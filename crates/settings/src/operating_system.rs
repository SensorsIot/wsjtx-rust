//! WstxCarriers::OperatingSystem as the settings use it: the filler of PcAudioSeam, which reads
//! the PC's active AudioEndpoints and opens none of them.
//!
//! Windows PowerShell reads them where Windows keeps them: each AudioEndpoint of the registry
//! of Windows' audio (MMDevices) whose state is active and whose device node is present, by its
//! id; its friendly name, its container and its device node's parents from Plug and Play.
//! Nothing is opened for it.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use crate::audio::{AudioDirection, AudioEndpointsReading, ReadAudioEndpoint, ReadAudioEndpoints};
use crate::seams::PcAudioSeam;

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
        thread::spawn(move || {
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

/// The reading `script` prints, or why there is none: what went wrong and the script's errors.
pub(crate) fn run_script(script: &str, limit: Duration) -> Result<Vec<ReadAudioEndpoint>, String> {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let powershell = std::path::Path::new(&root)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let mut child = Command::new(powershell)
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
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
}

/// The script that prints each active AudioEndpoint as a line `E`, its direction (`I` input,
/// `O` output), its id, its friendly name, its container and its USB parent, separated by
/// tabs, each value in base64 of its UTF-8 (empty for an empty value) and `-` where it cannot
/// be read; then `END`.
///
/// The friendly name is Plug and Play's; where it has none, the audio registry's description
/// and interface name, as "description (interface)". The container is absent where Windows
/// gives none or its null container. The USB parent is the parent of the USB device node the
/// AudioEndpoint belongs to: the node above it, and above a USB interface of a composite device
/// (`&MI_` in its instance id) the composite device; absent where that node is no USB node.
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
$root = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\'
$noContainer = '{00000000-0000-0000-ffff-ffffffffffff}'
$active = New-Object System.Collections.ArrayList
foreach ($flow in @(@('Capture', '1', 'I'), @('Render', '0', 'O'))) {
    foreach ($key in @(Get-ChildItem -LiteralPath ($root + $flow[0]))) {
        $state = (Get-ItemProperty -LiteralPath $key.PSPath -Name DeviceState).DeviceState
        if (($state -band 0x0F) -ne 1) { continue }
        $id = '{0.0.' + $flow[1] + '.00000000}.' + $key.PSChildName
        [void]$active.Add(@($flow[2], $id, ('SWD\MMDEVAPI\' + $id), $key.PSPath))
    }
}
$present = @{}; $name = @{}; $container = @{}; $parent = @{}
if ($active.Count -gt 0) {
    $nodes = @($active | ForEach-Object { $_[2] })
    $keys = 'DEVPKEY_Device_FriendlyName', 'DEVPKEY_Device_ContainerId', 'DEVPKEY_Device_Parent'
    foreach ($p in @(Get-PnpDeviceProperty -InstanceId $nodes -KeyName $keys -ThrottleLimit 1 -ErrorAction SilentlyContinue -ErrorVariable unread)) {
        $present[$p.InstanceId] = $true
        if ($null -eq $p.Data -or "$($p.Data)" -eq '') { continue }
        if ($p.KeyName -eq 'DEVPKEY_Device_FriendlyName') { $name[$p.InstanceId] = "$($p.Data)" }
        elseif ($p.KeyName -eq 'DEVPKEY_Device_ContainerId') {
            $c = "$($p.Data)".Trim('{', '}').ToLowerInvariant()
            if ('{' + $c + '}' -ne $noContainer) { $container[$p.InstanceId] = '{' + $c + '}' }
        }
        else { $parent[$p.InstanceId] = "$($p.Data)" }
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
$cursor = @{}; $usb = @{}
for ($k = 0; $k -lt $found.Count; $k++) { $cursor[$k] = $parent[$found[$k][2]] }
for ($round = 0; $round -lt 16; $round++) {
    $ask = @()
    for ($k = 0; $k -lt $found.Count; $k++) {
        $c = $cursor[$k]
        if ($usb.ContainsKey($k) -or -not $c) { continue }
        if ($c -notlike 'USB\*') { $usb[$k] = $null; continue }
        if (-not $parent.ContainsKey($c)) { $ask += $c }
    }
    $ask = @($ask | Select-Object -Unique)
    if ($ask.Count -gt 0) {
        foreach ($p in @(Get-PnpDeviceProperty -InstanceId $ask -KeyName 'DEVPKEY_Device_Parent' -ThrottleLimit 1 -ErrorAction SilentlyContinue)) {
            if ($null -ne $p.Data -and "$($p.Data)" -ne '') { $parent[$p.InstanceId] = "$($p.Data)" }
        }
        foreach ($a in $ask) { if (-not $parent.ContainsKey($a)) { $parent[$a] = $null } }
    }
    $moved = $false
    for ($k = 0; $k -lt $found.Count; $k++) {
        $c = $cursor[$k]
        if ($usb.ContainsKey($k) -or -not $c) { continue }
        if ($c -like 'USB\*' -and $c -notlike '*&MI_*') { $usb[$k] = $parent[$c] }
        else { $cursor[$k] = $parent[$c]; $moved = $true }
    }
    if (-not $moved) { break }
}
$lines = New-Object System.Collections.ArrayList
for ($k = 0; $k -lt $found.Count; $k++) {
    $f = $found[$k]
    [void]$lines.Add('E' + "`t" + $f[0] + "`t" + (V $f[1]) + "`t" + (V $name[$f[2]]) + "`t" + (V $container[$f[2]]) + "`t" + (V $usb[$k]))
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
            let [kind, direction, id, name, container, usb] = fields[..] else {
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
                container_id: value(container)?,
                usb_parent: value(usb)?,
            })
        })
        .collect()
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
    if bytes.len() % 4 != 0 {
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
