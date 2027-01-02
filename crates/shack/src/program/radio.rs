//! The radio thread: the RadioController and the Transmit of every OwnStation.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt::Debug;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Duration;

use wsjt_rust_qso::{Message, TransmissionStarted};
use wsjt_rust_radiocontroller::{
    AttenuatorRefusal, AudioBreak, AudioCondition, AudioInputSeam, AudioOutputSeam,
    FlexSessionSeam, HaltCauseSeen, HaltTransmitter, HamlibSeam, RadioAbility, RadioController,
    RadioControllerSeams, RadioControllerSettings, SerialPortsSeam, SliceAudioValues,
    SliceTwinValues, StationValues,
};
use wsjt_rust_receive::{AudioBlock, PackedText};
use wsjt_rust_settings::{SaveShack, SettingsConnection, SettingsRequest, StationLetter};
use wsjt_rust_transmit::{
    AudioEnded, AudioStarted, HaltAudio, ReleaseTransmitter, RequestTransmitter, Tone, Transmit,
    TransmitEnded, TransmitSeams, TransmitStarted, TransmitterNeed, TransmitterRefused, Waveform,
};
use wsjt_rust_ui::StationAct;

use super::shared::{index_of, sleep, EndsAllAtPanic, RadioValues, Shared, StationPlace};
use super::Filler;
use crate::data_directory;
use crate::journal;
use crate::operating_system::RadioLinkLogFolder;
use crate::own_station::{letter_name, ActDone, ActOutcome};
use crate::shack::STATION_LETTERS;
use crate::threads::{
    RadioEvent, ShackEvent, ShackThread, StationEvent, TransmitEvent, TransmitValues,
};

/// The time between two rounds, half of what RadioController and Transmit allow. The thread sleeps
/// it, since the PC wakes a wait for an event only at its coarse clock.
const ROUND_PAUSE: Duration = Duration::from_millis(5);

/// What the radio thread reaches of the PC and of the radio.
#[derive(Clone)]
pub(super) struct RadioFillers {
    pub hamlib: Filler<dyn HamlibSeam>,
    pub serial_ports: Filler<dyn SerialPortsSeam>,
    pub flex_session: Filler<dyn FlexSessionSeam>,
    pub audio_input: Filler<dyn AudioInputSeam>,
    pub audio_output: Filler<dyn AudioOutputSeam>,
}

/// The radio thread, until the program ends.
pub(super) fn run(shared: Arc<Shared>, events: &Receiver<RadioEvent>, fillers: RadioFillers) {
    let _ends_all = EndsAllAtPanic(Arc::clone(&shared));
    let mut radio = RadioThread::new(Arc::clone(&shared), fillers);
    radio.publish();
    let mut first = None;
    while !shared.ended() {
        shared.thread_pace.before_events(ShackThread::Radio);
        let waiting = first.take().into_iter().chain(events.try_iter());
        for event in halts_first(waiting.collect()) {
            radio.take(event);
        }
        radio.round();
        radio.publish();
        first = sleep(&shared, ShackThread::Radio, events, ROUND_PAUSE);
    }
}

/// The events in their order, but every HaltTransmitter before all others.
fn halts_first(mut events: Vec<RadioEvent>) -> Vec<RadioEvent> {
    events.sort_by_key(|event| !matches!(event, RadioEvent::HaltTransmitter));
    events
}

/// Whether the radio thread, which has counted `counted` emergency halts, hands the event on: none
/// that starts something and was given by an OwnStation that had taken fewer.
fn handed_on(event: &TransmitEvent, counted: u64) -> bool {
    match event {
        TransmitEvent::TransmitAllowed { allowed, halts } => !allowed || *halts >= counted,
        TransmitEvent::SetTune { set_tune, halts } => !set_tune.enabled || *halts >= counted,
        TransmitEvent::FindLevel { halts, .. } => *halts >= counted,
        _ => true,
    }
}

/// What a part gives another on this thread, handed on after the call in which it gave it.
type Step = Box<dyn FnOnce(&mut RadioThread)>;

