//! The definitions that cross the ports of Auto.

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LeaveCount {
    pub remaining: i64,
    pub staying: bool,
}
