//! TC-044-025 on the PC itself: its serial ports read, none opened ('CL-044-22'). What the PC
//! cannot be made to give stands in crates/radiocontroller/tests/tc_044_025_serial_ports.rs.
//!
//! The ExpectedValues come from Windows by another way than the product's (common::windows_ports):
//! the names of the ports from the registry key in which the drivers enter them
//! (HARDWARE\DEVICEMAP\SERIALCOMM), the rest from Plug and Play. The reading is done at the
//! CodeSeam, so that no RadioController asks for a radio on a port it names.

mod common;

use std::thread;
use std::time::{Duration, Instant};

use common::civ;
use common::windows_ports::{expected, in_order};
use wsjt_rust_radiocontroller::{PcSerialPort, SerialPortsSeam, WindowsSerialPorts};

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

// Proves: TC-044-025-P
#[test]
fn the_serial_ports_of_the_pc_are_read() {
    let expected = expected();
    assert_eq!(read(&mut WindowsSerialPorts::new()), expected);
}

/// Needed: the simulator's port or the real IC-7300's (common::real), free; no simulator behind it.
/// The test holds that port open, so that nobody else can open it.
// Proves: TC-044-025-N
#[test]
#[ignore = "needs the simulator's port or the real IC-7300's, free; see common::real"]
fn a_port_another_program_has_open_is_read_like_the_others() {
    let mut ports = WindowsSerialPorts::new();
    let free = read(&mut ports);
    let port = common::real::port();
    assert!(free.iter().any(|p| p.name == port), "{free:#?}");
    let held = civ::open_port();
    assert_eq!(read(&mut ports), free);
    drop(held);
}
