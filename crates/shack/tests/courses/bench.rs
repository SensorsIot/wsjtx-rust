//! The Bench of the courses: the real OwnStation, QSO, Ranking, and Auto or ManualSelector of a
//! station, with the real settings, ShackTime and ShackLog.
//!
//! The crate offers no way to give a whole station decoded messages, so the Bench joins the parts as
//! `src/program/station.rs` and `src/program/station/ends.rs` do, in the same order of steps: what one
//! part gives another waits as a step until the call in which it gave it is over, and only Auto and the
//! manual selector call the QSO at once.
//!
//! The test stands at receive: it gives each period's decoded messages and their PeriodDecoded, the
//! QSO before ranking, as the band picture does. At transmit stands a TestFake that sends the message
//! it was given last in each period of the own parity, while transmitting is allowed. The operating
//! strategy, the wanted list and the keys of the contest are the test's.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

use wsjt_rust_auto::{Auto, AutoSeams, Leaving};
use wsjt_rust_bandpicture as b;
use wsjt_rust_manualselector::{ManualSelector, ManualSelectorSeams, StationChosen};
use wsjt_rust_qso::{
    callsign_callable, CallStation, FoxVerificationAnswer, FoxVerificationQuery, HaltQSO, Message,
    QSOEnded, QSOExchange, QSOSeams, SetTxOffset, StartCQ, StartRefusal, StartRefused,
    TransmissionStarted, QSO,
};
use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_ranking as k;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_ranking::{RankedList, RankedMessage, Ranking, RankingSeams};
use wsjt_rust_receive::{operating_mode_figures, FreeSlotStatus, PeriodParity, SetRxOffset};
use wsjt_rust_settings as s;
use wsjt_rust_settings::{
    Activity, Contest, OperatingMode, OperatingStrategy, SettingChange, StationLetter,
    StationRecord,
};
use wsjt_rust_shack::{OwnStation, StationReadersSeam, StationSeams, StationValue};
use wsjt_rust_shacklog::{CompletedQSO, ContestSerialSent, ShackLog};
use wsjt_rust_shacktime::{CurrentTimeMs, ShackTime};
use wsjt_rust_ui::SetAuto;

use crate::convert::To;
use crate::folder::TestFolder;
use crate::real::{self, RealSettings, SharedMs};
use crate::shack_log::shack_log;
use crate::OWN;

/// The start of an even period in FT8 and in FT4, and of a minute, in ms since the Unix epoch.
const T0: i64 = 1_755_000_000_000;
const OWN_GRID: &str = "JN47PN";
const BAND: &str = "20m";
const TX_HZ: f64 = 1700.0;

/// The station before the course.
pub struct Setup {
    pub mode: OperatingMode,
    pub strategy: OperatingStrategy,
    /// Selected for the shack, with these keys.
    pub contest: Option<Contest>,
    pub wanted: Option<&'static str>,
}

/// What the parts read of the OwnStation, as it was after its last call.
struct Own {
    operating_mode: OperatingMode,
    band: Option<String>,
    selected_strategy: OperatingStrategy,
    activity_in_force: Activity,
    auto_on: bool,
    own_parity: PeriodParity,
    last_transmission_start_ms: Option<i64>,
    previous_rr73_ms: Option<i64>,
}

impl Own {
    fn of(own: &OwnStation) -> Self {
        Self {
            operating_mode: own.operating_mode(),
            band: own.band().map(str::to_owned),
            selected_strategy: own.selected_strategy().clone(),
            activity_in_force: own.activity_in_force(),
            auto_on: own.auto_on(),
            own_parity: own.own_parity(),
            last_transmission_start_ms: own.last_transmission_start_ms(),
            previous_rr73_ms: own.previous_rr73_ms(),
        }
    }
}

enum SetByQso {
    OwnParity(PeriodParity),
    LastTransmissionStartMs(i64),
    PreviousRr73Ms(i64),
}

type Step = Box<dyn FnOnce(&mut Station)>;

/// What the ends of the parts reach.
struct Context {
    settings: Rc<RealSettings>,
    strategy: OperatingStrategy,
    contest: Option<Contest>,
    wanted: Vec<k::settings::WantedEntry>,
    country_file: Arc<k::settings::CountryFile>,
    shack_time: Rc<RefCell<ShackTime>>,
    dial_hz: f64,
    own: RefCell<Option<Own>>,
    qso: RefCell<Option<QSO>>,
    ranking: RefCell<Option<Ranking>>,
    log: RefCell<ShackLog>,
    records: RefCell<Arc<Vec<ShackLogRecord>>>,
    receive_ready: Cell<bool>,
    /// What transmit has: the message it was given last, whether it may send, and its state.
    message: RefCell<Option<String>>,
    transmit_allowed: Cell<bool>,
    on_air: Cell<bool>,
    tx_offset_hz: Cell<f64>,
    /// Every decoded message given.
    heard: RefCell<Vec<b::DecodedMessage>>,
    /// The RankedLists Band Activity was given.
    shown: RefCell<Vec<RankedList>>,
    /// The CompletedQSOs on their way to the shack log.
    completed: RefCell<VecDeque<CompletedQSO>>,
    start_refused: RefCell<Vec<StartRefusal>>,
    steps: RefCell<VecDeque<Step>>,
    set_by_qso: RefCell<Vec<SetByQso>>,
}

