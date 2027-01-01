//! The ends of the station's parts: what each reads of the others and gives them.

use std::ops::RangeInclusive;
use std::rc::Rc;
use std::sync::Arc;

use wsjt_rust_auto::{AutoStart, WaitReason};
use wsjt_rust_bandpicture as band_picture;
use wsjt_rust_qso::{
    CQAnswered, HaltQSO, QSOCounts, QSOEnded, QSOExchange, QSOFinished, QSOInLogAlready,
    SetTxOffset, StartCQ, StartRefused,
};
use wsjt_rust_receive as receive;
use wsjt_rust_receive::{FreeSlotStatus, PeriodParity};
use wsjt_rust_settings::{
    Activity, AnswerCallers, Contest, OperatingMode, OperatingModeProperties, OperatingStrategy,
    SettingsCollection, SettingsConnection, SettingsRequest, StationLetter, StationRecord,
    UpdateEntry,
};
use wsjt_rust_shacklog::{CompletedQSO, ContestSerialSent, StationLoggedLast};
use wsjt_rust_transmit::transmit::LATEST_START_PCT;
use wsjt_rust_transmit::tx_offset_range;
use wsjt_rust_ui::{AnswerItem, StationItem};

use super::{BandPicture, CallStation, Context, SetByQso, StationThread, QSO};
use crate::convert::Convert;
use crate::journal;
use crate::station::{letter_name, StationHalted, StationValue, FIRST_OFFSET_HZ};
use crate::threads::{LogEvent, ShackEvent, TransmitEvent};

/// ranking as it writes its neighbours' definitions.
mod ranking {
    pub use wsjt_rust_ranking::band_picture::DecodedMessage;
    pub use wsjt_rust_ranking::qso::{Activity, Leaving, WaitingCaller};
    pub use wsjt_rust_ranking::settings::*;
    pub use wsjt_rust_ranking::shack_log::{ShackLogRecord, StationLoggedLast};
    pub use wsjt_rust_ranking::{RankedList, RankedMessage};
}

/// Every CodeSeam of every part of the station.
pub(super) struct Ends(Rc<Context>);

impl Ends {
    pub fn of(ctx: &Rc<Context>) -> Box<Self> {
        Box::new(Self(Rc::clone(ctx)))
    }

    fn step(&self, step: impl FnOnce(&mut StationThread) + 'static) {
        self.0.step(step);
    }

    fn free_slot_status(&self) -> Option<FreeSlotStatus> {
        Context::read(&self.0.receive, |receive| {
            receive.free_slot_status().cloned()
        })
        .flatten()
    }

    fn rx_offset_hz(&self) -> i64 {
        Context::read(&self.0.receive, receive::Receive::rx_offset_hz).unwrap_or_else(|| {
            self.0
                .settings(|settings| settings.record(self.0.letter)?.rx_offset_hz)
                .unwrap_or(FIRST_OFFSET_HZ)
        })
    }

    fn heard_by(&self) -> Vec<String> {
        sorted(Context::read(&self.0.band_picture, BandPicture::heard_by))
    }

    fn sending_psk_spots(&self) -> Vec<String> {
        sorted(Context::read(
            &self.0.band_picture,
            BandPicture::sending_psk_spots,
        ))
    }

    fn psk_spots_in_use(&self) -> bool {
        Context::read(&self.0.band_picture, BandPicture::psk_spots_in_use).unwrap_or(false)
    }

    /// StartPort::qsoActive.
    fn qso_in_progress(&self) -> bool {
        Context::read(&self.0.qso, QSO::qso_in_progress).unwrap_or(false)
    }

    fn call_station(
        &self,
        received_message: ranking::DecodedMessage,
        chosen_by_operator: bool,
    ) -> Option<StartRefused> {
        let call_station = CallStation {
            received_message: received_message.convert(),
            chosen_by_operator,
        };
        Context::call(&self.0.qso, |qso| qso.call_station(call_station))
    }

    fn start_cq(&self, start_cq: StartCQ) -> Option<StartRefused> {
        Context::call(&self.0.qso, |qso| qso.start_cq(start_cq))
    }

    /// Keeps the manual selector's answer for the act it answers.
    fn answer_choice(&self, answer: AnswerItem) {
        self.0.choice_answer.replace(Some(answer));
    }
}

/// The band picture gives its callsigns in no order.
fn sorted(callsigns: Option<Vec<String>>) -> Vec<String> {
    let mut callsigns = callsigns.unwrap_or_default();
    callsigns.sort_unstable();
    callsigns
}

