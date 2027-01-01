//! The thread of a station: its OwnStation, Receive, BandPicture, Ranking, QSO, Auto,
//! ManualSelector and StationUI.
//!
//! The parts call each other through `Ends`. What one gives another waits as a step until the call
//! in which it gave it is over. Only Auto and the manual selector call the QSO at once, since they
//! read what it made of it.

mod ends;

use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::thread::JoinHandle;

use wsjt_rust_auto::{Auto, AutoSeams};
use wsjt_rust_bandpicture::{BandPicture, BandPictureSeams, NameResolutionSeam, PskSpotsSeam};
use wsjt_rust_manualselector::{ManualSelector, ManualSelectorSeams, StationChosen};
use wsjt_rust_qso::{
    CallStation, FoxVerificationSeam, QSOEnded, QSOSeams, StartRefused, WaitingCaller, QSO,
};
use wsjt_rust_radiocontroller::SliceAudioValues;
use wsjt_rust_ranking::{RankedMessage, Ranking, RankingRefused, RankingSeams};
use wsjt_rust_receive::{
    APrioriContext, DecoderPaceSeam, HashedCallsign, PeriodParity, Receive, ReceiveSeams,
};
use wsjt_rust_settings::{
    Activity, OperatingMode, OperatingStrategy, SettingsAnswer, SettingsConnection,
    SettingsRequest, StationLetter,
};
use wsjt_rust_shacklog::ShackLogValue;
use wsjt_rust_ui::{
    ActAnswer, ActId, AnswerItem, RankedMessageRef, StationAct, StationItem, StationUI,
    StationUISeams, StationValue as UiValue,
};

use self::ends::Ends;
use super::shared::{
    index_of, take_waiting, EndsAllAtPanic, Settings, Shared, StationPlace, StationValues, Told,
    PAUSE, PROGRAM_VERSION,
};
use super::uis::{StationUiEnds, UiEnds};
use super::Filler;
use crate::convert::Convert;
use crate::journal::{self, JournalLine};
use crate::operator_link::{Answered, UiChange};
use crate::shack::PassedTimeMs;
use crate::station::{letter_name, ActDone, ActOutcome, OwnStation, StationSeams, StationValue};
use crate::threads::{
    LogEvent, RadioEvent, ShackEvent, ShackThread, StationEvent, TransmitEvent, TransmitValues,
};

/// How often the StationUI is given the values that no event tells of, in ms of the passed time.
const SHOW_INTERVAL_MS: i64 = 100;

/// What a station starts with.
pub(super) struct StationStart {
    pub letter: StationLetter,
    pub place: Arc<StationPlace>,
    /// The emergency halts its Transmit was given before this station, which takes none of them.
    pub halts: u64,
    /// The thread of the station that had the letter before; the two never run together.
    pub before: Option<JoinHandle<()>>,
    pub decoder_pace: Arc<dyn DecoderPaceSeam>,
    pub psk_spots: Filler<dyn PskSpotsSeam>,
    pub name_resolution: Arc<dyn NameResolutionSeam>,
    pub fox_verification: Filler<dyn FoxVerificationSeam>,
}

/// The thread of the station, until the station or the program ends.
pub(super) fn run(shared: Arc<Shared>, events: &Receiver<StationEvent>, mut start: StationStart) {
    let _ends_all = EndsAllAtPanic(Arc::clone(&shared));
    if let Some(before) = start.before.take() {
        // Its panic has ended the program.
        let _ = before.join();
    }
    let letter = start.letter;
    let place = Arc::clone(&start.place);
    let mut station = StationThread::new(Arc::clone(&shared), start);
    station.begin();
    let thread = ShackThread::Station(letter);
    loop {
        // Also the thread of a station that ends before its first round reaches the seam.
        shared.thread_pace.before_events(thread);
        if shared.ended() || place.ends() {
            break;
        }
        let waiting = take_waiting(&shared, thread, events, PAUSE);
        for event in halts_first(station.drop_halted(waiting)) {
            station.take(event);
            station.publish();
        }
        station.run();
        station.publish();
        station.show();
    }
    if !shared.ended() {
        station.end();
        for event in events.try_iter() {
            if let StationEvent::Act(act, answered) = event {
                station.note_act(&act, journal::outcome_of(&ActAnswer::NotFound));
                answered(ActAnswer::NotFound);
            }
        }
    }
    station.take_apart();
}

/// Whether the act starts something an emergency halt behind it takes back, or a station in
/// shutdown does not begin.
fn starts_something(act: &StationAct) -> bool {
    match act {
        StationAct::StartCq(_) | StationAct::StationChosen(_) | StationAct::FindLevel(_) => true,
        StationAct::SetAuto(set_auto) => set_auto.on,
        StationAct::SetTune(set_tune) => set_tune.enabled,
        _ => false,
    }
}

/// Whether the act's owner is on the radio thread, which then knows what comes of it.
fn is_for_radio(act: &StationAct) -> bool {
    matches!(
        act,
        StationAct::SetTune(_)
            | StationAct::FindLevel(_)
            | StationAct::ChooseBand(_)
            | StationAct::SetAttenuator(_)
    )
}

/// The events in their order, but every emergency halt before all others.
fn halts_first(mut events: Vec<StationEvent>) -> Vec<StationEvent> {
    events.sort_by_key(|event| !matches!(event, StationEvent::EmergencyHalt(_)));
    events
}

/// What a part gives another on this thread.
type Step = Box<dyn FnOnce(&mut StationThread)>;

/// An event for another thread, which goes once the values are published.
enum Leaving {
    Shack(ShackEvent),
    Radio(RadioEvent),
    Log(LogEvent),
}

/// What waits for the journal. An act stands where it was given, before what came of it, and what
/// stands behind it goes out once that is known.
enum Noted {
    Line(JournalLine),
    Asked { id: ActId, line: JournalLine },
}

/// A value the QSO set, on its way to the OwnStation.
enum SetByQso {
    OwnParity(PeriodParity),
    LastTransmissionStartMs(i64),
    PreviousRr73Ms(i64),
    FoxVerifiedMinuteMs(Option<i64>),
}

/// The values of the OwnStation as the other parts read them.
struct Own {
    operating_mode: OperatingMode,
    band: Option<String>,
    selected_strategy: OperatingStrategy,
    qso_exchange: Option<String>,
    tx_power: Option<String>,
    propagation_mode: Option<String>,
    activity_in_force: Activity,
    auto_on: bool,
    emergency_halted: bool,
    transmit_allowed: bool,
    own_parity: PeriodParity,
    last_transmission_start_ms: Option<i64>,
    previous_rr73_ms: Option<i64>,
    fox_verified_minute_ms: Option<i64>,
}

impl Own {
    fn of(own: &OwnStation) -> Self {
        Self {
            operating_mode: own.operating_mode(),
            band: own.band().map(str::to_owned),
            selected_strategy: own.selected_strategy().clone(),
            qso_exchange: own.qso_exchange().map(str::to_owned),
            tx_power: own.tx_power().map(str::to_owned),
            propagation_mode: own.propagation_mode().map(str::to_owned),
            activity_in_force: own.activity_in_force(),
            auto_on: own.auto_on(),
            emergency_halted: own.emergency_halt_cause().is_some(),
            transmit_allowed: own.transmit_allowed(),
            own_parity: own.own_parity(),
            last_transmission_start_ms: own.last_transmission_start_ms(),
            previous_rr73_ms: own.previous_rr73_ms(),
            fox_verified_minute_ms: own.fox_verified_minute_ms(),
        }
    }
}

