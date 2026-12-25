//! TC-044-025 on the PC itself: its serial ports read, none opened ('CL-044-22'). What the PC
//! cannot be made to give stands in crates/radiocontroller/tests/tc_044_025_serial_ports.rs.
//!
//! The ExpectedValues come from Windows by another way than the product's: the names of the ports
//! from the registry key in which the drivers enter them (HARDWARE\DEVICEMAP\SERIALCOMM), the rest
//! from Plug and Play. The reading is done at the CodeSeam, so that no RadioController asks for a
//! radio on a port it names.

mod common;

use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use common::civ;
use wsjt_rust_radiocontroller::{PcSerialPort, SerialPortsSeam, WindowsSerialPorts};

/// Each port of the PC as a line: its name, its friendly name, its vendor, its product, its
/// container and its USB parent, separated by tabs, the last two as RadioPlace defines them.
const EXPECTED: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
function P($id, $key) {
    (Get-PnpDeviceProperty -InstanceId $id -KeyName $key -ErrorAction SilentlyContinue).Data
}
$names = @()
if (Test-Path 'HKLM:\HARDWARE\DEVICEMAP\SERIALCOMM') {
    $key = Get-Item 'HKLM:\HARDWARE\DEVICEMAP\SERIALCOMM'
    $names = @($key.GetValueNames() | ForEach-Object { $key.GetValue($_) })
}
$devices = @(Get-CimInstance Win32_PnPEntity -Filter "Name LIKE '%(COM%'")
foreach ($name in $names) {
    $device = $devices | Where-Object { $_.Name.Contains("($name)") } | Select-Object -First 1
    $friendly = ''; $vendor = ''; $product = ''; $container = ''; $parent = ''
    if ($device) {
        $friendly = $device.Name
        $id = $device.PNPDeviceID
        if ($id -match 'VID_([0-9A-F]{4})') { $vendor = $Matches[1] }
        if ($id -match 'PID_([0-9A-F]{4})') { $product = $Matches[1] }
        $container = (Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Enum\$id").ContainerID
        $container = "$container".Trim('{', '}').ToLower()
        if ($container -match '^0{8}-0{4}-0{4}-(f{4}-f{12}|0{4}-0{12})$') { $container = '' }
        if ($container) { $container = "{$container}" }
        while ($id -and -not ($id -like 'USB\*' -and $id -notlike '*&MI_*')) {
            if ($id -like 'ROOT\*') { $id = $null; break }
            $id = P $id 'DEVPKEY_Device_Parent'
        }
        if ($id) { $parent = P $id 'DEVPKEY_Device_Parent' }
    }
    $name, $friendly, $vendor, $product, $container, $parent -join "`t"
}
"#;

/// The serial ports by the test's own way to them, read once for every test.
fn expected() -> &'static [PcSerialPort] {
    static PORTS: OnceLock<Vec<PcSerialPort>> = OnceLock::new();
    PORTS.get_or_init(ask_windows)
}

fn ask_windows() -> Vec<PcSerialPort> {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", EXPECTED])
        .output()
        .expect("Windows PowerShell runs");
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{errors}");
    let text = String::from_utf8(out.stdout).expect("UTF-8");
    let port = |line: &str| {
        let field = |n: usize| line.split('\t').nth(n).unwrap_or_default().trim();
        let given = |n: usize| Some(field(n).to_owned()).filter(|f| !f.is_empty());
        PcSerialPort {
            name: field(0).into(),
            friendly_name: given(1),
            usb_vendor: given(2),
            usb_product: given(3),
            container: given(4),
            usb_parent: given(5),
        }
    };
    let lines = text.trim_start_matches('\u{feff}').lines();
    in_order(lines.filter(|l| !l.is_empty()).map(port).collect())
}

/// In one order and one letter case: Windows spells an id in two ways.
fn in_order(mut ports: Vec<PcSerialPort>) -> Vec<PcSerialPort> {
    for port in &mut ports {
        for id in [
            &mut port.usb_vendor,
            &mut port.usb_product,
            &mut port.usb_parent,
        ] {
            *id = id.as_ref().map(|id| id.to_ascii_uppercase());
        }
    }
    ports.sort_by(|a, b| a.name.cmp(&b.name));
    ports
}

/// The serial ports as the product reads them.
#[track_caller]
fn read(ports: &mut WindowsSerialPorts) -> Vec<PcSerialPort> {
    ports.begin_reading();
    let begun = Instant::now();
    loop {
        if let Some(reading) = ports.reading() {
            assert_eq!(ports.reading(), None, "an end is given once");
            eprintln!("read in {:?}", begun.elapsed());
            return in_order(reading.expect("readable ports"));
        }
        // Twice what the product gives a reading (READ_MAX of windows_serial_ports).
        assert!(begun.elapsed() < Duration::from_secs(120), "no end");
        thread::sleep(Duration::from_millis(10));
    }
}

/// The own test of the ExpectedValues: Windows gives them, each with its name.
#[test]
fn windows_gives_the_expected_ports() {
    let ports = expected();
    eprintln!("{ports:#?}");
    assert!(ports.iter().all(|p| !p.name.is_empty()));
}

// Proves: TC-044-025-P
#[test]
fn the_serial_ports_of_the_pc_are_read() {
    let expected = expected();
    assert_eq!(read(&mut WindowsSerialPorts::new()), expected);
}

/// Needed: the com0com pair COM4/COM5 with COM4 free, no simulator; or the real IC-7300's port,
/// free (common::real). The test holds that port open, so that nobody else can open it.
// Proves: TC-044-025-N
#[test]
#[ignore = "needs COM4 of the com0com pair or the real IC-7300's port, free; see common::real"]
fn a_port_another_program_has_open_is_read_like_the_others() {
    let mut ports = WindowsSerialPorts::new();
    let free = read(&mut ports);
    let port = common::real::port();
    assert!(free.iter().any(|p| p.name == port), "{free:#?}");
    let held = civ::open_port();
    assert_eq!(read(&mut ports), free);
    drop(held);
}
