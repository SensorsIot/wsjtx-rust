//! WsjtRustBandPicture::BandPicture: the part, its CodeSeams filled, the items it takes and the
//! values it gives.

use std::sync::Arc;

use crate::ipfix::Receiver;
use crate::limits::kept_messages::{MAXIMUM_KEPT, MINIMUM_KEPT};
use crate::limits::reception_report::{DECODING_SOFTWARE_NAME, NO_RIG_INFORMATION};
use crate::message::DecodedMessage;
use crate::neighbours::{NewSource, OperatingMode, PeriodDecoded};
use crate::port::{
    DecodesCleared, FeedCondition, HearingCondition, OtherStationHearing, SpotReceiver,
    StationDecode, StationStatus,
};
use crate::reports::ReceptionReports;
use crate::seams::{
    FeedInputs, FeedSpotsWanted, NameResolutionSeam, PskSpotsSeam, QsoSeam, RandomSeam,
    RankingSeam, ReceiveSeam, RxFrequencySeam, SettingsAttribute, SettingsSeam, ShackLogSeam,
    ShackTimeReading, ShackTimeSeam, StationAttribute, StationSeam,
};
use crate::spots::{may_be_asked_for, KeptSpots};

/// The ports, the bound attributes and the PC's means of WsjtRustBandPicture::BandPicture, filled
/// by the entry point.
pub struct BandPictureSeams {
    /// BandPicture::decodingPort, its attribute.
    pub receive: Box<dyn ReceiveSeam>,
    /// BandPicture::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// The attributes of BandPicture the OwnStation binds.
    pub own_station: Box<dyn StationSeam>,
    /// BandPicture::currentTimeMs, and the passed time.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// BandPicture::decodedMessagePort.
    pub qso: Box<dyn QsoSeam>,
    /// BandPicture::bandPicturePort, its items.
    pub ranking: Box<dyn RankingSeam>,
    /// BandPicture::rxFrequencyPort, its items.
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

/// WsjtRustBandPicture::BandPicture. Each OwnStation has one of its own.
///
/// The entry point calls its operations one after the other, and none of them waits for the
/// network. It calls `run` again and again, at most RUN_INTERVAL_MS apart, also while the
/// OwnStation is not active. Any operation may come first after a longer time, as after a sleep of
/// the PC, and after a move of the PC clock.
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
    seams: BandPictureSeams,
    told: Told,
    decoded_messages: Vec<DecodedMessage>,
    spots: KeptSpots,
    /// What the pskSpots connection was given last; none before the first `run`.
    feed_inputs: Option<FeedInputs>,
    reports: ReceptionReports,
}

/// The attributes whose changes BandPicture is told, with the values it was told last.
struct Told {
    callsign: String,
    psk_spots_read: bool,
    reception_reports_sent: bool,
    slice_live: bool,
    band: Option<String>,
    other_callsign: Option<String>,
    decoding: bool,
}

impl BandPicture {
    /// The longest time between two calls of `run`.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// WsjtRustBandPicture::BandPicture at the shack's start. It reaches the network in later calls
    /// only.
    pub fn new(mut seams: BandPictureSeams) -> Self {
        let now = seams.shack_time.read();
        let told = Told {
            callsign: seams.settings.callsign(),
            psk_spots_read: seams.settings.psk_spots_read(),
            reception_reports_sent: seams.settings.reception_reports_sent(),
            slice_live: seams.own_station.slice_live(),
            band: seams.own_station.band(),
            other_callsign: seams.own_station.other_callsign(),
            decoding: seams.own_station.decoding(),
        };
        let observation_domain = seams.random.random_u32();
        let mut reports =
            ReceptionReports::new(Arc::clone(&seams.name_resolution), observation_domain);
        reports.dial.dial_frequency(
            seams.own_station.dial_frequency_hz(),
            seams.own_station.operating_mode(),
            now,
        );
        if told.reception_reports_sent {
            reports.start_sending(now.monotonic);
        }
        BandPicture {
            seams,
            told,
            decoded_messages: Vec::new(),
            spots: KeptSpots::default(),
            feed_inputs: None,
            reports,
        }
    }