/// The way out of the parts of this thread.
#[derive(Clone, Default)]
struct Given(Rc<RefCell<VecDeque<Step>>>);

impl Given {
    fn step(&self, step: impl FnOnce(&mut RadioThread) + 'static) {
        self.0.borrow_mut().push_back(Box::new(step));
    }

    fn to_shack(&self, event: ShackEvent) {
        self.step(move |radio| radio.leaving.push(Leaving::ToShack(event)));
    }

    fn to_station(&self, letter: StationLetter, event: StationEvent) {
        self.step(move |radio| radio.leaving.push(Leaving::ToStation(letter, event)));
    }
}

/// An event for another thread, which goes once the values are published.
enum Leaving {
    ToShack(ShackEvent),
    ToStation(StationLetter, StationEvent),
}

/// The Transmit of an OwnStation, with the OwnStation it was made for.
struct StationTransmit {
    place: Arc<StationPlace>,
    transmit: Transmit,
    /// The values of the OwnStation's slice twin, and the radio's abilities, as the OwnStation
    /// knows them.
    slice_told: Option<(SliceTwinValues, Vec<RadioAbility>)>,
}

struct RadioThread {
    shared: Arc<Shared>,
    given: Given,
    leaving: Vec<Leaving>,
    settings: RadioControllerSettings,
    controller: RadioController,
    transmits: [Option<StationTransmit>; STATION_LETTERS.len()],
    /// The emergency halts: each HaltTransmitter taken and each HaltCauseSeen given.
    halts: u64,
    shack_ends_taken: bool,
    /// The attenuatorRefusal of each OwnStation of which the journal has its line.
    attenuator_refusals: [Option<AttenuatorRefusal>; STATION_LETTERS.len()],
}

impl RadioThread {
    fn new(shared: Arc<Shared>, fillers: RadioFillers) -> Self {
        let given = Given::default();
        let settings = shared.settings().of_radio_controller();
        let controller = RadioController::new(
            RadioControllerSeams {
                transmit: Box::new(given.clone()),
                receive: Box::new(given.clone()),
                shack: Box::new(given.clone()),
                audio_journal: Box::new(AudioJournalEnd(Arc::clone(&shared))),
                settings: Box::new(given.clone()),
                slice_twin_time: Box::new(shared.clock.clone()),
                passed_time: Box::new(shared.clock.clone()),
                hamlib: (fillers.hamlib)(),
                radio_link_log: Box::new(RadioLinkLogFolder::new(data_directory::logs(
                    &shared.data_directory,
                ))),
                serial_ports: (fillers.serial_ports)(),
                audio_input: (fillers.audio_input)(),
                audio_output: (fillers.audio_output)(),
                flex_session: (fillers.flex_session)(),
            },
            settings.clone(),
        );
        Self {
            shared,
            given,
            leaving: Vec::new(),
            settings,
            controller,
            transmits: std::array::from_fn(|_| None),
            halts: 0,
            shack_ends_taken: false,
            attenuator_refusals: [None; STATION_LETTERS.len()],
        }
    }

