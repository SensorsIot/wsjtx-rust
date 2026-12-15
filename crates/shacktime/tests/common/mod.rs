//! What the tests of the part ShackTime share: the TestFakes of its neighbours, built from
//! PCTimePort and ReceiveShackTimePort, and the Bench that runs the part on them.
//!
//! The TestFake of the PC clock holds a time of day and a monotonic time that only the test moves:
//! together as time passes, the time of day alone as the PC clock steps or drifts.

// Each test file compiles this module for itself and uses a part of it.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::num::NonZeroU32;
use std::rc::Rc;

use wstx_shacktime::clock_correction_limits::{REQUEST_MAX_AGE_S, TX_BOUND_MS};
use wstx_shacktime::pc_reading_limits::BRACKET_MAX_MS;
use wstx_shacktime::*;

pub const AGE_MS: i64 = REQUEST_MAX_AGE_S * 1000;

/// The bracket of a reading that does not fail, so that the two monotonic times of a reading
/// differ.
pub const GOOD_BRACKET_MS: i64 = BRACKET_MAX_MS / 2;

/// The monotonic time at the start of each Bench, far from its time of day.
pub const MONOTONIC_START_MS: i64 = 4_321_987;

// ---------------------------------------------------------------------------------------------
// The period lengths: OperatingModeFigures (docs/sysml/settings/Settings.sysml). The crate has no
// constant for them.

/// An Integer attribute of OperatingModeFigures.
pub fn operating_mode_figure(name: &str) -> i64 {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/sysml/settings/Settings.sysml"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let (_, figures) = text
        .split_once("attribute def OperatingModeFigures {")
        .expect("OperatingModeFigures in Settings.sysml");
    let (_, value) = figures
        .split_once(&format!("attribute {name} : Integer = "))
        .unwrap_or_else(|| panic!("{name} in OperatingModeFigures"));
    let (value, _) = value.split_once(';').expect("the end of the value");
    value.parse().expect("an Integer")
}

pub fn ft8_period_ms() -> i64 {
    operating_mode_figure("ft8PeriodMs")
}

pub fn ft4_period_ms() -> i64 {
    operating_mode_figure("ft4PeriodMs")
}

// ---------------------------------------------------------------------------------------------
// The TestFakes.

/// The PC clock the test moves.
#[derive(Debug)]
pub struct PcClock {
    pub time_of_day_ms: i64,
    pub monotonic_ms: i64,
    /// How long a reading takes; beyond BRACKET_MAX_MS it fails.
    pub bracket_ms: i64,
    /// The readings made so far.
    pub readings: u32,
}

/// The TestFake of PCClock at ShackTime::pcTimePort.
pub struct FakePcTime(pub Rc<RefCell<PcClock>>);

impl PcTimeSeam for FakePcTime {
    fn read(&self) -> PcTimeReading {
        let mut pc = self.0.borrow_mut();
        pc.readings += 1;
        PcTimeReading {
            monotonic: MonotonicMs(pc.monotonic_ms),
            time_of_day: TimeOfDayMs(pc.time_of_day_ms),
            monotonic_after: MonotonicMs(pc.monotonic_ms + pc.bracket_ms),
        }
    }
}

/// The TestFake of one station's receive: it counts each pcClockStepped it is given.
pub struct FakeReceive(pub Rc<Cell<u32>>);

impl ReceiveShackTimeSeam for FakeReceive {
    fn pc_clock_stepped(&mut self, _: PCClockStepped) {
        self.0.set(self.0.get() + 1);
    }
}

// ---------------------------------------------------------------------------------------------
// The Bench.

/// The part at the shack's start, on the TestFakes of its neighbours.
pub struct Bench {
    pub shack_time: ShackTime,
    pub pc: Rc<RefCell<PcClock>>,
    told: Vec<Rc<Cell<u32>>>,
    /// The start of the span of FT8, and of FT4, in which the Bench starts.
    pub span_start: i64,
    pub ft8: i64,
}

impl Bench {
    /// A shack of one station, 1 s after the start of a span of FT8.
    pub fn new() -> Bench {
        Bench::of_stations(1)
    }