// The OwnStation.

impl crate::station::ReceiveSeam for Ends {
    fn slice_live(&self) -> bool {
        self.0.slice_audio.get().slice_live
    }

    fn receive_ready(&self) -> bool {
        self.0.receive_ready.get()
    }

    fn rx_offset_hz(&self) -> i64 {
        self.rx_offset_hz()
    }
}

impl crate::station::TransmitSeam for Ends {
    fn on_air(&self) -> bool {
        self.0.transmit().on_air
    }

    fn tune_on(&self) -> bool {
        self.0.transmit().tune_on
    }

    fn tx_offset_hz(&self) -> f64 {
        self.0.transmit().tx_offset_hz
    }
}

impl crate::station::StationQsoSeam for Ends {
    fn qso_active(&self) -> bool {
        self.0.a_priori_context().qso_active
    }

    /// Before all that waits: nothing of this call is told before the QSO has halted.
    fn halt_qso(&mut self) {
        self.0.steps.borrow_mut().push_front(Box::new(|station| {
            station.at_qso(|qso| qso.halt_qso(HaltQSO));
        }));
    }
}

impl crate::station::RankingSeam for Ends {
    /// Before ranking is made the kept one, or the start would write an empty list over it.
    fn ignore_list(&self) -> Vec<String> {
        Context::read(&self.0.ranking, |ranking| ranking.ignore_list().to_vec()).unwrap_or_else(
            || {
                self.0
                    .settings(|settings| {
                        let record = settings.record(self.0.letter);
                        record.map(|record| record.ignore_list.clone())
                    })
                    .unwrap_or_default()
            },
        )
    }
}

impl crate::station::StationSettingsSeam for Ends {
    fn operating_strategies(&self) -> Vec<OperatingStrategy> {
        self.0
            .settings(|settings| settings.values.operating_strategies.clone())
    }

    fn selected_contest(&self) -> Option<Contest> {
        self.0
            .settings(|settings| settings.values.selected_contest.clone())
    }

    fn station_record(&self, letter: StationLetter) -> Option<StationRecord> {
        self.0.settings(|settings| settings.record(letter).cloned())
    }

    fn retain_tx_power(&self) -> bool {
        self.0.settings(|settings| settings.values.retain_tx_power)
    }

    fn retain_propagation_mode(&self) -> bool {
        self.0
            .settings(|settings| settings.values.retain_propagation_mode)
    }

    fn update_station_record(&mut self, record: StationRecord) {
        self.0.to_shack(ShackEvent::SettingsRequest(
            SettingsConnection::StationSettings(self.0.letter),
            SettingsRequest::UpdateEntry(Box::new(UpdateEntry {
                collection: SettingsCollection::StationRecords,
                expected_revision: None,
                key: record.station_letter.clone(),
                operating_strategy: None,
                frequency: None,
                station_record: Some(record),
                contest_keys: None,
            })),
        ));
    }
}

impl crate::station::StationReadersSeam for Ends {
    fn changed(&mut self, value: StationValue) {
        self.step(move |station| station.own_changed(value));
    }

    fn transmit_allowed(&mut self, transmit_allowed: bool) {
        self.0.to_transmit(TransmitEvent::TransmitAllowed {
            allowed: transmit_allowed,
            halts: self.0.halts.get(),
        });
        self.step(|station| {
            station.at_receive(|receive| {
                receive.station_changed(receive::StationAttribute::TransmitAllowed);
            });
        });
    }

    fn station_halted(&mut self, station_halted: StationHalted) {
        self.0.note(journal::station_halted(station_halted));
    }
}

// Receive.

impl receive::SliceAudioSeam for Ends {
    fn audio_ready(&self) -> bool {
        self.0.slice_audio.get().audio_ready
    }

    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        self.0.slice_audio.get().actual_dial_frequency_hz
    }
}

impl receive::ShackTimeSeam for Ends {
    fn read(&self) -> receive::ShackTimeReading {
        let values = self.0.shared.clock.shack_time().read_receive_shack_time();
        receive::ShackTimeReading {
            current_time: receive::CurrentTimeMs(values.current_time.0),
            clock_correction: values.clock_correction.convert(),
        }
    }

    fn band_timing(&mut self, band_timing: receive::BandTiming) {
        self.0
            .shared
            .clock
            .shack_time()
            .band_timing(self.0.letter.convert(), band_timing.convert());
    }

