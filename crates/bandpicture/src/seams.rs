//! The CodeSeams of BandPicture: its ports, the attributes the station binds, its clocks, and
//! what it and its pskSpots connection need of the PC.
//!
//! The filler of a seam calls no operation of BandPicture while BandPicture calls it: an item
//! whose reader reads BandPicture is handed on after the call.

use std::io;
use std::net::SocketAddr;

use crate::message::DecodedMessage;
use crate::neighbours::{Activity, NewSource, OperatingMode, PeriodDecoded, QSOExchange};
use crate::port::{DecodesCleared, FeedCondition, PSKSpot, StationDecode};

/// BandPicture::decodingPort (~WsjtRustReceive::DecodingPort), its attribute.
pub trait ReceiveSeam {
    fn receive_ready(&self) -> bool;
}

/// BandPicture::settingsPort (~WsjtRustSettings::SettingsPort).
pub trait SettingsSeam {
    /// SettingsPort::callsign; empty: the shack has none.
    fn callsign(&self) -> String;
    /// SettingsPort::gridLocator; empty: the shack has none.
    fn grid_locator(&self) -> String;
    /// SettingsPort::radio, its RadioChoice::model.
    fn radio_model(&self) -> Option<String>;
    fn psk_spots_read(&self) -> bool;
    fn psk_spots_used(&self) -> bool;
    fn shack_id(&self) -> String;
    fn psk_spots_broker(&self) -> Option<String>;
    fn reception_reports_sent(&self) -> bool;
}

/// The attributes of BandPicture::settingsPort whose changes BandPicture is told. It reads the
/// others when it needs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsAttribute {
    Callsign,
    PskSpotsRead,
    PskSpotsUsed,
    ReceptionReportsSent,
}

/// The attributes of BandPicture the station binds (WsjtRustShack, the station's binds of
/// bandPicture), but the one of ShackTimeSeam.
pub trait StationSeam {
    fn slice_live(&self) -> bool;
    fn band(&self) -> Option<String>;
    fn operating_mode(&self) -> OperatingMode;
    fn station_letter(&self) -> String;
    fn other_callsign(&self) -> Option<String>;
    /// BandPicture::dialFrequency.
    fn dial_frequency_hz(&self) -> Option<f64>;
    fn other_grid(&self) -> Option<String>;
    fn report_sent(&self) -> Option<QSOExchange>;
    fn auto_on(&self) -> bool;
    fn on_air(&self) -> bool;
    fn decoding(&self) -> bool;
    /// StationStatus::rxOffset.
    fn rx_offset_hz(&self) -> f64;
    /// StationStatus::txOffset.
    fn tx_offset_hz(&self) -> f64;
    fn activity_in_force(&self) -> Activity;
    fn message_to_send(&self) -> Option<String>;
}

/// The attributes of StationSeam whose changes BandPicture is told. It reads the others when it
/// needs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationAttribute {
    SliceLive,
    Band,
    OtherCallsign,
    DialFrequency,
    Decoding,
}

/// BandPicture::currentTimeMs: the shack time, as Unix time in ms (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CurrentTimeMs(pub i64);

impl CurrentTimeMs {
    /// The whole seconds, rounded down.
    pub(crate) fn seconds(self) -> i64 {
        self.0.div_euclid(1000)
    }
}

/// The time that has passed, in ms from an origin of its own. It never goes back, and no change
/// of the PC clock or of the shack time moves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonotonicMs(pub i64);

/// The two clocks of BandPicture at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShackTimeReading {
    /// BandPicture::currentTimeMs.
    pub current_time: CurrentTimeMs,
    /// The passed time; in the product an OperatingSystemPassedTime gives it.
    pub monotonic: MonotonicMs,
}

/// BandPicture::currentTimeMs, which the station binds to its receive's
/// WsjtRustShackTime::ReceiveShackTimePort, and the passed time of the PC. Every time, age and wait
/// of BandPicture and of its two connections is taken from these two.
pub trait ShackTimeSeam {
    /// The two clocks, read now.
    fn read(&self) -> ShackTimeReading;
}

