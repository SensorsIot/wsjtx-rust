//! One OwnStation on the radio thread of the radio controller's tests: the real OwnStation, QSO,
//! Auto and Transmit over the real RadioController, on one thread and the clock of `World`.
//!
//! The program's own glue is not here: `CourseStation` hands on what one part gives another, as the
//! program does it, in the order given and after the call that gave it.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use wsjt_rust_auto as auto;
use wsjt_rust_bandpicture as bp;
use wsjt_rust_manualselector::StationChosen;
use wsjt_rust_qso as qso;
use wsjt_rust_qso::{QSOEnded, SetTxOffset, StartRefused, QSO};
use wsjt_rust_radiocontroller::{
    AudioBlock, HaltCause, HaltCauseSeen, HaltTransmitter, SliceAudioValues, StationValues,
};
use wsjt_rust_ranking as rk;
use wsjt_rust_receive::{FreeSlotStatus, PeriodParity, SetRxOffset};
use wsjt_rust_settings::{
    builtin_operating_strategies, Activity, AnswerCallers, AutoKeys, Contest, LeaveMode,
    OperatingMode, OperatingModeProperties, OperatingStrategy, ShackSettings, StationLetter,
    StationRecord,
};
use wsjt_rust_shack::{
    OwnStation, ReceiveSeam, StationHalted, StationQsoSeam, StationReadersSeam, StationSeams,
    StationSettingsSeam, StationValue, TransmitSeam,
};
use wsjt_rust_shacklog::{CompletedQSO, ContestSerialSent, StationLoggedLast};
use wsjt_rust_shacktime::CurrentTimeMs;
use wsjt_rust_transmit::{
    tx_offset_range, AudioEnded, AudioStarted, FindLevel, SetTune, Transmit, TransmitterRefused,
};
use wsjt_rust_ui::{SetAuto, SetOperatingMode};

use crate::messages::standard;
use crate::of_ranking::of_ranking;
use crate::radio_thread::{working_frequency, Clock, Setup, World, A};
use crate::{HIS, OWN};

const OWN_GRID: &str = "JN47PN";
/// The OtherStations that call CQ all the time, one in each parity: Auto always has one to call.
const CALLERS: [&str; 2] = ["G4ABC", "DL1AA"];
const TX_HZ: i64 = 1500;

/// Auto calls whoever calls CQ, and calls CQ itself where nobody does.
fn strategy() -> OperatingStrategy {
    let mut strategy = builtin_operating_strategies().remove(0);
    strategy.auto_keys = AutoKeys {
        leave_mode: LeaveMode::Calls,
        leave_calls: Some(3),
        tx_changes: None,
        leave_when_working_another: false,
        move_every_psk_heard: 0,
        move_every_psk_not_heard: 0,
        move_every_no_psk_spots: 0,
        cq_when_idle: true,
        cq_wait_periods: 1,
        cq_quiet_periods: 1,
        cq_calls: 2,
    };
    strategy
}

pub fn period_ms(mode: OperatingMode) -> i64 {
    mode.properties().period_ms
}

// ---------------------------------------------------------------------------------------------
// What the parts read of each other, and what they give.

/// What the parts read of each other, as last published.
struct Values {
    mode: OperatingMode,
    auto_on: bool,
    emergency_halted: bool,
    own_parity: PeriodParity,
    last_transmission_start_ms: Option<i64>,
    previous_rr73_ms: Option<i64>,
    fox_verified_minute_ms: Option<i64>,
    slice_audio: SliceAudioValues,
    on_air: bool,
    tune_on: bool,
    tx_offset_hz: f64,
    qso_active: bool,
    strategy: OperatingStrategy,
}

/// What one part has given another and is not handed on yet.
enum Item {
    // To transmit, and the SliceAudioValues to all their readers.
    Approval(bool, i64),
    Refused(TransmitterRefused),
    AudioStarted(AudioStarted),
    AudioEnded(AudioEnded),
    SliceAudio(SliceAudioValues),
    TransmitAllowed(bool),
    QsoActive(bool),
    /// messageToSend, endPending and otherCallsign.
    MessageToSend(Option<String>, bool, Option<String>),
    OwnParity(PeriodParity),
    TxOffsetByQso(SetTxOffset),
    TxOffsetByAuto(SetTxOffset),
    // To the QSO.
    TransmissionStarted(qso::TransmissionStarted),
    HaltQso,
    // To Auto.
    QsoEnded(QSOEnded),
    // To the OwnStation.
    Changed(StationValue),
    Set(Setting),
    RunStation,
    HaltCauseSeen(HaltCause),
}

