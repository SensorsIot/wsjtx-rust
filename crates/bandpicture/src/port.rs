//! What crosses the ports of BandPicture beside the decoded messages.

use crate::message::DecodedMessage;
use crate::neighbours::{Activity, OperatingMode, QSOExchange};

/// WstxBandPicture::StationDecode.
#[derive(Debug, Clone, PartialEq)]
pub struct StationDecode {
    /// stationLetter.
    pub station_letter: String,
    /// operatingMode.
    pub operating_mode: OperatingMode,
    /// decodedMessage.
    pub decoded_message: DecodedMessage,
}

/// WstxBandPicture::DecodesCleared.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DecodesCleared {
    /// stationLetter.
    pub station_letter: String,
}

/// WstxBandPicture::StationStatus.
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

/// WstxBandPicture::PSKSpot.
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
        let _ = payload;
        todo!()
    }
}

/// WstxBandPicture::OtherStationHearing.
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

/// WstxBandPicture::HearingCondition.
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

/// WstxBandPicture::FeedCondition.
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
