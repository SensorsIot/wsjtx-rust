//! The periods of the shack time.

use wsjt_rust_qso::PeriodParity;
use wsjt_rust_settings::OperatingMode;

/// The parity of the period that starts then.
pub(crate) fn parity(period_start_ms: i64, mode: OperatingMode) -> PeriodParity {
    if period_start_ms.div_euclid(mode.properties().period_ms) % 2 == 0 {
        PeriodParity::Even
    } else {
        PeriodParity::Odd
    }
}

/// The other parity.
pub(crate) fn opposite(parity: PeriodParity) -> PeriodParity {
    match parity {
        PeriodParity::Even => PeriodParity::Odd,
        PeriodParity::Odd => PeriodParity::Even,
    }
}
