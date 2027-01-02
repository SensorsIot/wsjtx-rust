//! The definitions that cross the ports of Auto.

use wsjt_rust_qso::StartRefusal;

/// WsjtRustAuto::WaitReason, the context reasons in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaitReason {
    NoReceive,
    CallsignOrGridUnusable,
    ActivitySet,
    NoQsoExchange,
    OffBand,
}

/// A call or a CQ Auto has asked the QSO for, and why.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AutoStart {
    /// The OtherStation called; absent for a CQ.
    pub other_callsign: Option<String>,
    pub start_reason: AutoStartReason,
    /// Why it began nothing; absent where it began.
    pub start_refusal: Option<StartRefusal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutoStartReason {
    /// By his DoubleClick ('CL-039-37').
    ChosenByOperator,
    /// He waits for an answer, and the QSO's OtherStation sent nothing new ('CL-039-36').
    CallsStation,
    /// The OtherStation called us during CQ ('CL-097-08').
    AnswersCq,
    /// He stands in the top line, and none of the others applies ('CL-039-05').
    TopLine,
    /// Of a CQ alone ('CL-097-08', 'CL-097-11').
    NothingToCall,
}