    fn clock_correction_request(&mut self, request: receive::ClockCorrectionRequest) {
        self.0
            .shared
            .clock
            .shack_time()
            .clock_correction_request(self.0.letter.convert(), request.convert());
    }
}

impl receive::SettingsSeam for Ends {
    fn callsign(&self) -> String {
        self.0.settings(|settings| settings.values.callsign.clone())
    }

    fn enable_ap(&self) -> bool {
        self.0.settings(|settings| settings.values.enable_ap)
    }

    fn decode_depth(&self) -> receive::DecodeDepth {
        self.0
            .settings(|settings| settings.values.decode_depth.convert())
    }

    fn flatten(&self) -> bool {
        self.0
            .settings(|settings| settings.values.display_settings.flatten)
    }
}

impl receive::StationSeam for Ends {
    fn operating_mode(&self) -> OperatingMode {
        self.0.own(|own| own.operating_mode)
    }

    fn activity_in_force(&self) -> receive::Activity {
        self.0.own(|own| own.activity_in_force.convert())
    }

    fn transmit_allowed(&self) -> bool {
        self.0.own(|own| own.transmit_allowed)
    }

    fn auto_on(&self) -> bool {
        self.0.own(|own| own.auto_on)
    }

    fn own_parity(&self) -> PeriodParity {
        self.0.own(|own| own.own_parity)
    }

    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.0.own(|own| own.last_transmission_start_ms)
    }

    fn tx_offset_hz(&self) -> f64 {
        self.0.transmit().tx_offset_hz
    }

    fn on_air(&self) -> bool {
        self.0.transmit().on_air
    }

    fn latest_start_pct(&self) -> i64 {
        LATEST_START_PCT
    }
}

impl receive::QsoSeam for Ends {
    fn a_priori_context(&self) -> receive::APrioriContext {
        self.0.a_priori_context()
    }
}

impl receive::BandPictureSeam for Ends {
    fn receive_ready_changed(&mut self, receive_ready: bool) {
        self.step(move |station| station.receive_ready_changed(receive_ready));
    }

    fn decoder_run_in_work_changed(&mut self, decoder_run_in_work: bool) {
        self.step(move |station| {
            station.ctx.decoding.set(decoder_run_in_work);
            station.at_band_picture(|band_picture| {
                band_picture.station_changed(band_picture::StationAttribute::Decoding);
            });
        });
    }

    fn new_source(&mut self, new_source: receive::NewSource) {
        self.step(move |station| {
            station.at_band_picture(|band_picture| band_picture.new_source(new_source.convert()));
        });
    }

    fn decoded_message(&mut self, decoded_message: receive::DecodedMessage) {
        self.step(|station| {
            station.at_band_picture(|band_picture| {
                band_picture.decoded_message(decoded_message.convert());
            });
        });
    }

    fn period_decoded(&mut self, period_decoded: receive::PeriodDecoded) {
        self.step(move |station| {
            station.at_band_picture(|band_picture| {
                band_picture.period_decoded(period_decoded.convert());
            });
        });
    }
}

impl receive::WaterfallSeam for Ends {
    fn spectrum_row(&mut self, spectrum_row: receive::SpectrumRow) {
        self.step(|station| station.ui.item(StationItem::SpectrumRow(spectrum_row)));
    }

    fn detailed_spectrum_row(&mut self, detailed_spectrum_row: receive::DetailedSpectrumRow) {
        self.step(|station| {
            let row = Box::new(detailed_spectrum_row);
            station.ui.item(StationItem::DetailedSpectrumRow(row));
        });
    }
}

// BandPicture.

impl band_picture::ReceiveSeam for Ends {
    fn receive_ready(&self) -> bool {
        self.0.receive_ready.get()
    }
}

impl band_picture::SettingsSeam for Ends {
    fn callsign(&self) -> String {
        self.0.settings(|settings| settings.values.callsign.clone())
    }

    fn grid_locator(&self) -> String {
        self.0
            .settings(|settings| settings.values.grid_locator.clone())
    }

    fn radio_model(&self) -> Option<String> {
        self.0
            .settings(|settings| Some(settings.values.radio.as_ref()?.model.clone()))
    }

    fn psk_spots_read(&self) -> bool {
        self.0.settings(|settings| settings.values.psk_spots_read)
    }

    fn shack_id(&self) -> String {
        self.0.settings(|settings| settings.values.shack_id.clone())
    }

    fn psk_spots_broker(&self) -> Option<String> {
        self.0
            .settings(|settings| settings.values.psk_spots_broker.clone())
    }