    fn take(&mut self, event: RadioEvent) {
        match event {
            RadioEvent::HaltTransmitter => {
                self.controller.halt_transmitter(HaltTransmitter);
                self.count_halt();
            }
            RadioEvent::ShackEnds => {
                self.controller.shack_ends();
                self.shack_ends_taken = true;
            }
            RadioEvent::ShackInService(in_service) => {
                self.controller.shack_in_service_changed(in_service);
            }
            RadioEvent::SettingsChanged { settings, named } => {
                self.settings = (*settings).clone();
                self.controller.settings_changed(*settings, named);
            }
            RadioEvent::StationChanged(letter, values) => self.station_changed(letter, values),
            RadioEvent::ChooseBand(letter, choose_band) => {
                let act = StationAct::ChooseBand(choose_band.clone());
                self.controller.choose_band(letter, choose_band);
                let twin = self.controller.slice_twin(letter);
                self.act_judged(letter, &act, twin.and_then(|twin| twin.band_refusal));
            }
            RadioEvent::SetAttenuator(letter, set_attenuator) => {
                self.controller.set_attenuator(letter, set_attenuator);
                let twin = self.controller.slice_twin(letter);
                let refusal = twin.and_then(|twin| twin.attenuator_refusal);
                self.attenuator_refusals[index_of(letter)] = refusal;
                self.act_judged(letter, &StationAct::SetAttenuator(set_attenuator), refusal);
            }
            RadioEvent::SliceLostAnswer(answer) => self.controller.slice_lost_answer(answer),
            RadioEvent::SetAudioDrive(set_audio_drive) => {
                self.controller.set_audio_drive(set_audio_drive)
            }
            RadioEvent::SetTxPower(set_tx_power) => self.controller.set_tx_power(set_tx_power),
            RadioEvent::Transmit(letter, event) => {
                let handed_on = handed_on(&event, self.halts);
                let act = match &event {
                    TransmitEvent::SetTune { set_tune, .. } => Some(StationAct::SetTune(*set_tune)),
                    TransmitEvent::FindLevel { find_level, .. } => {
                        Some(StationAct::FindLevel(*find_level))
                    }
                    _ => None,
                };
                if let Some(act) = act {
                    let outcome = match handed_on {
                        true => ActOutcome::Taken,
                        false => ActOutcome::DroppedAtHalt,
                    };
                    self.act_done(letter, &act, outcome, None);
                }
                if handed_on {
                    self.at_transmit(letter, |transmit| give(transmit, event));
                }
            }
        }
        self.hand_on();
    }

    /// The line of an act that the slice twin has taken or refused.
    fn act_judged(&self, letter: StationLetter, act: &StationAct, refusal: Option<impl Debug>) {
        let reason = refusal.map(journal::slice_twin_refusal);
        let outcome = match reason {
            Some(_) => ActOutcome::Refused,
            None => ActOutcome::Taken,
        };
        self.act_done(letter, act, outcome, reason);
    }

    /// The line of an act whose owner is on this thread, which alone knows what comes of it.
    fn act_done(
        &self,
        letter: StationLetter,
        act: &StationAct,
        outcome: ActOutcome,
        refusal_reason: Option<String>,
    ) {
        if let Some(act) = journal::act(act, None) {
            let act_done = ActDone {
                act,
                outcome,
                refusal_reason,
            };
            self.shared
                .to_journal(Some(letter), journal::act_done(&act_done));
        }
    }

    /// The radio controller runs and every `audio_ended` is handed on before a Transmit runs, which
    /// alone ends a transmission at its release deadline ('CL-009-03').
    fn round(&mut self) {
        self.controller.run();
        self.hand_on();
        for letter in STATION_LETTERS {
            self.at_transmit(letter, Transmit::run);
            self.hand_on();
        }
    }

    fn hand_on(&mut self) {
        loop {
            let step = self.given.0.borrow_mut().pop_front();
            match step {
                Some(step) => step(self),
                None => break,
            }
        }
    }

    /// The transmitter is halted already; every Transmit is given its halt ('CL-008-20').
    fn count_halt(&mut self) {
        self.halts += 1;
        for letter in STATION_LETTERS {
            self.at_transmit(letter, |transmit| transmit.transmit_allowed_changed(false));
        }
    }

    fn at_transmit(&mut self, letter: StationLetter, call: impl FnOnce(&mut Transmit)) {
        if let Some(own_station) = &mut self.transmits[index_of(letter)] {
            call(&mut own_station.transmit);
        }
    }

