//! The definitions that cross the ports of Auto.

use wsjt_rust_qso::StartRefusal;

/// WsjtRustAuto::NextStation: the station the operator chose ('CL-039-37').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NextStation {
    pub callsign: String,
    /// Why the call of him began nothing; None while he waits.
    pub start_refusal: Option<StartRefusal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DropNextStation;

/// WsjtRustAuto::WaitReason, the context reasons in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaitReason {
    NoReceive,
    CallsignOrGridUnusable,
    ActivitySet,
    OffBand,
    NoQsoExchange,
}