/// What the ends of the parts reach: the parts that others read, the values, and what waits.
struct Context {
    shared: Arc<Shared>,
    letter: StationLetter,
    settings: RefCell<Arc<Settings>>,
    own: RefCell<Option<Own>>,
    /// The attributes of SliceAudioPort as last given.
    slice_audio: Cell<SliceAudioValues>,
    /// DecodingPort::receiveReady and Receive::decoderRunInWork, each as last handed on.
    receive_ready: Cell<bool>,
    decoding: Cell<bool>,
    /// As last published; `Context::transmit` reads it.
    transmit: Cell<TransmitValues>,
    /// The emergency halts the station has taken.
    halts: Cell<u64>,
    receive: RefCell<Option<Receive>>,
    qso: RefCell<Option<QSO>>,
    band_picture: RefCell<Option<BandPicture>>,
    ranking: RefCell<Option<Ranking>>,
    /// What the manual selector answered the operator's choice with, until the act is answered.
    choice_answer: RefCell<Option<AnswerItem>>,
    steps: RefCell<VecDeque<Step>>,
    set_by_qso: RefCell<Vec<SetByQso>>,
    leaving: RefCell<Vec<Leaving>>,
    noted: RefCell<VecDeque<Noted>>,
}

impl Context {
    /// An event of now goes into the journal.
    fn note(&self, text: String) {
        let line = self.shared.journal_line(Some(self.letter), text);
        self.noted.borrow_mut().push_back(Noted::Line(line));
    }

    /// An act of the journal has been given; what came of it follows by `act_came`. Until then the
    /// text of its line is the act.
    fn note_asked(&self, id: ActId, act: String) {
        let line = self.shared.journal_line(Some(self.letter), act);
        self.noted.borrow_mut().push_back(Noted::Asked { id, line });
    }

    /// What came of an act of the journal; none where another thread writes its line.
    fn act_came(&self, id: ActId, came: Option<(ActOutcome, Option<String>)>) {
        let mut noted = self.noted.borrow_mut();
        let asked = |noted: &Noted| matches!(noted, Noted::Asked { id: asked, .. } if *asked == id);
        let Some(place) = noted.iter().position(asked) else {
            return;
        };
        let Some(Noted::Asked { mut line, .. }) = noted.remove(place) else {
            return;
        };
        if let Some((outcome, refusal_reason)) = came {
            line.text = journal::act_done(&ActDone {
                act: line.text,
                outcome,
                refusal_reason,
            });
            noted.insert(place, Noted::Line(line));
        }
    }

    /// Gives the journal its lines up to the first act whose answer is still to come.
    fn give_journal(&self) {
        let mut noted = self.noted.borrow_mut();
        while matches!(noted.front(), Some(Noted::Line(_))) {
            if let Some(Noted::Line(line)) = noted.pop_front() {
                self.shared.journal.write(line);
            }
        }
    }

    /// The values of Transmit; those of before an emergency halt the station took are of no
    /// transmission and no Tune (TransmitValues::halts).
    fn transmit(&self) -> TransmitValues {
        let values = self.transmit.get();
        let current = values.halts >= self.halts.get();
        TransmitValues {
            on_air: values.on_air && current,
            tune_on: values.tune_on && current,
            ..values
        }
    }

    fn own<V>(&self, read: impl FnOnce(&Own) -> V) -> V {
        read(
            self.own
                .borrow()
                .as_ref()
                .expect("the OwnStation is made before the parts that read it"),
        )
    }

    fn settings<V>(&self, read: impl FnOnce(&Settings) -> V) -> V {
        read(&self.settings.borrow())
    }

    /// Reads a part; none while it is not made yet.
    fn read<P, V>(part: &RefCell<Option<P>>, read: impl FnOnce(&P) -> V) -> Option<V> {
        part.borrow().as_ref().map(read)
    }

    fn call<P, V>(part: &RefCell<Option<P>>, call: impl FnOnce(&mut P) -> V) -> V {
        call(
            part.borrow_mut()
                .as_mut()
                .expect("the parts are called from the station's begin to its end"),
        )
    }

    fn a_priori_context(&self) -> APrioriContext {
        Self::read(&self.qso, QSO::a_priori_context).unwrap_or(NO_QSO)
    }

    /// Waits behind all that waits already.
    fn step(&self, step: impl FnOnce(&mut StationThread) + 'static) {
        self.steps.borrow_mut().push_back(Box::new(step));
    }

    fn to_shack(&self, event: ShackEvent) {
        self.leaving.borrow_mut().push(Leaving::Shack(event));
    }

    fn to_radio(&self, event: RadioEvent) {
        self.leaving.borrow_mut().push(Leaving::Radio(event));
    }

    fn to_transmit(&self, event: TransmitEvent) {
        self.to_radio(RadioEvent::Transmit(self.letter, event));
    }

    fn to_log(&self, event: LogEvent) {
        self.leaving.borrow_mut().push(Leaving::Log(event));
    }
}

/// aPrioriContext before the QSO part is made.
const NO_QSO: APrioriContext = APrioriContext {
    other_callsign: None,
    other_grid: None,
    step: 0,
    qso_active: false,
};

struct StationThread {
    ctx: Rc<Context>,
    place: Arc<StationPlace>,
    own: OwnStation,
    /// Only while Auto is on (autoWhileOn), and none in shutdown.
    auto: Option<Box<Auto>>,
    manual_selector: ManualSelector,
    ui: StationUI,
    ui_ends: Rc<UiEnds<StationAct, UiChange>>,
    /// The requests at settingsUI, answered in their order.
    settings_acts: VecDeque<ActId>,
    handing_on: bool,
    /// What the readers of the QSO, of Transmit and of the hashed callsigns were last told.
    qso_told: APrioriContext,
    waiting_callers_told: Vec<WaitingCaller>,
    slice_twin_told: Option<wsjt_rust_radiocontroller::StationValues>,
    on_air_told: bool,
    hashed_callsigns_told: HashSet<HashedCallsign>,
    /// Whether all the station hands over in shutdown has been sent.
    shutdown_sent: bool,
    values_told: Told<UiValue>,
    slice_values_told: Told<UiValue>,
    /// Whether what StationUI::shown gives of items may have changed.
    items_changed: bool,
    values_changed: bool,
    shown_at: PassedTimeMs,
}