    pub fn of_stations(stations: usize) -> Bench {
        let ft8 = ft8_period_ms();
        // A day in 2025, a whole multiple of the period of FT8 from the epoch.
        let span_start = 1_755_000_000_000 / ft8 * ft8;
        let pc = Rc::new(RefCell::new(PcClock {
            time_of_day_ms: span_start + 1000,
            monotonic_ms: MONOTONIC_START_MS,
            bracket_ms: GOOD_BRACKET_MS,
            readings: 0,
        }));
        let told: Vec<Rc<Cell<u32>>> = (0..stations).map(|_| Rc::default()).collect();
        let receives = told
            .iter()
            .map(|t| Box::new(FakeReceive(t.clone())) as Box<dyn ReceiveShackTimeSeam>)
            .collect();
        let shack_time = ShackTime::new(ShackTimeSeams {
            pc_time: Box::new(FakePcTime(pc.clone())),
            receives,
        });
        Bench {
            shack_time,
            pc,
            told,
            span_start,
            ft8,
        }
    }

    /// Time passes: the time of day and the monotonic time move together.
    pub fn advance(&self, ms: i64) {
        let mut pc = self.pc.borrow_mut();
        pc.time_of_day_ms += ms;
        pc.monotonic_ms += ms;
    }

    /// Time passes until the PC clock shows this time of day.
    pub fn advance_to(&self, time_of_day_ms: i64) {
        let ms = time_of_day_ms - self.time_of_day();
        assert!(ms >= 0, "time passes forward only");
        self.advance(ms);
    }

    /// The PC clock moves against the monotonic time, by a step or by its drift.
    pub fn move_pc_clock(&self, ms: i64) {
        self.pc.borrow_mut().time_of_day_ms += ms;
    }

    /// Every reading from here on takes this long.
    pub fn readings_take(&self, ms: i64) {
        self.pc.borrow_mut().bracket_ms = ms;
    }

    pub fn readings_fail(&self) {
        self.readings_take(BRACKET_MAX_MS + 1);
    }

    pub fn readings_go_well(&self) {
        self.readings_take(GOOD_BRACKET_MS);
    }

    pub fn time_of_day(&self) -> i64 {
        self.pc.borrow().time_of_day_ms
    }

    fn request(&mut self, difference_ms: i64, coarse_change: bool, period_ms: i64) {
        let period = u32::try_from(period_ms).expect("a period length");
        self.shack_time
            .clock_correction_request(ClockCorrectionRequest {
                difference_ms,
                coarse_change,
                period_ms: NonZeroU32::new(period).expect("a period length"),
            });
    }

    /// A request to the stations heard, of a station on FT8.
    pub fn ask(&mut self, difference_ms: i64) {
        self.request(difference_ms, false, self.ft8);
    }

    /// A request to the stations heard, of a station on FT4.
    pub fn ask_on_ft4(&mut self, difference_ms: i64) {
        self.request(difference_ms, false, ft4_period_ms());
    }

    /// A coarse request, of a station on FT8.
    pub fn ask_coarse(&mut self, difference_ms: i64) {
        self.request(difference_ms, true, self.ft8);
    }

    /// How many steps of the PC clock each receive was told of: every one the same number.
    #[track_caller]
    pub fn told(&self) -> u32 {
        let told: Vec<u32> = self.told.iter().map(|t| t.get()).collect();
        assert!(told.iter().all(|t| *t == told[0]), "each receive: {told:?}");
        told[0]
    }

    /// Reads at every port: each gives its values for this clockCorrection and condition, on the
    /// PC clock as it is.
    #[track_caller]
    pub fn expect(&mut self, correction_ms: i64, condition: ShackTimeCondition) {
        self.expect_at(self.time_of_day(), correction_ms, condition);
    }

    /// The same where the pair of the reading holds another time of day than the PC clock's.
    #[track_caller]
    pub fn expect_at(
        &mut self,
        time_of_day_ms: i64,
        correction_ms: i64,
        condition: ShackTimeCondition,
    ) {
        let monotonic = MonotonicMs(self.pc.borrow().monotonic_ms);
        let current_time = CurrentTimeMs(time_of_day_ms + correction_ms);
        let clock_correction = ClockCorrectionMs(correction_ms);
        assert_eq!(
            self.shack_time.read_receive_shack_time(),
            ReceiveShackTimeValues {
                current_time,
                clock_correction,
                time_condition: condition,
                monotonic,
                tx_bound_ms: TX_BOUND_MS,
            }
        );
        assert_eq!(self.shack_time.read_shack_time(), current_time);
        assert_eq!(
            self.shack_time.read_slice_twin_time(),
            SliceTwinTimeValues {
                time_of_day: TimeOfDayMs(time_of_day_ms),
                monotonic,
            }
        );
        assert_eq!(
            self.shack_time.read_time_condition(),
            TimeConditionValues {
                current_time,
                time_condition: condition,
                clock_correction,
            }
        );
        assert_eq!(
            self.shack_time.read_tx_begin(),
            TxBeginValues {
                current_time,
                time_condition: condition,
                clock_correction,
            }
        );
    }
}
