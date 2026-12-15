//! WstxBandPicture::BandPicture: the part, its CodeSeams filled, the items it takes and the
//! values it gives.

use std::sync::Arc;

use crate::message::DecodedMessage;
use crate::neighbours::{NewSource, PeriodDecoded};
use crate::port::{FeedCondition, OtherStationHearing, StationStatus};
use crate::seams::{
    NameResolutionSeam, PskSpotsSeam, QsoSeam, RandomSeam, RankingSeam, ReceiveSeam,
    RxFrequencySeam, SettingsAttribute, SettingsSeam, ShackLogSeam, ShackTimeSeam,
    StationAttribute, StationSeam,
};

/// The ports, the bound attributes and the PC's means of WstxBandPicture::BandPicture, filled by
/// the entry point.
pub struct BandPictureSeams {
    /// BandPicture::decodingPort, its attribute.
    pub receive: Box<dyn ReceiveSeam>,
    /// BandPicture::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// The attributes of BandPicture the station binds.
    pub station: Box<dyn StationSeam>,
    /// BandPicture::currentTimeMs and monotonicMs.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// BandPicture::decodedMessagePort.
    pub qso: Box<dyn QsoSeam>,
    /// BandPicture::bandPicturePort, its items.
    pub ranking: Box<dyn RankingSeam>,
    /// BandPicture::rxFrequencyPort, its item.
    pub rx_frequency: Box<dyn RxFrequencySeam>,
    /// BandPicture::stationReportsPort, its items.
    pub shack_log: Box<dyn ShackLogSeam>,
    /// BandPicture::pskSpotsPort; in the product a PSKSpotLink.
    pub psk_spots: Box<dyn PskSpotsSeam>,
    /// The addresses of the collector, to which BandPicture itself sends each ReceptionReport
    /// (ReceptionReportLink).
    pub name_resolution: Arc<dyn NameResolutionSeam>,
    /// The PC's random source.
    pub random: Box<dyn RandomSeam>,
    /// The program's version, as ReceptionReport::decodingSoftware names it.
    pub program_version: String,
}

/// WstxBandPicture::BandPicture. Each station has one of its own.
///
/// The entry point calls its operations one after the other, and none of them waits for the
/// network. It calls `run` again and again, at most RUN_INTERVAL_MS apart, also while the
/// station is not active; after a leap of a clock it calls `run` before any other operation.
///
/// It tells BandPicture each change of an attribute that SettingsAttribute, StationAttribute or
/// `receive_ready_changed` names, once the seam gives the new value and before the next change or
/// item. BandPicture takes the values the seams give at `new` without being told.
///
/// What a call gives its readers goes out through the seams during the call. What it sends PSK
/// Reporter has the values of the call, and may leave in a later `run`.
///
/// The shack's end comes to it as the end of sliceLive, told before it is dropped.
pub struct BandPicture {
    _seams: BandPictureSeams,
}

impl BandPicture {
    /// The longest time between two calls of `run`.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// WstxBandPicture::BandPicture at the shack's start. It reaches the network in later calls
    /// only.
    pub fn new(seams: BandPictureSeams) -> Self {
        let _ = seams;
        todo!()
    }

    /// Does what the clocks and the network have brought since the last call.
    pub fn run(&mut self) {
        todo!()
    }

    /// BandPicture::decodingPort.decodedMessage.
    pub fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        let _ = decoded_message;
        todo!()
    }

    /// BandPicture::decodingPort.periodDecoded.
    pub fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        let _ = period_decoded;
        todo!()
    }

    /// BandPicture::decodingPort.newSource.
    pub fn new_source(&mut self, new_source: NewSource) {
        let _ = new_source;
        todo!()
    }

    /// A change of BandPicture::decodingPort.receiveReady.
    pub fn receive_ready_changed(&mut self) {
        todo!()
    }

    /// A change of an attribute of BandPicture::settingsPort.
    pub fn settings_changed(&mut self, changed: SettingsAttribute) {
        let _ = changed;
        todo!()
    }

    /// A change of an attribute of BandPicture the station binds.
    pub fn station_changed(&mut self, changed: StationAttribute) {
        let _ = changed;
        todo!()
    }

    /// BandPicture::decodedMessages.
    pub fn decoded_messages(&self) -> &[DecodedMessage] {
        todo!()
    }

    /// BandPicture::bandPicturePort.receiveReady.
    pub fn receive_ready(&self) -> bool {
        todo!()
    }

    /// BandPicture::pskSpotsInUse.
    pub fn psk_spots_in_use(&self) -> bool {
        todo!()
    }

    /// BandPicture::heardBy at the shack time of this read, in no order.
    pub fn heard_by(&self) -> Vec<String> {
        todo!()
    }

    /// BandPicture::heardByCount at the shack time of this read.
    pub fn heard_by_count(&self) -> usize {
        todo!()
    }

    /// BandPicture::sendingPSKSpots at the shack time of this read, in no order.
    pub fn sending_psk_spots(&self) -> Vec<String> {
        todo!()
    }

    /// BandPicture::otherStationHearing at the shack time of this read.
    pub fn other_station_hearing(&self) -> Option<OtherStationHearing> {
        todo!()
    }

    /// BandPicture::feedCondition.
    pub fn feed_condition(&self) -> FeedCondition {
        todo!()
    }

    /// BandPicture::receptionReportLost.
    pub fn reception_report_lost(&self) -> bool {
        todo!()
    }

    /// BandPicture::stationReportsPort.stationStatus.
    pub fn station_status(&self) -> StationStatus {
        todo!()
    }
}
