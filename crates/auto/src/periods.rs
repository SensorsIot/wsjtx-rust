//! The periods of the shack time, and those in which the station transmitted.

use std::collections::VecDeque;

use wsjt_rust_qso::PeriodParity;
use wsjt_rust_receive::operating_mode_figures::{FT4_PERIOD_MS, FT8_PERIOD_MS};
use wsjt_rust_settings::OperatingMode;

/// The length of a period.
pub(crate) fn period_ms(mode: OperatingMode) -> i64 {
    match mode {
        OperatingMode::Ft8 => FT8_PERIOD_MS,
        OperatingMode::Ft4 => FT4_PERIOD_MS,
    }
}

/// The parity of the period that starts then.
pub(crate) fn parity(period_start_ms: i64, mode: OperatingMode) -> PeriodParity {
    if period_start_ms.div_euclid(period_ms(mode)) % 2 == 0 {
        PeriodParity::Even
    } else {
        PeriodParity::Odd
    }
}

/// The starts of the station's latest transmissions. The list of a period can come after the
/// station's next transmission has started; lastTransmissionStartMs then tells of that one and not
/// of the period before the list's.
#[derive(Debug, Default)]
pub struct Transmissions {
    starts_ms: VecDeque<i64>,
    /// lastTransmissionStartMs as noted last.
    last_ms: Option<i64>,
}

impl Transmissions {
    const KEPT: usize = 4;

    /// Takes lastTransmissionStartMs as it reads now.
    pub fn note(&mut self, last_start_ms: Option<i64>) {
        let Some(start_ms) = last_start_ms else {
            return;
        };
        if self.last_ms == Some(start_ms) {
            return;
        }
        self.last_ms = Some(start_ms);
        if self.starts_ms.len() == Self::KEPT {
            self.starts_ms.pop_front();
        }
        self.starts_ms.push_back(start_ms);
    }

    /// Lets the transmissions noted so far count no more.
    pub fn forget(&mut self) {
        self.starts_ms.clear();
    }

    /// Whether a transmission started in the period before the one that starts then.
    pub fn before(&self, period_start_ms: i64, mode: OperatingMode) -> bool {
        let previous = period_start_ms - period_ms(mode)..period_start_ms;
        self.starts_ms.iter().any(|start| previous.contains(start))
    }
}
