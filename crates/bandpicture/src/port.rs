//! What crosses the ports of BandPicture beside the decoded messages.

use std::ops::RangeInclusive;

use serde_json::{Map, Value};

use crate::limits::psk_spot_limits::MAX_FIELD_LENGTH;
use crate::message::DecodedMessage;
use crate::neighbours::{Activity, OperatingMode, QSOExchange};

#[derive(Debug, Clone, PartialEq)]
pub struct StationDecode {
    pub station_letter: String,
    pub operating_mode: OperatingMode,
    pub decoded_message: DecodedMessage,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DecodesCleared {
    pub station_letter: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StationStatus {
    pub station_letter: String,
    /// dialFrequency.
    pub dial_frequency_hz: Option<f64>,
    pub operating_mode: OperatingMode,
    pub other_callsign: Option<String>,
    pub other_grid: Option<String>,
    pub report_sent: Option<QSOExchange>,
    pub auto_on: bool,
    pub on_air: bool,
    pub decoding: bool,
    /// rxOffset.
    pub rx_offset_hz: f64,
    /// txOffset.
    pub tx_offset_hz: f64,
    pub callsign: String,
    pub grid_locator: String,
    pub activity_in_force: Activity,
    pub message_to_send: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PSKSpot {
    pub heard_callsign: String,
    pub receiver: String,
    pub receiver_grid_square: Option<String>,
    pub operating_mode: Option<OperatingMode>,
    pub band: Option<String>,
    pub sent_seconds: i64,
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
            receiver_grid_square: fields.get("rl").and_then(grid_square_of),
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

fn grid_square_of(value: &Value) -> Option<String> {
    let square = value.as_str()?.get(..4)?.to_ascii_uppercase();
    let is_square = square.bytes().enumerate().all(|(at, byte)| {
        if at < 2 {
            (b'A'..=b'R').contains(&byte)
        } else {
            byte.is_ascii_digit()
        }
    });
    is_square.then_some(square)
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

/// A receiver of BandPicture::heardByReceivers, with what its newest counting spot reports.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpotReceiver {
    pub callsign: String,
    pub grid_square: Option<String>,
    pub spot_seconds: i64,
    pub snr_db: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OtherStationHearing {
    pub callsign: String,
    pub condition: HearingCondition,
    pub spot_seconds: Option<i64>,
    pub snr_db: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HearingCondition {
    Heard,
    No,
    NotReporting,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FeedCondition {
    Off,
    Connecting,
    Connected,
    Error,
}
