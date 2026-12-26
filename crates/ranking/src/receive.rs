//! WsjtRustReceive: the definitions that cross Ranking::bandPicturePort.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PeriodDecoded {
    pub period_start_ms: i64,
    pub first_number: u32,
    pub next_number: u32,
    pub complete: bool,
    pub transmit_period: bool,
    pub decoded_late: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NewSource;
