//! The test of the TestFake itself; it carries no TestTag.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::FakePcTime;
use wstx_shacktime::*;

#[test]
fn fake_pc_time_gives_the_time_of_day_the_test_sets() {
    let pc = Rc::new(Cell::new(5000));
    let fake = FakePcTime(pc.clone());
    assert_eq!(fake.time_of_day(), TimeOfDayMs(5000));
    pc.set(4600);
    assert_eq!(fake.time_of_day(), TimeOfDayMs(4600));
}
