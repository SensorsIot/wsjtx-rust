//! What crosses the ports of BandPicture beside the decoded messages.

use std::ops::RangeInclusive;

use serde_json::{Map, Value};

use crate::limits::psk_spot_limits::MAX_FIELD_LENGTH;
use crate::message::DecodedMessage;
use crate::neighbours::{Activity, OperatingMode, QSOExchange};

/// WsjtRustBandPicture::StationDecode.
#[derive(Debug, Clone, PartialEq)]
pub struct StationDecode {
    /// stationLetter.
    pub station_letter: String,
    /// operatingMode.
    pub operating_mode: OperatingMode,
    /// decodedMessage.
    pub decoded_message: DecodedMessage,
}

/// WsjtRustBandPicture::DecodesCleared.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DecodesCleared {
    /// stationLetter.
    pub station_letter: String,
}

/// WsjtRustBandPicture::StationStatus.
#[derive(Debug, Clone, PartialEq)]
pub struct StationStatus {
    /// stationLetter.
    pub station_letter: String,
    /// dialFrequency.
    pub dial_frequency_hz: Option<f64>,
    /// operatingMode.
    pub operating_mode: OperatingMode,
    /// otherCallsign.
    pub other_callsign: Option<String>,
    /// otherGrid.
    pub other_grid: Option<String>,
    /// reportSent.
    pub report_sent: Option<QSOExchange>,
    /// autoOn.
    pub auto_on: bool,
    /// onAir.
    pub on_air: bool,
    /// decoding.
    pub decoding: bool,
    /// rxOffset.
    pub rx_offset_hz: f64,
    /// txOffset.
    pub tx_offset_hz: f64,
    /// callsign.
    pub callsign: String,
    /// gridLocator.
    pub grid_locator: String,
    /// activityInForce.
    pub activity_in_force: Activity,
    /// messageToSend.
    pub message_to_send: Option<String>,
}

/// WsjtRustBandPicture::PSKSpot.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PSKSpot {
    /// heardCallsign.
    pub heard_callsign: String,
    /// receiver.
    pub receiver: String,
    /// operatingMode.
    pub operating_mode: Option<OperatingMode>,
    /// band.
    pub band: Option<String>,
    /// sentSeconds.
    pub sent_seconds: i64,
    /// snrDb.
    pub snr_db: Option<i32>,
}

impl PSKSpot {
    /// The PSKSpot of a payload as the broker sends it, in the form PSKSpot gives; absent when
    /// the payload is none.
    pub fn from_payload(payload: &[u8]) -> Option<PSKSpot> {
        let fields: Map<String, Value> = serde_json::from_slice(payload).ok()?;
        let sent = fields.get("t_tx").or_else(|| fields.get("t"))?;
        Some(PSKSpot {
            heard_callsign: callsign_of(fields.get("sc")?)?,
            receiver: callsign_of(fields.get("rc")?)?,
            operating_mode: fields.get("md").and_then(operating_mode_of),
            band: fields
                .get("b")
                .and_then(Value::as_str)
                .map(str::to_ascii_lowercase),
            sent_seconds: whole_number(sent)?,
            snr_db: fields
                .get("rp")
                .and_then(whole_number)
                .filter(|snr_db| SNR_DB_RANGE.contains(snr_db))
                .and_then(|snr_db| i32::try_from(snr_db).ok()),
        })
    }
}

/// PSKSpot::snrRange.
const SNR_DB_RANGE: RangeInclusive<i64> = -99..=99;

fn callsign_of(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    (1..=MAX_FIELD_LENGTH)
        .contains(&text.chars().count())
        .then(|| text.to_ascii_uppercase())
}

fn operating_mode_of(value: &Value) -> Option<OperatingMode> {
    match value.as_str()?.to_ascii_uppercase().as_str() {
        "FT8" => Some(OperatingMode::Ft8),
        "FT4" => Some(OperatingMode::Ft4),
        _ => None,
    }
}

/// A number without a fraction, however JSON writes it (12, 12.0, 1.2e1).
fn whole_number(value: &Value) -> Option<i64> {
    /// Up to here every whole number has an f64 of its own.
    const EXACT_F64: f64 = 9_007_199_254_740_992.0;
    value.as_i64().or_else(|| {
        let number = value.as_f64()?;
        (number.fract() == 0.0 && number.abs() < EXACT_F64).then_some(number as i64)
    })
}

/// WsjtRustBandPicture::OtherStationHearing.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OtherStationHearing {
    /// callsign.
    pub callsign: String,
    /// condition.
    pub condition: HearingCondition,
    /// spotSeconds.
    pub spot_seconds: Option<i64>,
    /// snrDb.
    pub snr_db: Option<i32>,
}

/// WsjtRustBandPicture::HearingCondition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HearingCondition {
    /// heard.
    Heard,
    /// no.
    No,
    /// notReporting.
    NotReporting,
    /// unknown.
    Unknown,
}

/// WsjtRustBandPicture::FeedCondition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FeedCondition {
    /// off.
    Off,
    /// connecting.
    Connecting,
    /// connected.
    Connected,
    /// error.
    Error,
}

#[cfg(test)]
mod tests;