/// What the QSO sets at the OwnStation.
enum Setting {
    OwnParity(PeriodParity),
    LastTransmissionStart(i64),
    PreviousRr73(i64),
    FoxVerifiedMinute(Option<i64>),
}

struct Between {
    /// The clock of the World, which is made after its seams.
    clock: OnceCell<Clock>,
    values: RefCell<Values>,
    items: RefCell<VecDeque<Item>>,
    qso: RefCell<Option<QSO>>,
    /// The decoded messages of the lists Auto was given.
    heard: RefCell<Vec<bp::DecodedMessage>>,
    random: Cell<u64>,
}

/// The one filler of all their CodeSeams.
#[derive(Clone)]
struct Ends(Rc<Between>);

impl Ends {
    fn give(&self, item: Item) {
        self.0.items.borrow_mut().push_back(item);
    }
    fn read<T>(&self, of: impl FnOnce(&Values) -> T) -> T {
        of(&self.0.values.borrow())
    }
    fn set(&self, change: impl FnOnce(&mut Values)) {
        change(&mut self.0.values.borrow_mut());
    }
    fn at_qso<T>(&self, call: impl FnOnce(&mut QSO) -> T) -> T {
        call(self.0.qso.borrow_mut().as_mut().expect("the QSO"))
    }
    fn receive_ready(&self) -> bool {
        self.read(|v| v.slice_audio.slice_live && v.slice_audio.audio_ready)
    }
}

// The radio controller.

impl wsjt_rust_radiocontroller::TransmitSeam for Ends {
    fn approval_changed(&mut self, _: StationLetter, approved: bool, shift_hz: i64) {
        self.give(Item::Approval(approved, shift_hz));
    }
    fn transmitter_refused(&mut self, _: StationLetter, refused: TransmitterRefused) {
        self.give(Item::Refused(refused));
    }
    fn audio_started(&mut self, _: StationLetter, started: AudioStarted) {
        self.give(Item::AudioStarted(started));
    }
    fn audio_ended(&mut self, _: StationLetter, ended: AudioEnded) {
        self.give(Item::AudioEnded(ended));
    }
}

impl wsjt_rust_radiocontroller::ReceiveSeam for Ends {
    fn slice_audio_changed(&mut self, _: StationLetter, values: SliceAudioValues) {
        self.give(Item::SliceAudio(values));
    }
    fn audio_block(&mut self, _: StationLetter, _: AudioBlock) {}
}

impl wsjt_rust_radiocontroller::ShackSeam for Ends {
    fn halt_cause_seen(&mut self, seen: HaltCauseSeen) {
        // An emergency halt overtakes everything that waits.
        let mut items = self.0.items.borrow_mut();
        items.push_front(Item::HaltCauseSeen(seen.halt_cause));
    }
}

// Transmit.

impl wsjt_rust_transmit::QsoSeam for Ends {
    fn transmission_started(&mut self, started: qso::TransmissionStarted) {
        self.give(Item::TransmissionStarted(started));
    }
}

// The QSO.

impl qso::SettingsSeam for Ends {
    fn callsign(&self) -> String {
        OWN.into()
    }
    fn grid_locator(&self) -> String {
        OWN_GRID.into()
    }
    fn operator_callsign(&self) -> Option<String> {
        None
    }
    fn qso_comment(&self) -> Option<String> {
        None
    }
    fn answer_callers(&self) -> AnswerCallers {
        ShackSettings::ANSWER_CALLERS
    }
    fn fox_verification_url(&self) -> String {
        String::new()
    }
    fn selected_contest(&self) -> Option<Contest> {
        None
    }
    fn contest_selected_at(&self) -> Option<String> {
        None
    }
}

