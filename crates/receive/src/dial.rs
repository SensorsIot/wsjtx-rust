//! The period's dial frequency, as Receive finds it for itself by the rule of 'CL-039-28'
//! ('CL-007-01').

use crate::limits::reception_report_limits::{DIAL_TAKEN_FT4_MS, DIAL_TAKEN_FT8_MS};
use crate::neighbours::OperatingMode;
use crate::seams::PassedTimeMs;

#[cfg(test)]
mod tests;

/// The dial frequency of the slice and that of the period.
#[derive(Debug, Default)]
pub struct Dial {
    present_hz: Option<f64>,
    /// The last one it had.
    last_hz: Option<f64>,
    /// The period's dial frequency.
    period_hz: Option<f64>,
    /// The moments at which the period's dial frequency takes the last one.
    takes: Vec<PassedTimeMs>,
}

impl Dial {
    /// Takes the period's dial frequency on to `now`; called before anything else of `now`.
    pub fn advance(&mut self, now: PassedTimeMs) {
        let waiting = self.takes.len();
        self.takes.retain(|&moment| moment > now);
        if self.takes.len() < waiting {
            self.period_hz = self.last_hz;
        }
    }

    /// Takes the dial frequency of the slice; true when that is a change of it.
    pub fn set(&mut self, dial_hz: Option<f64>, mode: OperatingMode, now: PassedTimeMs) -> bool {
        self.present_hz = dial_hz;
        if dial_hz.is_none() || dial_hz == self.last_hz {
            return false;
        }
        self.last_hz = dial_hz;
        let taken_ms = match mode {
            OperatingMode::Ft8 => DIAL_TAKEN_FT8_MS,
            OperatingMode::Ft4 => DIAL_TAKEN_FT4_MS,
        };
        self.takes.push(PassedTimeMs(now.0 + taken_ms));
        true
    }

    /// A decoder run is made: the period's dial frequency that holds for it.
    pub fn decoder_run_made(&mut self) -> Option<f64> {
        if self.period_hz.is_none() {
            self.period_hz = self.last_hz;
        }
        self.period_hz
    }

    /// The slice has another dial frequency than that of a decoder run. An absent one is no
    /// other.
    pub fn is_other_than(&self, run_hz: Option<f64>) -> bool {
        matches!((self.present_hz, run_hz), (Some(present), Some(run)) if present != run)
    }
}
