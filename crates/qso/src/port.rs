//! The definitions that cross the ports of QSO.

use wsjt_rust_bandpicture::DecodedMessage;

/// WsjtRustQSO::CallStation.
#[derive(Debug, Clone, PartialEq)]
pub struct CallStation {
    /// receivedMessage, with the fields by which 'CL-010-02' classes it.
    pub received_message: DecodedMessage,
}

/// WsjtRustQSO::StartCQ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StartCQ;

/// WsjtRustQSO::StartRefused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StartRefused {
    /// reason.
    pub reason: StartRefusal,
}

/// WsjtRustQSO::StartRefusal; 'CL-111-02' says when each applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StartRefusal {
    /// sliceNotLive.
    SliceNotLive,
    /// callsignOrGridUnusable.
    CallsignOrGridUnusable,
    /// houndCallsNoCQ.
    HoundCallsNoCq,
    /// stationNotCallable.
    StationNotCallable,
    /// noQSOExchange.
    NoQsoExchange,
    /// contestSerialTooHigh.
    ContestSerialTooHigh,
    /// callsignsNotSendable.
    CallsignsNotSendable,
}

/// WsjtRustQSO::HaltQSO.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltQSO;

/// WsjtRustQSO::MoveToFreeSlot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MoveToFreeSlot;

/// WsjtRustQSO::NoFreeSlot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoFreeSlot {
    /// moveToFreeSlot, the request it refuses.
    pub move_to_free_slot: MoveToFreeSlot,
}

/// WsjtRustQSO::RepetitionCount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RepetitionCount {
    /// transmissions.
    pub transmissions: u32,
    /// limit.
    pub limit: i64,
}

/// WsjtRustQSO::QSOEnded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QSOEnded {
    /// wasLogged.
    pub was_logged: bool,
}

/// WsjtRustBandPicture::Message: a message of the station as it goes on the air.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// content.
    pub content: String,
    /// frequency.
    pub frequency_hz: f64,
    /// periodStartMs.
    pub period_start_ms: i64,
    /// snrDb.
    pub snr_db: Option<i32>,
}

/// WsjtRustQSO::TransmissionStarted.
#[derive(Debug, Clone, PartialEq)]
pub struct TransmissionStarted {
    /// sentMessage.
    pub sent_message: Message,
}

/// WsjtRustTransmit::SetTxOffset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetTxOffset {
    /// frequency.
    pub frequency_hz: f64,
}

/// QSO::DialogueEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DialogueEntry {
    /// transmitted.
    pub transmitted: bool,
    /// text.
    pub text: String,
    /// snrDb.
    pub snr_db: Option<i32>,
    /// periodStartMs.
    pub period_start_ms: i64,
    /// count.
    pub count: u32,
}

/// WsjtRustQSO::FoxVerificationQuery.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FoxVerificationQuery {
    /// foxCallsign.
    pub fox_callsign: String,
    /// periodStartUTC, written YYYY-MM-DDThh:mm:ssZ.
    pub period_start_utc: String,
    /// code, its six digits.
    pub code: String,
}

/// WsjtRustQSO::FoxVerificationAnswer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FoxVerificationAnswer {
    /// query.
    pub query: FoxVerificationQuery,
    /// status.
    pub status: u16,
    /// body, its first 1024 bytes; bytes that are no UTF-8 stand as U+FFFD.
    pub body: String,
}

/// QSO::FoxCheckResult.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoxCheckResult {
    /// verified.
    Verified,
    /// invalid.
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