impl Context {
    fn own<V>(&self, read: impl FnOnce(&Own) -> V) -> V {
        read(self.own.borrow().as_ref().expect("the OwnStation is made"))
    }

    fn read_qso<V>(&self, read: impl FnOnce(&QSO) -> V) -> V {
        read(self.qso.borrow().as_ref().expect("the QSO is made"))
    }

    fn call_qso<V>(&self, call: impl FnOnce(&mut QSO) -> V) -> V {
        call(self.qso.borrow_mut().as_mut().expect("the QSO is made"))
    }

    fn step(&self, step: impl FnOnce(&mut Station) + 'static) {
        self.steps.borrow_mut().push_back(Box::new(step));
    }
}

/// Every CodeSeam of every part.
struct Ends(Rc<Context>);

impl Ends {
    fn of(ctx: &Rc<Context>) -> Box<Self> {
        Box::new(Self(Rc::clone(ctx)))
    }

    fn callsign(&self) -> String {
        self.0.settings.values(|v| v.callsign.clone())
    }

    fn grid_locator(&self) -> String {
        self.0.settings.values(|v| v.grid_locator.clone())
    }

    fn call_station(&self, received: &k::band_picture::DecodedMessage) -> Option<StartRefused> {
        let heard = self.0.heard.borrow();
        let received_message = heard
            .iter()
            .find(|m| m.message_number == received.message_number)
            .expect("a message the Bench gave")
            .clone();
        drop(heard);
        self.0
            .call_qso(|qso| qso.call_station(CallStation { received_message }))
    }

    fn halt(&self, halt_qso: HaltQSO) {
        self.0.call_qso(|qso| qso.halt_qso(halt_qso));
    }

    fn in_progress(&self) -> bool {
        self.0.read_qso(QSO::qso_in_progress)
    }

    fn other(&self) -> Option<String> {
        self.0.read_qso(|qso| qso.a_priori_context().other_callsign)
    }

    fn message(&self) -> Option<String> {
        self.0
            .read_qso(|qso| qso.message_to_send().map(str::to_owned))
    }

    fn busy(&self) -> Option<String> {
        self.0.read_qso(|qso| qso.busy_with().map(str::to_owned))
    }
}

// The OwnStation.

impl wsjt_rust_shack::ReceiveSeam for Ends {
    fn slice_live(&self) -> bool {
        true
    }
    fn receive_ready(&self) -> bool {
        self.0.receive_ready.get()
    }
    fn rx_offset_hz(&self) -> i64 {
        1500
    }
}

impl wsjt_rust_shack::TransmitSeam for Ends {
    fn on_air(&self) -> bool {
        self.0.on_air.get()
    }
    fn tune_on(&self) -> bool {
        false
    }
    fn tx_offset_hz(&self) -> f64 {
        self.0.tx_offset_hz.get()
    }
}

impl wsjt_rust_shack::StationQsoSeam for Ends {
    fn qso_active(&self) -> bool {
        self.0.read_qso(|qso| qso.a_priori_context().qso_active)
    }
    fn started(&self) -> bool {
        self.0.read_qso(QSO::started)
    }
    fn halt_qso(&mut self) {
        self.0.steps.borrow_mut().push_front(Box::new(|station| {
            station.at_qso(|qso| qso.halt_qso(HaltQSO));
        }));
    }
}

impl wsjt_rust_shack::StationSettingsSeam for Ends {
    fn operating_strategies(&self) -> Vec<OperatingStrategy> {
        vec![self.0.strategy.clone()]
    }
    fn selected_contest(&self) -> Option<Contest> {
        self.0.contest.clone()
    }
    fn station_record(&self, _: StationLetter) -> Option<StationRecord> {
        None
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
        self.0.step(move |station| station.own_changed(value));
    }
    fn transmit_allowed(&mut self, transmit_allowed: bool) {
        self.0.transmit_allowed.set(transmit_allowed);
    }
}

// The QSO.

impl wsjt_rust_qso::SettingsSeam for Ends {
    fn callsign(&self) -> String {
        Ends::callsign(self)
    }
    fn grid_locator(&self) -> String {
        Ends::grid_locator(self)
    }
    fn operator_callsign(&self) -> Option<String> {
        None
    }
    fn qso_comment(&self) -> Option<String> {
        None
    }
    fn hold_tx(&self) -> bool {
        self.0.settings.values(|v| v.hold_tx)
    }
    fn fox_verification_url(&self) -> String {
        self.0.settings.values(|v| v.fox_verification_url.clone())
    }
    fn selected_contest(&self) -> Option<Contest> {
        self.0.contest.clone()
    }
    fn contest_selected_at(&self) -> Option<String> {
        self.0.settings.values(|v| v.contest_selected_at.clone())
    }
}

