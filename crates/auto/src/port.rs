//! The definitions that cross the ports of Auto.

use wsjt_rust_settings::OperatingMode;

/// WsjtRustAuto::WaitReason, the context reasons in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaitReason {
    /// noReceive.
    NoReceive,
    /// callsignOrGridUnusable.
    CallsignOrGridUnusable,
    /// activitySet.
    ActivitySet,
    /// offBand.
    OffBand,
    /// noQSOExchange.
    NoQsoExchange,
}

/// WsjtRustAuto::Leaving.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Leaving {
    /// otherCallsign.
    pub other_callsign: String,
    /// leaveReason.
    pub leave_reason: LeaveReason,
}

/// WsjtRustAuto::LeaveReason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeaveReason {
    /// repetitions.
    Repetitions,
    /// gone.
    Gone,
    /// txChangesUsed.
    TxChangesUsed,
    /// callingStation.
    CallingStation,
}

/// WsjtRustAuto::RetryPause.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RetryPause {
    /// otherCallsign.
    pub other_callsign: String,
    /// band.
    pub band: Option<String>,
    /// operatingMode.
    pub operating_mode: OperatingMode,
    /// endMs.
    pub end_ms: i64,
}

/// WsjtRustAuto::LeaveCount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LeaveCount {
    /// remaining.
    pub remaining: i64,
    /// staying.
    pub staying: bool,
}