    /// The first change of an OwnStation makes its Transmit.
    fn station_changed(&mut self, letter: StationLetter, values: StationValues) {
        self.controller.station_changed(letter, values);
        let Some(place) = self.shared.own_stations.get(letter) else {
            return;
        };
        let kept = &mut self.transmits[index_of(letter)];
        if matches!(kept, Some(own_station) if Arc::ptr_eq(&own_station.place, &place)) {
            return;
        }
        let tx_offset_hz = self
            .settings
            .station_records
            .iter()
            .find(|record| record.station_letter == letter_name(letter))
            .and_then(|record| record.tx_offset_hz);
        let ends = || Box::new(TransmitEnds(letter, self.given.clone()));
        *kept = Some(StationTransmit {
            place,
            transmit: Transmit::new(
                TransmitSeams {
                    shack_time: Box::new(self.shared.clock.clone()),
                    passed_time: Box::new(self.shared.clock.clone()),
                    qso: ends(),
                    receive: ends(),
                    transmitter_twin: ends(),
                    rx_frequency: ends(),
                    journal: Box::new(JournalEnds(letter, Arc::clone(&self.shared))),
                },
                values.operating_mode,
                tx_offset_hz,
            ),
            slice_told: None,
        });
        // The letter's slice may have been live before this OwnStation was there.
        if let Some(twin) = self.controller.slice_twin(letter) {
            let values = SliceAudioValues {
                slice_live: twin.slice_live,
                audio_ready: twin.audio_condition == AudioCondition::AudioRunning,
                actual_dial_frequency_hz: twin.actual_dial_frequency_hz,
            };
            self.given
                .to_station(letter, StationEvent::SliceAudioChanged(values));
        }
    }

    /// Publishes what has changed, and then sends the events of the calls before.
    fn publish(&mut self) {
        let values = self.radio_values();
        for (letter, twin) in STATION_LETTERS.into_iter().zip(&values.slice_twins) {
            let refusal = twin.as_ref().and_then(|twin| twin.attenuator_refusal);
            let told = std::mem::replace(&mut self.attenuator_refusals[index_of(letter)], refusal);
            if let Some(refusal) = refusal.filter(|_| told != refusal) {
                self.shared
                    .to_journal(Some(letter), journal::attenuator_not_switched(refusal));
            }
        }
        let before = self.shared.radio.read();
        let changed = before.as_ref().as_ref() != Some(&values);
        if changed {
            self.shared.radio.publish(Some(values.clone()));
        }
        for (own_station, twin) in self.transmits.iter_mut().zip(&values.slice_twins) {
            let Some(own_station) = own_station else {
                continue;
            };
            let transmit = transmit_values(&own_station.transmit, self.halts);
            if *own_station.place.transmit.read() != transmit {
                own_station.place.transmit.publish(transmit);
                let _ = own_station.place.events.send(StationEvent::TransmitChanged);
            }
            let slice = twin.clone().map(|twin| (twin, values.abilities.clone()));
            if own_station.slice_told != slice {
                own_station.slice_told = slice;
                let _ = own_station.place.events.send(StationEvent::SliceChanged);
            }
        }
        for leaving in self.leaving.drain(..) {
            match leaving {
                Leaving::ToShack(event) => {
                    let _ = self.shared.to_shack.send(event);
                }
                Leaving::ToStation(letter, event) => self.shared.own_stations.send(letter, event),
            }
        }
        if changed {
            let _ = self.shared.to_shack.send(ShackEvent::RadioChanged);
        }
    }

    fn radio_values(&self) -> RadioValues {
        let controller = &self.controller;
        let hamlib_rigs = match self.shared.radio.read().as_ref() {
            Some(before) if *before.hamlib_rigs == controller.hamlib_rigs() => {
                Arc::clone(&before.hamlib_rigs)
            }
            _ => Arc::new(controller.hamlib_rigs().to_vec()),
        };
        RadioValues {
            radio_found: controller.radio_found().cloned(),
            radio_differs: controller.radio_differs(),
            no_radio: controller.no_radio(),
            slices_lost: controller.slices_lost(),
            slices_offered: controller.slices_offered(),
            hamlib_rigs,
            radio_place: controller.radio_place().cloned(),
            attached_letters: controller.attached_letters(),
            retry_after_ms: controller.retry_after_ms(),
            link_closed: controller.link_closed(),
            shack_ends_taken: self.shack_ends_taken,
            abilities: controller.abilities().to_vec(),
            transmitter_twin: controller.transmitter_twin(),
            slice_twins: STATION_LETTERS.map(|letter| controller.slice_twin(letter)),
        }
    }
}

