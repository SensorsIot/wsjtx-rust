//! What the tests of the part ShackTime share: the TestFake of the PC clock, built from
//! PCTimePort, and the Bench that runs the part on it.

// Each test file compiles this module for itself and uses a part of it.
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::Arc;

use wstx_shacktime::*;

pub const HOUR_MS: i64 = 3_600_000;

/// The TestFake of PCClock at ShackTime::pcTimePort: a time of day only the test moves.
pub struct FakePcTime(pub Arc<AtomicI64>);

impl PcTimeSeam for FakePcTime {
    fn time_of_day(&self) -> TimeOfDayMs {
        TimeOfDayMs(self.0.load(SeqCst))
    }
}

/// The part at the shack's start, on its TestFake.
pub struct Bench {
    pub shack_time: ShackTime,
    pc: Arc<AtomicI64>,
}

impl Bench {
    pub fn new() -> Bench {
        // A day in 2025, no whole second.
        let pc = Arc::new(AtomicI64::new(1_755_000_001_234));
        Bench {
            shack_time: ShackTime::new(ShackTimeSeams {
                pc_time: Box::new(FakePcTime(pc.clone())),
            }),
            pc,
        }
    }

    /// The time of day of the PC clock goes on, or is moved, by `ms`.
    pub fn move_pc_clock(&self, ms: i64) {
        self.pc.fetch_add(ms, SeqCst);
    }

    pub fn tell(&mut self, station: StationLetter, evidence: TimingEvidence) {
        self.shack_time
            .band_timing(station, BandTiming { evidence });
    }

    pub fn ask(&mut self, station: StationLetter, clock_correction_ms: i64) {
        let clock_correction = ClockCorrectionMs(clock_correction_ms);
        self.shack_time
            .clock_correction_request(station, ClockCorrectionRequest { clock_correction });
    }

    /// Reads at every port: each gives its values for this clockCorrection and condition, on the
    /// PC clock as it is.
    #[track_caller]
    pub fn expect(&self, what: &str, correction_ms: i64, time_condition: ShackTimeCondition) {
        let time_of_day = TimeOfDayMs(self.pc.load(SeqCst));
        let current_time = CurrentTimeMs(time_of_day.0 + correction_ms);
        let clock_correction = ClockCorrectionMs(correction_ms);
        assert_eq!(
            self.shack_time.read_receive_shack_time(),
            ReceiveShackTimeValues {
                current_time,
                clock_correction,
            },
            "{what}"
        );
        assert_eq!(self.shack_time.read_shack_time(), current_time, "{what}");
        assert_eq!(
            self.shack_time.read_slice_twin_time(),
            SliceTwinTimeValues { time_of_day },
            "{what}"
        );
        assert_eq!(
            self.shack_time.read_time_condition(),
            TimeConditionValues {
                current_time,
                time_condition,
                clock_correction,
            },
            "{what}"
        );
        assert_eq!(
            self.shack_time.read_tx_begin(),
            TxBeginValues {
                current_time,
                time_condition,
                clock_correction,
            },
            "{what}"
        );
    }
}
