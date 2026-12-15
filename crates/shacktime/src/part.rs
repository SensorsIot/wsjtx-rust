//! WstxShackTime::ShackTime: the part, its CodeSeams filled, its reads and the item it takes.

use crate::limits::clock_correction_limits::{
    MAX_STEP_RESTART_MS, REQUEST_MAX_AGE_S, START_CORRECTION_MS, TX_BOUND_MS,
};
use crate::pc_clock::{PcClockReadings, ReadingPair};
use crate::port::{
    ClockCorrectionMs, ClockCorrectionRequest, CurrentTimeMs, MonotonicMs, PCClockStepped,
    ReceiveShackTimeValues, ShackTimeCondition, SliceTwinTimeValues, TimeConditionValues,
    TxBeginValues,
};
use crate::seams::{PcTimeSeam, ReceiveShackTimeSeam};
use crate::slew::SlewTotal;

/// The ports of WstxShackTime::ShackTime through which it reads and sends, filled by the entry
/// point.
pub struct ShackTimeSeams {
    /// ShackTime::pcTimePort.
    pub pc_time: Box<dyn PcTimeSeam>,
    /// ShackTime::receiveShackTimePort, its out item: one for the receive of each station of
    /// the shack.
    pub receives: Vec<Box<dyn ReceiveShackTimeSeam>>,
}

/// WstxShackTime::ShackTime ('CL-043-01').
///
/// One serves the whole shack: the entry point gives it the reads of every reader and the
/// requests of every station one after the other. Each read and each request makes one reading,
/// so a reader that needs several values of one moment takes them from one read.
pub struct ShackTime {
    seams: ShackTimeSeams,
    readings: PcClockReadings,
    slew: SlewTotal,
    /// ShackTime::clockCorrection.
    clock_correction_ms: i64,
    /// ShackTime::evidenceGiven.
    evidence_given: bool,
    /// Whether ShackTime::life is in coarse.
    coarse: bool,
    /// When the latest request taken that is not coarse was taken, if its difference is beyond
    /// txBoundMs and no step was noticed since.
    found_off: Option<MonotonicMs>,
}

impl ShackTime {
    /// WstxShackTime::ShackTime at the shack's start. It makes no reading of the PC clock.
    pub fn new(seams: ShackTimeSeams) -> Self {
        ShackTime {
            seams,
            readings: PcClockReadings::default(),
            slew: SlewTotal::default(),
            clock_correction_ms: START_CORRECTION_MS,
            evidence_given: false,
            coarse: false,
            found_off: None,
        }
    }

    /// A read of ShackTime::shackTimePort.
    pub fn read_shack_time(&mut self) -> CurrentTimeMs {
        self.read_receive_shack_time().current_time
    }

    /// A read of ShackTime::receiveShackTimePort.
    pub fn read_receive_shack_time(&mut self) -> ReceiveShackTimeValues {
        let (pair, _) = self.read_pc_clock();
        ReceiveShackTimeValues {
            current_time: CurrentTimeMs(
                pair.time_of_day.0.saturating_add(self.clock_correction_ms),
            ),
            clock_correction: ClockCorrectionMs(self.clock_correction_ms),
            time_condition: self.condition_at(pair.monotonic),
            monotonic: pair.monotonic,
            tx_bound_ms: TX_BOUND_MS,
        }
    }

    /// A read of ShackTime::sliceTwinTimePort.
    pub fn read_slice_twin_time(&mut self) -> SliceTwinTimeValues {
        let (pair, _) = self.read_pc_clock();
        SliceTwinTimeValues {
            time_of_day: pair.time_of_day,
            monotonic: pair.monotonic,
        }
    }

    /// A read of ShackTime::timeConditionPort.
    pub fn read_time_condition(&mut self) -> TimeConditionValues {
        let values = self.read_receive_shack_time();
        TimeConditionValues {
            current_time: values.current_time,
            time_condition: values.time_condition,
            clock_correction: values.clock_correction,
        }
    }

    /// A read of ShackTime::txBeginPort.
    pub fn read_tx_begin(&mut self) -> TxBeginValues {
        let values = self.read_receive_shack_time();
        TxBeginValues {
            current_time: values.current_time,
            time_condition: values.time_condition,
            clock_correction: values.clock_correction,
        }
    }

    /// ShackTime::receiveShackTimePort.clockCorrectionRequest, of any station's receive. It has
    /// no answer; what became of it shows at the next read.
    pub fn clock_correction_request(&mut self, request: ClockCorrectionRequest) {
        let (pair, request_dropped) = self.read_pc_clock();
        if request_dropped || (request.coarse_change && self.evidence_given) {
            return;
        }
        let difference_ms = request.difference_ms;
        let moved = if request.coarse_change {
            difference_ms
        } else {
            self.evidence_given = true;
            self.found_off = beyond(difference_ms, TX_BOUND_MS).then_some(pair.monotonic);
            self.slew
                .take(difference_ms, request.period_ms, pair.time_of_day)
        };
        self.coarse = request.coarse_change;
        self.clock_correction_ms = self.clock_correction_ms.saturating_sub(moved);
        self.readings.request_taken();
    }

    /// Makes the one reading of a read or a request, and takes up the step it notices. Gives the
    /// pair of the reading and whether it noticed a step.
    fn read_pc_clock(&mut self) -> (ReadingPair, bool) {
        let (pair, step) = self.readings.take(self.seams.pc_time.read());
        if let Some(step_ms) = step {
            if self.clock_correction_ms != 0 {
                let corrected = self.clock_correction_ms.saturating_sub(step_ms);
                self.clock_correction_ms = if beyond(corrected, MAX_STEP_RESTART_MS) {
                    0
                } else {
                    corrected
                };
            }
            self.found_off = None;
            for receive in &mut self.seams.receives {
                receive.pc_clock_stepped(PCClockStepped);
            }
        }
        (pair, step.is_some())
    }

    /// ShackTime::timeCondition at `now`.
    fn condition_at(&self, now: MonotonicMs) -> ShackTimeCondition {
        if self.coarse {
            return ShackTimeCondition::Coarse;
        }
        match self.found_off {
            Some(taken) if now.0 - taken.0 <= REQUEST_MAX_AGE_S * 1000 => {
                ShackTimeCondition::Unsynchronized
            }
            _ => ShackTimeCondition::Synchronized,
        }
    }
}

/// Whether `value` is beyond `limit` either way.
fn beyond(value: i64, limit: i64) -> bool {
    value > limit || value < -limit
}

#[cfg(test)]
mod tests;
