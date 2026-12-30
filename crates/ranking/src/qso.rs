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
    /// He is the station logged last; else his QSO ended unlogged and can go on.
    pub was_logged: bool,
    /// Present exactly when was_logged is true.
    pub answers: Option<u32>,
    /// The first four characters of the grid locator he is logged last for; absent: he is it for
    /// every one.
    pub grid_locator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Leaving {
    pub other_callsign: String,
    pub leave_reason: LeaveReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeaveReason {
    Repetitions,
    TxChangesUsed,
    WorksAnother,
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