    /// Does what the clocks and the network have brought since the last call.
    pub fn run(&mut self) {
        let now = self.advance();
        let inputs = self.inputs_of_feed();
        self.run_feed(inputs, now);
        self.reports.deliver();
    }

    pub fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        let now = self.advance();
        let operating_mode = self.seams.own_station.operating_mode();
        self.reports.decoded_message(
            &decoded_message,
            &self.told.callsign,
            &self.seams.settings.grid_locator(),
            operating_mode,
            now,
        );

        self.seams.qso.decoded_message(decoded_message.clone());
        self.seams.ranking.decoded_message(decoded_message.clone());
        if decoded_message.for_rx_frequency {
            self.seams
                .rx_frequency
                .decoded_message(decoded_message.clone());
        }
        self.seams.shack_log.station_decode(StationDecode {
            station_letter: self.seams.own_station.station_letter(),
            operating_mode,
            decoded_message: decoded_message.clone(),
        });

        // The oldest leave many at once, so that not every message moves all that are kept.
        if self.decoded_messages.len() == MAXIMUM_KEPT {
            self.decoded_messages.drain(..MAXIMUM_KEPT - MINIMUM_KEPT);
        }
        self.decoded_messages.push(decoded_message);
    }

    pub fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        // The QSO first: ranking's RankedList is read with what the QSO made of the period.
        self.seams.qso.period_decoded(period_decoded);
        self.seams.ranking.period_decoded(period_decoded);
    }

    pub fn new_source(&mut self, new_source: NewSource) {
        self.decoded_messages.clear();
        self.seams.ranking.new_source(new_source);
        self.seams.rx_frequency.new_source(new_source);
    }

    /// A change of BandPicture::decodingPort.receiveReady.
    pub fn receive_ready_changed(&mut self) {
        if !self.seams.receive.receive_ready() {
            self.decoded_messages.clear();
        }
    }

    /// A change of an attribute of BandPicture::settingsPort.
    pub fn settings_changed(&mut self, changed: SettingsAttribute) {
        let now = self.advance();
        match changed {
            SettingsAttribute::PskSpotsRead => {
                self.told.psk_spots_read = self.seams.settings.psk_spots_read();
                if !self.told.psk_spots_read {
                    self.spots.forget_all();
                }
            }
            SettingsAttribute::ReceptionReportsSent => {
                let sent = self.seams.settings.reception_reports_sent();
                if sent != self.told.reception_reports_sent {
                    self.told.reception_reports_sent = sent;
                    if sent {
                        self.reports.start_sending(now.monotonic);
                    } else {
                        self.reports
                            .end_sending(now, &|| receiver_now(&self.told, &self.seams));
                    }
                }
            }
        }
        self.tell_feed(now);
    }

    /// A change of an attribute of BandPicture the OwnStation binds.
    pub fn station_changed(&mut self, changed: StationAttribute) {
        let now = self.advance();
        match changed {
            StationAttribute::SliceLive => {
                self.told.slice_live = self.seams.own_station.slice_live();
            }
            // WSJT-X also sends its reports at once when the operator picks another frequency on
            // the same band. We do not, on purpose: only a change of the band sends them early.
            StationAttribute::Band => {
                let band = self.seams.own_station.band();
                if band != self.told.band {
                    self.told.band = band;
                    self.reports
                        .band_changed(now, &|| receiver_now(&self.told, &self.seams));
                    self.seams.shack_log.decodes_cleared(DecodesCleared {
                        station_letter: self.seams.own_station.station_letter(),
                    });
                }
            }
            StationAttribute::OtherCallsign => {
                let other_callsign = self.seams.own_station.other_callsign();
                if other_callsign != self.told.other_callsign {
                    self.told.other_callsign = other_callsign;
                    self.spots.forget_other_station();
                }
            }
            StationAttribute::DialFrequency => self.reports.dial.dial_frequency(
                self.seams.own_station.dial_frequency_hz(),
                self.seams.own_station.operating_mode(),
                now,
            ),
            StationAttribute::Decoding => {
                let decoding = self.seams.own_station.decoding();
                if decoding && !self.told.decoding {
                    self.reports.dial.decoder_run_made();
                }
                self.told.decoding = decoding;
            }
        }
        self.tell_feed(now);
    }

    pub fn decoded_messages(&self) -> &[DecodedMessage] {
        &self.decoded_messages
    }

    pub fn receive_ready(&self) -> bool {
        self.seams.receive.receive_ready()
    }

    pub fn psk_spots_in_use(&self) -> bool {
        self.told.psk_spots_read
    }

    /// BandPicture::heardBy at the shack time of this read, in no order.
    pub fn heard_by(&self) -> Vec<String> {
        if !self.psk_spots_in_use() {
            return Vec::new();
        }
        self.spots
            .heard_by(&self.place(), self.now_seconds())
            .map(|(receiver, _)| receiver.clone())
            .collect()
    }

    /// BandPicture::heardByReceivers at the shack time of this read, in no order.
    pub fn heard_by_receivers(&self) -> Vec<SpotReceiver> {
        if !self.psk_spots_in_use() {
            return Vec::new();
        }
        self.spots
            .heard_by(&self.place(), self.now_seconds())
            .map(|(receiver, heard)| SpotReceiver {
                callsign: receiver.clone(),
                grid_square: heard.grid_square.clone(),
                spot_seconds: heard.seconds,
                snr_db: heard.snr_db,
            })
            .collect()
    }

    /// BandPicture::heardByCount at the shack time of this read; none while it is unknown.
    pub fn heard_by_count(&self) -> Option<usize> {
        let count = self.heard_by().len();
        // With no spot the count is known only where one would have come.
        let is_known = count > 0
            || (self.psk_spots_in_use()
                && self.feed_condition() == FeedCondition::Connected
                && self.told.band.is_some()
                && may_be_asked_for(&self.told.callsign));
        is_known.then_some(count)
    }

    /// BandPicture::sendingPSKSpots at the shack time of this read, in no order.
    pub fn sending_psk_spots(&self) -> Vec<String> {
        let mut sending = self.heard_by();
        if let Some(other_callsign) = &self.told.other_callsign {
            if self.psk_spots_in_use()
                && !sending.contains(other_callsign)
                && self
                    .spots
                    .other_station_hears_others(&self.place(), self.now_seconds())
            {
                sending.push(other_callsign.clone());
            }
        }
        sending
    }

    /// BandPicture::otherStationHearing at the shack time of this read.
    pub fn other_station_hearing(&self) -> Option<OtherStationHearing> {
        if !self.psk_spots_in_use() {
            return None;
        }
        let callsign = self.told.other_callsign.clone()?;
        let place = self.place();
        let now_seconds = self.now_seconds();
        let heard = self.spots.heard_at(&callsign, &place, now_seconds);
        let condition = if heard.is_some() {
            HearingCondition::Heard
        } else if self.feed_condition() != FeedCondition::Connected
            || self.told.band.is_none()
            || !may_be_asked_for(&callsign)
        {
            HearingCondition::Unknown
        } else if self.spots.other_station_hears_others(&place, now_seconds) {
            HearingCondition::No
        } else {
            HearingCondition::NotReporting
        };
        Some(OtherStationHearing {
            callsign,
            condition,
            spot_seconds: heard.map(|spot| spot.seconds),
            snr_db: heard.and_then(|spot| spot.snr_db),
        })
    }

    pub fn feed_condition(&self) -> FeedCondition {
        self.seams.psk_spots.feed_condition()
    }

    pub fn reception_report_lost(&self) -> bool {
        self.reports.reception_report_lost()
    }

    pub fn station_status(&self) -> StationStatus {
        let own_station = &self.seams.own_station;
        StationStatus {
            station_letter: own_station.station_letter(),
            dial_frequency_hz: own_station.dial_frequency_hz(),
            operating_mode: own_station.operating_mode(),
            other_callsign: own_station.other_callsign(),
            other_grid: own_station.other_grid(),
            report_sent: own_station.report_sent(),
            auto_on: own_station.auto_on(),
            on_air: own_station.on_air(),
            decoding: own_station.decoding(),
            rx_offset_hz: own_station.rx_offset_hz(),
            tx_offset_hz: own_station.tx_offset_hz(),
            callsign: self.seams.settings.callsign(),
            grid_locator: self.seams.settings.grid_locator(),
            activity_in_force: own_station.activity_in_force(),
            message_to_send: own_station.message_to_send(),
        }
    }

    /// Does what the clocks have brought, with the values told until now, and gives the clocks.
    fn advance(&mut self) -> ShackTimeReading {
        let now = self.seams.shack_time.read();
        self.reports
            .advance(now, &|| receiver_now(&self.told, &self.seams));
        now
    }

    /// Gives the pskSpots connection a change of its inputs, from the first `run` on.
    fn tell_feed(&mut self, now: ShackTimeReading) {
        if self.feed_inputs.is_none() {
            return;
        }
        let inputs = self.inputs_of_feed();
        if self.feed_inputs.as_ref() != Some(&inputs) {
            self.run_feed(inputs, now);
        }
    }

    fn run_feed(&mut self, inputs: FeedInputs, now: ShackTimeReading) {
        let spots = self.seams.psk_spots.run(&inputs, now.monotonic);
        if inputs.slice_live && inputs.psk_spots_read {
            for spot in spots {
                self.spots.take(
                    spot,
                    &self.told.callsign,
                    self.told.other_callsign.as_deref(),
                    now.current_time.seconds(),
                );
            }
        }
        self.feed_inputs = Some(inputs);
    }

    fn inputs_of_feed(&self) -> FeedInputs {
        let asked_for = |callsign: &String| may_be_asked_for(callsign);
        FeedInputs {
            slice_live: self.told.slice_live,
            psk_spots_read: self.told.psk_spots_read,
            psk_spots_broker: self.seams.settings.psk_spots_broker(),
            callsign: self.told.callsign.clone(),
            shack_id: self.seams.settings.shack_id(),
            station_letter: self.seams.own_station.station_letter(),
            spots_wanted: FeedSpotsWanted {
                heard: self
                    .told
                    .psk_spots_read
                    .then(|| self.told.callsign.clone())
                    .filter(asked_for),
                received_by: self
                    .told
                    .other_callsign
                    .clone()
                    .filter(|_| self.told.psk_spots_read)
                    .filter(asked_for),
            },
        }
    }

    /// The OwnStation's band and OperatingMode, which a spot that counts has.
    fn place(&self) -> (Option<String>, Option<OperatingMode>) {
        (
            self.told.band.clone(),
            Some(self.seams.own_station.operating_mode()),
        )
    }

    fn now_seconds(&self) -> i64 {
        self.seams.shack_time.read().current_time.seconds()
    }
}

/// The receiver a send moment names now; none while the shack has no callsign or the OwnStation is
/// not active.
fn receiver_now(told: &Told, seams: &BandPictureSeams) -> Option<Receiver> {
    if told.callsign.is_empty() || !told.slice_live {
        return None;
    }
    Some(Receiver {
        callsign: told.callsign.clone(),
        grid: seams.settings.grid_locator(),
        decoding_software: format!("{DECODING_SOFTWARE_NAME} {}", seams.program_version),
        rig_information: seams
            .settings
            .radio_model()
            .unwrap_or_else(|| NO_RIG_INFORMATION.to_owned()),
    })
}
