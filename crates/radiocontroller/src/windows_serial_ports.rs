//! The serial ports as Windows keeps them, read by Windows PowerShell: their names from the map of
//! the present ones in the registry, the rest from the device node of each and those above it.
//! Nothing is opened for it ('CL-044-22').

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::serial_ports::{PcSerialPort, SerialPortsUnreadable};

/// Without an end by then the ports count as unreadable. A PC with much to do took 15.5 s.
const READ_MAX: Duration = Duration::from_secs(60);

/// CREATE_NO_WINDOW of Windows' process creation flags.
const NO_WINDOW: u32 = 0x0800_0000;

/// Prints each port as a line `P`, its name, its friendly name, its container and the instance ids
/// of its device node and of each one above it, the nearest first; separated by tabs, a value that
/// cannot be read empty; then `END`.
const READ_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Add-Type -Namespace WsjtRust -Name Nodes -MemberDefinition @'
[DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
public static extern int CM_Locate_DevNodeW(out uint node, string id, int flags);
[DllImport("cfgmgr32.dll")]
public static extern int CM_Get_Parent(out uint parent, uint node, int flags);
[DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
public static extern int CM_Get_Device_IDW(uint node, System.Text.StringBuilder id, int length, int flags);
'@
$tab = [string][char]9
function Chain([string]$id) {
    [uint32]$node = 0
    if ([WsjtRust.Nodes]::CM_Locate_DevNodeW([ref]$node, $id, 0) -ne 0) { return }
    do {
        $text = New-Object System.Text.StringBuilder 201
        if ([WsjtRust.Nodes]::CM_Get_Device_IDW($node, $text, $text.Capacity, 0) -ne 0) { return }
        $text.ToString()
        [uint32]$above = 0
        $more = [WsjtRust.Nodes]::CM_Get_Parent([ref]$above, $node, 0) -eq 0
        $node = $above
    } while ($more)
}
$names = @()
$map = 'HKLM:\HARDWARE\DEVICEMAP\SERIALCOMM'
if (Test-Path -LiteralPath $map) {
    $key = Get-Item -LiteralPath $map
    $names = @($key.GetValueNames() | ForEach-Object { [string]$key.GetValue($_) })
}
$device = @{}
if ($names.Count -gt 0) {
    foreach ($d in @(Get-PnpDevice -PresentOnly -Class Ports, Modem -ErrorAction SilentlyContinue)) {
        $at = 'HKLM:\SYSTEM\CurrentControlSet\Enum\' + $d.InstanceId
        $set = Get-ItemProperty -LiteralPath ($at + '\Device Parameters') -ErrorAction SilentlyContinue
        if ($null -eq $set -or -not $set.PortName) { continue }
        $of = Get-ItemProperty -LiteralPath $at -ErrorAction SilentlyContinue
        $device[[string]$set.PortName] = @([string]$d.FriendlyName, [string]$of.ContainerID) + @(Chain $d.InstanceId)
    }
}
$lines = @($names | ForEach-Object { (@('P', $_) + @($device[$_])) -join $tab }) + 'END'
$bytes = [Text.Encoding]::UTF8.GetBytes($lines -join [string][char]10)
$out = [Console]::OpenStandardOutput()
$out.Write($bytes, 0, $bytes.Length)
$out.Flush()
"#;

/// The PC's serial ports. It waits for them.
pub(crate) fn read() -> Result<Vec<PcSerialPort>, SerialPortsUnreadable> {
    read_within(READ_MAX)
}

fn read_within(limit: Duration) -> Result<Vec<PcSerialPort>, SerialPortsUnreadable> {
    let text = output_of(READ_SCRIPT, limit).ok_or(SerialPortsUnreadable)?;
    ports_of(&text).ok_or(SerialPortsUnreadable)
}

/// What the script prints; none where it does not start, fails or does not end within `limit`.
fn output_of(script: &str, limit: Duration) -> Option<String> {
    let mut child = Command::new("powershell.exe")
        .args(["-NoLogo", "-NoProfile", "-NonInteractive"])
        .args(["-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut pipe = child.stdout.take()?;
    let text = thread::Builder::new()
        .name("serial-ports-script".to_owned())
        .spawn(move || {
            let mut bytes = Vec::new();
            pipe.read_to_end(&mut bytes).map(|_| bytes)
        })
        .expect("the PC starts the threads of the program");
    let begun = Instant::now();
    let exit = loop {
        match child.try_wait() {
            Ok(Some(exit)) => break exit,
            Ok(None) if begun.elapsed() < limit => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let bytes = text.join().ok()?.ok()?;
    exit.success().then_some(())?;
    String::from_utf8(bytes).ok()
}

/// The ports of the script's output; none where it did not come to its end.
fn ports_of(text: &str) -> Option<Vec<PcSerialPort>> {
    let (lines, _) = text.split_once("END")?;
    lines
        .lines()
        .map(|line| {
            let mut fields = line.split('\t');
            if fields.next() != Some("P") {
                return None;
            }
            let name = fields.next()?.to_owned();
            let mut value = || fields.next().filter(|v| !v.is_empty()).map(str::to_owned);
            let (friendly_name, container) = (value(), value());
            let nodes: Vec<&str> = fields.collect();
            Some(PcSerialPort {
                name,
                friendly_name,
                usb_vendor: usb_number(&nodes, "VID_"),
                usb_product: usb_number(&nodes, "PID_"),
                container: container.as_deref().and_then(container_of),
                usb_parent: usb_parent_of(&nodes),
            })
        })
        .collect()
}

/// The four hexadecimal digits after `mark` in the nearest USB device node.
fn usb_number(nodes: &[&str], mark: &str) -> Option<String> {
    let id = nodes
        .iter()
        .map(|id| id.to_ascii_uppercase())
        .find(|id| id.starts_with("USB\\VID_"))?;
    let digits = id.split_once(mark)?.1.get(..4)?;
    digits
        .bytes()
        .all(|b| b.is_ascii_hexdigit())
        .then(|| digits.to_owned())
}

/// The containers Windows gives devices that have none of their own.
const NULL_CONTAINERS: [&str; 2] = [
    "{00000000-0000-0000-ffff-ffffffffffff}",
    "{00000000-0000-0000-0000-000000000000}",
];

/// RadioPlace::container, written as the settings write an AudioEndpoint's, with which it is
/// compared.
fn container_of(container: &str) -> Option<String> {
    let guid = container.trim_matches(['{', '}']).to_ascii_lowercase();
    let container = format!("{{{guid}}}");
    (!NULL_CONTAINERS.contains(&container.as_str())).then_some(container)
}

/// RadioPlace::usbParent of the device nodes from the port's own upwards.
fn usb_parent_of(nodes: &[&str]) -> Option<String> {
    let device = nodes.iter().position(|id| {
        let id = id.to_ascii_uppercase();
        id.starts_with("USB\\") && !id.contains("&MI_")
    })?;
    nodes.get(device + 1).map(|&id| id.to_owned())
}

#[cfg(test)]
mod tests;
