//! BandPicture::periodDialFrequency, and whether the station's dial frequency holds for a decoded
//! message ('CL-039-28').

use crate::limits::reception_report_limits::{
    DIAL_SETTLE_FT4_SECONDS, DIAL_SETTLE_FT8_SECONDS, DIAL_TAKEN_FT4_MS, DIAL_TAKEN_FT8_MS,
};
use crate::neighbours::OperatingMode;
use crate::seams::{MonotonicMs, ShackTimeReading};

#[derive(Default)]
pub(crate) struct Dial {
    present_hz: Option<f64>,
    /// The last dial frequency of the station.
    last_hz: Option<f64>,
    /// The shack time of its last change.
    changed_seconds: i64,
    period_dial_frequency_hz: Option<f64>,
    /// The moments at which the period's dial frequency takes the last one.
    takes: Vec<MonotonicMs>,
    /// The period's dial frequency when the last decoder run was made.
    run_hz: Option<f64>,
    /// The dial frequency was that one at each decoded message of the run.
    run_held: bool,
}

impl Dial {
    /// Takes the period's dial frequency on to `now`; called before anything else of `now`.
    pub(crate) fn advance(&mut self, now: MonotonicMs) {
        let waiting = self.takes.len();
        self.takes.retain(|&moment| moment > now);
        if self.takes.len() < waiting {
            self.period_dial_frequency_hz = self.last_hz;
        }
    }

    pub(crate) fn dial_frequency(
        &mut self,
        dial_hz: Option<f64>,
        operating_mode: OperatingMode,
        now: ShackTimeReading,
    ) {
        self.present_hz = dial_hz;
        if dial_hz.is_none() || dial_hz == self.last_hz {
            return;
        }
        self.last_hz = dial_hz;
        self.changed_seconds = now.current_time.seconds();
        let taken_ms = match operating_mode {
            OperatingMode::Ft8 => DIAL_TAKEN_FT8_MS,
            OperatingMode::Ft4 => DIAL_TAKEN_FT4_MS,
        };
        self.takes.push(MonotonicMs(now.monotonic.0 + taken_ms));
    }

    pub(crate) fn decoder_run_made(&mut self) {
        if self.period_dial_frequency_hz.is_none() {
            self.period_dial_frequency_hz = self.last_hz;
        }
        self.run_hz = self.period_dial_frequency_hz;
        self.run_held = true;
    }

    /// The dial frequency that holds for the decoded message that comes now; called for every
    /// decoded message, as one that finds another dial frequency ends it for the whole run.
    pub(crate) fn holds_for_message(
        &mut self,
        operating_mode: OperatingMode,
        now_seconds: i64,
    ) -> Option<f64> {
        self.run_held &= self.present_hz.is_some() && self.present_hz == self.run_hz;
        let settle_seconds = match operating_mode {
            OperatingMode::Ft8 => DIAL_SETTLE_FT8_SECONDS,
            OperatingMode::Ft4 => DIAL_SETTLE_FT4_SECONDS,
        };
        let settled = now_seconds - self.changed_seconds > settle_seconds;
        self.present_hz.filter(|_| self.run_held && settled)
    }
}

#[cfg(test)]
mod tests;
