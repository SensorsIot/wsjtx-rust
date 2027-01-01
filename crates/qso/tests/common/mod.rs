//! What the tests of the part QSO share: the Bench, which runs the part with the real settings,
//! the real ShackTime, the real Receive and the real ShackLog, wired as
//! docs/sysml/shack/Shack.sysml connects them.
//!
//! TestFakes stand at the PC clock, the PC's random source, the Fox verifier, and at the parts
//! that stand above the QSO: the station and its selector. Transmit is a recorder too: this crate
//! does not depend on it. The tests can supply a free slot status without
//! audio. All write to one record, so the order of all calls is visible.
//! As the band picture does, the Bench gives the QSO each
//! period's PeriodDecoded after that period's decoded messages, also of a period without one.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

#[path = "../../../transmit/tests/common/around_receive.rs"]
mod around_receive;
pub mod below;
#[path = "../../../shacklog/tests/support/folder.rs"]
pub mod folder;
pub mod messages;
#[path = "../../../shacklog/tests/support/real.rs"]
pub mod real;
#[path = "../../../shacklog/tests/support/real_port.rs"]
mod real_port;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wsjt_rust_bandpicture::{DecodedMessage, PeriodDecoded};
use wsjt_rust_qso::*;
use wsjt_rust_ranking::{RankedList, RankedMessage};
use wsjt_rust_receive as rx;
use wsjt_rust_settings::{
    builtin_operating_strategies, AnswerCallers, Contest, OperatingModeProperties,
    OperatingStrategy, SettingChange, ShackSettings,
};
use wsjt_rust_shacklog::ShackLog;
use wsjt_rust_shacktime as sh;

use folder::TestFolder;
use real::RealSettings;

pub use messages::*;
pub use real::SharedMs;
pub use wsjt_rust_qso::Activity;
pub use wsjt_rust_qso::PeriodParity::{Even, Odd};
pub use wsjt_rust_settings::OperatingMode::{self, Ft4, Ft8};

/// The start of an even period in FT8 and in FT4, and of a minute, in ms since the Unix epoch.
pub const T0: i64 = 1_755_000_000_000;
pub const OWN: &str = "HB9BLA";
pub const OWN_GRID: &str = "JN47PN";
pub const HIS: &str = "K1ABC";
/// A third station.
pub const OTHER: &str = "W9XYZ";
/// The Tx offset before any move.
pub const TX_HZ: f64 = 1700.0;
pub const DIAL_HZ: f64 = 14_074_000.0;

/// One call the QSO made, in the order of all of them.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    /// messageToSend with endPending and otherCallsign.
    Message(Option<String>, bool, Option<String>),
    OwnParity(PeriodParity),
    SetTxOffset(f64),
    SetRxOffset(f64),
    SerialSent(i64),
    Completed(Box<CompletedQSO>),
    InLogAlready(QSOInLogAlready),
    Ended(QSOEnded),
    Query(String, FoxVerificationQuery),
}

pub fn message_call(text: &str, to: Option<&str>) -> Call {
    Call::Message(Some(text.into()), false, to.map(String::from))
}

/// What the station, the radio and transmit give the QSO.
#[derive(Debug, Clone)]
pub struct Values {
    pub mode: OperatingMode,
    /// The entry of an OperatingMode the program does not have, which the QSO is given in place of
    /// that of `mode`. Receive cannot decode it and stays in `mode`.
    pub invented_mode: Option<&'static OperatingModeProperties>,
    pub activity: Activity,
    pub qso_exchange: Option<String>,
    pub strategy: OperatingStrategy,
    /// The contest selected; without one the settings say which.
    pub contest: Option<Contest>,
    /// Not of the real settings, which the courses of a thread share.
    pub answer_callers: AnswerCallers,
    pub receive_ready: bool,
    pub auto_on: bool,
    /// emergencyHaltCause is present: from an emergency halt until a QSO or a CQ begins.
    pub emergency_halted: bool,
    pub own_parity: PeriodParity,
    pub last_transmission_start_ms: Option<i64>,
    pub previous_rr73_ms: Option<i64>,
    pub fox_verified_minute_ms: Option<i64>,
    pub tx_offset_hz: f64,
    pub dial_hz: f64,
    pub free_slots: Option<rx::FreeSlotStatus>,
    /// heardBy, the stations that hear the shack; none while no PSK spots are in use.
    pub heard_by: Option<Vec<String>>,
}