    fn reception_reports_sent(&self) -> bool {
        self.0
            .settings(|settings| settings.values.reception_reports_sent)
    }
}

impl band_picture::StationSeam for Ends {
    fn slice_live(&self) -> bool {
        self.0.slice_audio.get().slice_live
    }

    fn band(&self) -> Option<String> {
        self.0.own(|own| own.band.clone())
    }

    fn operating_mode(&self) -> OperatingMode {
        self.0.own(|own| own.operating_mode)
    }

    fn station_letter(&self) -> String {
        letter_name(self.0.letter).to_owned()
    }

    fn other_callsign(&self) -> Option<String> {
        self.0.a_priori_context().other_callsign
    }

    fn dial_frequency_hz(&self) -> Option<f64> {
        self.0.slice_audio.get().actual_dial_frequency_hz
    }

    fn other_grid(&self) -> Option<String> {
        self.0.a_priori_context().other_grid
    }

    fn report_sent(&self) -> Option<QSOExchange> {
        Context::read(&self.0.qso, |qso| qso.qso_exchange_sent().cloned()).flatten()
    }

    fn auto_on(&self) -> bool {
        self.0.own(|own| own.auto_on)
    }

    fn on_air(&self) -> bool {
        self.0.transmit().on_air
    }

    fn decoding(&self) -> bool {
        self.0.decoding.get()
    }

    fn rx_offset_hz(&self) -> f64 {
        self.rx_offset_hz() as f64
    }

    fn tx_offset_hz(&self) -> f64 {
        self.0.transmit().tx_offset_hz
    }

    fn activity_in_force(&self) -> band_picture::Activity {
        self.0.own(|own| own.activity_in_force.convert())
    }

    fn message_to_send(&self) -> Option<String> {
        Context::read(&self.0.qso, |qso| qso.next_message().map(str::to_owned)).flatten()
    }
}

impl band_picture::QsoSeam for Ends {
    /// For the journal too, the shack's end of decodedMessagePort.
    fn decoded_message(&mut self, decoded_message: band_picture::DecodedMessage) {
        let to_shack = self.0.settings(|settings| {
            wsjt_rust_qso::speaks_to(&decoded_message, &settings.values.callsign)
        });
        if to_shack {
            self.0.note(journal::heard(&decoded_message.content));
        }
        self.step(|station| station.at_qso(|qso| qso.decoded_message(decoded_message)));
    }

    fn period_decoded(&mut self, period_decoded: band_picture::PeriodDecoded) {
        self.step(move |station| station.at_qso(|qso| qso.period_decoded(period_decoded)));
    }
}

impl band_picture::RankingSeam for Ends {
    fn decoded_message(&mut self, decoded_message: band_picture::DecodedMessage) {
        self.step(|station| {
            station.at_ranking(|ranking| ranking.decoded_message(decoded_message.convert()));
        });
    }

    fn period_decoded(&mut self, period_decoded: band_picture::PeriodDecoded) {
        self.step(move |station| {
            station.at_ranking(|ranking| ranking.period_decoded(period_decoded.convert()));
        });
    }

    fn new_source(&mut self, new_source: band_picture::NewSource) {
        self.step(move |station| {
            station.at_ranking(|ranking| ranking.new_source(new_source.convert()));
        });
    }
}

impl band_picture::RxFrequencySeam for Ends {
    fn decoded_message(&mut self, decoded_message: band_picture::DecodedMessage) {
        self.step(|station| {
            let message = Box::new(decoded_message);
            station.ui.item(StationItem::DecodedMessage(message));
            station.items_changed = true;
        });
    }

    fn new_source(&mut self, _new_source: band_picture::NewSource) {
        self.step(|station| {
            station.ui.new_source();
            station.items_changed = true;
        });
    }
}

impl band_picture::ShackLogSeam for Ends {
    fn station_decode(&mut self, station_decode: band_picture::StationDecode) {
        self.0
            .to_log(LogEvent::StationDecode(Box::new(station_decode)));
    }

    fn decodes_cleared(&mut self, decodes_cleared: band_picture::DecodesCleared) {
        self.0.to_log(LogEvent::DecodesCleared(decodes_cleared));
    }
}

// Ranking.

impl wsjt_rust_ranking::SettingsSeam for Ends {
    fn callsign(&self) -> String {
        self.0.settings(|settings| settings.values.callsign.clone())
    }

    fn grid_locator(&self) -> String {
        self.0
            .settings(|settings| settings.values.grid_locator.clone())
    }