impl StationThread {
    fn new(shared: Arc<Shared>, start: StationStart) -> Self {
        let letter = start.letter;
        let settings = shared.settings();
        let record = settings.record(letter);
        let rx_offset_hz = record.and_then(|record| record.rx_offset_hz);
        let ignore_list = record.map(|record| record.ignore_list.clone());
        let ctx = Rc::new(Context {
            letter,
            settings: RefCell::new(settings),
            own: RefCell::default(),
            slice_audio: Cell::new(SliceAudioValues {
                slice_live: false,
                audio_ready: false,
                actual_dial_frequency_hz: None,
            }),
            receive_ready: Cell::new(false),
            decoding: Cell::new(false),
            transmit: Cell::new(*start.place.transmit.read()),
            halts: Cell::new(start.halts),
            receive: RefCell::default(),
            qso: RefCell::default(),
            band_picture: RefCell::default(),
            ranking: RefCell::default(),
            choice_answer: RefCell::default(),
            steps: RefCell::default(),
            set_by_qso: RefCell::default(),
            leaving: RefCell::default(),
            noted: RefCell::default(),
            shared,
        });
        let own = OwnStation::new(
            letter,
            StationSeams {
                receive: Ends::of(&ctx),
                transmit: Ends::of(&ctx),
                qso: Ends::of(&ctx),
                ranking: Ends::of(&ctx),
                settings: Ends::of(&ctx),
                readers: Ends::of(&ctx),
            },
        );
        ctx.own.replace(Some(Own::of(&own)));
        ctx.qso.replace(Some(QSO::new(QSOSeams {
            settings: Ends::of(&ctx),
            station: Ends::of(&ctx),
            selector: Ends::of(&ctx),
            transmit: Ends::of(&ctx),
            receive: Ends::of(&ctx),
            shack_log: Ends::of(&ctx),
            controls: Ends::of(&ctx),
            shack_time: Box::new(ctx.shared.clock.clone()),
            fox_verification: (start.fox_verification)(),
            random: Box::new(wsjt_rust_qso::OperatingSystemRandom),
            journal: Ends::of(&ctx),
        })));
        let receive = Receive::new(
            ReceiveSeams {
                slice_audio: Ends::of(&ctx),
                shack_time: Ends::of(&ctx),
                settings: Ends::of(&ctx),
                station: Ends::of(&ctx),
                qso: Ends::of(&ctx),
                band_picture: Ends::of(&ctx),
                waterfall: Ends::of(&ctx),
                passed_time: Box::new(ctx.shared.clock.clone()),
                decoder_pace: start.decoder_pace,
            },
            rx_offset_hz,
        );
        ctx.receive.replace(Some(receive));
        let band_picture = BandPicture::new(BandPictureSeams {
            receive: Ends::of(&ctx),
            settings: Ends::of(&ctx),
            station: Ends::of(&ctx),
            shack_time: Box::new(ctx.shared.clock.clone()),
            qso: Ends::of(&ctx),
            ranking: Ends::of(&ctx),
            rx_frequency: Ends::of(&ctx),
            shack_log: Ends::of(&ctx),
            psk_spots: (start.psk_spots)(),
            name_resolution: start.name_resolution,
            random: Box::new(wsjt_rust_bandpicture::OperatingSystemRandom),
            program_version: PROGRAM_VERSION.to_owned(),
        });
        ctx.band_picture.replace(Some(band_picture));
        let ranking = Ranking::new(RankingSeams {
            settings: Ends::of(&ctx),
            band_picture: Ends::of(&ctx),
            worked_before: Ends::of(&ctx),
            station: Ends::of(&ctx),
            auto: Ends::of(&ctx),
            band_activity: Ends::of(&ctx),
            rx_frequency: Ends::of(&ctx),
        });
        let ranking = ranking.with_ignore_list(ignore_list.unwrap_or_default());
        ctx.ranking.replace(Some(ranking));
        let ui_ends = Rc::new(UiEnds::default());
        let shown_at = ctx.shared.clock.passed_time().read();
        Self {
            auto: None,
            manual_selector: ManualSelector::new(ManualSelectorSeams {
                qso: Ends::of(&ctx),
                manual_choice: Ends::of(&ctx),
                manual_cq: Ends::of(&ctx),
            }),
            ui: StationUI::new(StationUISeams {
                owners: Box::new(StationUiEnds(letter, Rc::clone(&ui_ends))),
                links: Box::new(StationUiEnds(letter, Rc::clone(&ui_ends))),
            }),
            qso_told: ctx.a_priori_context(),
            waiting_callers_told: Vec::new(),
            ctx,
            place: start.place,
            own,
            ui_ends,
            settings_acts: VecDeque::new(),
            handing_on: false,
            slice_twin_told: None,
            on_air_told: false,
            hashed_callsigns_told: HashSet::new(),
            shutdown_sent: false,
            values_told: Told::default(),
            slice_values_told: Told::default(),
            items_changed: false,
            values_changed: true,
            shown_at,
        }
    }

    /// Gives the radio thread every value a Transmit has of its station, with the change of SlicePort
    /// first, which makes the Transmit.
    fn begin(&mut self) {
        self.tell_slice_twin();
        let (operating_mode, auto_on, own_parity, transmit_allowed) = self.ctx.own(|own| {
            (
                own.operating_mode,
                own.auto_on,
                own.own_parity,
                own.transmit_allowed,
            )
        });
        let (message_to_send, end_pending) = Context::call(&self.ctx.qso, |qso| {
            let message_to_send = qso.message_to_send().map(str::to_owned);
            (message_to_send, qso.end_pending())
        });
        for event in [
            TransmitEvent::OperatingMode(operating_mode),
            TransmitEvent::AutoOn(auto_on),
            TransmitEvent::QsoActive(self.qso_told.qso_active),
            TransmitEvent::OwnParity(own_parity),
            TransmitEvent::MessageToSend {
                message_to_send,
                end_pending,
                other_callsign: self.qso_told.other_callsign.clone(),
            },
            TransmitEvent::SliceLive(self.ctx.slice_audio.get().slice_live),
            TransmitEvent::TransmitAllowed {
                allowed: transmit_allowed,
                halts: self.ctx.halts.get(),
            },
        ] {
            self.ctx.to_transmit(event);
        }
        self.slice_changed();
        self.hand_on();
        self.publish();
        self.show();
    }

    /// Answers each act that starts something and waits before an emergency halt, and drops it
    /// ('CL-008-20').
    fn drop_halted(&mut self, events: Vec<StationEvent>) -> Vec<StationEvent> {
        let mut halts_behind = events
            .iter()
            .filter(|event| matches!(event, StationEvent::EmergencyHalt(_)))
            .count();
        let mut left = Vec::with_capacity(events.len());
        for event in events {
            match event {
                StationEvent::Act(act, answered) if halts_behind > 0 && starts_something(&act) => {
                    self.note_act(&act, (ActOutcome::DroppedAtHalt, None));
                    answered(ActAnswer::Given);
                }
                event => {
                    if matches!(event, StationEvent::EmergencyHalt(_)) {
                        halts_behind -= 1;
                    }
                    left.push(event);
                }
            }
        }
        left
    }

    /// The act as the journal names it; none where it is no act of the journal.
    fn act_for_journal(&self, act: &StationAct) -> Option<String> {
        let named = match act {
            StationAct::StationChosen(chosen) => {
                let ranked = self.ui.ranked_message_of_any_source(chosen.ranked_message);
                ranked.map(|ranked| ranked.decoded_message.content.clone())
            }
            StationAct::SelectContest(select) => self.ctx.settings(|settings| {
                let mut contests = settings.values.contests.iter();
                let contest =
                    contests.find(|contest| Some(&contest.id) == select.contest_id.as_ref());
                contest.map(|contest| contest.name.clone())
            }),
            _ => None,
        };
        journal::act(act, named.as_deref())
    }

