//! WsjtRustCarriers::OperatingSystem as the settings use it: the fillers of TimerSeam and
//! RandomSeam, and that of PcAudioSeam, which reads the PC's active AudioEndpoints and opens none
//! of them.
//!
//! Windows PowerShell reads them where Windows keeps them: each AudioEndpoint of the registry
//! of Windows' audio (MMDevices) whose state is active and whose device node is present, by its
//! id; its friendly name and its container from Plug and Play; the device nodes above it from
//! Windows' Configuration Manager.
//! Nothing is opened for it.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use crate::audio::{AudioDirection, AudioEndpointsReading, ReadAudioEndpoint, ReadAudioEndpoints};
use crate::seams::{PcAudioSeam, RandomSeam, TimerId, TimerSeam};

/// Starts a thread with a name, as `thread::spawn` starts one without.
pub(crate) fn spawn_named<T: Send + 'static>(
    name: &str,
    run: impl FnOnce() -> T + Send + 'static,
) -> thread::JoinHandle<T> {
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(run)
        .expect("the PC starts the threads of the program")
}

/// The filler of TimerSeam: each timer waits on a thread of its own, and its identity goes to
/// `elapsed`, for ShackSettings::timer_elapsed.
pub struct OperatingSystemTimer {
    elapsed: Sender<TimerId>,
}

impl OperatingSystemTimer {
    /// The filler that sends the identity of each elapsed timer to `elapsed`.
    pub fn new(elapsed: Sender<TimerId>) -> Self {
        OperatingSystemTimer { elapsed }
    }
}

impl TimerSeam for OperatingSystemTimer {
    fn start_timer(&mut self, timer: TimerId, after_seconds: i64) {
        let elapsed = self.elapsed.clone();
        let wait = Duration::from_secs(u64::try_from(after_seconds).unwrap_or(0));
        spawn_named("settings-timer", move || {
            thread::sleep(wait);
            // The receiver is gone when the shack has ended; the timer is then for nobody.
            let _ = elapsed.send(timer);
        });
    }
}

/// The filler of RandomSeam.
pub struct OperatingSystemRandom;

impl RandomSeam for OperatingSystemRandom {
    fn random_u32(&mut self) -> u32 {
        // The standard library draws the keys of each RandomState from the operating system's
        // random source; the keyed hash of nothing spreads them evenly over the bits.
        let [a, b, c, d, ..] = RandomState::new().build_hasher().finish().to_le_bytes();
        u32::from_le_bytes([a, b, c, d])
    }
}

/// The filler of PcAudioSeam: each read runs on a thread of its own, and its
/// AudioEndpointsReading goes to `readings`, for ShackSettings::audio_endpoints_reading.
pub struct OperatingSystemPcAudio {
    readings: Sender<AudioEndpointsReading>,
}

impl OperatingSystemPcAudio {
    /// The filler that sends each reading to `readings`.
    pub fn new(readings: Sender<AudioEndpointsReading>) -> Self {
        OperatingSystemPcAudio { readings }
    }
}

impl PcAudioSeam for OperatingSystemPcAudio {
    fn read_audio_endpoints(&mut self, read: ReadAudioEndpoints) {
        let readings = self.readings.clone();
        spawn_named("audio-endpoints", move || {
            let limit = Duration::from_secs(
                u64::try_from(ReadAudioEndpoints::ANSWER_MAX_SECONDS).unwrap_or(5),
            );
            let reading = match read_endpoints(limit) {
                Some(endpoints) => AudioEndpointsReading {
                    read: read.read,
                    endpoints,
                    failed: false,
                },
                None => AudioEndpointsReading {
                    read: read.read,
                    endpoints: Vec::new(),
                    failed: true,
                },
            };
            // The receiver is gone when the shack has ended; the reading is then for nobody.
            let _ = readings.send(reading);
        });
    }
}

/// The PC's active AudioEndpoints, in the order Windows gives them; `None` where they, or the
/// id or the name of one of them, cannot be read within `limit`.
pub(crate) fn read_endpoints(limit: Duration) -> Option<Vec<ReadAudioEndpoint>> {
    run_script(READ_SCRIPT, limit).ok()
}

/// CREATE_NO_WINDOW of Windows' process creation flags ('CL-005-23').
pub(crate) const NO_WINDOW: u32 = 0x0800_0000;

/// Windows PowerShell, which Windows names in PATH.
const POWERSHELL: &str = "powershell.exe";

