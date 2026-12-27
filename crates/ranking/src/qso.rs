//! WsjtRustQSO: the definitions that cross the ports of Ranking.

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
pub struct KeptCallsign {
    pub callsign: String,
    pub was_logged: bool,
    /// Present exactly when was_logged is true.
    pub answers: Option<u32>,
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
