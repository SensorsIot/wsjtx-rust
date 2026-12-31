//! The definitions that cross the ports of QSO.

use wsjt_rust_bandpicture::DecodedMessage;

#[derive(Debug, Clone, PartialEq)]
pub struct CallStation {
    /// receivedMessage, with the fields by which 'CL-010-02' classes it.
    pub received_message: DecodedMessage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StartCQ;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StartRefused {
    pub reason: StartRefusal,
}

/// WsjtRustQSO::StartRefusal in order of precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StartRefusal {
    ReceiveNotReady,
    SliceNotLive,
    CallsignOrGridUnusable,
    HoundCallsNoCq,
    StationNotCallable,
    AlreadyLogged,
    NoQsoExchange,
    ContestSerialTooHigh,
    CallsignsNotSendable,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeptCallsign {
    pub callsign: String,
    /// He is the station logged last; else his QSO ended unlogged and can go on.
    pub was_logged: bool,
    /// answers; None while was_logged is false.
    pub answers: Option<u32>,
    /// gridLocator, that of his StationLoggedLast; None while was_logged is false.
    pub grid_locator: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltQSO;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MoveToFreeSlot;

/// Tx=Rx: the Tx offset is to go to the Rx offset ('CL-010-53').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MoveToRxOffset;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoFreeSlot {
    /// moveToFreeSlot, the request it refuses.
    pub move_to_free_slot: MoveToFreeSlot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QSOEnded {
    pub how_ended: QSOEnd,
    /// The start of the period of the list, the message or the own transmission that ended it; None
    /// where none of these did.
    pub period_start_ms: Option<i64>,
}

/// WsjtRustQSO::QSOEnd ('CL-011-04').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QSOEnd {
    Logged,
    GivenUp,
    CqCallsMade,
    Halted,
}

/// WsjtRustQSO::QSOInLogAlready: a QSO completed with the station logged last, which gave no
/// CompletedQSO ('CL-085-02').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QSOInLogAlready {
    pub other_callsign: String,
}

/// WsjtRustQSO::QSOCounts, as they stand once the QSO has judged a list ('CL-010-44').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QSOCounts {
    pub has_progressed: bool,
    pub last_list_progressed: bool,
    /// True at once, from the decoded message on that answers, before the list of its period.
    pub has_answered: bool,
    pub unanswered_calls: i64,
    pub change_points: i64,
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
    /// He began with another station.
    WorksAnother,
}

/// A QSO or a CQ has ended: what ended it, and whether it was handed to the shack log.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QSOFinished {
    /// Absent for a CQ.
    pub other_callsign: Option<String>,
    pub end_cause: QSOEndCause,
    /// Present with `GivenUp` alone.
    pub leave_reason: Option<LeaveReason>,
    /// Absent for a CQ.
    pub log_handover: Option<LogHandover>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QSOEndCause {
    /// A message sent or received completed it.
    Completed,
    GivenUp,
    CqCallsMade,
    /// By the operator's Halt QSO or by a halt of the station.
    HaltQsoGiven,
    ReceiveNotReady,
    HoundLimit,
    /// The special activity became Hound during a CQ.
    ActivityChanged,
    /// A start took its place.
    NewStart,
    /// The call to a station that answers the CQ took its place ('CL-010-54').
    CqAnswered,
}

/// WsjtRustQSO::CQAnswered: a call to a station that answers a CQ, made without a start
/// ('CL-010-54') and accepted or refused.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CQAnswered {
    pub other_callsign: String,
    /// Absent for an accepted call.
    pub start_refusal: Option<StartRefusal>,
    /// The call answered a repeat of the station logged last, without opening a QSO.
    pub answers_repeat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogHandover {
    HandedOver,
    /// It completed with the station logged last: the controls get `QSOInLogAlready` instead.
    LoggedAlready,
    NotCompleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LeaveCount {
    pub remaining: i64,
    pub staying: bool,
}

/// WsjtRustBandPicture::Message: a message of the station as it goes on the air.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub content: String,
    /// frequency.
    pub frequency_hz: f64,
    pub period_start_ms: i64,
    pub snr_db: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransmissionStarted {
    pub sent_message: Message,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetTxOffset {
    /// frequency.
    pub frequency_hz: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DialogueEntry {
    pub transmitted: bool,
    pub text: String,
    pub snr_db: Option<i32>,
    pub period_start_ms: i64,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FoxVerificationQuery {
    pub fox_callsign: String,
    /// periodStartUTC, written YYYY-MM-DDThh:mm:ssZ.
    pub period_start_utc: String,
    /// code, its six digits.
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FoxVerificationAnswer {
    pub query: FoxVerificationQuery,
    pub status: u16,
    /// body, its first 1024 bytes; bytes that are no UTF-8 stand as U+FFFD.
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoxCheckResult {
    Verified,
    Invalid,
}

/// One result of QSO::foxVerificationResult with what 'CL-024-07' says it is of.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FoxVerificationResult {
    /// What the Fox verifier said.
    pub result: FoxCheckResult,
    /// The Fox's callsign.
    pub fox_callsign: String,
    /// The period start of the code's message.
    pub period_start_ms: i64,
    /// The offset of the code's message: 750 Hz for a SuperFox, else its frequency rounded.
    pub offset_hz: i64,
}