    /// The journal's line of an act that reaches no owner.
    fn note_act(&self, act: &StationAct, (outcome, refusal_reason): (ActOutcome, Option<String>)) {
        if let Some(act) = self.act_for_journal(act) {
            self.ctx.note(journal::act_done(&ActDone {
                act,
                outcome,
                refusal_reason,
            }));
        }
    }

    fn take(&mut self, event: StationEvent) {
        self.values_changed |= !matches!(event, StationEvent::AudioBlock(_));
        match event {
            StationEvent::EmergencyHalt(halt_cause) => {
                self.ctx.halts.set(self.ctx.halts.get() + 1);
                self.at_own(|own| own.emergency_halt(halt_cause));
                self.tell_on_air();
            }
            StationEvent::ShutDownStation => self.at_own(OwnStation::shut_down_station),
            StationEvent::Act(act, answered) => self.take_act(act, answered),
            StationEvent::SettingsChanged => self.settings_changed(),
            StationEvent::SettingsAnswer(connection, answer) => {
                self.settings_answer(connection, answer);
            }
            StationEvent::LogChanged(ShackLogValue::Records) => {
                self.at_ranking(Ranking::worked_before_changed);
            }
            // Their readers read them when they need them.
            StationEvent::LogChanged(_) => {}
            StationEvent::LogAnswer(id, item) => self.answer(id, item),
            StationEvent::QsoKept(qso_kept) => self.ui.item(StationItem::QsoKept(qso_kept)),
            StationEvent::SliceAudioChanged(values) => self.slice_audio_changed(values),
            StationEvent::AudioBlock(audio_block) => {
                self.at_receive(|receive| receive.audio_block(audio_block));
            }
            StationEvent::SliceChanged => self.slice_changed(),
            StationEvent::TransmitChanged => {
                self.ctx.transmit.set(*self.place.transmit.read());
                self.tell_on_air();
                self.at_own(OwnStation::run);
            }
            StationEvent::TransmissionStarted(transmission_started) => {
                self.at_qso(|qso| qso.transmission_started(transmission_started));
            }
            StationEvent::PackedText(packed_text) => {
                self.at_receive(|receive| receive.packed_text(packed_text));
                self.tell_hashed_callsigns();
            }
            StationEvent::SentMessage(message) => {
                self.ui.item(StationItem::SentMessage(message));
                self.items_changed = true;
            }
        }
    }

    /// Takes the parts on to the present.
    fn run(&mut self) {
        self.at_receive(Receive::run);
        self.at_qso(QSO::run);
        self.at_band_picture(BandPicture::run);
        self.at_own(OwnStation::run);
    }

    /// The station leaves the shack: it halts, and each act that waits is answered.
    fn end(&mut self) {
        self.at_own(OwnStation::shut_down_station);
        let ended = SliceAudioValues {
            slice_live: false,
            audio_ready: false,
            ..self.ctx.slice_audio.get()
        };
        self.slice_audio_changed(ended);
        self.run();
        self.publish();
        self.ui_ends.give_up();
    }

    /// Drops the parts, which the ends they hold would keep.
    fn take_apart(self) {
        let ctx = &self.ctx;
        // Its owner has each act whose answer comes no more.
        let left = |noted: &Noted| match noted {
            Noted::Asked { id, .. } => Some(*id),
            Noted::Line(_) => None,
        };
        let left: Vec<ActId> = ctx.noted.borrow().iter().filter_map(left).collect();
        for id in left {
            ctx.act_came(id, Some((ActOutcome::Taken, None)));
        }
        ctx.give_journal();
        drop((ctx.receive.take(), ctx.qso.take()));
        drop((ctx.band_picture.take(), ctx.ranking.take()));
        ctx.steps.take();
    }

    // The calls of the parts. After each one, what the part gave others is handed on.

    fn at_own<V>(&mut self, call: impl FnOnce(&mut OwnStation) -> V) -> V {
        for set in self.ctx.set_by_qso.take() {
            match set {
                SetByQso::OwnParity(own_parity) => self.own.own_parity_set(own_parity),
                SetByQso::LastTransmissionStartMs(start_ms) => {
                    self.own.last_transmission_start_set(start_ms);
                }
                SetByQso::PreviousRr73Ms(previous_rr73_ms) => {
                    self.own.previous_rr73_set(previous_rr73_ms);
                }
                SetByQso::FoxVerifiedMinuteMs(minute_ms) => {
                    self.own.fox_verified_minute_set(minute_ms);
                }
            }
        }
        let given = call(&mut self.own);
        self.ctx.own.replace(Some(Own::of(&self.own)));
        self.hand_on();
        given
    }

    fn at_receive(&mut self, call: impl FnOnce(&mut Receive)) {
        let waiting = self.ctx.steps.borrow().len();
        Context::call(&self.ctx.receive, call);
        if self.ctx.steps.borrow().len() > waiting {
            // Before the messages from which the table has them, so that an answer to one of them
            // can be packed.
            self.tell_hashed_callsigns();
        }
        self.at_own(OwnStation::run);
    }

    fn at_qso<V>(&mut self, call: impl FnOnce(&mut QSO) -> V) -> V {
        let given = Context::call(&self.ctx.qso, call);
        self.follow_qso();
        given
    }

    fn at_band_picture(&mut self, call: impl FnOnce(&mut BandPicture)) {
        Context::call(&self.ctx.band_picture, call);
        self.hand_on();
    }

    fn at_ranking<V>(&mut self, call: impl FnOnce(&mut Ranking) -> V) -> V {
        let given = Context::call(&self.ctx.ranking, call);
        self.hand_on();
        given
    }

    /// A change of the ignoreList, which the station then sends with its record.
    fn change_ignore_list(
        &mut self,
        change: impl FnOnce(&mut Ranking) -> Result<(), RankingRefused>,
    ) -> Option<AnswerItem> {
        let answer = self.at_ranking(change);
        self.at_own(OwnStation::run);
        ranking_refused(answer)
    }

    /// None while Auto is off.
    fn at_auto<V>(&mut self, call: impl FnOnce(&mut Auto) -> V) -> Option<V> {
        let given = call(self.auto.as_mut()?);
        self.follow_qso();
        Some(given)
    }

    fn at_manual_selector(&mut self, call: impl FnOnce(&mut ManualSelector)) {
        call(&mut self.manual_selector);
        self.follow_qso();
    }

    /// Hands on what waits, in its order. A step whose call gives more leaves that to the loop that
    /// runs already.
    fn hand_on(&mut self) {
        if std::mem::replace(&mut self.handing_on, true) {
            return;
        }
        loop {
            let step = self.ctx.steps.borrow_mut().pop_front();
            match step {
                Some(step) => step(self),
                None => break,
            }
        }
        self.handing_on = false;
    }

