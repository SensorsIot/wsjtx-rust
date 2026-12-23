//! The test of the TestFake itself; it carries no TestTag.

mod common;

use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::Arc;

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