/// Gives the Transmit what its OwnStation gave it.
fn give(transmit: &mut Transmit, event: TransmitEvent) {
    match event {
        TransmitEvent::OperatingMode(operating_mode) => {
            transmit.operating_mode_changed(operating_mode);
        }
        TransmitEvent::TransmitAllowed { allowed, .. } => {
            transmit.transmit_allowed_changed(allowed);
        }
        TransmitEvent::AutoOn(auto_on) => transmit.auto_on_changed(auto_on),
        TransmitEvent::QsoActive(qso_active) => transmit.qso_active_changed(qso_active),
        TransmitEvent::MessageToSend {
            message_to_send,
            end_pending,
            other_callsign,
        } => transmit.message_to_send_changed(message_to_send, end_pending, other_callsign),
        TransmitEvent::OwnParity(own_parity) => transmit.own_parity_changed(own_parity),
        TransmitEvent::HashedCallsignTable(table) => transmit.hashed_callsign_table_changed(table),
        TransmitEvent::SliceLive(slice_live) => transmit.slice_live_changed(slice_live),
        TransmitEvent::SetTxOffsetByQso(set) => transmit.set_tx_offset_by_qso(set),
        TransmitEvent::SetTxOffsetByWaterfall(set) => transmit.set_tx_offset_by_waterfall(set),
        TransmitEvent::SetTxOffsetByAuto(set) => transmit.set_tx_offset_by_auto(set),
        TransmitEvent::SetTune { set_tune, .. } => transmit.set_tune(set_tune),
        TransmitEvent::FindLevel { find_level, .. } => transmit.find_level(find_level),
    }
}

fn transmit_values(transmit: &Transmit, halts: u64) -> TransmitValues {
    TransmitValues {
        halts,
        tx_offset_hz: transmit.tx_offset_hz(),
        on_air: transmit.on_air(),
        refusal: transmit.refusal(),
        transmitter_refusal: transmit.transmitter_refusal(),
        tune_on: transmit.tune_on(),
        tune_remaining_seconds: transmit.tune_remaining_seconds(),
        period_gone_pct: transmit.period_gone_pct(),
    }
}

impl wsjt_rust_radiocontroller::TransmitSeam for Given {
    fn approval_changed(&mut self, letter: StationLetter, approved: bool, shift_hz: i64) {
        self.step(move |radio| {
            radio.at_transmit(letter, |transmit| {
                transmit.approval_changed(approved, shift_hz);
            });
        });
    }

    fn transmitter_refused(&mut self, letter: StationLetter, refused: TransmitterRefused) {
        self.step(move |radio| {
            radio.at_transmit(letter, |transmit| transmit.transmitter_refused(refused));
        });
    }

    fn audio_started(&mut self, letter: StationLetter, audio_started: AudioStarted) {
        self.step(move |radio| {
            radio.at_transmit(letter, |transmit| transmit.audio_started(audio_started));
        });
    }

    fn audio_ended(&mut self, letter: StationLetter, audio_ended: AudioEnded) {
        self.step(move |radio| {
            radio.at_transmit(letter, |transmit| transmit.audio_ended(audio_ended));
        });
    }
}

impl wsjt_rust_radiocontroller::ReceiveSeam for Given {
    fn slice_audio_changed(&mut self, letter: StationLetter, values: SliceAudioValues) {
        self.to_station(letter, StationEvent::SliceAudioChanged(values));
    }

    fn audio_block(&mut self, letter: StationLetter, audio_block: AudioBlock) {
        self.to_station(letter, StationEvent::AudioBlock(audio_block));
    }
}