impl qso::StationSeam for Ends {
    fn operating_mode(&self) -> &'static OperatingModeProperties {
        self.read(|v| v.mode.properties())
    }
    fn activity_in_force(&self) -> Activity {
        Activity::None
    }
    fn qso_exchange(&self) -> Option<String> {
        None
    }
    fn selected_strategy(&self) -> OperatingStrategy {
        self.read(|v| v.strategy.clone())
    }
    fn receive_ready(&self) -> bool {
        Ends::receive_ready(self)
    }
    fn auto_on(&self) -> bool {
        self.read(|v| v.auto_on)
    }
    fn emergency_halted(&self) -> bool {
        self.read(|v| v.emergency_halted)
    }
    fn psk_spots_in_use(&self) -> bool {
        false
    }
    fn heard_by(&self) -> Vec<String> {
        Vec::new()
    }
    fn sending_psk_spots(&self) -> Vec<String> {
        Vec::new()
    }
    fn tx_power(&self) -> Option<String> {
        None
    }
    fn propagation_mode(&self) -> Option<String> {
        None
    }
    fn own_parity(&self) -> PeriodParity {
        self.read(|v| v.own_parity)
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.read(|v| v.last_transmission_start_ms)
    }
    fn previous_rr73_ms(&self) -> Option<i64> {
        self.read(|v| v.previous_rr73_ms)
    }
    fn fox_verified_minute_ms(&self) -> Option<i64> {
        self.read(|v| v.fox_verified_minute_ms)
    }
    fn set_own_parity(&mut self, own_parity: PeriodParity) {
        self.set(|v| v.own_parity = own_parity);
        self.give(Item::Set(Setting::OwnParity(own_parity)));
    }
    fn set_last_transmission_start_ms(&mut self, start_ms: i64) {
        self.set(|v| v.last_transmission_start_ms = Some(start_ms));
        self.give(Item::Set(Setting::LastTransmissionStart(start_ms)));
    }
    fn set_previous_rr73_ms(&mut self, previous_rr73_ms: i64) {
        self.set(|v| v.previous_rr73_ms = Some(previous_rr73_ms));
        self.give(Item::Set(Setting::PreviousRr73(previous_rr73_ms)));
    }
    fn set_fox_verified_minute_ms(&mut self, minute_ms: Option<i64>) {
        self.set(|v| v.fox_verified_minute_ms = minute_ms);
        self.give(Item::Set(Setting::FoxVerifiedMinute(minute_ms)));
    }
}

impl qso::SelectorSeam for Ends {
    fn qso_ended(&mut self, qso_ended: QSOEnded) {
        self.give(Item::QsoEnded(qso_ended));
    }
}

impl qso::TransmitSeam for Ends {
    fn message_to_send_changed(
        &mut self,
        message: Option<String>,
        end_pending: bool,
        other: Option<String>,
    ) {
        self.give(Item::MessageToSend(message, end_pending, other));
    }
    fn own_parity_changed(&mut self, own_parity: PeriodParity) {
        self.give(Item::OwnParity(own_parity));
    }
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        self.give(Item::TxOffsetByQso(set_tx_offset));
    }
    fn tx_offset_hz(&self) -> f64 {
        self.read(|v| v.tx_offset_hz)
    }
    fn tx_offset_range_hz(&self) -> std::ops::RangeInclusive<f64> {
        tx_offset_range::MINIMUM_HZ as f64..=tx_offset_range::MAXIMUM_HZ as f64
    }
}

impl qso::ReceiveSeam for Ends {
    fn slice_live(&self) -> bool {
        self.read(|v| v.slice_audio.slice_live)
    }
    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        self.read(|v| v.slice_audio.actual_dial_frequency_hz)
    }
    fn rx_offset_hz(&self) -> i64 {
        TX_HZ
    }
    fn free_slot_status(&self) -> Option<FreeSlotStatus> {
        None
    }
    fn set_rx_offset(&mut self, _: SetRxOffset) {}
    fn a_priori_context_changed(&mut self) {}
}

impl qso::ShackLogSeam for Ends {
    fn next_contest_serial(&self) -> i64 {
        1
    }
    fn station_logged_last(&self) -> Option<StationLoggedLast> {
        None
    }
    fn contest_serial_sent(&mut self, _: ContestSerialSent) {}
    fn completed_qso(&mut self, _: CompletedQSO) {}
}

impl qso::ControlsSeam for Ends {
    fn qso_in_log_already(&mut self, _: qso::QSOInLogAlready) {}
}

impl qso::JournalSeam for Ends {
    fn qso_finished(&mut self, _: qso::QSOFinished) {}
    fn cq_answered(&mut self, _: qso::CQAnswered) {}
}

impl qso::ShackTimeSeam for Ends {
    fn current_time(&self) -> CurrentTimeMs {
        CurrentTimeMs(self.0.clock.get().expect("the World's clock").pc_ms())
    }
}

impl qso::FoxVerificationSeam for Ends {
    fn query(&mut self, _: &str, _: qso::FoxVerificationQuery) {}
    fn answers(&mut self) -> Vec<qso::FoxVerificationAnswer> {
        Vec::new()
    }
}

impl qso::RandomSeam for Ends {
    fn random_u64(&mut self) -> u64 {
        self.0.random.set(self.0.random.get() + 1);
        self.0.random.get()
    }
}

// Auto.

