//! The periods of an OperatingMode and the start window in them ('CL-009-02'). All times are in ms.

use wstx_receive::{operating_mode_figures, PeriodParity};
use wstx_settings::OperatingMode;

use crate::limits::{release_limits, start_window, transmit};

#[cfg(test)]
mod tests;

/// The samples of the waveform in one ms.
pub const SAMPLES_PER_MS: i64 = 48;

/// The figures of an OperatingMode that a transmission is planned by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// The length of a period.
    pub period_ms: i64,
    /// How long after the period start the audio is due.
    pub audio_delay_ms: i64,
    /// The length of the waveform.
    pub frame_ms: i64,
    /// How long after the period start the transmitter is given back at the latest.
    pub release_bound_ms: i64,
}

/// The figures of `operating_mode`.
pub fn timing(operating_mode: OperatingMode) -> Timing {
    match operating_mode {
        OperatingMode::Ft8 => Timing {
            period_ms: operating_mode_figures::FT8_PERIOD_MS,
            audio_delay_ms: start_window::FT8_AUDIO_DELAY_MS,
            // 79 symbols of 160 ms.
            frame_ms: 12_640,
            release_bound_ms: release_limits::RELEASE_BOUND_FT8_MS,
        },
        OperatingMode::Ft4 => Timing {
            period_ms: operating_mode_figures::FT4_PERIOD_MS,
            audio_delay_ms: start_window::FT4_AUDIO_DELAY_MS,
            // 103 symbols and two ramp symbols of 48 ms.
            frame_ms: 5040,
            release_bound_ms: release_limits::RELEASE_BOUND_FT4_MS,
        },
    }
}

impl Timing {
    /// Whether a transmission may still start `gone_ms` after its period start: the window is open,
    /// and the waveform has not ended.
    pub fn may_start(&self, gone_ms: i64) -> bool {
        gone_ms * 100 < transmit::LATEST_START_PCT * self.period_ms
            && gone_ms < self.audio_delay_ms + self.frame_ms
    }
}

/// A period by the shack time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    /// Its start.
    pub start_ms: i64,
    /// Its length.
    pub length_ms: i64,
}

impl Period {
    /// The period of `operating_mode` that holds `time_ms`.
    pub fn at(operating_mode: OperatingMode, time_ms: i64) -> Self {
        let length_ms = timing(operating_mode).period_ms;
        Self {
            start_ms: time_ms.div_euclid(length_ms) * length_ms,
            length_ms,
        }
    }

    /// Its parity: even for the period that starts with the minute.
    pub fn parity(&self) -> PeriodParity {
        if self.start_ms.div_euclid(self.length_ms).rem_euclid(2) == 0 {
            PeriodParity::Even
        } else {
            PeriodParity::Odd
        }
    }

    /// Whether the two have a moment in common.
    pub fn overlaps(&self, other: &Period) -> bool {
        self.start_ms < other.start_ms + other.length_ms
            && other.start_ms < self.start_ms + self.length_ms
    }
}

/// The part of the current period gone by, in whole percent rounded down.
pub fn period_gone_pct(operating_mode: OperatingMode, time_ms: i64) -> i64 {
    let period = Period::at(operating_mode, time_ms);
    (time_ms - period.start_ms) * 100 / period.length_ms
}