    /// Tells whoever reads the QSO what a call made of it.
    fn follow_qso(&mut self) {
        let now = self.ctx.a_priori_context();
        let before = std::mem::replace(&mut self.qso_told, now.clone());
        if now.qso_active != before.qso_active {
            self.ctx
                .to_transmit(TransmitEvent::QsoActive(now.qso_active));
            self.tell_slice_twin();
        }
        if now.other_callsign != before.other_callsign {
            self.ctx.step(|station| {
                station.at_band_picture(|band_picture| {
                    band_picture
                        .station_changed(wsjt_rust_bandpicture::StationAttribute::OtherCallsign);
                });
                station.at_ranking(|ranking| {
                    ranking.station_changed(wsjt_rust_ranking::StationAttribute::OtherCallsign);
                });
            });
        }
        let waiting_callers = Context::call(&self.ctx.qso, |qso| qso.waiting_callers());
        if waiting_callers != self.waiting_callers_told {
            self.waiting_callers_told = waiting_callers;
            self.ctx.step(|station| {
                station.at_ranking(|ranking| {
                    ranking.station_changed(wsjt_rust_ranking::StationAttribute::WaitingCallers);
                });
            });
        }
        self.at_own(OwnStation::run);
    }

    fn tell_slice_twin(&mut self) {
        let values = self
            .ctx
            .own(|own| wsjt_rust_radiocontroller::StationValues {
                operating_mode: own.operating_mode,
                activity_in_force: own.activity_in_force,
                auto_on: own.auto_on,
                qso_active: self.qso_told.qso_active,
            });
        if self.slice_twin_told != Some(values) {
            self.slice_twin_told = Some(values);
            self.ctx
                .to_radio(RadioEvent::StationChanged(self.ctx.letter, values));
        }
    }

    fn tell_on_air(&mut self) {
        let on_air = self.ctx.transmit().on_air;
        if std::mem::replace(&mut self.on_air_told, on_air) != on_air {
            self.at_receive(|receive| {
                receive.station_changed(wsjt_rust_receive::StationAttribute::OnAir);
            });
        }
    }

    fn tell_hashed_callsigns(&mut self) {
        let table = Context::call(&self.ctx.receive, |receive| receive.hashed_callsign_table());
        let hashed_callsigns = table.hashed_callsigns.iter().cloned().collect();
        if self.hashed_callsigns_told != hashed_callsigns {
            self.hashed_callsigns_told = hashed_callsigns;
            self.ctx
                .to_transmit(TransmitEvent::HashedCallsignTable(table));
        }
    }

    /// A value of the OwnStation has changed; `ctx.own` has it.
    fn own_changed(&mut self, value: StationValue) {
        use wsjt_rust_auto::StationAttribute as ForAuto;
        use wsjt_rust_bandpicture::StationAttribute as ForBandPicture;
        use wsjt_rust_qso::StationAttribute as ForQso;
        use wsjt_rust_ranking::StationAttribute as ForRanking;
        use wsjt_rust_receive::StationAttribute as ForReceive;
        match value {
            StationValue::OperatingMode => {
                let operating_mode = self.ctx.own(|own| own.operating_mode);
                self.ctx
                    .to_transmit(TransmitEvent::OperatingMode(operating_mode));
                self.tell_slice_twin();
                self.at_receive(|receive| receive.station_changed(ForReceive::OperatingMode));
                self.at_ranking(|ranking| ranking.station_changed(ForRanking::OperatingMode));
            }
            StationValue::Band => {
                // Here and not with the values of `show`, which come after the items: an own
                // transmission between the two is of the new band.
                let now = self.ctx.shared.clock.shack_time().read_receive_shack_time();
                self.ui.rx_frequency_band(self.own.band(), now.current_time);
                self.items_changed = true;
                self.at_band_picture(|picture| picture.station_changed(ForBandPicture::Band));
                self.at_ranking(|ranking| ranking.station_changed(ForRanking::Band));
            }
            StationValue::SelectedStrategy => {
                self.at_ranking(|ranking| ranking.station_changed(ForRanking::SelectedStrategy));
            }
            StationValue::QsoExchange => {
                self.at_qso(|qso| qso.station_changed(ForQso::QsoExchange));
                self.at_auto(|auto| auto.station_changed(ForAuto::QsoExchange));
            }
            StationValue::ActivityInForce => {
                self.tell_slice_twin();
                self.at_qso(|qso| qso.station_changed(ForQso::ActivityInForce));
                self.at_auto(|auto| auto.station_changed(ForAuto::ActivityInForce));
            }
            StationValue::AutoOn => self.auto_changed(),
            StationValue::OwnParity => {
                self.at_receive(|receive| receive.station_changed(ForReceive::OwnParity));
            }
            StationValue::LastTransmissionStartMs => self.at_receive(|receive| {
                receive.station_changed(ForReceive::LastTransmissionStartMs);
            }),
            StationValue::InShutdown => self.auto = None,
            // Only the StationUI shows them, or their readers read them when they need them.
            StationValue::SpecialActivity
            | StationValue::TxPower
            | StationValue::PropagationMode
            | StationValue::OffReason
            | StationValue::EmergencyHaltCause
            | StationValue::TransmitCondition
            | StationValue::PreviousRr73Ms
            | StationValue::FoxVerifiedMinuteMs => {}
        }
    }

    /// autoWhileOn: Auto is made or dropped. The QSO stays as it is ('CL-081-01').
    fn auto_changed(&mut self) {
        let auto_on = self.ctx.own(|own| own.auto_on);
        self.ctx.to_transmit(TransmitEvent::AutoOn(auto_on));
        self.tell_slice_twin();
        if !self.own.in_shutdown() {
            self.auto = auto_on.then(|| {
                Box::new(Auto::new(AutoSeams {
                    qso: Ends::of(&self.ctx),
                    settings: Ends::of(&self.ctx),
                    receive: Ends::of(&self.ctx),
                    transmit: Ends::of(&self.ctx),
                    station: Ends::of(&self.ctx),
                    journal: Ends::of(&self.ctx),
                }))
            });
        }
        self.at_ranking(|ranking| {
            ranking.station_changed(wsjt_rust_ranking::StationAttribute::AutoOn);
        });
    }

    fn qso_ended(&mut self, qso_ended: QSOEnded) {
        self.at_auto(|auto| auto.qso_ended(qso_ended));
    }

    fn receive_ready_changed(&mut self, receive_ready: bool) {
        self.ctx.receive_ready.set(receive_ready);
        self.at_band_picture(BandPicture::receive_ready_changed);
        self.at_ranking(Ranking::receive_ready_changed);
        self.at_auto(Auto::receive_ready_changed);
        self.at_qso(|qso| qso.station_changed(wsjt_rust_qso::StationAttribute::ReceiveReady));
        self.at_own(OwnStation::run);
    }