/// The reading `script` prints, or why there is none: what went wrong and the script's errors.
pub(crate) fn run_script(script: &str, limit: Duration) -> Result<Vec<ReadAudioEndpoint>, String> {
    let mut child = Command::new(POWERSHELL)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
            &encoded_command(script),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|e| format!("PowerShell does not start: {e}"))?;
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let deadline = Instant::now() + limit;
    let exit = loop {
        match child.try_wait() {
            Ok(Some(exit)) => break Some(exit),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let text = out.join().unwrap_or_default();
    let errors = String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned();
    match exit {
        None => Err(format!("no reading within {limit:?}")),
        Some(exit) if !exit.success() => Err(format!("PowerShell ended with {exit}: {errors}")),
        Some(_) => std::str::from_utf8(&text)
            .ok()
            .and_then(parse_reading)
            .ok_or_else(|| {
                let shown = String::from_utf8_lossy(&text);
                format!("the output is no reading: {shown:?} {errors}")
            }),
    }
}

/// The bytes of a pipe until it closes, read on a thread of their own.
fn drain(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<Vec<u8>> {
    spawn_named("powershell-pipe", move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
}

/// The script that prints each active AudioEndpoint as a line `E`, its direction (`I` input,
/// `O` output), its id, its friendly name, its container and the instance ids of its device node
/// and of each one above it, the nearest first, a line each; separated by tabs, each value in
/// base64 of its UTF-8 (empty for an empty value) and `-` where it cannot be read; then `END`.
///
/// The friendly name is Plug and Play's; where it has none, the audio registry's description
/// and interface name, as "description (interface)". The device nodes above come from the
/// Configuration Manager: Get-PnpDeviceProperty takes over 0.1 s for each of them, more in all
/// than ReadAudioEndpoints::ANSWER_MAX_SECONDS leaves.
///
/// `-ThrottleLimit 1` asks Plug and Play for one device node after the other: asked for several
/// at once, Get-PnpDeviceProperty gives the answer of some nodes twice and that of others not at
/// all, without an error. An active AudioEndpoint is left out only where Windows says that its
/// device node is not found; without an answer for it the script fails.
pub(crate) const READ_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
function B([string]$t) { [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($t)) }
function V($t) { if ($null -eq $t) { '-' } else { B "$t" } }
Add-Type -Namespace WsjtRust -Name Nodes -MemberDefinition @'
[DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
public static extern int CM_Locate_DevNodeW(out uint node, string id, int flags);
[DllImport("cfgmgr32.dll")]
public static extern int CM_Get_Parent(out uint parent, uint node, int flags);
[DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
public static extern int CM_Get_Device_IDW(uint node, System.Text.StringBuilder id, int length, int flags);
'@
function Chain([string]$id) {
    [uint32]$node = 0
    if ([WsjtRust.Nodes]::CM_Locate_DevNodeW([ref]$node, $id, 0) -ne 0) { return $null }
    $chain = @()
    do {
        $text = New-Object System.Text.StringBuilder 201
        if ([WsjtRust.Nodes]::CM_Get_Device_IDW($node, $text, $text.Capacity, 0) -ne 0) { break }
        $chain += $text.ToString()
        [uint32]$above = 0
        $more = [WsjtRust.Nodes]::CM_Get_Parent([ref]$above, $node, 0) -eq 0
        $node = $above
    } while ($more)
    $chain -join "`n"
}
$root = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\'
$active = New-Object System.Collections.ArrayList
foreach ($flow in @(@('Capture', '1', 'I'), @('Render', '0', 'O'))) {
    foreach ($key in @(Get-ChildItem -LiteralPath ($root + $flow[0]))) {
        $state = (Get-ItemProperty -LiteralPath $key.PSPath -Name DeviceState).DeviceState
        if (($state -band 0x0F) -ne 1) { continue }
        $id = '{0.0.' + $flow[1] + '.00000000}.' + $key.PSChildName
        [void]$active.Add(@($flow[2], $id, ('SWD\MMDEVAPI\' + $id), $key.PSPath))
    }
}
$present = @{}; $name = @{}; $container = @{}
if ($active.Count -gt 0) {
    $nodes = @($active | ForEach-Object { $_[2] })
    $keys = 'DEVPKEY_Device_FriendlyName', 'DEVPKEY_Device_ContainerId'
    foreach ($p in @(Get-PnpDeviceProperty -InstanceId $nodes -KeyName $keys -ThrottleLimit 1 -ErrorAction SilentlyContinue -ErrorVariable unread)) {
        $present[$p.InstanceId] = $true
        if ($null -eq $p.Data -or "$($p.Data)" -eq '') { continue }
        if ($p.KeyName -eq 'DEVPKEY_Device_FriendlyName') { $name[$p.InstanceId] = "$($p.Data)" }
        else { $container[$p.InstanceId] = "$($p.Data)" }
    }
    $absent = @($unread | Where-Object { $_.FullyQualifiedErrorId -like 'CmdletizationQuery_NotFound*' } | ForEach-Object { "$($_.TargetObject)" })
    foreach ($n in $nodes) {
        if (-not $present.ContainsKey($n) -and $absent -notcontains $n) { throw "no answer for $n" }
    }
}
$found = New-Object System.Collections.ArrayList
foreach ($f in $active) { if ($present.ContainsKey($f[2])) { [void]$found.Add($f) } }
foreach ($f in $found) {
    if ($name.ContainsKey($f[2])) { continue }
    $props = Get-ItemProperty -LiteralPath ($f[3] + '\Properties') -ErrorAction SilentlyContinue
    if ($null -eq $props) { continue }
    $desc = $props.'{a45c254e-df1c-4efd-8020-67d146a850e0},2'
    $face = $props.'{b3f8fa53-0004-438e-9003-51a46e139bfc},6'
    if ($desc -and $face) { $name[$f[2]] = "$desc ($face)" }
}
$lines = New-Object System.Collections.ArrayList
foreach ($f in $found) {
    [void]$lines.Add('E' + "`t" + $f[0] + "`t" + (V $f[1]) + "`t" + (V $name[$f[2]]) + "`t" + (V $container[$f[2]]) + "`t" + (V (Chain $f[2])))
}
[void]$lines.Add('END')
[Console]::Out.Write(($lines -join "`n") + "`n")
"#;

/// The script as PowerShell's -EncodedCommand takes it: base64 of its UTF-16LE.
pub(crate) fn encoded_command(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    base64_encode(&bytes)
}

/// The AudioEndpoints of the script's output; `None` where it did not end, a line is not of
/// its form, or an id or a name cannot be read.
pub(crate) fn parse_reading(text: &str) -> Option<Vec<ReadAudioEndpoint>> {
    let mut lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    while lines.last() == Some(&"") {
        lines.pop();
    }
    if lines.pop() != Some("END") {
        return None;
    }
    lines
        .into_iter()
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [kind, direction, id, name, container, nodes] = fields[..] else {
                return None;
            };
            if kind != "E" {
                return None;
            }
            let direction = match direction {
                "I" => AudioDirection::Input,
                "O" => AudioDirection::Output,
                _ => return None,
            };
            Some(ReadAudioEndpoint {
                id: value(id)??,
                friendly_name: value(name)??,
                direction,
                container_id: value(container)?.and_then(|c| container_of(&c)),
                usb_parent: value(nodes)?.and_then(|n| usb_parent_of(&n)),
            })
        })
        .collect()
}

/// The containers Windows gives devices that have none of their own.
const NULL_CONTAINERS: [&str; 2] = [
    "{00000000-0000-0000-ffff-ffffffffffff}",
    "{00000000-0000-0000-0000-000000000000}",
];

/// RadioPlace::container of a thing whose device Windows puts in `container`.
fn container_of(container: &str) -> Option<String> {
    let guid = container.trim_matches(['{', '}']).to_ascii_lowercase();
    let container = format!("{{{guid}}}");
    (!NULL_CONTAINERS.contains(&container.as_str())).then_some(container)
}

/// RadioPlace::usbParent of a thing whose device node and those above it are `nodes`, an
/// instance id a line, the nearest first.
fn usb_parent_of(nodes: &str) -> Option<String> {
    let mut nodes = nodes.lines();
    nodes.find(|id| {
        let id = id.to_ascii_uppercase();
        id.starts_with("USB\\") && !id.contains("&MI_")
    })?;
    nodes.next().map(str::to_owned)
}

/// A field: `Some(None)` where it cannot be read (`-`), `None` where it is not base64 of UTF-8.
fn value(field: &str) -> Option<Option<String>> {
    if field == "-" {
        return Some(None);
    }
    String::from_utf8(base64_decode(field)?).ok().map(Some)
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (index, chunk) in bytes.chunks(4).enumerate() {
        let last = index + 1 == bytes.len() / 4;
        let pad = chunk.iter().rev().take_while(|&&b| b == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &b in &chunk[..4 - pad] {
            let digit = ALPHABET.iter().position(|&a| a == b)?;
            n = (n << 6) | u32::try_from(digit).ok()?;
        }
        n <<= 6 * u32::try_from(pad).ok()?;
        let [_, high, middle, low] = n.to_be_bytes();
        out.extend_from_slice(&[high, middle, low][..3 - pad]);
    }
    Some(out)
}

#[cfg(test)]
mod tests;
