//! The periods of the shack time.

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
