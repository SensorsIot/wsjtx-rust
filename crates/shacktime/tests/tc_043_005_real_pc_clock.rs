//! TC-043-005 'The time of day of the real PC clock', verifying CL-043-01 at CaseLevel 3.
//!
//! It works with the OperatingSystem of the PC it runs on: the product's own filler
//! OperatingSystemPcTime fills pcTimePort. It reads the PC clock and never sets it.
//!
//! The ExpectedValues come from Windows itself, asked by another process
//! (common::windows) just before and just after each read of the product: what the
//! product reads lies between the two. So no tolerance stands for the time the asking takes.
//!
//! Needed on the PC: Windows PowerShell.

mod common;

use common::windows::Windows;
use wsjt_rust_shacktime::*;

const ROUNDS: usize = 50;

// Proves: TC-043-005-P
#[test]
fn shack_time_runs_on_the_pcs_own_time_of_day() {
    let mut windows = Windows::start();
    let shack_time = ShackTime::new(ShackTimeSeams {
        pc_time: Box::new(OperatingSystemPcTime),
    });
    for _ in 0..ROUNDS {
        windows.assert_reads_the_time_of_day(|| shack_time.read_shack_time().0);
        windows.assert_reads_the_time_of_day(|| shack_time.read_slice_twin_time().time_of_day.0);
    }
}
