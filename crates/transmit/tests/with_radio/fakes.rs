//! The tests' own way to the radio's port (`civ`) opens it at the rate given.

use crate::civ;
use crate::real::{baud, port};

const DIAL_HZ: u64 = 14_074_000;

/// The tests' own way to the port. A port keeps the rate the last program left there, and a com0com
/// pair may carry data between two rates, so the rate is read back from Windows.
#[test]
#[ignore = "needs the IC-7300 simulator or the real IC-7300; see `real`"]
fn a_port_left_at_another_rate_is_opened_at_the_rate_given() {
    let _radio = civ::kept();
    let given = u32::try_from(baud()).expect("a rate in baud");
    let left = if given == 19_200 { 4_800 } else { 19_200 };
    civ::set_line(&civ::open_port(), left);
    let as_left = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!(r"\\.\{}", port()))
        .expect("the port");
    assert_eq!(civ::line_of(&as_left).baud, left, "the port keeps its rate");
    drop(as_left);
    let opened = civ::open_port();
    let line = civ::line_of(&opened);
    let read_back = (line.baud, line.data_bits, line.parity, line.stop_bits);
    assert_eq!(read_back, (given, 8, 0, 0));
    drop(opened);
    civ::set_dial_hz(DIAL_HZ);
    assert_eq!(civ::dial_hz(), DIAL_HZ as f64, "the radio answers");
}
