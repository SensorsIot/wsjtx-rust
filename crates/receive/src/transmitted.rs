//! Receive's memory of the periods the station transmitted in ('CL-061-04').

use std::collections::BTreeSet;

use crate::limits::operating_mode_figures::FT4_PERIOD_MS;
use crate::limits::transmit_periods::KEPT_PERIODS;
use crate::neighbours::OperatingMode;
use crate::shack_clock::{period_ms, period_start_ms};

#[cfg(test)]
mod tests;

/// The transmit periods, as the FT4 periods that hold a moment of a transmission: an FT8 period
/// is made of two of them, so that the memory holds through a change of the OperatingMode.
#[derive(Debug, Default)]
pub struct TransmitPeriods(BTreeSet<i64>);

impl TransmitPeriods {
    /// The station transmits at this shack time.
    pub fn mark(&mut self, time_ms: i64, mode: OperatingMode) {
        self.0.insert(period_start_ms(time_ms, OperatingMode::Ft4));
        while self.kept(mode) > KEPT_PERIODS {
            self.0.pop_first();
        }
    }

    fn kept(&self, mode: OperatingMode) -> usize {
        let starts = self.0.iter().map(|&start| period_start_ms(start, mode));
        starts.collect::<BTreeSet<_>>().len()
    }

    /// Whether the period that starts at this shack time is a transmit period.
    pub fn contains(&self, start_ms: i64, mode: OperatingMode) -> bool {
        debug_assert_eq!(start_ms % FT4_PERIOD_MS, 0);
        let period = start_ms..start_ms + period_ms(mode);
        self.0.range(period).next().is_some()
    }

    /// The shack time is set back.
    pub fn forget(&mut self) {
        self.0.clear();
    }
}
