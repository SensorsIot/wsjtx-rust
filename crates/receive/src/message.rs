//! WsjtRustBandPicture::DecodedMessage and the fields of its message families.

use crate::neighbours::QSOExchange;

/// WsjtRustBandPicture::DecodedMessage.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedMessage {
    /// Message::content.
    pub content: String,
    /// Message::frequency.
    pub frequency_hz: f64,
    /// Message::periodStartMs.
    pub period_start_ms: i64,
    /// snrDb.
    pub snr_db: i32,
    /// dt.
    pub dt_s: f64,
    /// aPriori.
    pub a_priori: Option<u8>,
    /// lowConfidence.
    pub low_confidence: bool,
    /// family.
    pub family: Option<MessageFamily>,
    /// fields.
    pub fields: Option<PayloadFields>,
    /// messageNumber.
    pub message_number: u32,
    /// forRxFrequency.
    pub for_rx_frequency: bool,
}

/// WsjtRustBandPicture::MessageFamily.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MessageFamily {
    /// freeText.
    FreeText,
    /// dxpedition.
    Dxpedition,
    /// fieldDay.
    FieldDay,
    /// telemetry.
    Telemetry,
    /// wspr.
    Wspr,
    /// standard.
    Standard,
    /// portable.
    Portable,
    /// rttyRoundup.
    RttyRoundup,
    /// nonstandard.
    Nonstandard,
    /// euVHF.
    EuVhf,
}

/// WsjtRustBandPicture::PayloadFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PayloadFields {
    /// FreeTextFields.
    FreeText(FreeTextFields),
    /// TelemetryFields.
    Telemetry(TelemetryFields),
    /// StandardFields.
    Standard(StandardFields),
    /// RTTYRoundupFields.
    RttyRoundup(RTTYRoundupFields),
    /// DXpeditionFields.
    Dxpedition(DXpeditionFields),
    /// FieldDayFields.
    FieldDay(FieldDayFields),
    /// NonstandardFields.
    Nonstandard(NonstandardFields),
    /// EuVHFFields.
    EuVhf(EuVHFFields),
}

/// WsjtRustBandPicture::FreeTextFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FreeTextFields {
    /// value.
    pub value: String,
}

/// WsjtRustBandPicture::TelemetryFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TelemetryFields {
    /// value.
    pub value: String,
}

/// WsjtRustBandPicture::StandardFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StandardFields {
    /// toCallsign.
    pub to_callsign: CallsignField,
    /// fromCallsign.
    pub from_callsign: CallsignField,
    /// ack.
    pub ack: bool,
    /// exchange.
    pub exchange: QSOExchange,
}

/// WsjtRustBandPicture::RTTYRoundupFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RTTYRoundupFields {
    /// tu.
    pub tu: bool,
    /// toCallsign.
    pub to_callsign: CallsignField,
    /// fromCallsign.
    pub from_callsign: CallsignField,
    /// ack.
    pub ack: bool,
    /// rst.
    pub rst: u32,
    /// exchange.
    pub exchange: QSOExchange,
}

/// WsjtRustBandPicture::DXpeditionFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DXpeditionFields {
    /// firstCallsign.
    pub first_callsign: CallsignField,
    /// secondCallsign.
    pub second_callsign: CallsignField,
    /// hashedCallsign.
    pub hashed_callsign: CallsignField,
    /// reportDb.
    pub report_db: i32,
}

/// WsjtRustBandPicture::FieldDayFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FieldDayFields {
    /// toCallsign.
    pub to_callsign: CallsignField,
    /// fromCallsign.
    pub from_callsign: CallsignField,
    /// ack.
    pub ack: bool,
    /// transmitters.
    pub transmitters: u32,
    /// class.
    pub class: String,
    /// section.
    pub section: String,
}

/// WsjtRustBandPicture::NonstandardFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NonstandardFields {
    /// fullCallsign.
    pub full_callsign: CallsignField,
    /// hashedCallsign.
    pub hashed_callsign: CallsignField,
    /// hashSecond.
    pub hash_second: bool,
    /// cq.
    pub cq: bool,
    /// rogerWord.
    pub roger_word: String,
}

/// WsjtRustBandPicture::EuVHFFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EuVHFFields {
    /// toCallsign.
    pub to_callsign: CallsignField,
    /// fromCallsign.
    pub from_callsign: CallsignField,
    /// ack.
    pub ack: bool,
    /// rs.
    pub rs: u32,
    /// contestSerial.
    pub contest_serial: u32,
    /// locator.
    pub locator: String,
}

/// WsjtRustBandPicture::CallsignField.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CallsignField {
    /// callsignKind.
    pub callsign_kind: CallsignFieldKind,
    /// text.
    pub text: Option<String>,
    /// hashBits.
    pub hash_bits: Option<u32>,
    /// hashValue.
    pub hash_value: Option<u32>,
}

/// WsjtRustBandPicture::CallsignFieldKind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::enum_variant_names)] // The variants carry the SysmlModel's names.
pub enum CallsignFieldKind {
    /// isCallsign.
    IsCallsign,
    /// isToken.
    IsToken,
    /// isHash.
    IsHash,
}