impl auto::QsoSeam for Ends {
    fn call_station(
        &mut self,
        received: rk::band_picture::DecodedMessage,
        chosen_by_operator: bool,
        accepted: &mut dyn FnMut(qso::StartAccepted),
    ) -> Option<StartRefused> {
        let heard = self.0.heard.borrow();
        let same = |m: &&bp::DecodedMessage| m.message_number == received.message_number;
        let received_message = heard.iter().find(same).expect("a message heard").clone();
        let call = qso::CallStation {
            received_message,
            chosen_by_operator,
        };
        self.at_qso(|q| q.call_station_with(call, accepted))
    }
    fn start_cq(
        &mut self,
        start_cq: qso::StartCQ,
        accepted: &mut dyn FnMut(qso::StartAccepted),
    ) -> Option<StartRefused> {
        self.at_qso(|q| q.start_cq_with(start_cq, accepted))
    }
    fn qso_active(&self) -> bool {
        self.at_qso(|q| q.qso_in_progress())
    }
    fn tx_offset_kept(&self) -> bool {
        self.at_qso(|q| q.tx_offset_kept())
    }
    fn other_callsign(&self) -> Option<String> {
        self.at_qso(|q| q.a_priori_context().other_callsign)
    }
    fn qso_counts(&self) -> Option<qso::QSOCounts> {
        self.at_qso(|q| q.qso_counts())
    }
}

impl auto::SettingsSeam for Ends {
    fn operating_strategies(&self) -> Vec<OperatingStrategy> {
        vec![self.read(|v| v.strategy.clone())]
    }
    fn contests(&self) -> Vec<Contest> {
        Vec::new()
    }
    fn selected_contest(&self) -> Option<Contest> {
        None
    }
    fn callsign(&self) -> String {
        OWN.into()
    }
    fn grid_locator(&self) -> String {
        OWN_GRID.into()
    }
}

impl auto::ReceiveSeam for Ends {
    fn receive_ready(&self) -> bool {
        Ends::receive_ready(self)
    }
    fn free_slot_status(&self, _: PeriodParity) -> Option<FreeSlotStatus> {
        None
    }
}

impl auto::TransmitSeam for Ends {
    fn tx_offset_hz(&self) -> f64 {
        self.read(|v| v.tx_offset_hz)
    }
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        self.give(Item::TxOffsetByAuto(set_tx_offset));
    }
}

impl auto::StationSeam for Ends {
    fn selected_strategy(&self) -> OperatingStrategy {
        self.read(|v| v.strategy.clone())
    }
    fn operating_mode(&self) -> OperatingMode {
        self.read(|v| v.mode)
    }
    fn activity_in_force(&self) -> Activity {
        Activity::None
    }
    fn own_parity(&self) -> PeriodParity {
        self.read(|v| v.own_parity)
    }
    fn qso_exchange(&self) -> Option<String> {
        None
    }
    fn psk_spots_in_use(&self) -> bool {
        false
    }
    fn heard_by(&self) -> Vec<String> {
        Vec::new()
    }
    fn sending_psk_spots(&self) -> Vec<String> {
        Vec::new()
    }
}

impl auto::JournalSeam for Ends {
    fn wait_reason_changed(&mut self, _: Option<auto::WaitReason>) {}
    fn auto_start(&mut self, _: auto::AutoStart) {}
}

// The OwnStation.

impl ReceiveSeam for Ends {
    fn slice_live(&self) -> bool {
        self.read(|v| v.slice_audio.slice_live)
    }
    fn receive_ready(&self) -> bool {
        Ends::receive_ready(self)
    }
    fn rx_offset_hz(&self) -> i64 {
        TX_HZ
    }
}

impl TransmitSeam for Ends {
    fn on_air(&self) -> bool {
        self.read(|v| v.on_air)
    }
    fn tune_on(&self) -> bool {
        self.read(|v| v.tune_on)
    }
    fn tx_offset_hz(&self) -> f64 {
        self.read(|v| v.tx_offset_hz)
    }
}

impl StationQsoSeam for Ends {
    fn qso_active(&self) -> bool {
        self.read(|v| v.qso_active)
    }
    fn halt_qso(&mut self) {
        self.give(Item::HaltQso);
    }
}

impl StationSettingsSeam for Ends {
    fn operating_strategies(&self) -> Vec<OperatingStrategy> {
        vec![self.read(|v| v.strategy.clone())]
    }
    fn selected_contest(&self) -> Option<Contest> {
        None
    }
    fn station_record(&self, _: StationLetter) -> Option<StationRecord> {
        Some(StationRecord {
            station_letter: "A".into(),
            band: None,
            operating_mode: self.read(|v| v.mode),
            selected_strategy_name: self.read(|v| v.strategy.name.clone()),
            special_activity: Activity::None,
            qso_exchange: None,
            rx_offset_hz: Some(TX_HZ),
            tx_offset_hz: Some(TX_HZ),
            tx_power: None,
            propagation_mode: None,
            ignore_list: Vec::new(),
        })
    }
    fn retain_tx_power(&self) -> bool {
        false
    }
    fn retain_propagation_mode(&self) -> bool {
        false
    }
    fn update_station_record(&mut self, _: StationRecord) {}
}