impl Values {
    /// The entry of the OperatingMode the QSO is given.
    pub fn operating_mode(&self) -> &'static OperatingModeProperties {
        self.invented_mode.unwrap_or_else(|| self.mode.properties())
    }
}

/// The shack before the QSO starts.
pub struct Start {
    pub values: Values,
    /// The operator's values.
    pub settings: Vec<SettingChange>,
}

#[derive(Clone)]
struct Around {
    calls: Rc<RefCell<Vec<Call>>>,
    finished: Rc<RefCell<Vec<QSOFinished>>>,
    values: Rc<RefCell<Values>>,
    settings: Rc<RealSettings>,
    shack_time: Rc<RefCell<sh::ShackTime>>,
    receive: Rc<RefCell<rx::Receive>>,
    log: Rc<RefCell<ShackLog>>,
    context_told: Rc<Cell<bool>>,
    random: Rc<Cell<u64>>,
}

impl Around {
    fn push(&self, call: Call) {
        self.calls.borrow_mut().push(call);
    }
}

impl SettingsSeam for Around {
    fn callsign(&self) -> String {
        self.settings.values(|v| v.callsign.clone())
    }
    fn grid_locator(&self) -> String {
        self.settings.values(|v| v.grid_locator.clone())
    }
    fn operator_callsign(&self) -> Option<String> {
        self.settings.values(|v| v.operator_callsign.clone())
    }
    fn qso_comment(&self) -> Option<String> {
        self.settings.values(|v| v.qso_comment.clone())
    }
<<<<<<< HEAD
=======
    fn hold_tx(&self) -> bool {
        self.settings.values(|v| v.hold_tx)
    }
    fn answer_callers(&self) -> AnswerCallers {
        self.values.borrow().answer_callers
    }
>>>>>>> 054f4c937df71ec89a59fee492a90585ea5e50ad
    fn fox_verification_url(&self) -> String {
        self.settings.values(|v| v.fox_verification_url.clone())
    }
    fn selected_contest(&self) -> Option<Contest> {
        let of_the_test = self.values.borrow().contest.clone();
        of_the_test.or_else(|| self.settings.values(|v| v.selected_contest.clone()))
    }
    fn contest_selected_at(&self) -> Option<String> {
        self.settings.values(|v| v.contest_selected_at.clone())
    }
}

impl StationSeam for Around {
    fn operating_mode(&self) -> &'static OperatingModeProperties {
        self.values.borrow().operating_mode()
    }
    fn activity_in_force(&self) -> Activity {
        self.values.borrow().activity
    }
    fn qso_exchange(&self) -> Option<String> {
        self.values.borrow().qso_exchange.clone()
    }
    fn selected_strategy(&self) -> OperatingStrategy {
        self.values.borrow().strategy.clone()
    }
    fn receive_ready(&self) -> bool {
        self.values.borrow().receive_ready
    }
    fn auto_on(&self) -> bool {
        self.values.borrow().auto_on
    }
    fn emergency_halted(&self) -> bool {
        self.values.borrow().emergency_halted
    }
    fn psk_spots_in_use(&self) -> bool {
        self.values.borrow().heard_by.is_some()
    }
    fn heard_by(&self) -> Vec<String> {
        self.values.borrow().heard_by.clone().unwrap_or_default()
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
        self.values.borrow().own_parity
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.values.borrow().last_transmission_start_ms
    }
    fn previous_rr73_ms(&self) -> Option<i64> {
        self.values.borrow().previous_rr73_ms
    }
    fn fox_verified_minute_ms(&self) -> Option<i64> {
        self.values.borrow().fox_verified_minute_ms
    }
    fn set_own_parity(&mut self, own_parity: PeriodParity) {
        self.values.borrow_mut().own_parity = own_parity;
    }
    fn set_last_transmission_start_ms(&mut self, last_transmission_start_ms: i64) {
        self.values.borrow_mut().last_transmission_start_ms = Some(last_transmission_start_ms);
    }
    fn set_previous_rr73_ms(&mut self, previous_rr73_ms: i64) {
        self.values.borrow_mut().previous_rr73_ms = Some(previous_rr73_ms);
    }
    fn set_fox_verified_minute_ms(&mut self, fox_verified_minute_ms: Option<i64>) {
        self.values.borrow_mut().fox_verified_minute_ms = fox_verified_minute_ms;
    }
}