    /// The DialFrequency comes before the rest, so that receive has it when the audio runs.
    fn slice_audio_changed(&mut self, values: SliceAudioValues) {
        use wsjt_rust_bandpicture::StationAttribute as ForBandPicture;
        use wsjt_rust_receive::SliceAudioAttribute as ForReceive;
        let before = self.ctx.slice_audio.replace(values);
        if values.actual_dial_frequency_hz != before.actual_dial_frequency_hz {
            self.at_receive(|receive| {
                receive.slice_audio_changed(ForReceive::ActualDialFrequency);
            });
            self.at_band_picture(|picture| picture.station_changed(ForBandPicture::DialFrequency));
        }
        if values.slice_live != before.slice_live {
            self.ctx
                .to_transmit(TransmitEvent::SliceLive(values.slice_live));
            self.at_band_picture(|picture| picture.station_changed(ForBandPicture::SliceLive));
            self.at_own(OwnStation::run);
        }
        if values.audio_ready != before.audio_ready {
            self.at_receive(|receive| receive.slice_audio_changed(ForReceive::AudioReady));
        }
    }

    fn slice_changed(&mut self) {
        let radio = self.ctx.shared.radio.read();
        let twin = radio
            .as_ref()
            .as_ref()
            .and_then(|radio| radio.slice_twins[index_of(self.ctx.letter)].as_ref());
        let band = twin.and_then(|twin| twin.band.clone());
        if self.own.band() != band.as_deref() {
            self.at_own(|own| own.band_changed(band));
        }
    }

    /// The OwnStation takes the settings before any other part is told of them.
    fn settings_changed(&mut self) {
        use wsjt_rust_auto::SettingsAttribute as ForAuto;
        use wsjt_rust_bandpicture::SettingsAttribute as ForBandPicture;
        use wsjt_rust_ranking::SettingsAttribute as ForRanking;
        let now = self.ctx.shared.settings();
        let before = self.ctx.settings.replace(Arc::clone(&now));
        self.at_own(OwnStation::settings_changed);
        let same_country_file = Arc::ptr_eq(&now.country_file, &before.country_file);
        let (now, before) = (&now.values, &before.values);
        let grid_locator = now.grid_locator != before.grid_locator;
        let selected_contest = now.selected_contest != before.selected_contest;
        for (changed, attribute) in [
            (
                now.psk_spots_read != before.psk_spots_read,
                ForBandPicture::PskSpotsRead,
            ),
            (
                now.reception_reports_sent != before.reception_reports_sent,
                ForBandPicture::ReceptionReportsSent,
            ),
        ] {
            if changed {
                self.at_band_picture(|band_picture| band_picture.settings_changed(attribute));
            }
        }
        for (changed, attribute) in [
            (grid_locator, ForRanking::GridLocator),
            (
                now.operating_strategies != before.operating_strategies,
                ForRanking::OperatingStrategies,
            ),
            (now.contests != before.contests, ForRanking::Contests),
            (selected_contest, ForRanking::SelectedContest),
            (
                now.contest_selected_at != before.contest_selected_at,
                ForRanking::ContestSelectedAt,
            ),
            (
                now.most_wanted_list_in_use != before.most_wanted_list_in_use,
                ForRanking::MostWantedListInUse,
            ),
            (!same_country_file, ForRanking::CountryFileInUse),
            (
                now.wanted_list != before.wanted_list,
                ForRanking::WantedList,
            ),
            (
                now.shack_continent != before.shack_continent,
                ForRanking::ShackContinent,
            ),
            (now.cq_words != before.cq_words, ForRanking::CqWords),
            (
                now.display_settings != before.display_settings,
                ForRanking::DisplaySettings,
            ),
        ] {
            if changed {
                self.at_ranking(|ranking| ranking.settings_changed(attribute));
            }
        }
        for (changed, attribute) in [
            (selected_contest, ForAuto::SelectedContest),
            (grid_locator, ForAuto::GridLocator),
        ] {
            if changed {
                self.at_auto(|auto| auto.settings_changed(attribute));
            }
        }
    }

    fn settings_answer(&mut self, connection: SettingsConnection, answer: SettingsAnswer) {
        // The station's own requests and ranking's are theirs alone, and neither reads an answer.
        if connection != SettingsConnection::SettingsUI(self.ctx.letter) {
            return;
        }
        if let Some(id) = self.settings_acts.pop_front() {
            let answer = ActAnswer::Item(Box::new(settings_answer_item(answer)));
            self.ctx.act_came(id, Some(journal::outcome_of(&answer)));
            self.ui.act_answered(id, answer);
        }
    }

    fn answer(&mut self, id: ActId, item: AnswerItem) {
        self.ui.act_answered(id, ActAnswer::Item(Box::new(item)));
    }

    /// The StationUI has the values before the act: it holds back by AutoOn ('CL-039-35').
    fn take_act(&mut self, act: StationAct, answered: Answered) {
        self.give_values();
        let id = self.ctx.shared.draw_act();
        self.ui_ends.begun(id, answered);
        if let Some(act) = self.act_for_journal(&act) {
            self.ctx.note_asked(id, act);
        }
        self.ui.act(id, act);
        // Of an act for two owners the journal has what the last of them made of it.
        let mut came = Some(Some((ActOutcome::HeldBack, None)));
        loop {
            let asked = self.ui_ends.asked.borrow_mut().pop_front();
            let Some((id, act)) = asked else {
                break;
            };
            let is_dropped = self.own.in_shutdown() && starts_something(&act);
            let is_for_radio = is_for_radio(&act);
            let answer = self.carry_out(id, act);
            came = match &answer {
                _ if is_dropped => Some(Some((ActOutcome::DroppedAtHalt, None))),
                _ if is_for_radio => Some(None),
                Some(answer) => Some(Some(journal::outcome_of(answer))),
                // The answer comes later.
                None => None,
            };
            if let Some(answer) = answer {
                self.ui.act_answered(id, answer);
            }
        }
        if let Some(came) = came {
            self.ctx.act_came(id, came);
        }
    }

