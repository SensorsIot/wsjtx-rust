//! WsjtRustPCClock::PCTimeLink, carried by WsjtRustCarriers::OperatingSystem: the filler of
//! PcTimeSeam.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::port::TimeOfDayMs;
use crate::seams::PcTimeSeam;

/// The filler of PcTimeSeam: the clock of the PC the shack runs on.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemPcTime;

impl PcTimeSeam for OperatingSystemPcTime {
    fn time_of_day(&self) -> TimeOfDayMs {
        TimeOfDayMs(unix_ms_rounded_down(SystemTime::now()))
    }
}

/// `time` as Unix time in whole ms.
fn unix_ms_rounded_down(time: SystemTime) -> i64 {
    let ns = |duration: Duration| {
        i128::try_from(duration.as_nanos()).expect("a Duration in ns is below 2^94")
    };
    let since_epoch = match time.duration_since(UNIX_EPOCH) {
        Ok(after) => ns(after),
        Err(before) => -ns(before.duration()),
    };
    i64::try_from(since_epoch.div_euclid(1_000_000)).expect("Windows' clocks in ms fit an i64")
}

#[cfg(test)]
mod tests;