impl StationReadersSeam for Ends {
    fn changed(&mut self, value: StationValue) {
        self.give(Item::Changed(value));
    }
    fn transmit_allowed(&mut self, transmit_allowed: bool) {
        self.give(Item::TransmitAllowed(transmit_allowed));
    }
    fn station_halted(&mut self, _: StationHalted) {}
}

// ---------------------------------------------------------------------------------------------
// The OwnStation.

pub struct CourseStation {
    pub w: World,
    ends: Ends,
    own: OwnStation,
    transmit: Transmit,
    auto: Option<auto::Auto>,
    /// What the shack last sent to HIS, by which he answers.
    sent_to_him: Option<String>,
    /// The newest message of HIS the operator can click.
    his_newest: bp::DecodedMessage,
    messages: u32,
    /// The emergency halts the radio controller asked for since the last `halts`.
    halts: Vec<HaltCause>,
    /// The messages whose transmission started.
    pub started: usize,
}

impl Drop for CourseStation {
    /// The QSO has the ends, and the ends have the QSO.
    fn drop(&mut self) {
        self.ends.0.qso.take();
    }
}

fn values_of(ends: &Ends) -> StationValues {
    ends.read(|v| StationValues {
        operating_mode: v.mode,
        activity_in_force: Activity::None,
        auto_on: v.auto_on,
        qso_active: v.qso_active,
    })
}

impl CourseStation {
    /// The shack in service, its radio linked and at rest, `into_period_ms` into an even period;
    /// HIS has just called CQ in the period before.
    pub fn new(mode: OperatingMode, into_period_ms: i64) -> CourseStation {
        let values = Values {
            mode,
            auto_on: false,
            emergency_halted: false,
            own_parity: PeriodParity::Odd,
            last_transmission_start_ms: None,
            previous_rr73_ms: None,
            fox_verified_minute_ms: None,
            slice_audio: SliceAudioValues {
                slice_live: false,
                audio_ready: false,
                actual_dial_frequency_hz: None,
            },
            on_air: false,
            tune_on: false,
            tx_offset_hz: TX_HZ as f64,
            qso_active: false,
            strategy: strategy(),
        };
        let ends = Ends(Rc::new(Between {
            clock: OnceCell::new(),
            values: RefCell::new(values),
            items: RefCell::default(),
            qso: RefCell::default(),
            heard: RefCell::default(),
            random: Cell::new(0),
        }));
        let setup = Setup::cat().direct().with(|s| {
            let ft4_on_40m = working_frequency(OperatingMode::Ft4, "40m", 7_047_500.0);
            s.working_frequencies.push(ft4_on_40m);
        });
        let seam = || Box::new(ends.clone());
        let mut w = World::filled(setup, |seams| {
            seams.transmit = seam();
            seams.receive = seam();
            seams.shack = seam();
        });
        let clock = ends.0.clock.set(w.clock.clone());
        assert!(clock.is_ok(), "one World for an OwnStation");

        let qso = QSO::new(qso::QSOSeams {
            settings: seam(),
            own_station: seam(),
            selector: seam(),
            transmit: seam(),
            receive: seam(),
            shack_log: seam(),
            controls: seam(),
            shack_time: seam(),
            fox_verification: seam(),
            random: seam(),
            journal: seam(),
        });
        *ends.0.qso.borrow_mut() = Some(qso);
        let mut transmit_seams = w.transmit_seams(A);
        transmit_seams.qso = seam();
        let transmit = Transmit::new(transmit_seams, mode, Some(TX_HZ));
        let own = OwnStation::new(
            A,
            StationSeams {
                receive: seam(),
                transmit: seam(),
                qso: seam(),
                ignore_list: Box::new(Vec::new),
                settings: seam(),
                readers: seam(),
            },
        );
        w.rc.station_changed(A, values_of(&ends));
        w.link();

        // The radio is at rest, and the PC clock goes to the moment the course begins at.
        let period = period_ms(mode);
        let now = w.clock.pc_ms();
        let even = (now.div_euclid(2 * period) + 1) * 2 * period;
        w.clock.move_pc(even + into_period_ms - now);
        let mut own_station = CourseStation {
            his_newest: bp::DecodedMessage {
                period_start_ms: even - period,
                ..standard("CQ", HIS, "FN42")
            },
            w,
            ends,
            own,
            transmit,
            auto: None,
            sent_to_him: None,
            messages: 1,
            halts: Vec::new(),
            started: 0,
        };
        own_station.hand_on();
        own_station
    }