    /// Gives the act to its owner, and gives the answer where it has one at once.
    fn carry_out(&mut self, id: ActId, act: StationAct) -> Option<ActAnswer> {
        if self.own.in_shutdown() && starts_something(&act) {
            return Some(ActAnswer::Given);
        }
        let halts = self.ctx.halts.get();
        let refused = match act {
            StationAct::IgnoreCommand(ignore_command) => {
                self.change_ignore_list(|ranking| ranking.ignore_command(ignore_command))
            }
            StationAct::ClearIgnoreList(clear) => {
                self.change_ignore_list(|ranking| ranking.clear_ignore_list(clear))
            }
            StationAct::ClearOperatorAlerts(clear) => {
                ranking_refused(self.at_ranking(|ranking| ranking.clear_operator_alerts(clear)))
            }
            StationAct::StationChosen(station_chosen) => {
                return Some(self.station_chosen(station_chosen));
            }
            StationAct::DxCallGiven(dx_call_given) => {
                self.ctx.to_log(LogEvent::DxCallGiven(dx_call_given));
                None
            }
            StationAct::SetRxOffset(set_rx_offset) => {
                self.at_receive(|receive| receive.set_rx_offset_by_waterfall(set_rx_offset));
                None
            }
            StationAct::SetTxOffset(set_tx_offset) => {
                self.ctx
                    .to_transmit(TransmitEvent::SetTxOffsetByWaterfall(set_tx_offset));
                None
            }
            StationAct::MoveToFreeSlot(move_to_free_slot) => self
                .at_qso(|qso| qso.move_to_free_slot(move_to_free_slot))
                .err()
                .map(AnswerItem::NoFreeSlot),
            StationAct::MoveToRxOffset(move_to_rx_offset) => {
                let is_kept = self.at_qso(|qso| {
                    qso.move_to_rx_offset(move_to_rx_offset);
                    qso.tx_offset_kept()
                });
                if is_kept {
                    self.at_auto(Auto::tx_offset_kept);
                }
                None
            }
            StationAct::HaltQso(halt_qso) => {
                self.at_qso(|qso| qso.halt_qso(halt_qso));
                None
            }
            StationAct::SetOperatingMode(set_operating_mode) => self
                .at_own(|own| own.set_operating_mode(set_operating_mode))
                .err()
                .map(AnswerItem::OperatingModeRefused),
            StationAct::SetOperatingStrategy(set_operating_strategy) => self
                .at_own(|own| own.set_operating_strategy(set_operating_strategy))
                .err()
                .map(AnswerItem::StrategySelectionRefused),
            StationAct::SetSpecialActivity(set_special_activity) => self
                .at_own(|own| own.set_special_activity(set_special_activity))
                .err()
                .map(AnswerItem::StrategySelectionRefused),
            StationAct::SetLogFields(set_log_fields) => self
                .at_own(|own| own.set_log_fields(set_log_fields))
                .err()
                .map(AnswerItem::StrategySelectionRefused),
            StationAct::SetTune(set_tune) => {
                self.ctx
                    .to_transmit(TransmitEvent::SetTune { set_tune, halts });
                None
            }
            StationAct::FindLevel(find_level) => {
                self.ctx
                    .to_transmit(TransmitEvent::FindLevel { find_level, halts });
                None
            }
            // It has gone to the shack already (Uis::act).
            StationAct::EmergencyHaltRequest(_) => None,
            StationAct::StartCq(start_cq) => {
                self.at_manual_selector(|manual_selector| manual_selector.start_cq(start_cq));
                self.ctx.choice_answer.take()
            }
            StationAct::SetAuto(set_auto) => {
                self.at_own(|own| own.set_auto(set_auto));
                None
            }
            StationAct::LogAgain(mut log_again) => {
                log_again.station_letter = letter_name(self.ctx.letter).to_owned();
                self.ctx.to_log(LogEvent::LogAgain(id, log_again));
                return None;
            }
            StationAct::SaveShack(save_shack) => {
                self.ask_settings(id, SettingsRequest::SaveShack(save_shack));
                return None;
            }
            StationAct::CreateEntry(create_entry) => {
                self.ask_settings(id, SettingsRequest::CreateEntry(create_entry));
                return None;
            }
            StationAct::DeleteEntry(delete_entry) => {
                self.ask_settings(id, SettingsRequest::DeleteEntry(delete_entry));
                return None;
            }
            StationAct::SelectContest(select_contest) => {
                self.ask_settings(id, SettingsRequest::SelectContest(select_contest));
                return None;
            }
            StationAct::ChooseBand(choose_band) => {
                self.ctx
                    .to_radio(RadioEvent::ChooseBand(self.ctx.letter, choose_band));
                None
            }
            StationAct::SetAttenuator(set_attenuator) => {
                self.ctx
                    .to_radio(RadioEvent::SetAttenuator(self.ctx.letter, set_attenuator));
                None
            }
        };
        Some(match refused {
            Some(item) => ActAnswer::Item(Box::new(item)),
            None => ActAnswer::Given,
        })
    }

    fn ask_settings(&mut self, id: ActId, request: SettingsRequest) {
        self.settings_acts.push_back(id);
        self.ctx.to_shack(ShackEvent::SettingsRequest(
            SettingsConnection::SettingsUI(self.ctx.letter),
            request,
        ));
    }

    /// Auto takes it while it is on, else the manual selector. The act names no list: both lists
    /// are answered alike.
    fn station_chosen(&mut self, chosen: wsjt_rust_ui::StationChosen) -> ActAnswer {
        // Without reception no row is looked for ('CL-003-08').
        let refused = Context::call(&self.ctx.qso, |qso| qso.call_refused());
        if refused.is_some() {
            return start_answer(refused);
        }
        let Some(ranked_message) = self.choosable(chosen.ranked_message).cloned() else {
            return ActAnswer::NotFound;
        };
        let station_chosen = StationChosen { ranked_message };
        if self.auto.is_some() {
            let refused = self.at_auto(|auto| auto.station_chosen(station_chosen));
            return start_answer(refused.flatten());
        }
        self.at_manual_selector(|manual_selector| manual_selector.station_chosen(station_chosen));
        match self.ctx.choice_answer.take() {
            Some(item) => ActAnswer::Item(Box::new(item)),
            None => ActAnswer::Given,
        }
    }

    /// The RankedMessage a choice names: that of a caller as long as he is listed, any other while
    /// its source counts and the band picture holds its message.
    fn choosable(&self, named: RankedMessageRef) -> Option<&RankedMessage> {
        self.ui.listed_caller(named).or_else(|| {
            let kept = Context::call(&self.ctx.band_picture, |band_picture| {
                band_picture
                    .decoded_messages()
                    .iter()
                    .any(|message| message.message_number == named.message_number)
            });
            self.ui.ranked_message(named).filter(|_| kept)
        })
    }

    /// Publishes what has changed, and then sends what the parts gave other threads, so that the
    /// journal has its lines before those of what the others make of it. That the station is in
    /// shutdown is published last, when all it hands over has been sent.
    fn publish(&mut self) {
        self.ctx.give_journal();
        self.publish_values();
        for leaving in self.ctx.leaving.take() {
            // A closed queue is that of a program that ends.
            match leaving {
                Leaving::Shack(event) => drop(self.ctx.shared.to_shack.send(event)),
                Leaving::Radio(event) => drop(self.ctx.shared.to_radio.send(event)),
                Leaving::Log(event) => drop(self.ctx.shared.to_log.send(event)),
            }
        }
        if self.own.in_shutdown() && !self.shutdown_sent {
            self.shutdown_sent = true;
            self.publish_values();
        }
    }

    fn publish_values(&mut self) {
        let status = Context::call(&self.ctx.band_picture, |band_picture| {
            band_picture.station_status()
        });
        let values = StationValues {
            in_shutdown: self.shutdown_sent,
            auto_on: self.own.auto_on(),
            qso_active: self.qso_told.qso_active,
            selected_strategy: self.own.selected_strategy().clone(),
            status,
        };
        let before = self.place.station.read();
        let status_changed = match before.as_ref() {
            Some(before) if *before == values => return,
            Some(before) => before.status != values.status,
            None => true,
        };
        self.place.station.publish(Some(values));
        let shared = &self.ctx.shared;
        if status_changed {
            let _ = shared.to_log.send(LogEvent::StationStatusChanged);
        }
        let _ = shared
            .to_shack
            .send(ShackEvent::StationChanged(self.ctx.letter));
    }