impl SelectorSeam for Around {
    fn qso_ended(&mut self, qso_ended: QSOEnded) {
        self.push(Call::Ended(qso_ended));
    }
}

impl TransmitSeam for Around {
    fn message_to_send_changed(
        &mut self,
        message: Option<String>,
        end_pending: bool,
        other: Option<String>,
    ) {
        self.push(Call::Message(message, end_pending, other));
    }
    fn own_parity_changed(&mut self, own_parity: PeriodParity) {
        self.push(Call::OwnParity(own_parity));
    }
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        self.push(Call::SetTxOffset(set_tx_offset.frequency_hz));
    }
    fn tx_offset_hz(&self) -> f64 {
        self.values.borrow().tx_offset_hz
    }
    /// The recorder takes every Tx offset.
    fn tx_offset_range_hz(&self) -> std::ops::RangeInclusive<f64> {
        0.0..=f64::MAX
    }
}

impl ReceiveSeam for Around {
    fn slice_live(&self) -> bool {
        true
    }
    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        self.receive.borrow().actual_dial_frequency_hz()
    }
    fn rx_offset_hz(&self) -> i64 {
        self.receive.borrow().rx_offset_hz()
    }
    fn free_slot_status(&self) -> Option<rx::FreeSlotStatus> {
        self.values.borrow().free_slots.clone()
    }
    fn set_rx_offset(&mut self, set_rx_offset: rx::SetRxOffset) {
        self.push(Call::SetRxOffset(set_rx_offset.frequency_hz));
    }
    fn a_priori_context_changed(&mut self) {
        self.context_told.set(true);
    }
}

impl ShackLogSeam for Around {
    fn next_contest_serial(&self) -> i64 {
        self.log.borrow().next_contest_serial()
    }
    fn station_logged_last(&self) -> Option<StationLoggedLast> {
        self.log.borrow().station_logged_last().cloned()
    }
    fn contest_serial_sent(&mut self, contest_serial_sent: ContestSerialSent) {
        self.push(Call::SerialSent(contest_serial_sent.serial));
    }
    fn completed_qso(&mut self, completed_qso: CompletedQSO) {
        self.push(Call::Completed(Box::new(completed_qso)));
    }
}

impl ControlsSeam for Around {
    fn qso_in_log_already(&mut self, qso_in_log_already: QSOInLogAlready) {
        self.push(Call::InLogAlready(qso_in_log_already));
    }
}

impl ShackTimeSeam for Around {
    fn current_time(&self) -> sh::CurrentTimeMs {
        self.shack_time.borrow().read_shack_time()
    }
}

impl FoxVerificationSeam for Around {
    fn query(&mut self, url: &str, query: FoxVerificationQuery) {
        self.push(Call::Query(url.into(), query));
    }
    fn answers(&mut self) -> Vec<FoxVerificationAnswer> {
        Vec::new()
    }
}

impl RandomSeam for Around {
    /// SplitMix64, whose values are equally likely.
    fn random_u64(&mut self) -> u64 {
        let state = self.random.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
        self.random.set(state);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

impl JournalSeam for Around {
    fn qso_finished(&mut self, qso_finished: QSOFinished) {
        self.finished.borrow_mut().push(qso_finished);
    }
    fn cq_answered(&mut self, _: CQAnswered) {}
}

/// A state of an active QSO, with the step of its aPrioriContext.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Replying = 1,
    SignalReport,
    RogerSignalReport,
    Rogers,
    Signoff,
}

impl State {
    pub const WITH_A_STATION: [State; 5] = [
        State::Replying,
        State::SignalReport,
        State::RogerSignalReport,
        State::Rogers,
        State::Signoff,
    ];