    pub fn mode(&self) -> OperatingMode {
        self.own.operating_mode()
    }

    /// The radio thread goes on by one step of the clocks: what sounds, and then the radio
    /// controller and Transmit.
    pub fn runs(&mut self) {
        self.w.step();
        self.hand_on();
        self.at_transmit(Transmit::run);
        self.hand_on();
    }

    /// The OwnStation's own thread goes on.
    pub fn qso_runs(&mut self) {
        self.at_qso(QSO::run);
        self.hand_on();
    }

    /// The HaltCauseSeen that have halted the OwnStation since the last time.
    pub fn halts(&mut self) -> Vec<HaltCause> {
        std::mem::take(&mut self.halts)
    }

    // -----------------------------------------------------------------------------------------
    // What the parts give each other.

    /// Hands on what waits, until nothing does.
    fn hand_on(&mut self) {
        loop {
            let item = self.ends.0.items.borrow_mut().pop_front();
            match item {
                Some(item) => self.give(item),
                None => {
                    self.w.pump();
                    if self.ends.0.items.borrow().is_empty() {
                        return;
                    }
                }
            }
        }
    }

    fn give(&mut self, item: Item) {
        match item {
            Item::Approval(approved, shift_hz) => {
                self.at_transmit(|t| t.approval_changed(approved, shift_hz));
            }
            Item::Refused(refused) => self.at_transmit(|t| t.transmitter_refused(refused)),
            Item::AudioStarted(started) => self.at_transmit(|t| t.audio_started(started)),
            Item::AudioEnded(ended) => self.at_transmit(|t| t.audio_ended(ended)),
            Item::SliceAudio(values) => self.slice_audio(values),
            Item::TransmitAllowed(allowed) => {
                self.at_transmit(|t| t.transmit_allowed_changed(allowed));
            }
            Item::QsoActive(active) => {
                self.at_transmit(|t| t.qso_active_changed(active));
                self.w.rc.station_changed(A, values_of(&self.ends));
            }
            Item::MessageToSend(message, end_pending, other) => {
                self.at_transmit(|t| t.message_to_send_changed(message, end_pending, other));
            }
            Item::OwnParity(parity) => self.at_transmit(|t| t.own_parity_changed(parity)),
            Item::TxOffsetByQso(set) => self.at_transmit(|t| t.set_tx_offset_by_qso(set)),
            Item::TxOffsetByAuto(set) => self.at_transmit(|t| t.set_tx_offset_by_auto(set)),
            Item::TransmissionStarted(started) => {
                self.started += 1;
                let content = &started.sent_message.content;
                if content.starts_with(HIS) {
                    self.sent_to_him = Some(content.clone());
                }
                self.at_qso(|q| q.transmission_started(started));
            }
            Item::HaltQso => self.at_qso(|q| q.halt_qso(qso::HaltQSO)),
            Item::QsoEnded(ended) => self.at_auto(|auto| auto.qso_ended(ended)),
            Item::Changed(value) => self.station_value(value),
            Item::Set(Setting::OwnParity(parity)) => self.own.own_parity_set(parity),
            Item::Set(Setting::LastTransmissionStart(ms)) => {
                self.own.last_transmission_start_set(ms);
            }
            Item::Set(Setting::PreviousRr73(ms)) => self.own.previous_rr73_set(ms),
            Item::Set(Setting::FoxVerifiedMinute(ms)) => self.own.fox_verified_minute_set(ms),
            Item::RunStation => self.own.run(),
            Item::HaltCauseSeen(cause) => {
                self.halts.push(cause);
                self.emergency_halt(cause);
            }
        }
    }

    /// An emergency halt, as the shack gives it: the radio controller first, then the OwnStation.
    /// What the OwnStation gives at it goes out before everything that waits.
    fn emergency_halt(&mut self, cause: HaltCause) {
        self.w.rc.halt_transmitter(HaltTransmitter);
        self.w.pump();
        let mut waiting = self.ends.0.items.take();
        // What allows transmitting, and transmit's values, are of before this halt.
        waiting.retain(|item| !matches!(item, Item::TransmitAllowed(true)));
        self.ends.set(|v| {
            v.on_air = false;
            v.tune_on = false;
        });
        self.own.emergency_halt(cause);
        self.ends.0.items.borrow_mut().extend(waiting);
    }