impl Ends {
    /// The next read gives the value; the OwnStation takes it before its next call.
    fn set(&self, set: SetByQso) {
        if let Some(own) = self.0.own.borrow_mut().as_mut() {
            match set {
                SetByQso::OwnParity(own_parity) => own.own_parity = own_parity,
                SetByQso::LastTransmissionStartMs(ms) => own.last_transmission_start_ms = Some(ms),
                SetByQso::PreviousRr73Ms(ms) => own.previous_rr73_ms = Some(ms),
            }
        }
        self.0.set_by_qso.borrow_mut().push(set);
    }
}

impl wsjt_rust_qso::StationSeam for Ends {
    fn operating_mode(&self) -> OperatingMode {
        self.0.own(|own| own.operating_mode)
    }
    fn activity_in_force(&self) -> Activity {
        self.0.own(|own| own.activity_in_force)
    }
    fn qso_exchange(&self) -> Option<String> {
        None
    }
    fn auto_on(&self) -> bool {
        self.0.own(|own| own.auto_on)
    }
    fn tx_power(&self) -> Option<String> {
        None
    }
    fn propagation_mode(&self) -> Option<String> {
        None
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
        None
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
    fn set_fox_verified_minute_ms(&mut self, _: Option<i64>) {}
}

impl wsjt_rust_qso::SelectorSeam for Ends {
    fn qso_ended(&mut self, qso_ended: QSOEnded) {
        self.0.step(move |station| {
            station.at_auto(|auto| auto.qso_ended(qso_ended));
            station.at_manual_selector(|manual| manual.qso_ended(qso_ended));
        });
    }
}

impl wsjt_rust_qso::TransmitSeam for Ends {
    fn message_to_send_changed(&mut self, message: Option<String>, _: Option<String>) {
        self.0.message.replace(message);
    }
    fn own_parity_changed(&mut self, _: PeriodParity) {}
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        self.0.tx_offset_hz.set(set_tx_offset.frequency_hz);
    }
    fn tx_offset_hz(&self) -> f64 {
        self.0.tx_offset_hz.get()
    }
}

impl wsjt_rust_qso::ReceiveSeam for Ends {
    fn slice_live(&self) -> bool {
        true
    }
    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        Some(self.0.dial_hz)
    }
    fn free_slot_status(&self) -> Option<FreeSlotStatus> {
        None
    }
    fn set_rx_offset(&mut self, _: SetRxOffset) {}
    fn a_priori_context_changed(&mut self) {}
}

impl wsjt_rust_qso::ShackLogSeam for Ends {
    fn next_contest_serial(&self) -> i64 {
        self.0.log.borrow().next_contest_serial()
    }
    fn contest_serial_sent(&mut self, _: ContestSerialSent) {}
    fn completed_qso(&mut self, completed_qso: CompletedQSO) {
        self.0.completed.borrow_mut().push_back(completed_qso);
    }
}

impl wsjt_rust_qso::ShackTimeSeam for Ends {
    fn current_time(&self) -> CurrentTimeMs {
        self.0.shack_time.borrow().read_shack_time()
    }
}

impl wsjt_rust_qso::FoxVerificationSeam for Ends {
    fn query(&mut self, _: &str, _: FoxVerificationQuery) {
        panic!("no course has a Fox");
    }
    fn answers(&mut self) -> Vec<FoxVerificationAnswer> {
        Vec::new()
    }
}

// Ranking.

impl k::SettingsSeam for Ends {
    fn callsign(&self) -> String {
        Ends::callsign(self)
    }
    fn grid_locator(&self) -> String {
        Ends::grid_locator(self)
    }
    fn operating_strategies(&self) -> Vec<k::settings::OperatingStrategy> {
        vec![self.0.strategy.clone().to()]
    }
    fn contests(&self) -> Vec<k::settings::Contest> {
        self.0.contest.clone().into_iter().map(To::to).collect()
    }
    fn selected_contest(&self) -> Option<k::settings::Contest> {
        self.0.contest.clone().to()
    }
    fn contest_selected_at(&self) -> Option<String> {
        self.0.settings.values(|v| v.contest_selected_at.clone())
    }
    fn most_wanted_list_in_use(&self) -> Option<k::settings::MostWantedList> {
        None
    }
    fn country_file_in_use(&self) -> Arc<k::settings::CountryFile> {
        Arc::clone(&self.0.country_file)
    }
    fn wanted_list(&self) -> Vec<k::settings::WantedEntry> {
        self.0.wanted.clone()
    }
    fn shack_continent(&self) -> Option<k::settings::Continent> {
        None
    }
    fn cq_words(&self) -> Vec<String> {
        self.0.settings.values(|v| v.cq_words.clone())
    }
    fn display_settings(&self) -> k::settings::DisplaySettings {
        self.0.settings.values(|v| v.display_settings).to()
    }
    /// The entry stays in the list: a wanted station that was worked is in its retry pause for the
    /// rest of a course.
    fn wanted_worked(&mut self, _: k::settings::WantedWorked) {}
}