    fn operating_strategies(&self) -> Vec<ranking::OperatingStrategy> {
        self.0
            .settings(|settings| settings.values.operating_strategies.clone())
            .convert()
    }

    fn contests(&self) -> Vec<ranking::Contest> {
        self.0
            .settings(|settings| settings.values.contests.clone())
            .convert()
    }

    fn selected_contest(&self) -> Option<ranking::Contest> {
        self.0
            .settings(|settings| settings.values.selected_contest.clone())
            .convert()
    }

    fn contest_selected_at(&self) -> Option<String> {
        self.0
            .settings(|settings| settings.values.contest_selected_at.clone())
    }

    fn most_wanted_list_in_use(&self) -> Option<ranking::MostWantedList> {
        self.0
            .settings(|settings| settings.values.most_wanted_list_in_use.clone())
            .convert()
    }

    fn country_file_in_use(&self) -> Arc<ranking::CountryFile> {
        self.0
            .settings(|settings| Arc::clone(&settings.country_file))
    }

    fn wanted_list(&self) -> Vec<ranking::WantedEntry> {
        self.0
            .settings(|settings| settings.values.wanted_list.clone())
            .convert()
    }

    fn shack_continent(&self) -> Option<ranking::Continent> {
        self.0
            .settings(|settings| settings.values.shack_continent)
            .convert()
    }

    fn cq_words(&self) -> Vec<String> {
        self.0.settings(|settings| settings.values.cq_words.clone())
    }

    fn display_settings(&self) -> ranking::DisplaySettings {
        self.0
            .settings(|settings| settings.values.display_settings)
            .convert()
    }

    fn wanted_worked(&mut self, wanted_worked: ranking::WantedWorked) {
        self.0.to_shack(ShackEvent::SettingsRequest(
            SettingsConnection::RankingSettings(self.0.letter),
            SettingsRequest::WantedWorked(wanted_worked.convert()),
        ));
    }
}

impl wsjt_rust_ranking::BandPictureSeam for Ends {
    fn receive_ready(&self) -> bool {
        self.0.receive_ready.get()
    }

    fn psk_spots_in_use(&self) -> bool {
        self.psk_spots_in_use()
    }

    fn heard_by(&self) -> Vec<String> {
        self.heard_by()
    }
}

impl wsjt_rust_ranking::WorkedBeforeSeam for Ends {
    fn records(&self) -> Arc<Vec<ranking::ShackLogRecord>> {
        Arc::clone(&self.0.shared.log.read().records)
    }
}

impl wsjt_rust_ranking::StationSeam for Ends {
    fn selected_strategy(&self) -> ranking::OperatingStrategy {
        self.0.own(|own| own.selected_strategy.clone()).convert()
    }

    fn band(&self) -> Option<String> {
        self.0.own(|own| own.band.clone())
    }

    fn operating_mode(&self) -> OperatingMode {
        self.0.own(|own| own.operating_mode)
    }

    fn auto_on(&self) -> bool {
        self.0.own(|own| own.auto_on)
    }

    fn other_callsign(&self) -> Option<String> {
        self.0.a_priori_context().other_callsign
    }

    fn activity_in_force(&self) -> ranking::Activity {
        self.0.own(|own| own.activity_in_force.convert())
    }

    fn left(&self) -> Option<ranking::Leaving> {
        Context::read(&self.0.qso, |qso| qso.left().cloned())
            .flatten()
            .convert()
    }

    fn waiting_callers(&self) -> Vec<ranking::WaitingCaller> {
        Context::read(&self.0.qso, QSO::waiting_callers)
            .unwrap_or_default()
            .convert()
    }

    fn station_logged_last(&self) -> Option<ranking::StationLoggedLast> {
        let log = self.0.shared.log.read();
        log.station_logged_last.clone().convert()
    }

    fn callsign_callable(&self, other_callsign: &str) -> bool {
        let own_callsign = self
            .0
            .settings(|settings| settings.values.callsign.trim().to_ascii_uppercase());
        let activity = self.0.own(|own| own.activity_in_force);
        wsjt_rust_qso::callsign_callable(activity, &own_callsign, other_callsign)
    }
}

impl wsjt_rust_ranking::AutoSeam for Ends {
    fn ranked_list(&mut self, ranked_list: ranking::RankedList) {
        self.step(|station| {
            // The QSO judges the list before Auto acts on it ('CL-039-22').
            station.at_qso(|qso| qso.ranked_list(&ranked_list));
            station.at_auto(|auto| auto.ranked_list(ranked_list));
        });
    }
}

