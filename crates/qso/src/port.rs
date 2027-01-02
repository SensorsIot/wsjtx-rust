//! The definitions that cross the ports of QSO.

use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_receive::PeriodParity;

#[derive(Debug, Clone, PartialEq)]
pub struct CallStation {
    /// receivedMessage, with the fields by which 'CL-010-02' classes it.
    pub received_message: DecodedMessage,
    /// False for Auto's own choice: only the operator's begins the counts anew ('CL-010-44').
    pub chosen_by_operator: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StartCQ;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StartRefused {
    pub reason: StartRefusal,
}

/// The values of StartPort as an accepted start has left them, while transmit has been given
/// nothing of that start yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartAccepted {
    /// None: a CQ.
    pub other_callsign: Option<String>,
    /// None: a CQ.
    pub qso_counts: Option<QSOCounts>,
    /// The parity the shack transmits in from this start on. The OwnStation may still give the
    /// former one.
    pub own_parity: PeriodParity,
    /// The operator's Tx=Rx goes on holding the Tx offset ('CL-010-53').
    pub tx_offset_kept: bool,
}

/// WsjtRustQSO::StartRefusal in order of precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StartRefusal {
    ReceiveNotReady,
    SliceNotLive,
    CallsignOrGridUnusable,
    HoundCallsNoCq,
    StationNotCallable,
    /// His last message is a 73 to the shack.
    NothingToAnswer,
    NoQsoExchange,
    ContestSerialTooHigh,
    CallsignsNotSendable,
}

/// WsjtRustQSO::WaitingCaller: an OtherStation that waits for an answer ('CL-010-55').
#[derive(Debug, Clone, PartialEq)]
pub struct WaitingCaller {
    pub callsign: String,
    /// His last message, which needs the answer. The QSO keeps it itself: the band picture clears
    /// its messages with each source.
    pub received_message: DecodedMessage,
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

/// WsjtRustQSO::QSOInLogAlready: a QSO completed with the LoggedLast OtherStation, which gave no
/// CompletedQSO ('CL-085-02').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QSOInLogAlready {
    pub other_callsign: String,
}

/// WsjtRustQSO::QSOCounts, as they stand once the QSO has judged a list ('CL-010-44').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QSOCounts {
    /// His period after the newest transmission to him brought nothing new ('CL-010-02'); false
    /// before that transmission.
    pub nothing_new: bool,
    /// It follows each message and each transmission at once, before the list of the period.
    pub qso_stage: QSOStage,
    pub unanswered_calls: i64,
    pub change_points: i64,
}

/// WsjtRustQSO::QSOStage: how far the QSO with an OtherStation is ('CL-010-56').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QSOStage {
    BeforeRunningQSO,
    RunningQSO,
    /// Also while the shack's 73 is still to be sent.
    ValidQSO,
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
    /// He began with another OtherStation.
    WorksAnother,
    /// HaltQSO ended his QSO.
    HaltQsoGiven,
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
    /// By the operator's Halt QSO or by a halt of the OwnStation.
    HaltQsoGiven,
    ReceiveNotReady,
    HoundLimit,
    /// The special activity became Hound during a CQ.
    ActivityChanged,
    /// A start took its place.
    NewStart,
    /// The call to a waiting caller took its place ('CL-010-54').
    CqAnswered,
    /// A 73, his or ours after his RR73, ended a QSO that is not complete ('CL-011-04').
    SignedOff,
}

/// WsjtRustQSO::CQAnswered: a call to a waiting caller, made without a start ('CL-010-54') and
/// accepted or refused.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CQAnswered {
    pub other_callsign: String,
    /// Absent for an accepted call.
    pub start_refusal: Option<StartRefusal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogHandover {
    HandedOver,
    /// It was complete and gave no record: a QSO with the LoggedLast OtherStation, of which the
    /// controls get `QSOInLogAlready`, or a further answer in a logged QSO.
    LoggedAlready,
    NotCompleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LeaveCount {
    pub remaining: i64,
}

/// WsjtRustBandPicture::Message: a message of the OwnStation as it goes on the air.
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