    pub fn step(self) -> u8 {
        self as u8
    }

    /// The message of HIS whose CallStation starts the QSO in this state, without an activity; for
    /// signoff the one that starts its exchange, which goes on to his RR73.
    pub fn start_message(self) -> DecodedMessage {
        match self {
            State::Replying => his_cq(),
            State::SignalReport => to_me("FN42"),
            State::RogerSignalReport | State::Signoff => to_me("-12"),
            State::Rogers => to_me("R-12"),
        }
    }
}

/// The QSO with its neighbours. Times are ms after T0; it starts at T0, with no QSO active.
pub struct Bench {
    pub qso: QSO,
    calls: Rc<RefCell<Vec<Call>>>,
    /// The ends given for the journal, in order.
    pub finished: Rc<RefCell<Vec<QSOFinished>>>,
    /// The calls already handed on.
    handed_on: usize,
    pub values: Rc<RefCell<Values>>,
    pub settings: Rc<RealSettings>,
    receive: Rc<RefCell<rx::Receive>>,
    context: Rc<RefCell<rx::APrioriContext>>,
    context_told: Rc<Cell<bool>>,
    pub log: Rc<RefCell<ShackLog>>,
    /// The latest messageToSend, endPending and otherCallsign transmit was given.
    given: (Option<String>, bool, Option<String>),
    clock: SharedMs,
    passed: SharedMs,
    messages: u32,
    /// The period of the latest message given and the number of its first.
    open: Option<(i64, u32)>,
    /// The end of the latest period whose PeriodDecoded has come.
    decoded_to: i64,
    /// The longest time that passes between two calls of `run`: RUN_INTERVAL_MS, unless the test
    /// has nothing that comes from the passing of time alone and sets more.
    pub longest_step_ms: i64,
    _folder: TestFolder,
}

impl Bench {
    /// FT8 without an activity, Auto off.
    pub fn new() -> Bench {
        Bench::with(|_| {})
    }

    pub fn ft4() -> Bench {
        Bench::with(|s| s.values.mode = Ft4)
    }

    /// The same under this activity.
    pub fn under(activity: Activity) -> Bench {
        Bench::with(|s| s.values.activity = activity)
    }

    /// The same under fieldDay or rtty with this QSO exchange.
    pub fn exchanging(activity: Activity, qso_exchange: &str) -> Bench {
        Bench::with(|s| {
            s.values.activity = activity;
            s.values.qso_exchange = Some(qso_exchange.into());
        })
    }

    /// The shack as `change` makes it before the QSO starts.
    pub fn with(change: impl FnOnce(&mut Start)) -> Bench {
        Bench::on(None, change)
    }