    fn at_transmit(&mut self, call: impl FnOnce(&mut Transmit)) {
        call(&mut self.transmit);
        self.w.pump();
        let now = (self.transmit.on_air(), self.transmit.tune_on());
        let before = self.ends.read(|v| (v.on_air, v.tune_on));
        let tx_offset_hz = self.transmit.tx_offset_hz();
        self.ends.set(|v| {
            (v.on_air, v.tune_on) = now;
            v.tx_offset_hz = tx_offset_hz;
        });
        if now != before {
            self.ends.give(Item::RunStation);
        }
    }

    /// A call of the QSO, or one of Auto, which calls the QSO: its qsoActive goes before what the
    /// call gave, and the OwnStation follows.
    fn calls_qso<T>(&mut self, call: impl FnOnce(&mut Self) -> T) -> T {
        let waiting = self.ends.0.items.take();
        let answer = call(self);
        let given = self.ends.0.items.replace(waiting);
        let active = self.ends.at_qso(|q| q.a_priori_context().qso_active);
        if self.ends.read(|v| v.qso_active) != active {
            self.ends.set(|v| v.qso_active = active);
            self.ends.give(Item::QsoActive(active));
        }
        self.ends.0.items.borrow_mut().extend(given);
        self.ends.give(Item::RunStation);
        answer
    }

    fn at_qso<T>(&mut self, call: impl FnOnce(&mut QSO) -> T) -> T {
        self.calls_qso(|s| s.ends.at_qso(call))
    }

    fn at_auto(&mut self, call: impl FnOnce(&mut auto::Auto)) {
        self.calls_qso(|s| s.auto.as_mut().map(call));
    }

    fn slice_audio(&mut self, values: SliceAudioValues) {
        let was_ready = self.ends.receive_ready();
        let was_live = self.ends.read(|v| v.slice_audio.slice_live);
        self.ends.set(|v| v.slice_audio = values);
        if values.slice_live != was_live {
            self.at_transmit(|t| t.slice_live_changed(values.slice_live));
        }
        if self.ends.receive_ready() != was_ready {
            self.at_auto(auto::Auto::receive_ready_changed);
            self.at_qso(|q| q.station_changed(qso::StationAttribute::ReceiveReady));
        }
        self.ends.give(Item::RunStation);
    }

    fn station_value(&mut self, value: StationValue) {
        match value {
            StationValue::AutoOn => {
                let auto_on = self.own.auto_on();
                self.ends.set(|v| v.auto_on = auto_on);
                self.at_transmit(|t| t.auto_on_changed(auto_on));
                self.w.rc.station_changed(A, values_of(&self.ends));
                if auto_on {
                    let seam = || Box::new(self.ends.clone());
                    self.auto = Some(auto::Auto::new(auto::AutoSeams {
                        qso: seam(),
                        settings: seam(),
                        receive: seam(),
                        transmit: seam(),
                        own_station: seam(),
                        journal: seam(),
                    }));
                } else {
                    self.auto = None;
                }
            }
            StationValue::EmergencyHaltCause => {
                let emergency_halted = self.own.emergency_halt_cause().is_some();
                self.ends.set(|v| v.emergency_halted = emergency_halted);
            }
            StationValue::OperatingMode => {
                let mode = self.own.operating_mode();
                self.ends.set(|v| v.mode = mode);
                self.at_transmit(|t| t.operating_mode_changed(mode));
                self.w.rc.station_changed(A, values_of(&self.ends));
            }
            // No course changes the strategy, the activity or the log fields, and the others only
            // show.
            _ => {}
        }
    }

    // -----------------------------------------------------------------------------------------
    // What is heard.

