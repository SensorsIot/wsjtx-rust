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

/// A call or a CQ Auto has asked the QSO for, and why.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AutoStart {
    /// The station called; absent for a CQ.
    pub other_callsign: Option<String>,
    pub start_reason: AutoStartReason,
    /// Why it began nothing; absent where it began.
    pub start_refusal: Option<StartRefusal>,
    /// It began the answer to a repeat of the station logged last, which is no QSO ('CL-010-42').
    pub answers_repeat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutoStartReason {
    /// The next station, or one called at the double-click ('CL-039-37').
    ChosenByOperator,
    /// He calls the station, and Auto leaves for him one that has not answered ('CL-039-36').
    CallsStation,
    /// He calls the station during Auto's CQ ('CL-097-08').
    AnswersCq,
    /// He stands in the top line, and none of the others applies ('CL-039-05').
    TopLine,
    /// Of a CQ alone ('CL-097-08', 'CL-097-11').
    NothingToCall,
}

/// The next station waits for his call, and for what: the QSO in progress, else the context reason,
/// else the next list ('CL-039-37').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NextStationWaits {
    pub callsign: String,
    /// The other station of the QSO in progress he waits for.
    pub qso_with: Option<String>,
    pub wait_reason: Option<WaitReason>,
}

/// A station the operator chose is not called, and why.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NextStationDropped {
    pub callsign: String,
    pub drop_reason: DropReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DropReason {
    /// His cancel or his Halt QSO.
    DroppedByOperator,
    OtherChosen,
    AutoOff,
    /// He is the other station of the answered QSO in progress: nothing changes.
    WorkedAlready,
}