/// BandPicture::decodedMessagePort (DecodedMessagePort), connection qsoBandPicture.
pub trait QsoSeam {
    fn decoded_message(&mut self, decoded_message: DecodedMessage);
    /// DecodedMessagePort::periodDecoded, after the period's decoded messages and before ranking
    /// has it. A reader that does not need it may leave it.
    fn period_decoded(&mut self, _period_decoded: PeriodDecoded) {}
}

/// BandPicture::bandPicturePort (BandPicturePort), its items, connection rankingBandPicture.
pub trait RankingSeam {
    fn decoded_message(&mut self, decoded_message: DecodedMessage);
    fn period_decoded(&mut self, period_decoded: PeriodDecoded);
    fn new_source(&mut self, new_source: NewSource);
}

/// BandPicture::rxFrequencyPort (RxFrequencyPort), its items, connection uiBandPicture.
pub trait RxFrequencySeam {
    fn decoded_message(&mut self, decoded_message: DecodedMessage);
    fn new_source(&mut self, new_source: NewSource);
}

/// BandPicture::stationReportsPort (StationReportsPort), its items, connection stationReports.
pub trait ShackLogSeam {
    fn station_decode(&mut self, station_decode: StationDecode);
    fn decodes_cleared(&mut self, decodes_cleared: DecodesCleared);
}

/// BandPicture::pskSpotsPort (~PSKSpotsPort), connection pskSpots. PSKSpotLink fills it.
pub trait PskSpotsSeam {
    /// Takes the pskSpots connection on to `now` and gives the PSKSpots that came since the
    /// last call, in the order they came. BandPicture calls it once in each BandPicture::run
    /// and once for each change of a value of `inputs` it is told; the first call is in the
    /// first run. It does not wait for the network.
    fn run(&mut self, inputs: &FeedInputs, now: MonotonicMs) -> Vec<PSKSpot>;
    /// PSKSpotsPort::feedCondition, as the last `run` left it.
    fn feed_condition(&self) -> FeedCondition;
}

/// What BandPicture gives its pskSpots connection ('CL-039-27').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FeedInputs {
    pub slice_live: bool,
    pub psk_spots_read: bool,
    pub psk_spots_broker: Option<String>,
    /// SettingsPort::callsign; empty: the shack has none.
    pub callsign: String,
    pub shack_id: String,
    pub station_letter: String,
    pub spots_wanted: FeedSpotsWanted,
}

/// BandPicture::spotsWanted, each callsign with the side of a spot it stands on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FeedSpotsWanted {
    /// The shack's callsign, whose spots are those in which it is heard; absent when it is not
    /// asked for.
    pub heard: Option<String>,
    /// The QSO's other station, whose spots are those he received; absent when he is not asked
    /// for.
    pub received_by: Option<String>,
}

/// The PC's resolution of names, for the broker of the connection pskSpots (PSKSpotLink) and the
/// collector of the connection receptionReports (ReceptionReportLink). The SysmlModel has no port
/// or part for it. OperatingSystemNameResolution fills it.
pub trait NameResolutionSeam: Send + Sync {
    /// The addresses of a host with the port, in the order they are tried. `host` is the name
    /// or the address as the settings or the SysmlModel give it, an IPv6 address without its
    /// brackets. An error and an empty list mean that the name does not resolve.
    ///
    /// It is asked for the broker once at the beginning of each attempt, and for the collector
    /// once at each send moment that has a ReceptionReport to send. Each call comes on a thread
    /// of its own and may wait as long as it needs.
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>>;
}

/// The root certificates at which the certificate chain of the broker of the connection pskSpots
/// (PSKSpotLink) may end. The SysmlModel has no port or part for them. BuiltInRoots fills it.
pub trait AcceptedRootsSeam {
    /// The accepted roots, read at the beginning of each attempt.
    fn accepted_roots(&self) -> Vec<RootCertificate>;
}

/// A root certificate, X.509 in DER.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RootCertificate(pub Vec<u8>);

/// The PC's random source, from which the observation domain is drawn ('CL-039-28'). The SysmlModel
/// has no port or part for it. OperatingSystemRandom fills it.
pub trait RandomSeam {
    /// A number drawn at random, every value equally likely. BandPicture draws once, in
    /// BandPicture::new, and the number is the observation domain.
    fn random_u32(&mut self) -> u32;
}
