//! WsjtRustBandPicture::DecodedMessage and the fields of its message families.

use crate::neighbours::QSOExchange;

#[derive(Debug, Clone, PartialEq)]
pub struct DecodedMessage {
    pub content: String,
    /// Message::frequency.
    pub frequency_hz: f64,
    pub period_start_ms: i64,
    pub snr_db: i32,
    /// dt.
    pub dt_s: f64,
    pub a_priori: Option<u8>,
    pub low_confidence: bool,
    pub family: Option<MessageFamily>,
    pub fields: Option<PayloadFields>,
    pub message_number: u32,
    pub for_rx_frequency: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MessageFamily {
    FreeText,
    Dxpedition,
    FieldDay,
    Telemetry,
    Wspr,
    Standard,
    Portable,
    RttyRoundup,
    Nonstandard,
    EuVhf,
}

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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FreeTextFields {
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TelemetryFields {
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StandardFields {
    pub to_callsign: CallsignField,
    pub from_callsign: CallsignField,
    pub ack: bool,
    pub exchange: QSOExchange,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RTTYRoundupFields {
    pub tu: bool,
    pub to_callsign: CallsignField,
    pub from_callsign: CallsignField,
    pub ack: bool,
    pub rst: u32,
    pub exchange: QSOExchange,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DXpeditionFields {
    pub first_callsign: CallsignField,
    pub second_callsign: CallsignField,
    pub hashed_callsign: CallsignField,
    pub report_db: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FieldDayFields {
    pub to_callsign: CallsignField,
    pub from_callsign: CallsignField,
    pub ack: bool,
    pub transmitters: u32,
    pub class: String,
    pub section: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NonstandardFields {
    pub full_callsign: CallsignField,
    pub hashed_callsign: CallsignField,
    pub hash_second: bool,
    pub cq: bool,
    pub roger_word: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EuVHFFields {
    pub to_callsign: CallsignField,
    pub from_callsign: CallsignField,
    pub ack: bool,
    pub rs: u32,
    pub contest_serial: u32,
    pub locator: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CallsignField {
    pub callsign_kind: CallsignFieldKind,
    pub text: Option<String>,
    pub hash_bits: Option<u32>,
    pub hash_value: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::enum_variant_names)] // The variants carry the SysmlModel's names.
pub enum CallsignFieldKind {
    IsCallsign,
    IsToken,
    IsHash,
}