impl wsjt_rust_ranking::BandActivitySeam for Ends {
    fn ranked_list(&mut self, ranked_list: ranking::RankedList) {
        self.step(|station| {
            let list = Box::new(ranked_list);
            station.ui.item(StationItem::RankedList(list));
            station.items_changed = true;
        });
    }

    fn ranked_message(&mut self, ranked_message: ranking::RankedMessage) {
        self.step(|station| {
            let message = Box::new(ranked_message);
            station.ui.item(StationItem::RankedMessage(message));
            station.items_changed = true;
        });
    }
}

impl wsjt_rust_ranking::RxFrequencySeam for Ends {
    /// The StationUI has it already: ranking gives it to Band Activity first, and both lists show the
    /// one item.
    fn ranked_message(&mut self, _ranked_message: ranking::RankedMessage) {}
}

// The QSO.

impl wsjt_rust_qso::SettingsSeam for Ends {
    fn callsign(&self) -> String {
        self.0.settings(|settings| settings.values.callsign.clone())
    }

    fn grid_locator(&self) -> String {
        self.0
            .settings(|settings| settings.values.grid_locator.clone())
    }

    fn operator_callsign(&self) -> Option<String> {
        self.0
            .settings(|settings| settings.values.operator_callsign.clone())
    }

    fn qso_comment(&self) -> Option<String> {
        self.0
            .settings(|settings| settings.values.qso_comment.clone())
    }

    fn hold_tx(&self) -> bool {
        self.0.settings(|settings| settings.values.hold_tx)
    }

    fn answer_callers(&self) -> AnswerCallers {
        self.0.settings(|settings| settings.values.answer_callers)
    }

    fn fox_verification_url(&self) -> String {
        self.0
            .settings(|settings| settings.values.fox_verification_url.clone())
    }

    fn selected_contest(&self) -> Option<Contest> {
        self.0
            .settings(|settings| settings.values.selected_contest.clone())
    }

    fn contest_selected_at(&self) -> Option<String> {
        self.0
            .settings(|settings| settings.values.contest_selected_at.clone())
    }
}

impl wsjt_rust_qso::StationSeam for Ends {
    fn operating_mode(&self) -> &'static OperatingModeProperties {
        self.0.own(|own| own.operating_mode.properties())
    }

    fn activity_in_force(&self) -> Activity {
        self.0.own(|own| own.activity_in_force)
    }

    fn qso_exchange(&self) -> Option<String> {
        self.0.own(|own| own.qso_exchange.clone())
    }

    fn selected_strategy(&self) -> OperatingStrategy {
        self.0.own(|own| own.selected_strategy.clone())
    }

    fn receive_ready(&self) -> bool {
        self.0.receive_ready.get()
    }

    fn auto_on(&self) -> bool {
        self.0.own(|own| own.auto_on)
    }

    fn emergency_halted(&self) -> bool {
        self.0.own(|own| own.emergency_halted)
    }

    fn psk_spots_in_use(&self) -> bool {
        self.psk_spots_in_use()
    }

    fn heard_by(&self) -> Vec<String> {
        self.heard_by()
    }

    fn sending_psk_spots(&self) -> Vec<String> {
        self.sending_psk_spots()
    }

    fn tx_power(&self) -> Option<String> {
        self.0.own(|own| own.tx_power.clone())
    }

    fn propagation_mode(&self) -> Option<String> {
        self.0.own(|own| own.propagation_mode.clone())
    }

    fn own_parity(&self) -> PeriodParity {
        self.0.own(|own| own.own_parity)
    }

    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.0.own(|own| own.last_transmission_start_ms)
    }

    fn previous_rr73_ms(&self) -> Option<i64> {
        self.0.own(|own| own.previous_rr73_ms)
    }

    fn fox_verified_minute_ms(&self) -> Option<i64> {
        self.0.own(|own| own.fox_verified_minute_ms)
    }

    fn set_own_parity(&mut self, own_parity: PeriodParity) {
        self.set(SetByQso::OwnParity(own_parity));
    }

    fn set_last_transmission_start_ms(&mut self, last_transmission_start_ms: i64) {
        self.set(SetByQso::LastTransmissionStartMs(
            last_transmission_start_ms,
        ));
    }

    fn set_previous_rr73_ms(&mut self, previous_rr73_ms: i64) {
        self.set(SetByQso::PreviousRr73Ms(previous_rr73_ms));
    }

    fn set_fox_verified_minute_ms(&mut self, fox_verified_minute_ms: Option<i64>) {
        self.set(SetByQso::FoxVerifiedMinuteMs(fox_verified_minute_ms));
    }
}