    /// The same. `running`: the settings of an earlier Bench, for a test that alters none; they
    /// stay as they are, and `settings` of the Start has no effect.
    pub fn on(running: Option<Rc<RealSettings>>, change: impl FnOnce(&mut Start)) -> Bench {
        // Default, but with the calls going on while the station called works another one: a test of
        // that setting switches it on.
        let mut strategy = builtin_operating_strategies().remove(0);
        strategy.auto_keys.leave_when_working_another = false;
        let mut start = Start {
            values: Values {
                mode: Ft8,
                invented_mode: None,
                activity: Activity::None,
                qso_exchange: None,
                strategy,
                contest: None,
                answer_callers: ShackSettings::ANSWER_CALLERS,
                receive_ready: true,
                auto_on: false,
                emergency_halted: false,
                own_parity: Odd,
                last_transmission_start_ms: None,
                previous_rr73_ms: None,
                fox_verified_minute_ms: None,
                tx_offset_hz: TX_HZ,
                dial_hz: DIAL_HZ,
                free_slots: None,
                heard_by: None,
            },
            settings: vec![
                SettingChange::Callsign(OWN.into()),
                SettingChange::GridLocator(OWN_GRID.into()),
            ],
        };
        change(&mut start);
        let folder = TestFolder::new();
        let clock = SharedMs::new(T0);
        let passed = SharedMs::new(5_000_000);
        let shack_time = real::shack_time(clock.clone());
        let settings = running.unwrap_or_else(|| {
            RealSettings::start(shack_time.clone(), folder.path(), start.settings)
        });
        let values = Rc::new(RefCell::new(start.values));
        let context = Rc::new(RefCell::new(rx::APrioriContext {
            other_callsign: None,
            other_grid: None,
            step: 0,
            qso_active: false,
        }));
        let receive = below::receive(&shack_time, &settings, &values, &context, &passed);
        let log = below::shack_log(&shack_time, &settings, &folder);
        let around = Around {
            calls: Rc::default(),
            finished: Rc::default(),
            values: values.clone(),
            settings: settings.clone(),
            shack_time,
            receive: Rc::new(RefCell::new(receive)),
            log: Rc::new(RefCell::new(log)),
            context_told: Rc::default(),
            random: Rc::new(Cell::new(1)),
        };
        let qso = QSO::new(QSOSeams {
            settings: Box::new(around.clone()),
            station: Box::new(around.clone()),
            selector: Box::new(around.clone()),
            transmit: Box::new(around.clone()),
            receive: Box::new(around.clone()),
            shack_log: Box::new(around.clone()),
            controls: Box::new(around.clone()),
            shack_time: Box::new(around.clone()),
            fox_verification: Box::new(around.clone()),
            random: Box::new(around.clone()),
            journal: Box::new(around.clone()),
        });
        let mut bench = Bench {
            qso,
            calls: around.calls,
            finished: around.finished,
            handed_on: 0,
            values,
            settings,
            receive: around.receive,
            context,
            context_told: around.context_told,
            log: around.log,
            given: (None, false, None),
            clock,
            passed,
            messages: 0,
            open: None,
            decoded_to: 0,
            longest_step_ms: QSO::RUN_INTERVAL_MS as i64,
            _folder: folder,
        };
        bench.run();
        bench
    }

    /// A QSO with HIS in this state, without an activity. Its message to send has not gone out, and
    /// in signoff it is in the log.
    pub fn in_state(state: State) -> Bench {
        Bench::in_state_with(state, |_| {})
    }

    pub fn in_state_with(state: State, change: impl FnOnce(&mut Start)) -> Bench {
        let mut b = Bench::with(change);
        b.call(state.start_message());
        if state == State::Signoff {
            b.transmit();
            b.hear(to_me("RR73"));
        }
        assert_eq!(b.step(), state.step(), "the QSO of the test: {state:?}");
        assert!(b.active(), "the QSO of the test");
        b.take();
        b
    }

    // -----------------------------------------------------------------------------------------
    // What is told the QSO.

    /// One call of the QSO and its `run`; after each, what it gave is handed on.
    pub fn tell(&mut self, call: impl FnOnce(&mut QSO)) {
        self.only(call);
        self.run();
    }

    pub fn run(&mut self) {
        self.only(QSO::run);
    }

    /// One call of the QSO. What it gave the parts below is then given them, and each value they
    /// were told is the QSO's.
    #[track_caller]
    pub fn only(&mut self, call: impl FnOnce(&mut QSO)) {
        call(&mut self.qso);
        if self.active() {
            self.values.borrow_mut().emergency_halted = false;
        }
        let new: Vec<Call> = self.calls.borrow()[self.handed_on..].to_vec();
        self.handed_on += new.len();
        for call in new {
            match call {
                Call::Message(message, end_pending, other) => {
                    self.given = (message, end_pending, other);
                }
                Call::SetTxOffset(hz) => self.values.borrow_mut().tx_offset_hz = hz.round(),
                Call::SetRxOffset(frequency_hz) => {
                    let item = rx::SetRxOffset { frequency_hz };
                    self.receive.borrow_mut().set_rx_offset_by_qso(item);
                }
                Call::SerialSent(serial) => self.serial_sent(serial),
                Call::Completed(qso) => self.log.borrow_mut().completed_qso("A".into(), *qso),
                Call::OwnParity(_) | Call::InLogAlready(_) | Call::Ended(_) | Call::Query(..) => {}
            }
        }
        let context = self.qso.a_priori_context();
        if *self.context.borrow() != context {
            assert!(self.context_told.get(), "receive is told {context:?}");
            *self.context.borrow_mut() = context;
        }
        if self.context_told.replace(false) {
            self.receive.borrow_mut().a_priori_context_changed();
        }
        let pending = self.qso.end_pending();
        let now = (self.text(), pending, self.other());
        assert_eq!(self.given, now, "transmit has the QSO's message to send");
        // 'CL-111-10': a limit is reached only in an active QSO whose sending it has halted.
        if self.hound_limit_reached() {
            assert!(self.active(), "the limit reached in an active QSO");
            assert_eq!(self.text(), None, "the limit reached halts the sending");
        }
    }

