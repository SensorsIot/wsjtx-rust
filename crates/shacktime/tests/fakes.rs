//! The tests of the TestFake and of the ExpectedValues themselves; they carry no TestTag.

mod common;

use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use common::windows::{unix_ms, Windows};
use common::FakePcTime;
use wsjt_rust_shacktime::*;

#[test]
fn fake_pc_time_gives_the_time_of_day_the_test_sets() {
    let pc = Arc::new(AtomicI64::new(5000));
    let fake = FakePcTime(pc.clone());
    assert_eq!(fake.time_of_day(), TimeOfDayMs(5000));
    pc.store(4600, SeqCst);
    assert_eq!(fake.time_of_day(), TimeOfDayMs(4600));
}

/// The own test of unix_ms: the year 2000 starts 125911584000000000 times 100 ns after the year
/// 1601 and 946684800 s after the year 1970, in UTC; the time is rounded down.
#[test]
fn unix_ms_counts_whole_ms_from_1970() {
    assert_eq!(unix_ms(125_911_584_000_019_999), 946_684_800_001);
}

/// The script's own test: its time of day is the PC's.
#[test]
fn windows_answers_with_the_pcs_time_of_day() {
    Windows::start().assert_reads_the_time_of_day(|| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        now.as_millis() as i64
    });
}
