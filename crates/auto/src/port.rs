//! The definitions that cross the ports of Auto.

use wsjt_rust_settings::OperatingMode;

/// WsjtRustAuto::WaitReason, the context reasons in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaitReason {
    NoReceive,
    CallsignOrGridUnusable,
    ActivitySet,
    OffBand,
    NoQsoExchange,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Leaving {
    pub other_callsign: String,
    pub leave_reason: LeaveReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeaveReason {
    Repetitions,
    Gone,
    TxChangesUsed,
    CallingStation,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RetryPause {
    pub other_callsign: String,
    pub band: Option<String>,
    pub operating_mode: OperatingMode,
    pub end_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LeaveCount {
    pub remaining: i64,
    pub staying: bool,
}
