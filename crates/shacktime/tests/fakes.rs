//! The tests of the TestFakes and the fixtures themselves; they carry no TestTag.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::*;
use wstx_shacktime::*;

#[test]
fn fake_pc_time_gives_the_times_the_test_sets_and_counts_its_readings() {
    let pc = Rc::new(RefCell::new(PcClock {
        time_of_day_ms: 5000,
        monotonic_ms: 70,
        bracket_ms: 2,
        readings: 0,
    }));
    let fake = FakePcTime(pc.clone());
    let reading = |monotonic, time_of_day, monotonic_after| PcTimeReading {
        monotonic: MonotonicMs(monotonic),
        time_of_day: TimeOfDayMs(time_of_day),
        monotonic_after: MonotonicMs(monotonic_after),
    };
    assert_eq!(fake.read(), reading(70, 5000, 72));
    pc.borrow_mut().time_of_day_ms -= 400;
    pc.borrow_mut().bracket_ms = 3;
    assert_eq!(fake.read(), reading(70, 4600, 73));
    assert_eq!(pc.borrow().readings, 2);
}

#[test]
fn fake_receive_counts_each_step_it_is_told_of() {
    let told = Rc::new(Cell::new(0));
    let mut fake = FakeReceive(told.clone());
    fake.pc_clock_stepped(PCClockStepped);
    fake.pc_clock_stepped(PCClockStepped);
    assert_eq!(told.get(), 2);
}

#[test]
fn period_lengths_are_read_from_the_sysml_model() {
    let (ft8, ft4) = (ft8_period_ms(), ft4_period_ms());
    assert!(ft4 > 1000, "{ft4}");
    assert_eq!(ft8, 2 * ft4, "two spans of FT4 in one of FT8");
}