    /// One start and its `run`, with the StartRefused that answers it. What holds at every start
    /// ('CL-111-02'): one refused leaves the QSO, or the CQ it calls, as it is; after one not
    /// refused a QSO or a CQ is active, or an answer waits ('CL-010-42').
    #[track_caller]
    pub fn start(
        &mut self,
        start: impl FnOnce(&mut QSO) -> Option<StartRefused>,
    ) -> Option<StartRefused> {
        let before = (self.qso.a_priori_context(), self.text());
        let mut answer = None;
        self.only(|q| answer = start(q));
        let after = (self.qso.a_priori_context(), self.text());
        match &answer {
            Some(StartRefused { reason }) => {
                assert_eq!(after, before, "{reason:?} begins nothing");
            }
            None => assert!(
                after.0.qso_active,
                "a start that begins nothing has its reason"
            ),
        }
        self.run();
        answer
    }

    /// A station's QSO of the shack has sent this ContestSerial.
    pub fn serial_sent(&self, serial: i64) {
        let mut log = self.log.borrow_mut();
        log.contest_serial_sent(ContestSerialSent { serial });
    }

    #[track_caller]
    pub fn start_cq(&mut self) {
        self.start(|q| q.start_cq(StartCQ));
    }

    pub fn halt(&mut self) {
        self.tell(|q| q.halt_qso(HaltQSO));
    }

    /// An emergency halt: the station has its cause before it halts the QSO ('CL-008-20').
    pub fn emergency_halt(&mut self) {
        self.values.borrow_mut().emergency_halted = true;
        self.halt();
    }

    /// A CallStation with this message, which the station decoded in the next even period.
    pub fn call(&mut self, message: DecodedMessage) {
        let period = self.next_period(Even);
        self.call_of(message, period);
    }

    /// The operator's CallStation with this message of the period that starts at `period`, at its
    /// end; now for a period that has ended.
    pub fn call_of(&mut self, message: DecodedMessage, period: i64) {
        self.to((period + self.period_ms()).max(self.now()));
        self.end_period(period);
        let received_message = self.of_period(message, period);
        self.start(|q| {
            q.call_station(CallStation {
                received_message,
                chosen_by_operator: true,
            })
        });
    }

    /// The CallStation for this waiting caller, with the message he waits with; the reason where it
    /// is refused.
    #[track_caller]
    pub fn call_waiting(
        &mut self,
        callsign: &str,
        chosen_by_operator: bool,
    ) -> Option<StartRefused> {
        let waiting = self.qso.waiting_callers();
        let caller = waiting.into_iter().find(|w| w.callsign == callsign);
        let received_message = caller.expect("he waits").received_message;
        self.start(|q| {
            q.call_station(CallStation {
                received_message,
                chosen_by_operator,
            })
        })
    }

    /// Who waits for an answer, each with the text of the message he waits with.
    pub fn waiting(&self) -> Vec<(String, String)> {
        let waiting = self.qso.waiting_callers().into_iter();
        waiting
            .map(|w| (w.callsign, w.received_message.content))
            .collect()
    }

    /// The station decodes this message in the next period of the parity opposite its own.
    pub fn hear(&mut self, message: DecodedMessage) {
        let parity = match self.values.borrow().own_parity {
            Even => Odd,
            Odd => Even,
        };
        let period = self.next_period(parity);
        self.hear_of(message, period);
    }