    /// Gives the StationUI what changed, the links what it shows, and then each act its answer.
    fn show(&mut self) {
        let now = self.ctx.shared.clock.passed_time().read();
        if self.values_changed || now.0 - self.shown_at.0 >= SHOW_INTERVAL_MS {
            self.values_changed = false;
            self.shown_at = now;
            self.give_values();
        }
        // The items go with the values, so that no page opens with a new band and the old periods.
        let changes = self.ui_ends.shown.take();
        let items = std::mem::take(&mut self.items_changed)
            .then(|| self.ui.shown().1.into_iter().cloned().collect());
        if !changes.is_empty() || items.is_some() {
            self.ctx
                .shared
                .hub
                .station_changed(self.ctx.letter, &self.place, changes, items);
        }
        self.ui_ends.give_answers();
    }

    /// Gives the StationUI each value that has changed.
    fn give_values(&mut self) {
        for value in self.values_told.changes(self.values()) {
            // Another band ('CL-057-04') or OperatingMode ('CL-057-03') hides the periods shown.
            self.items_changed |= matches!(value, UiValue::Band(_) | UiValue::OperatingMode(_));
            self.ui.value(value);
        }
        for value in self.slice_values_told.changes(self.slice_values()) {
            self.ui.value(value);
        }
    }

    /// The values the slice twin gives, none before the radio controller has it.
    fn slice_values(&self) -> Vec<UiValue> {
        let radio = self.ctx.shared.radio.read();
        let Some(radio) = radio.as_ref() else {
            return Vec::new();
        };
        let Some(twin) = &radio.slice_twins[index_of(self.ctx.letter)] else {
            return Vec::new();
        };
        vec![
            UiValue::ActualAttenuatorDb(twin.actual_attenuator_db),
            UiValue::AttenuatorRefusal(twin.attenuator_refusal),
            UiValue::ActualPreamp(twin.actual_preamp),
            UiValue::ValueNotSetBack(twin.value_not_set_back),
            UiValue::BandRefusal(twin.band_refusal),
            UiValue::BandOffers(twin.band_offers.clone()),
            UiValue::RadioAbilities(radio.abilities.clone()),
            UiValue::AudioCondition(twin.audio_condition),
        ]
    }

    /// Every other value of the StationUI.
    fn values(&self) -> Vec<UiValue> {
        let ctx = &self.ctx;
        let own = &self.own;
        let transmit = ctx.transmit();
        let slice_audio = ctx.slice_audio.get();
        let mut values = vec![
            UiValue::StationLetter(ctx.letter),
            UiValue::OperatingMode(own.operating_mode()),
            UiValue::Band(own.band().map(str::to_owned)),
            UiValue::ActivityInForce(own.activity_in_force()),
            UiValue::AutoOn(own.auto_on()),
            UiValue::OffReason(own.off_reason()),
            UiValue::EmergencyHaltCause(own.emergency_halt_cause()),
            UiValue::TransmitCondition(own.transmit_condition()),
            UiValue::SliceLive(slice_audio.slice_live),
            UiValue::ActualDialFrequency(slice_audio.actual_dial_frequency_hz),
            UiValue::SelectedStrategy(Box::new(own.selected_strategy().clone())),
            UiValue::SpecialActivity(own.special_activity()),
            UiValue::QsoExchange(own.qso_exchange().map(str::to_owned)),
            UiValue::TxPower(own.tx_power().map(str::to_owned)),
            UiValue::PropagationMode(own.propagation_mode().map(str::to_owned)),
            UiValue::OnAir(transmit.on_air),
            UiValue::TxOffset(transmit.tx_offset_hz),
            UiValue::TuneOn(transmit.tune_on),
            UiValue::TuneRemainingSeconds(transmit.tune_remaining_seconds),
            UiValue::Refusal(transmit.refusal),
            UiValue::TransmitterRefusal(transmit.transmitter_refusal),
            UiValue::PeriodGonePct(transmit.period_gone_pct),
            UiValue::UdpConditions(ctx.shared.log.read().udp_conditions.clone()),
        ];
        Context::call(&ctx.qso, |qso| {
            values.extend([
                UiValue::MessageToSend(qso.next_message().map(str::to_owned)),
                UiValue::CallsCq(qso.calls_cq()),
                UiValue::OtherCallsign(qso.a_priori_context().other_callsign),
                UiValue::BusyWith(qso.busy_with().map(str::to_owned)),
                UiValue::HoundLimitReached(qso.hound_limit_reached()),
                UiValue::Left(qso.left().cloned()),
                UiValue::LeaveCount(qso.leave_count()),
                UiValue::HoundVerified(qso.hound_verified()),
                UiValue::FoxVerificationResult(qso.fox_verification_result().to_vec()),
            ]);
        });
        Context::call(&ctx.receive, |receive| {
            values.extend([
                UiValue::FreeSlotStatus(receive.free_slot_status().cloned()),
                UiValue::RxOffset(receive.rx_offset_hz()),
                UiValue::ReceiveLevelDb(receive.receive_level_db()),
                UiValue::LevelMark(receive.level_mark()),
                UiValue::ReceiveReady(receive.receive_ready()),
            ]);
        });
        Context::call(&ctx.band_picture, |band_picture| {
            let mut heard_by = band_picture.heard_by();
            heard_by.sort_unstable();
            let mut receivers = band_picture.heard_by_receivers();
            receivers.sort_unstable_by(|one, other| one.callsign.cmp(&other.callsign));
            values.extend([
                UiValue::HeardByCount(band_picture.heard_by_count()),
                UiValue::HeardBy(heard_by),
                UiValue::HeardByReceivers(receivers),
                UiValue::OtherStationHearing(band_picture.other_station_hearing()),
                UiValue::FeedCondition(band_picture.feed_condition()),
                UiValue::ReceptionReportLost(band_picture.reception_report_lost()),
            ]);
        });
        Context::call(&ctx.ranking, |ranking| {
            values.extend([
                UiValue::IgnoreList(ranking.ignore_list().to_vec()),
                UiValue::OwnContinent(ranking.own_continent().convert()),
                UiValue::OperatorAlertHistory(ranking.operator_alert_history().to_vec()),
                UiValue::RetryPauses(ranking.retry_pauses()),
            ]);
        });
        let auto = self.auto.as_deref();
        values.extend([
            UiValue::WaitReason(auto.and_then(Auto::wait_reason)),
            UiValue::CqPauseLeft(auto.and_then(Auto::cq_pause_left)),
            UiValue::TxChoice(auto.and_then(Auto::tx_choice)),
        ]);
        values
    }
}

fn start_answer(refused: Option<StartRefused>) -> ActAnswer {
    refused.map_or(ActAnswer::Given, |refused| {
        ActAnswer::Item(Box::new(AnswerItem::StartRefused(refused)))
    })
}

fn ranking_refused(answer: Result<(), RankingRefused>) -> Option<AnswerItem> {
    answer.err().map(AnswerItem::RankingRefused)
}

/// The answer of the settings as a UI gives it.
pub(super) fn settings_answer_item(answer: SettingsAnswer) -> AnswerItem {
    match answer {
        SettingsAnswer::Taken(taken) => AnswerItem::SettingsTaken(taken),
        SettingsAnswer::Refused(refused) => AnswerItem::SettingsRefused(refused),
        SettingsAnswer::Failed(failed) => AnswerItem::SettingsFailed(failed),
    }
}
