//! The definitions of Receive, the QSO and the settings that cross the ports of BandPicture.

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Activity {
    None,
    NaVhf,
    EuVhf,
    WwDigi,
    ArrlDigi,
    FieldDay,
    Rtty,
    Hound,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QSOExchange {
    pub exchange_kind: QSOExchangeKind,
    pub text_value: Option<String>,
    pub numeric_value: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QSOExchangeKind {
    Blank,
    Grid,
    Report,
    RogerOr73,
    StateOrProvince,
    Serial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatingMode {
    Ft8,
    Ft4,
}