impl Ends {
    /// The next read gives the value; the OwnStation takes it before its next call.
    fn set(&self, set: SetByQso) {
        if let Some(own) = self.0.own.borrow_mut().as_mut() {
            match &set {
                SetByQso::OwnParity(own_parity) => own.own_parity = *own_parity,
                SetByQso::LastTransmissionStartMs(start_ms) => {
                    own.last_transmission_start_ms = Some(*start_ms);
                }
                SetByQso::PreviousRr73Ms(previous_rr73_ms) => {
                    own.previous_rr73_ms = Some(*previous_rr73_ms);
                }
                SetByQso::FoxVerifiedMinuteMs(minute_ms) => {
                    own.fox_verified_minute_ms = *minute_ms;
                }
            }
        }
        self.0.set_by_qso.borrow_mut().push(set);
    }
}

impl wsjt_rust_qso::SelectorSeam for Ends {
    fn qso_ended(&mut self, qso_ended: QSOEnded) {
        self.step(move |station| station.qso_ended(qso_ended));
    }
}

impl wsjt_rust_qso::TransmitSeam for Ends {
    fn message_to_send_changed(
        &mut self,
        message_to_send: Option<String>,
        end_pending: bool,
        other_callsign: Option<String>,
    ) {
        self.0.to_transmit(TransmitEvent::MessageToSend {
            message_to_send,
            end_pending,
            other_callsign,
        });
    }

    fn own_parity_changed(&mut self, own_parity: PeriodParity) {
        self.0.to_transmit(TransmitEvent::OwnParity(own_parity));
    }

    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        self.0
            .to_transmit(TransmitEvent::SetTxOffsetByQso(set_tx_offset));
    }

    fn tx_offset_hz(&self) -> f64 {
        self.0.transmit().tx_offset_hz
    }

    fn tx_offset_range_hz(&self) -> RangeInclusive<f64> {
        tx_offset_range::MINIMUM_HZ as f64..=tx_offset_range::MAXIMUM_HZ as f64
    }
}

impl wsjt_rust_qso::ReceiveSeam for Ends {
    fn slice_live(&self) -> bool {
        self.0.slice_audio.get().slice_live
    }

    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        self.0.slice_audio.get().actual_dial_frequency_hz
    }

    fn rx_offset_hz(&self) -> i64 {
        self.rx_offset_hz()
    }

    fn free_slot_status(&self) -> Option<FreeSlotStatus> {
        self.free_slot_status()
    }

    fn set_rx_offset(&mut self, set_rx_offset: receive::SetRxOffset) {
        self.step(move |station| {
            station.at_receive(|receive| receive.set_rx_offset_by_qso(set_rx_offset));
        });
    }

    fn a_priori_context_changed(&mut self) {
        self.step(|station| station.at_receive(receive::Receive::a_priori_context_changed));
    }
}

impl wsjt_rust_qso::ShackLogSeam for Ends {
    fn next_contest_serial(&self) -> i64 {
        self.0.shared.log.read().next_contest_serial
    }

    fn station_logged_last(&self) -> Option<StationLoggedLast> {
        self.0.shared.log.read().station_logged_last.clone()
    }

    fn contest_serial_sent(&mut self, contest_serial_sent: ContestSerialSent) {
        self.0
            .to_log(LogEvent::ContestSerialSent(contest_serial_sent));
    }

    fn completed_qso(&mut self, completed_qso: CompletedQSO) {
        self.0.to_log(LogEvent::CompletedQso(
            self.0.letter,
            Box::new(completed_qso),
        ));
    }
}

impl wsjt_rust_qso::ControlsSeam for Ends {
    fn qso_in_log_already(&mut self, qso_in_log_already: QSOInLogAlready) {
        self.step(|station| {
            station
                .ui
                .item(StationItem::QsoInLogAlready(qso_in_log_already));
        });
    }
}

impl wsjt_rust_qso::JournalSeam for Ends {
    fn qso_finished(&mut self, qso_finished: QSOFinished) {
        self.0.note(journal::qso_finished(&qso_finished));
    }

    fn cq_answered(&mut self, cq_answered: CQAnswered) {
        let answer_callers = self.0.settings(|settings| settings.values.answer_callers);
        self.0
            .note(journal::cq_answered(&cq_answered, answer_callers));
    }
}