    /// The period that started then has ended. `heard`: the shack did not transmit in it. HIS
    /// `answers` what he was sent, or is not heard.
    pub fn period_ends(&mut self, period_start_ms: i64, heard: bool, answers: bool) {
        let period = period_ms(self.mode());
        let parity = |start_ms: i64| start_ms.div_euclid(period).rem_euclid(2);
        let mut messages = Vec::new();
        if heard {
            if answers && parity(period_start_ms) == parity(self.his_newest.period_start_ms) {
                messages.push(self.his_answer());
            }
            let caller = CALLERS[parity(period_start_ms) as usize];
            messages.push(standard("CQ", caller, "JO62"));
        }
        let first_number = self.messages;
        for message in &mut messages {
            message.period_start_ms = period_start_ms;
            message.message_number = self.messages;
            self.messages += 1;
        }
        for message in &messages {
            if message.content.contains(HIS) {
                self.his_newest = message.clone();
            }
        }
        self.ends.0.heard.borrow_mut().extend(messages.clone());
        let ranked_messages = messages.iter().enumerate().map(ranked).collect();
        for message in messages {
            self.at_qso(|q| q.decoded_message(message));
            self.hand_on();
        }
        let next_number = self.messages;
        self.at_qso(|q| {
            q.period_decoded(bp::PeriodDecoded {
                period_start_ms,
                first_number,
                next_number,
                complete: true,
                transmit_period: !heard,
                decoded_late: false,
            });
        });
        self.hand_on();
        let list = rk::RankedList {
            period_decoded: rk::receive::PeriodDecoded {
                period_start_ms,
                first_number,
                next_number,
                complete: true,
                transmit_period: !heard,
                decoded_late: false,
            },
            ranked_messages,
            off_band: false,
            tally: None,
        };
        self.at_qso(|q| q.ranked_list(&list));
        self.hand_on();
        self.at_auto(|auto| auto.ranked_list(list));
        self.hand_on();
    }

    /// What HIS sends who has copied the shack's last message to him.
    fn his_answer(&self) -> bp::DecodedMessage {
        let sent = self.sent_to_him.as_deref().unwrap_or_default();
        let said = sent.rsplit(' ').next().unwrap_or_default();
        match said {
            "" | "73" => standard("CQ", HIS, "FN42"),
            "RR73" => standard(OWN, HIS, "73"),
            _ if said.starts_with("R-") || said.starts_with("R+") => standard(OWN, HIS, "RR73"),
            _ if said.starts_with(['-', '+']) => standard(OWN, HIS, "R-09"),
            _ => standard(OWN, HIS, "-08"),
        }
    }

    // -----------------------------------------------------------------------------------------
    // The operator.

    pub fn click(&mut self) {
        let received_message = self.his_newest.clone();
        if self.auto.is_some() {
            self.ends
                .0
                .heard
                .borrow_mut()
                .push(received_message.clone());
            let ranked_message = ranked((0, &received_message));
            self.at_auto(|auto| {
                auto.station_chosen(StationChosen { ranked_message });
            });
        } else {
            self.at_qso(|q| {
                q.call_station(qso::CallStation {
                    received_message,
                    chosen_by_operator: true,
                })
            });
        }
        self.hand_on();
    }

    /// The StationUI holds a CQ back while Auto is on.
    pub fn cq(&mut self) {
        if self.auto.is_none() {
            self.at_qso(|q| q.start_cq(qso::StartCQ));
            self.hand_on();
        }
    }

    pub fn halt_qso(&mut self) {
        self.at_qso(|q| q.halt_qso(qso::HaltQSO));
        self.hand_on();
    }

    pub fn set_auto(&mut self, on: bool) {
        self.own.set_auto(SetAuto { on });
        self.hand_on();
    }

    pub fn tune(&mut self, enabled: bool) {
        self.at_transmit(|t| {
            t.set_tune(SetTune {
                enabled,
                tx_offset_hz: None,
            });
        });
        self.hand_on();
    }

    pub fn find_level(&mut self) {
        self.at_transmit(|t| t.find_level(FindLevel));
        self.hand_on();
    }

    pub fn operator_halts(&mut self) {
        self.emergency_halt(HaltCause::OperatorAsked);
        self.hand_on();
    }

    pub fn choose_band(&mut self, band: &str) {
        self.w.choose_band(A, band);
        self.hand_on();
    }

    /// Whether the OwnStation took it.
    pub fn choose_mode(&mut self, operating_mode: OperatingMode) -> bool {
        let taken = self
            .own
            .set_operating_mode(SetOperatingMode { operating_mode });
        self.hand_on();
        taken.is_ok()
    }
}

fn ranked((at, message): (usize, &bp::DecodedMessage)) -> rk::RankedMessage {
    let (class, result_kind) = if message.content.starts_with(OWN) {
        let calls_us = rk::RankingResultKind::CallsOwnCallsign;
        (rk::RankingClass::CallsUs, calls_us)
    } else {
        let candidate = rk::RankingResultKind::Candidate;
        (rk::RankingClass::CallsCQ, candidate)
    };
    rk::RankedMessage {
        decoded_message: of_ranking(message),
        dxpedition_addressee: None,
        ranking_class: Some(class),
        rank: Some(at as u32),
        result_kind: Some(result_kind),
        grey: false,
        why: None,
        contest_result: None,
        dxcc_entity: None,
        grid_distance: None,
        grid_square: None,
        flags: Vec::new(),
        callsign_standing: None,
        highlight: None,
        highlight_class: None,
    }
}
