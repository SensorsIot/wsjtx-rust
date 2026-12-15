//! WstxPCClock::PCTimeLink, carried by WstxCarriers::OperatingSystem: the filler of PcTimeSeam.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::port::{MonotonicMs, TimeOfDayMs};
use crate::seams::{PcTimeReading, PcTimeSeam};

/// The filler of PcTimeSeam: the clock of the PC the shack runs on.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemPcTime;

impl PcTimeSeam for OperatingSystemPcTime {
    fn read(&self) -> PcTimeReading {
        // Only the time of day is read between the two counts, so that the bracket stays short.
        let frequency = performance_frequency();
        let before = performance_counter();
        let time_of_day = SystemTime::now();
        let after = performance_counter();
        PcTimeReading {
            monotonic: MonotonicMs(ms_rounded_down(before, frequency)),
            time_of_day: TimeOfDayMs(unix_ms_rounded_down(time_of_day)),
            monotonic_after: MonotonicMs(ms_rounded_up(after, frequency)),
        }
    }
}

#[link(name = "kernel32")]
extern "system" {
    fn QueryPerformanceCounter(count: *mut i64) -> i32;
    fn QueryPerformanceFrequency(frequency: *mut i64) -> i32;
}

/// The performance counter, in counts from its own origin.
#[allow(unsafe_code)] // Windows gives the performance counter through its C interface only.
fn performance_counter() -> i64 {
    let mut count = 0;
    // SAFETY: `count` is a valid, aligned i64 that Windows writes during the call only.
    let done = unsafe { QueryPerformanceCounter(&mut count) };
    assert!(done != 0, "Windows gives the counter since Windows XP");
    count
}

/// The counts of the performance counter in a second.
#[allow(unsafe_code)] // Windows gives the frequency through its C interface only.
fn performance_frequency() -> i64 {
    let mut frequency = 0;
    // SAFETY: `frequency` is a valid, aligned i64 that Windows writes during the call only.
    let done = unsafe { QueryPerformanceFrequency(&mut frequency) };
    assert!(
        done != 0 && frequency > 0,
        "Windows gives the frequency since Windows XP"
    );
    frequency
}

fn ms_rounded_down(count: i64, frequency: i64) -> i64 {
    to_i64((i128::from(count) * 1000).div_euclid(i128::from(frequency)))
}

fn ms_rounded_up(count: i64, frequency: i64) -> i64 {
    to_i64(-(-i128::from(count) * 1000).div_euclid(i128::from(frequency)))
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
    to_i64(since_epoch.div_euclid(1_000_000))
}

fn to_i64(ms: i128) -> i64 {
    i64::try_from(ms).expect("Windows' clocks in ms fit an i64")
}

#[cfg(test)]
mod tests;