impl wsjt_rust_radiocontroller::ShackSeam for Given {
    fn halt_cause_seen(&mut self, halt_cause_seen: HaltCauseSeen) {
        self.step(RadioThread::count_halt);
        self.to_shack(ShackEvent::HaltCauseSeen(halt_cause_seen.halt_cause));
    }
}

impl wsjt_rust_radiocontroller::SettingsSeam for Given {
    fn save_shack(&mut self, save_shack: SaveShack) {
        self.to_shack(ShackEvent::SettingsRequest(
            SettingsConnection::RadioControllerSettings,
            SettingsRequest::SaveShack(save_shack),
        ));
    }
}

/// The ends of the Transmit of the OwnStation.
struct TransmitEnds(StationLetter, Given);

impl TransmitEnds {
    fn at_controller(&self, call: impl FnOnce(&mut RadioController, StationLetter) + 'static) {
        let letter = self.0;
        self.1
            .step(move |radio| call(&mut radio.controller, letter));
    }
}

impl wsjt_rust_transmit::QsoSeam for TransmitEnds {
    fn transmission_started(&mut self, transmission_started: TransmissionStarted) {
        self.1.to_station(
            self.0,
            StationEvent::TransmissionStarted(transmission_started),
        );
    }
}

impl wsjt_rust_transmit::ReceiveSeam for TransmitEnds {
    fn packed_text(&mut self, packed_text: PackedText) {
        self.1
            .to_station(self.0, StationEvent::PackedText(packed_text));
    }
}

impl wsjt_rust_transmit::RxFrequencySeam for TransmitEnds {
    fn sent_message(&mut self, sent_message: Message) {
        self.1
            .to_station(self.0, StationEvent::SentMessage(sent_message));
    }
}

/// The end of the transmitter twin's journalPort.
struct AudioJournalEnd(Arc<Shared>);

impl wsjt_rust_radiocontroller::AudioJournalSeam for AudioJournalEnd {
    fn audio_break(&mut self, audio_break: AudioBreak) {
        let own_station = Some(audio_break.station_letter);
        self.0
            .to_journal(own_station, journal::audio_break(audio_break.kind));
    }
}

/// The end of the journalPort of the OwnStation's Transmit.
struct JournalEnds(StationLetter, Arc<Shared>);

impl wsjt_rust_transmit::JournalSeam for JournalEnds {
    fn transmit_started(&mut self, transmit_started: TransmitStarted) {
        self.1
            .to_journal(Some(self.0), journal::transmit_started(transmit_started));
    }

    fn sent_message(&mut self, sent_message: Message) {
        self.1
            .to_journal(Some(self.0), journal::sent_message(&sent_message));
    }

    fn transmit_ended(&mut self, transmit_ended: TransmitEnded) {
        self.1
            .to_journal(Some(self.0), journal::transmit_ended(transmit_ended));
    }
}

impl wsjt_rust_transmit::TransmitterTwinSeam for TransmitEnds {
    fn transmitter_need_changed(&mut self, transmitter_need: Option<TransmitterNeed>) {
        self.at_controller(move |controller, letter| {
            controller.transmitter_need_changed(letter, transmitter_need);
        });
    }

    fn request_transmitter(&mut self, request_transmitter: RequestTransmitter) {
        self.at_controller(move |controller, letter| {
            controller.request_transmitter(letter, request_transmitter);
        });
    }

    fn release_transmitter(&mut self, release_transmitter: ReleaseTransmitter) {
        self.at_controller(move |controller, letter| {
            controller.release_transmitter(letter, release_transmitter);
        });
    }

    fn waveform(&mut self, waveform: Waveform) {
        self.at_controller(move |controller, letter| controller.waveform(letter, waveform));
    }

    fn tone(&mut self, tone: Tone) {
        self.at_controller(move |controller, letter| controller.tone(letter, tone));
    }

    fn halt_audio(&mut self, halt_audio: HaltAudio) {
        self.at_controller(move |controller, letter| controller.halt_audio(letter, halt_audio));
    }
}