impl k::BandPictureSeam for Ends {
    fn receive_ready(&self) -> bool {
        self.0.receive_ready.get()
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

impl k::WorkedBeforeSeam for Ends {
    fn records(&self) -> Arc<Vec<ShackLogRecord>> {
        Arc::clone(&self.0.records.borrow())
    }
}

impl k::StationSeam for Ends {
    fn selected_strategy(&self) -> k::settings::OperatingStrategy {
        self.0.own(|own| own.selected_strategy.clone()).to()
    }
    fn band(&self) -> Option<String> {
        self.0.own(|own| own.band.clone())
    }
    fn operating_mode(&self) -> k::settings::OperatingMode {
        self.0.own(|own| own.operating_mode).to()
    }
    fn auto_on(&self) -> bool {
        self.0.own(|own| own.auto_on)
    }
    fn other_callsign(&self) -> Option<String> {
        self.other()
    }
    fn activity_in_force(&self) -> k::qso::Activity {
        self.0.own(|own| own.activity_in_force).to()
    }
    fn kept_callsigns(&self) -> Vec<k::qso::KeptCallsign> {
        let kept = self.0.read_qso(QSO::kept_callsigns).into_iter();
        kept.map(|kept| k::qso::KeptCallsign {
            callsign: kept.callsign,
            was_logged: kept.was_logged,
            answers: kept.answers,
        })
        .collect()
    }
    fn callsign_callable(&self, other_callsign: &str) -> bool {
        let activity = self.0.own(|own| own.activity_in_force);
        callsign_callable(activity, &Ends::callsign(self), other_callsign)
    }
}

impl k::AutoSeam for Ends {
    fn ranked_list(&mut self, ranked_list: RankedList) {
        self.0.step(|station| {
            station.at_manual_selector(|manual| manual.ranked_list(&ranked_list));
            station.at_auto(|auto| auto.ranked_list(ranked_list));
        });
    }
}

impl k::BandActivitySeam for Ends {
    fn ranked_list(&mut self, ranked_list: RankedList) {
        self.0.shown.borrow_mut().push(ranked_list);
    }
    fn ranked_message(&mut self, _: RankedMessage) {}
}

impl k::RxFrequencySeam for Ends {
    fn ranked_message(&mut self, _: RankedMessage) {}
}

// Auto.

impl wsjt_rust_auto::QsoSeam for Ends {
    /// Each station Auto calls is that of the top line of the list Band Activity was given last.
    fn call_station(&mut self, received_message: k::band_picture::DecodedMessage) {
        let shown = self.0.shown.borrow();
        let list = shown.last().expect("a list before Auto calls");
        let top = list.ranked_messages.first().expect("a top line");
        assert!(top.rank.is_some(), "the top line has a rank: {top:?}");
        assert_eq!(received_message, top.decoded_message, "Auto's CallStation");
        drop(shown);
        let refused = Ends::call_station(self, &received_message);
        assert_eq!(refused, None, "Auto's CallStation begins");
    }
    fn start_cq(&mut self, start_cq: StartCQ) {
        self.0.call_qso(|qso| qso.start_cq(start_cq));
    }
    fn halt_qso(&mut self, halt_qso: HaltQSO) {
        self.halt(halt_qso);
    }
    fn qso_active(&self) -> bool {
        self.in_progress()
    }
    fn other_callsign(&self) -> Option<String> {
        self.other()
    }
    fn message_to_send(&self) -> Option<String> {
        self.message()
    }
    fn busy_with(&self) -> Option<String> {
        self.busy()
    }
    fn qso_exchange_rcvd(&self) -> Option<QSOExchange> {
        self.0.read_qso(|qso| qso.qso_exchange_rcvd().cloned())
    }
}

impl wsjt_rust_auto::SettingsSeam for Ends {
    fn operating_strategies(&self) -> Vec<OperatingStrategy> {
        vec![self.0.strategy.clone()]
    }
    fn contests(&self) -> Vec<Contest> {
        self.0.contest.clone().into_iter().collect()
    }
    fn selected_contest(&self) -> Option<Contest> {
        self.0.contest.clone()
    }
    fn callsign(&self) -> String {
        Ends::callsign(self)
    }
    fn grid_locator(&self) -> String {
        Ends::grid_locator(self)
    }
}

impl wsjt_rust_auto::ReceiveSeam for Ends {
    fn receive_ready(&self) -> bool {
        self.0.receive_ready.get()
    }
    fn free_slot_status(&self) -> Option<FreeSlotStatus> {
        None
    }
}

impl wsjt_rust_auto::TransmitSeam for Ends {
    fn tx_offset_hz(&self) -> f64 {
        self.0.tx_offset_hz.get()
    }
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        self.0.tx_offset_hz.set(set_tx_offset.frequency_hz);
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
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.0.own(|own| own.last_transmission_start_ms)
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

// The manual selector.

impl wsjt_rust_manualselector::QsoSeam for Ends {
    fn call_station(
        &mut self,
        received_message: k::band_picture::DecodedMessage,
    ) -> Option<StartRefused> {
        Ends::call_station(self, &received_message)
    }
    fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused> {
        self.0.call_qso(|qso| qso.start_cq(start_cq))
    }
    fn halt_qso(&mut self, halt_qso: HaltQSO) {
        self.halt(halt_qso);
    }
    fn qso_active(&self) -> bool {
        self.in_progress()
    }
    fn other_callsign(&self) -> Option<String> {
        self.other()
    }
    fn message_to_send(&self) -> Option<String> {
        self.message()
    }
    fn busy_with(&self) -> Option<String> {
        self.busy()
    }
}

impl wsjt_rust_manualselector::SettingsSeam for Ends {
    fn selected_contest(&self) -> Option<Contest> {
        self.0.contest.clone()
    }
    fn callsign(&self) -> String {
        Ends::callsign(self)
    }
}

impl wsjt_rust_manualselector::StationSeam for Ends {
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
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.0.own(|own| own.last_transmission_start_ms)
    }
    fn receive_ready(&self) -> bool {
        self.0.receive_ready.get()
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

impl wsjt_rust_manualselector::ManualChoiceSeam for Ends {
    fn start_refused(&mut self, start_refused: StartRefused) {
        self.0.start_refused.borrow_mut().push(start_refused.reason);
    }
}

impl wsjt_rust_manualselector::ManualCQSeam for Ends {
    fn start_refused(&mut self, start_refused: StartRefused) {
        self.0.start_refused.borrow_mut().push(start_refused.reason);
    }
}

// The station.

enum Selector {
    Auto(Box<Auto>),
    Manual(Box<ManualSelector>),
}

/// The station of a course. It starts at T0 with Auto off, receive ready and no QSO; the other
/// stations transmit in the periods opposite the own parity.
pub struct Station {
    ctx: Rc<Context>,
    own: OwnStation,
    selector: Selector,
    handing_on: bool,
    other_told: Option<String>,
    clock: SharedMs,
    /// The number of the next period, from T0.
    period: i64,
    /// The start of each transmission's period, in ms of UTC, with its text.
    sent: Vec<(i64, String)>,
    _folder: TestFolder,
}

impl Station {
    pub fn start(setup: Setup) -> Self {
        let folder = TestFolder::new();
        let clock = SharedMs::new(T0);
        let shack_time = real::shack_time(clock.clone());
        let settings = RealSettings::start(
            shack_time.clone(),
            folder.path(),
            vec![
                SettingChange::Callsign(OWN.into()),
                SettingChange::GridLocator(OWN_GRID.into()),
            ],
        );
        if let Some(contest) = &setup.contest {
            settings.select_contest(&contest.id);
        }
        let log = shack_log(&shack_time, &settings, &folder);
        let wanted = setup.wanted.map(|pattern| k::settings::WantedEntry {
            pattern: pattern.into(),
            added_utc_ms: T0,
        });
        let ctx = Rc::new(Context {
            country_file: Arc::new(settings.values(|v| v.country_file_in_use.clone()).to()),
            settings,
            strategy: setup.strategy,
            contest: setup.contest,
            wanted: wanted.into_iter().collect(),
            shack_time,
            dial_hz: match setup.mode {
                OperatingMode::Ft8 => 14_074_000.0,
                OperatingMode::Ft4 => 14_080_000.0,
            },
            own: RefCell::default(),
            qso: RefCell::default(),
            ranking: RefCell::default(),
            log: RefCell::new(log),
            records: RefCell::default(),
            receive_ready: Cell::new(true),
            message: RefCell::default(),
            transmit_allowed: Cell::new(false),
            on_air: Cell::new(false),
            tx_offset_hz: Cell::new(TX_HZ),
            heard: RefCell::default(),
            shown: RefCell::default(),
            completed: RefCell::default(),
            start_refused: RefCell::default(),
            steps: RefCell::default(),
            set_by_qso: RefCell::default(),
        });
        let mut own = OwnStation::new(
            StationLetter::A,
            StationSeams {
                receive: Ends::of(&ctx),
                transmit: Ends::of(&ctx),
                qso: Ends::of(&ctx),
                settings: Ends::of(&ctx),
                readers: Ends::of(&ctx),
            },
        );
        let mode = wsjt_rust_ui::SetOperatingMode {
            operating_mode: setup.mode,
        };
        ctx.own.replace(Some(Own::of(&own)));
        ctx.qso.replace(Some(QSO::new(QSOSeams {
            settings: Ends::of(&ctx),
            station: Ends::of(&ctx),
            selector: Ends::of(&ctx),
            transmit: Ends::of(&ctx),
            receive: Ends::of(&ctx),
            shack_log: Ends::of(&ctx),
            shack_time: Ends::of(&ctx),
            fox_verification: Ends::of(&ctx),
            random: Box::new(wsjt_rust_qso::OperatingSystemRandom),
        })));
        own.set_operating_mode(mode).expect("the OperatingMode");
        own.band_changed(Some(BAND.into()));
        ctx.own.replace(Some(Own::of(&own)));
        ctx.ranking.replace(Some(Ranking::new(RankingSeams {
            settings: Ends::of(&ctx),
            band_picture: Ends::of(&ctx),
            worked_before: Ends::of(&ctx),
            station: Ends::of(&ctx),
            auto: Ends::of(&ctx),
            band_activity: Ends::of(&ctx),
            rx_frequency: Ends::of(&ctx),
        })));
        let mut station = Self {
            selector: manual_selector(&ctx),
            ctx,
            own,
            handing_on: false,
            other_told: None,
            clock,
            period: 0,
            sent: Vec::new(),
            _folder: folder,
        };
        station.at_own(OwnStation::run);
        station.settle();
        station
    }

    // The calls of the parts, as station.rs makes them.

    fn at_own(&mut self, call: impl FnOnce(&mut OwnStation)) {
        for set in self.ctx.set_by_qso.take() {
            match set {
                SetByQso::OwnParity(own_parity) => self.own.own_parity_set(own_parity),
                SetByQso::LastTransmissionStartMs(ms) => self.own.last_transmission_start_set(ms),
                SetByQso::PreviousRr73Ms(ms) => self.own.previous_rr73_set(ms),
            }
        }
        call(&mut self.own);
        self.ctx.own.replace(Some(Own::of(&self.own)));
        self.hand_on();
    }

    fn at_qso(&mut self, call: impl FnOnce(&mut QSO)) {
        self.ctx.call_qso(call);
        self.follow_qso();
    }

    fn at_ranking(&mut self, call: impl FnOnce(&mut Ranking)) {
        call(
            self.ctx
                .ranking
                .borrow_mut()
                .as_mut()
                .expect("ranking is made"),
        );
        self.hand_on();
    }

    fn at_auto(&mut self, call: impl FnOnce(&mut Auto)) {
        if let Selector::Auto(auto) = &mut self.selector {
            call(auto);
            self.follow_qso();
        }
    }

    fn at_manual_selector(&mut self, call: impl FnOnce(&mut ManualSelector)) {
        if let Selector::Manual(manual) = &mut self.selector {
            call(manual);
            self.follow_qso();
        }
    }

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

    fn follow_qso(&mut self) {
        let now = self.other();
        let before = std::mem::replace(&mut self.other_told, now.clone());
        if now != before {
            self.ctx.step(|station| {
                station.at_ranking(|ranking| {
                    ranking.station_changed(k::StationAttribute::OtherCallsign);
                });
            });
        }
        self.at_own(OwnStation::run);
    }

    fn own_changed(&mut self, value: StationValue) {
        match value {
            StationValue::OperatingMode => self.at_ranking(|ranking| {
                ranking.station_changed(k::StationAttribute::OperatingMode);
            }),
            StationValue::Band => {
                self.at_ranking(|ranking| ranking.station_changed(k::StationAttribute::Band));
            }
            StationValue::AutoOn => self.auto_changed(),
            // No course changes the others the parts are told of.
            _ => {}
        }
    }

    fn auto_changed(&mut self) {
        self.selector = if self.own.auto_on() {
            Selector::Auto(Box::new(Auto::new(AutoSeams {
                qso: Ends::of(&self.ctx),
                settings: Ends::of(&self.ctx),
                receive: Ends::of(&self.ctx),
                transmit: Ends::of(&self.ctx),
                station: Ends::of(&self.ctx),
            })))
        } else {
            manual_selector(&self.ctx)
        };
        self.follow_qso();
        self.at_ranking(|ranking| ranking.station_changed(k::StationAttribute::AutoOn));
    }

    /// The shack log takes what the station completed, on its own thread in the product, and then
    /// ranking its records.
    fn settle(&mut self) {
        loop {
            let completed = self.ctx.completed.borrow_mut().pop_front();
            let Some(completed) = completed else { break };
            self.ctx
                .log
                .borrow_mut()
                .completed_qso("A".into(), completed);
            let records = self.ctx.log.borrow().records().to_vec();
            self.ctx.records.replace(Arc::new(records));
            self.at_ranking(Ranking::worked_before_changed);
        }
    }

    // What happens.

    fn period_ms(&self) -> i64 {
        match self.own.operating_mode() {
            OperatingMode::Ft8 => operating_mode_figures::FT8_PERIOD_MS,
            OperatingMode::Ft4 => operating_mode_figures::FT4_PERIOD_MS,
        }
    }

    fn next_is_own(&self) -> bool {
        let parity = match self.period % 2 {
            0 => PeriodParity::Even,
            _ => PeriodParity::Odd,
        };
        parity == self.own.own_parity()
    }

    /// The next period, in which the station decodes these messages, in this order.
    #[track_caller]
    pub fn period(&mut self, heard: Vec<b::DecodedMessage>) {
        let start = T0 + self.period * self.period_ms();
        let own = self.next_is_own();
        self.period += 1;
        self.clock.set(start);
        self.at_qso(QSO::run);
        let message = self.ctx.message.borrow().clone();
        let message = message.filter(|_| own && self.ctx.transmit_allowed.get());
        if let Some(content) = message {
            assert!(heard.is_empty(), "inconclusive: it transmits {content:?}");
            self.clock.set(start + 500);
            self.sent.push((start, content.clone()));
            self.ctx.on_air.set(true);
            self.at_own(OwnStation::run);
            let sent_message = Message {
                content,
                frequency_hz: self.ctx.tx_offset_hz.get(),
                period_start_ms: start,
                snr_db: None,
            };
            self.at_qso(|qso| qso.transmission_started(TransmissionStarted { sent_message }));
            self.at_manual_selector(ManualSelector::transmission_started);
            self.settle();
        }
        self.clock.set(start + self.period_ms() - 500);
        self.ctx.on_air.set(false);
        self.at_own(OwnStation::run);
        self.at_qso(QSO::run);
        if self.ctx.receive_ready.get() {
            self.decode(start, heard);
        }
        self.settle();
    }

    fn decode(&mut self, period_start_ms: i64, heard: Vec<b::DecodedMessage>) {
        let first_number = self.ctx.heard.borrow().len() as u32;
        let mut next_number = first_number;
        for mut message in heard {
            message.period_start_ms = period_start_ms;
            message.message_number = next_number;
            next_number += 1;
            self.ctx.heard.borrow_mut().push(message.clone());
            self.at_qso(|qso| qso.decoded_message(message.clone()));
            self.at_ranking(|ranking| ranking.decoded_message(message.to()));
        }
        let sent = self.sent.last();
        let period_decoded = b::PeriodDecoded {
            period_start_ms,
            first_number,
            next_number,
            complete: true,
            transmit_period: sent.is_some_and(|(start, _)| *start == period_start_ms),
            decoded_late: false,
        };
        self.at_qso(|qso| qso.period_decoded(period_decoded));
        self.at_ranking(|ranking| ranking.period_decoded(period_decoded.to()));
    }

    /// The next period of the other stations, in which the station decodes these messages, after
    /// the own one before it; what went on the air meanwhile.
    #[track_caller]
    pub fn round(&mut self, heard: Vec<b::DecodedMessage>) -> Option<String> {
        let before = self.sent.len();
        if self.next_is_own() {
            self.period(Vec::new());
        }
        self.period(heard);
        let sent = &self.sent[before..];
        assert!(sent.len() <= 1, "one transmission in a round: {sent:?}");
        sent.first().map(|(_, text)| text.clone())
    }

    pub fn auto(&mut self, on: bool) {
        self.at_own(|own| own.set_auto(SetAuto { on }));
        self.settle();
    }

    /// The operator double-clicks this message, as Band Activity was given it last; the
    /// StartRefused that answers him.
    #[track_caller]
    pub fn double_click(&mut self, content: &str) -> Option<StartRefusal> {
        let shown = self.ctx.shown.borrow();
        let messages = shown.iter().rev().flat_map(|list| &list.ranked_messages);
        let mut chosen = messages.filter(|m| m.decoded_message.content == content);
        let ranked_message = chosen.next().expect("a row of Band Activity").clone();
        drop(shown);
        let station_chosen = StationChosen { ranked_message };
        self.at_manual_selector(|manual| manual.station_chosen(station_chosen));
        self.settle();
        self.answered()
    }

    pub fn start_cq(&mut self) -> Option<StartRefusal> {
        self.at_manual_selector(|manual| manual.start_cq(StartCQ));
        self.settle();
        self.answered()
    }

    fn answered(&self) -> Option<StartRefusal> {
        let answers = self.ctx.start_refused.take();
        assert!(answers.len() <= 1, "one answer to a choice: {answers:?}");
        answers.first().copied()
    }

    /// The operator's Halt QSO.
    pub fn halt_qso(&mut self) {
        self.at_qso(|qso| qso.halt_qso(HaltQSO));
        self.settle();
    }

    pub fn emergency_halt(&mut self) {
        self.at_own(|own| own.emergency_halt(HaltCause::OperatorAsked));
        self.settle();
    }

    pub fn receive_ready(&mut self, receive_ready: bool) {
        self.ctx.receive_ready.set(receive_ready);
        self.at_ranking(|ranking| {
            ranking.band_picture_changed(k::BandPictureAttribute::ReceiveReady);
        });
        self.at_auto(Auto::receive_ready_changed);
        self.at_manual_selector(|manual| {
            manual.station_changed(wsjt_rust_manualselector::StationAttribute::ReceiveReady);
        });
        self.at_own(OwnStation::run);
        self.settle();
    }

    // What is seen.

    /// messageToSend.
    pub fn message(&self) -> Option<String> {
        self.ctx
            .read_qso(|qso| qso.message_to_send().map(str::to_owned))
    }

    /// otherCallsign.
    pub fn other(&self) -> Option<String> {
        self.ctx
            .read_qso(|qso| qso.a_priori_context().other_callsign)
    }

    /// The text of each entry of the dialogue.
    pub fn dialogue(&self) -> Vec<String> {
        self.ctx.read_qso(|qso| {
            let entries = qso.dialogue().iter();
            entries.map(|entry| entry.text.clone()).collect()
        })
    }

    /// The start of the period in which this text went on the air first, in ms of UTC.
    #[track_caller]
    pub fn first_sent(&self, text: &str) -> i64 {
        let found = self.sent.iter().find(|(_, sent)| sent == text);
        found.expect("a text that was sent").0
    }

    pub fn left(&self) -> Option<Leaving> {
        match &self.selector {
            Selector::Auto(auto) => auto.left().cloned(),
            Selector::Manual(manual) => manual.left().cloned(),
        }
    }

    /// The top line of the list Band Activity was given last.
    #[track_caller]
    pub fn top_line(&self) -> RankedMessage {
        let shown = self.ctx.shown.borrow();
        let list = shown.last().expect("a list");
        list.ranked_messages.first().expect("a top line").clone()
    }

    /// The row of this message as Band Activity was given it last.
    #[track_caller]
    pub fn row(&self, content: &str) -> RankedMessage {
        let shown = self.ctx.shown.borrow();
        let messages = shown.iter().rev().flat_map(|list| &list.ranked_messages);
        let mut found = messages.filter(|m| m.decoded_message.content == content);
        found.next().expect("a row of Band Activity").clone()
    }

    /// The records of the shack log.
    pub fn records(&self) -> Vec<ShackLogRecord> {
        self.ctx.log.borrow().records().to_vec()
    }

    /// The callsigns of the records of the shack log, in the order of logging.
    pub fn logged(&self) -> Vec<String> {
        self.records().into_iter().map(|r| r.call).collect()
    }
}

impl Drop for Station {
    /// Drops the parts, which the ends they hold would keep.
    fn drop(&mut self) {
        drop((self.ctx.qso.take(), self.ctx.ranking.take()));
        self.ctx.steps.take();
    }
}

fn manual_selector(ctx: &Rc<Context>) -> Selector {
    Selector::Manual(Box::new(ManualSelector::new(ManualSelectorSeams {
        qso: Ends::of(ctx),
        manual_choice: Ends::of(ctx),
        rx_frequency_choice: Ends::of(ctx),
        manual_cq: Ends::of(ctx),
        settings: Ends::of(ctx),
        station: Ends::of(ctx),
    })))
}

/// The keys of the courses: he is left after `calls` calls, nobody is left for a station that calls,
/// and no CQ is called when idle.
pub fn auto_keys(calls: i64) -> s::AutoKeys {
    s::AutoKeys {
        leave_mode: s::LeaveMode::Calls,
        leave_calls: Some(calls),
        leave_calls_heard: Some(calls),
        gone_minutes: None,
        tx_changes: None,
        move_every_heard: 0,
        move_every_not_heard: 0,
        move_every_no_reports: 0,
        cq_when_idle: false,
        cq_wait_periods: 0,
        retry_minutes: 10,
        cq_quiet_periods: 0,
        cq_calls: 10,
        leave_for_calling_stations: false,
    }
}

/// Default with these keys.
pub fn strategy(auto_keys: s::AutoKeys) -> OperatingStrategy {
    let mut strategy = s::builtin_operating_strategies().remove(0);
    strategy.auto_keys = auto_keys;
    strategy
}

/// An FT8 station under this strategy, without a contest and without a wanted station.
pub fn station(strategy: OperatingStrategy) -> Station {
    Station::start(Setup {
        mode: OperatingMode::Ft8,
        strategy,
        contest: None,
        wanted: None,
    })
}

/// The three LeaveModes for a station that has answered and then repeats its message without end:
/// the keys, the own transmissions of the message that stays the same until he is left, and the
/// LeaveReason.
pub fn leave_modes() -> [(s::AutoKeys, usize, wsjt_rust_auto::LeaveReason); 3] {
    use wsjt_rust_auto::LeaveReason;
    let (calls, minutes, changes, every) = (3, 2, 1, 2);
    let base = auto_keys(calls);
    let until_logged = s::AutoKeys {
        leave_mode: s::LeaveMode::UntilLogged,
        leave_calls: None,
        leave_calls_heard: None,
        gone_minutes: Some(minutes),
        ..base
    };
    let contest = s::AutoKeys {
        leave_mode: s::LeaveMode::Contest,
        leave_calls: None,
        leave_calls_heard: None,
        tx_changes: Some(changes),
        move_every_heard: every,
        move_every_not_heard: every,
        move_every_no_reports: every,
        ..base
    };
    let round_ms = 2 * operating_mode_figures::FT8_PERIOD_MS;
    [
        (base, calls as usize, LeaveReason::Repetitions),
        (
            until_logged,
            (minutes * 60_000 / round_ms) as usize,
            LeaveReason::Gone,
        ),
        // A change point at every `every` calls; at the one after the last change he is left.
        (
            contest,
            ((changes + 1) * every) as usize,
            LeaveReason::TxChangesUsed,
        ),
    ]
}
