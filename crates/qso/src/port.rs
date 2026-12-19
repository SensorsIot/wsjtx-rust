//! The definitions that cross the ports of QSO.

use wstx_bandpicture::DecodedMessage;

/// WstxQSO::CallStation.
#[derive(Debug, Clone, PartialEq)]
pub struct CallStation {
    /// receivedMessage, with the fields by which 'CL-010-02' classes it.
    pub received_message: DecodedMessage,
}

/// WstxQSO::StartCQ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StartCQ;

/// WstxQSO::HaltQSO.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltQSO;

/// WstxQSO::QSOEnded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QSOEnded {
    /// wasLogged.
    pub was_logged: bool,
}

/// WstxBandPicture::Message: a message of the station as it goes on the air.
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

/// WstxQSO::TransmissionStarted.
#[derive(Debug, Clone, PartialEq)]
pub struct TransmissionStarted {
    /// sentMessage.
    pub sent_message: Message,
}

/// WstxQSO::TransmissionRefused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransmissionRefused;

/// WstxTransmit::SetTxOffset.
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

/// QSO::Tx4Form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tx4Form {
    /// rrr.
    Rrr,
    /// rr73.
    Rr73,
}

/// WstxQSO::FoxVerificationQuery.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FoxVerificationQuery {
    /// foxCallsign.
    pub fox_callsign: String,
    /// periodStartUTC, written YYYY-MM-DDThh:mm:ssZ.
    pub period_start_utc: String,
    /// code, its six digits.
    pub code: String,
}

/// WstxQSO::FoxVerificationAnswer.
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

/// QSO::foxVerificationResult with what 'CL-024-07' says it is of.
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