    /// The station decodes this message in the period that starts at `period`, its only one; that
    /// period's PeriodDecoded follows.
    pub fn hear_of(&mut self, message: DecodedMessage, period: i64) {
        self.hear_all(period, vec![message]);
    }

    /// The station decodes these messages, in this order, in the period that starts at `period`;
    /// at its end, then its PeriodDecoded.
    pub fn hear_all(&mut self, period: i64, messages: Vec<DecodedMessage>) {
        self.to((period + self.period_ms()).max(self.now()));
        for message in messages {
            self.hear_now(message, period);
        }
        self.end_period(period);
    }

    /// This message of the period that starts at `period`, without a change of the time and
    /// without its PeriodDecoded: that follows by `end_period`, or as time passes its end. Gives
    /// the message as the QSO was given it, with its number.
    pub fn hear_now(&mut self, message: DecodedMessage, period: i64) -> DecodedMessage {
        let message = self.of_period(message, period);
        if !matches!(self.open, Some((open, _)) if open == period) {
            self.open = Some((period, message.message_number));
        }
        self.tell(|q| q.decoded_message(message.clone()));
        message
    }

    /// The PeriodDecoded of the period that starts at `period`, after those of the periods
    /// before it; none that has come comes again.
    pub fn end_period(&mut self, period: i64) {
        let length = self.period_ms();
        while self.decoded_to <= period {
            let start = self.decoded_to;
            self.give_period_decoded(start);
            self.decoded_to = start + length;
        }
    }

    /// The RankedList of the period that starts at `period`, at its end; a late one comes now.
    pub fn list(&mut self, period: i64, complete: bool, ranked_messages: Vec<RankedMessage>) {
        self.to((period + self.period_ms()).max(self.now()));
        self.end_period(period);
        let list = RankedList {
            period_decoded: wsjt_rust_ranking::receive::PeriodDecoded {
                period_start_ms: T0 + period,
                first_number: 0,
                next_number: 0,
                complete,
                transmit_period: false,
                decoded_late: false,
            },
            ranked_messages,
            off_band: false,
            tally: None,
        };
        self.tell(|q| q.ranked_list(&list));
    }

    /// The PeriodDecoded of every period that ended before now.
    fn periods_ended(&mut self) {
        let length = self.period_ms();
        while self.decoded_to + length < self.now() {
            let start = self.decoded_to;
            self.give_period_decoded(start);
            self.decoded_to = start + length;
        }
    }

    fn give_period_decoded(&mut self, start: i64) {
        let first_number = match self.open {
            Some((open, first)) if open == start => first,
            _ => self.messages,
        };
        let own = self.values.borrow().own_parity;
        let even = (start / self.period_ms()) % 2 == 0;
        let period_decoded = PeriodDecoded {
            period_start_ms: T0 + start,
            first_number,
            next_number: self.messages,
            complete: true,
            transmit_period: even == (own == Even),
            decoded_late: false,
        };
        self.tell(|q| q.period_decoded(period_decoded));
    }

    fn of_period(&mut self, mut message: DecodedMessage, period: i64) -> DecodedMessage {
        message.period_start_ms = T0 + period;
        message.message_number = self.messages;
        self.messages += 1;
        message
    }

    /// The message to send goes on the air in the next own period; the start of that period.
    #[track_caller]
    pub fn transmit(&mut self) -> i64 {
        let text = self.text().expect("a message to send");
        let own_parity = self.values.borrow().own_parity;
        let period = self.next_period(own_parity);
        self.transmit_of(&text, period);
        period
    }

    /// The transmission of this text starts, half a second after the start of its period.
    #[track_caller]
    pub fn transmit_of(&mut self, text: &str, period: i64) {
        self.to((period + 500).max(self.now()));
        let sent_message = Message {
            content: text.into(),
            frequency_hz: self.values.borrow().tx_offset_hz,
            period_start_ms: T0 + period,
            snr_db: None,
        };
        self.tell(|q| q.transmission_started(TransmissionStarted { sent_message }));
    }

    pub fn set_activity(&mut self, activity: Activity) {
        self.values.borrow_mut().activity = activity;
        self.tell(|q| q.station_changed(StationAttribute::ActivityInForce));
    }

