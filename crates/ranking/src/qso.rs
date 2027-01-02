//! WsjtRustQSO: the definitions that cross the ports of Ranking.

use crate::band_picture::DecodedMessage;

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

/// An OtherStation that waits for an answer of the shack ('CL-010-55').
#[derive(Debug, Clone, PartialEq)]
pub struct WaitingCaller {
    pub callsign: String,
    /// The message he waits with, also one of an earlier period.
    pub received_message: DecodedMessage,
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
    HaltQsoGiven,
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