// Auto and the manual selector.

impl wsjt_rust_auto::JournalSeam for Ends {
    fn wait_reason_changed(&mut self, wait_reason: Option<WaitReason>) {
        self.0.note(journal::wait_reason(wait_reason));
    }

    fn auto_start(&mut self, auto_start: AutoStart) {
        self.0.note(journal::auto_start(&auto_start));
    }
}

impl wsjt_rust_auto::QsoSeam for Ends {
    fn call_station(
        &mut self,
        received_message: ranking::DecodedMessage,
        chosen_by_operator: bool,
    ) -> Option<StartRefused> {
        Ends::call_station(self, received_message, chosen_by_operator)
    }

    fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused> {
        Ends::start_cq(self, start_cq)
    }

    fn qso_active(&self) -> bool {
        self.qso_in_progress()
    }

    fn tx_offset_kept(&self) -> bool {
        Context::read(&self.0.qso, QSO::tx_offset_kept).unwrap_or(false)
    }

    fn other_callsign(&self) -> Option<String> {
        self.0.a_priori_context().other_callsign
    }

    fn qso_exchange_rcvd(&self) -> Option<QSOExchange> {
        Context::read(&self.0.qso, |qso| qso.qso_exchange_rcvd().cloned()).flatten()
    }

    fn qso_counts(&self) -> Option<QSOCounts> {
        Context::read(&self.0.qso, QSO::qso_counts).flatten()
    }
}

impl wsjt_rust_auto::SettingsSeam for Ends {
    fn operating_strategies(&self) -> Vec<OperatingStrategy> {
        self.0
            .settings(|settings| settings.values.operating_strategies.clone())
    }

    fn contests(&self) -> Vec<Contest> {
        self.0.settings(|settings| settings.values.contests.clone())
    }

    fn selected_contest(&self) -> Option<Contest> {
        self.0
            .settings(|settings| settings.values.selected_contest.clone())
    }

    fn callsign(&self) -> String {
        self.0.settings(|settings| settings.values.callsign.clone())
    }

    fn grid_locator(&self) -> String {
        self.0
            .settings(|settings| settings.values.grid_locator.clone())
    }
}

impl wsjt_rust_auto::ReceiveSeam for Ends {
    fn receive_ready(&self) -> bool {
        self.0.receive_ready.get()
    }

    fn free_slot_status(&self) -> Option<FreeSlotStatus> {
        self.free_slot_status()
    }
}

impl wsjt_rust_auto::TransmitSeam for Ends {
    fn tx_offset_hz(&self) -> f64 {
        self.0.transmit().tx_offset_hz
    }

    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        self.0
            .to_transmit(TransmitEvent::SetTxOffsetByAuto(set_tx_offset));
    }
}

impl wsjt_rust_auto::StationSeam for Ends {
    fn selected_strategy(&self) -> OperatingStrategy {
        self.0.own(|own| own.selected_strategy.clone())
    }

    fn operating_mode(&self) -> OperatingMode {
        self.0.own(|own| own.operating_mode)
    }

    fn activity_in_force(&self) -> Activity {
        self.0.own(|own| own.activity_in_force)
    }

    fn own_parity(&self) -> PeriodParity {
        self.0.own(|own| own.own_parity)
    }

    fn qso_exchange(&self) -> Option<String> {
        self.0.own(|own| own.qso_exchange.clone())
    }

    fn psk_spots_in_use(&self) -> bool {
        self.psk_spots_in_use()
    }

    fn heard_by(&self) -> Vec<String> {
        self.heard_by()
    }

    fn sending_psk_spots(&self) -> Vec<String> {
        self.sending_psk_spots()
    }
}

impl wsjt_rust_manualselector::QsoSeam for Ends {
    fn call_station(
        &mut self,
        received_message: ranking::DecodedMessage,
        chosen_by_operator: bool,
    ) -> Option<StartRefused> {
        Ends::call_station(self, received_message, chosen_by_operator)
    }

    fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused> {
        Ends::start_cq(self, start_cq)
    }
}

impl wsjt_rust_manualselector::ManualChoiceSeam for Ends {
    fn start_refused(&mut self, start_refused: StartRefused) {
        self.answer_choice(AnswerItem::StartRefused(start_refused));
    }
}

impl wsjt_rust_manualselector::ManualCQSeam for Ends {
    fn start_refused(&mut self, start_refused: StartRefused) {
        self.answer_choice(AnswerItem::StartRefused(start_refused));
    }
}