    pub fn set_receive_ready(&mut self, receive_ready: bool) {
        self.values.borrow_mut().receive_ready = receive_ready;
        self.tell(|q| q.station_changed(StationAttribute::ReceiveReady));
    }

    pub fn set_qso_exchange(&mut self, qso_exchange: Option<&str>) {
        self.values.borrow_mut().qso_exchange = qso_exchange.map(String::from);
        self.tell(|q| q.station_changed(StationAttribute::QsoExchange));
    }

    /// The operator saves this setting.
    pub fn save(&mut self, change: SettingChange) {
        self.settings.save(vec![change]);
        self.run();
    }

    // -----------------------------------------------------------------------------------------
    // Time.

    pub fn now(&self) -> i64 {
        self.clock.get() - T0
    }

    /// Time passes until `ms` after T0, with a `run` at least every `longest_step_ms` and one at
    /// that moment.
    #[track_caller]
    pub fn to(&mut self, ms: i64) {
        assert!(ms >= self.now(), "inconclusive: time does not go back");
        while self.now() < ms {
            let step = (ms - self.now()).min(self.longest_step_ms);
            self.clock.set(self.clock.get() + step);
            self.passed.set(self.passed.get() + step);
            self.periods_ended();
            self.run();
        }
    }

    pub fn period_ms(&self) -> i64 {
        self.values.borrow().operating_mode().period_ms
    }

    /// The start of the first period of this parity that has not begun before now.
    pub fn next_period(&self, parity: PeriodParity) -> i64 {
        let length = self.period_ms();
        let number = (self.now() + length - 1) / length;
        let even = number % 2 == 0;
        let number = match even == (parity == Even) {
            true => number,
            false => number + 1,
        };
        number * length
    }

    // -----------------------------------------------------------------------------------------
    // What the QSO gives.

    /// The calls since the last take.
    pub fn take(&mut self) -> Vec<Call> {
        self.handed_on = 0;
        std::mem::take(&mut *self.calls.borrow_mut())
    }

    pub fn text(&self) -> Option<String> {
        self.qso.message_to_send().map(String::from)
    }

    pub fn step(&self) -> u8 {
        self.qso.a_priori_context().step
    }

    /// The rxOffset of receive.
    pub fn rx_offset_hz(&self) -> i64 {
        self.receive.borrow().rx_offset_hz()
    }

    /// A QSO or a CQ is in progress.
    pub fn active(&self) -> bool {
        self.qso.qso_in_progress()
    }

    pub fn other(&self) -> Option<String> {
        self.qso.a_priori_context().other_callsign
    }

    /// houndLimitReached as the QSO gives it the controls.
    pub fn hound_limit_reached(&self) -> bool {
        self.qso.hound_limit_reached()
    }

    /// Nothing is active, nothing is to be sent, and no other station is kept.
    #[track_caller]
    pub fn assert_not_started(&self) {
        assert_eq!(self.text(), None);
        assert!(!self.active());
        assert_eq!(self.other(), None);
        assert_eq!(self.step(), 0);
    }
}

/// The CompletedQSOs among these calls.
pub fn completed(calls: &[Call]) -> Vec<CompletedQSO> {
    let each = calls.iter().filter_map(|c| match c {
        Call::Completed(qso) => Some((**qso).clone()),
        _ => None,
    });
    each.collect()
}

/// The QSOEnded among these calls.
pub fn ends(calls: &[Call]) -> Vec<QSOEnded> {
    let each = calls.iter().filter_map(|c| match c {
        Call::Ended(qso_ended) => Some(*qso_ended),
        _ => None,
    });
    each.collect()
}

/// The QSOEnded among these calls, each by whether its QSO was logged.
pub fn ended(calls: &[Call]) -> Vec<bool> {
    let each = ends(calls).into_iter();
    each.map(|e| e.how_ended == QSOEnd::Logged).collect()
}

/// The ContestSerials of the ContestSerialSent among these calls.
pub fn serials(calls: &[Call]) -> Vec<i64> {
    let each = calls.iter().filter_map(|c| match c {
        Call::SerialSent(serial) => Some(*serial),
        _ => None,
    });
    each.collect()
}
