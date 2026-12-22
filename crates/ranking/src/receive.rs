//! WsjtRustReceive: the definitions that cross Ranking::bandPicturePort.

/// WsjtRustReceive::PeriodDecoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PeriodDecoded {
    /// periodStartMs.
    pub period_start_ms: i64,
    /// firstNumber.
    pub first_number: u32,
    /// nextNumber.
    pub next_number: u32,
    /// complete.
    pub complete: bool,
    /// transmitPeriod.
    pub transmit_period: bool,
    /// decodedLate.
    pub decoded_late: bool,
}

/// WsjtRustReceive::NewSource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NewSource;
