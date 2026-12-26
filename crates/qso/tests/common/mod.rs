//! What the tests of the part QSO share: the Bench, which runs the part with the real settings,
//! the real ShackTime, the real Receive and the real ShackLog, wired as
//! docs/sysml/shack/Shack.sysml connects them.
//!
//! TestFakes stand at the PC clock, the PC's random source, the Fox verifier, and at the parts
//! that stand above the QSO: the station and its selector. Transmit is a recorder too: this crate
//! does not depend on it; tests of Transmit join the real QSO. The free slots are given by the
//! test, since no audio makes the real Receive give the values of a run. All write to one record,
//! so the order of all calls is visible. As the band picture does, the Bench gives the QSO each
//! period's PeriodDecoded after that period's decoded messages, also of a period without one.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod below;
#[path = "../../../shacklog/tests/support/folder.rs"]
pub mod folder;
pub mod messages;
#[path = "../../../shacklog/tests/support/real.rs"]
pub mod real;

use std::cell::{Cell, RefCell};
use std::mem::discriminant;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::Arc;

use wsjt_rust_bandpicture::{DecodedMessage, PeriodDecoded};
use wsjt_rust_qso::*;
use wsjt_rust_receive as rx;
use wsjt_rust_settings::{Contest, SettingChange};
use wsjt_rust_shacklog::ShackLog;
use wsjt_rust_shacktime as sh;

use folder::TestFolder;
use real::RealSettings;

pub use messages::*;
pub use wsjt_rust_qso::Activity;
pub use wsjt_rust_qso::PeriodParity::{Even, Odd};
pub use wsjt_rust_qso::StartRefusal;
pub use wsjt_rust_settings::OperatingMode::{self, Ft4, Ft8};

/// The start of an even period in FT8 and in FT4, and of a minute, in ms since the Unix epoch.
pub const T0: i64 = 1_755_000_000_000;
pub const MINUTE_MS: i64 = 60_000;
pub const OWN: &str = "HB9BLA";
pub const OWN_GRID: &str = "JN47PN";
pub const HIS: &str = "K1ABC";
/// A third station.
pub const OTHER: &str = "W9XYZ";
/// The Tx offset before any move.
pub const TX_HZ: f64 = 1700.0;
pub const DIAL_HZ: f64 = 14_074_000.0;

/// A time in ms that the test steps.
#[derive(Clone)]
pub struct SharedMs(Arc<AtomicI64>);

impl SharedMs {
    pub fn new(ms: i64) -> SharedMs {
        SharedMs(Arc::new(AtomicI64::new(ms)))
    }
    pub fn get(&self) -> i64 {
        self.0.load(SeqCst)
    }
    pub fn set(&self, ms: i64) {
        self.0.store(ms, SeqCst);
    }
}

/// One call the QSO made, in the order of all of them.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    /// messageToSend with otherCallsign.
    Message(Option<String>, Option<String>),
    OwnParity(PeriodParity),
    SetTxOffset(f64),
    SetRxOffset(f64),
    SerialSent(i64),
    Completed(Box<CompletedQSO>),
    Ended {
        was_logged: bool,
    },
    Query(String, FoxVerificationQuery),
}

pub fn message_call(text: &str, to: Option<&str>) -> Call {
    Call::Message(Some(text.into()), to.map(String::from))
}

pub const NO_MESSAGE: Call = Call::Message(None, None);

/// What the station, the radio and transmit give the QSO.
#[derive(Debug, Clone)]
pub struct Values {
    pub mode: OperatingMode,
    pub activity: Activity,
    pub qso_exchange: Option<String>,
    pub auto_on: bool,
    pub tx_power: Option<String>,
    pub propagation_mode: Option<String>,
    pub own_parity: PeriodParity,
    pub last_transmission_start_ms: Option<i64>,
    pub previous_rr73_ms: Option<i64>,
    pub fox_verified_minute_ms: Option<i64>,
    pub slice_live: bool,
    pub dial_hz: Option<f64>,
    pub free_slots: Option<rx::FreeSlotStatus>,
    pub tx_offset_hz: f64,
    /// The answers of the Fox verifier that have come.
    pub fox_answers: Vec<FoxVerificationAnswer>,
}

/// The shack before the QSO starts.
pub struct Start {
    pub values: Values,
    /// The operator's values; one a test adds takes the place of an earlier one of its setting.
    pub settings: Vec<SettingChange>,
    pub contest: Option<&'static str>,
    pub random_seed: u64,
    /// The filler of the connection to the Fox verifier; none: a recorder.
    pub fox_verification: Option<Box<dyn FoxVerificationSeam>>,
}

#[derive(Clone)]
struct Around {
    calls: Rc<RefCell<Vec<Call>>>,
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
    fn call_first(&self) -> bool {
        self.settings.values(|v| v.call_first)
    }
    fn hold_tx(&self) -> bool {
        self.settings.values(|v| v.hold_tx)
    }
    fn repetition_limit(&self) -> i64 {
        self.settings.values(|v| v.repetition_limit)
    }
    fn fox_verification_url(&self) -> String {
        self.settings.values(|v| v.fox_verification_url.clone())
    }
    fn selected_contest(&self) -> Option<Contest> {
        self.settings.values(|v| v.selected_contest.clone())
    }
    fn contest_selected_at(&self) -> Option<String> {
        self.settings.values(|v| v.contest_selected_at.clone())
    }
}

impl StationSeam for Around {
    fn operating_mode(&self) -> OperatingMode {
        self.values.borrow().mode
    }
    fn activity_in_force(&self) -> Activity {
        self.values.borrow().activity
    }
    fn qso_exchange(&self) -> Option<String> {
        self.values.borrow().qso_exchange.clone()
    }
    fn auto_on(&self) -> bool {
        self.values.borrow().auto_on
    }
    fn tx_power(&self) -> Option<String> {
        self.values.borrow().tx_power.clone()
    }
    fn propagation_mode(&self) -> Option<String> {
        self.values.borrow().propagation_mode.clone()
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
        self.push(Call::Ended {
            was_logged: qso_ended.was_logged,
        });
    }
}

impl TransmitSeam for Around {
    fn message_to_send_changed(&mut self, message: Option<String>, other: Option<String>) {
        self.push(Call::Message(message, other));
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
}

impl ReceiveSeam for Around {
    fn slice_live(&self) -> bool {
        self.values.borrow().slice_live
    }
    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        self.receive.borrow().actual_dial_frequency_hz()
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
    fn contest_serial_sent(&mut self, contest_serial_sent: ContestSerialSent) {
        self.push(Call::SerialSent(contest_serial_sent.serial));
    }
    fn completed_qso(&mut self, completed_qso: CompletedQSO) {
        self.push(Call::Completed(Box::new(completed_qso)));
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
        std::mem::take(&mut self.values.borrow_mut().fox_answers)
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

/// A state of an active QSO, with the step of its aPrioriContext.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Calling,
    Replying,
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

    /// The message of HIS whose CallStation starts the QSO in this state, without an activity.
    pub fn start_message(self) -> DecodedMessage {
        match self {
            State::Calling => panic!("StartCQ starts it"),
            State::Replying => his_cq(),
            State::SignalReport => to_me("FN42"),
            State::RogerSignalReport => to_me("-12"),
            State::Rogers => to_me("R-12"),
            State::Signoff => to_me("RR73"),
        }
    }
}

/// The QSO with its neighbours. Times are ms after T0; it starts at T0, with no QSO active.
pub struct Bench {
    pub qso: QSO,
    calls: Rc<RefCell<Vec<Call>>>,
    /// The calls already handed on.
    handed_on: usize,
    pub values: Rc<RefCell<Values>>,
    pub settings: Rc<RealSettings>,
    receive: Rc<RefCell<rx::Receive>>,
    context: Rc<RefCell<rx::APrioriContext>>,
    context_told: Rc<Cell<bool>>,
    pub log: Rc<RefCell<ShackLog>>,
    pub said: Rc<below::Said>,
    /// The reason of each StartRefused given since the last `refused`.
    refused: Vec<StartRefusal>,
    /// The latest messageToSend and otherCallsign transmit was given.
    given: (Option<String>, Option<String>),
    clock: SharedMs,
    passed: SharedMs,
    messages: u32,
    /// The period of the latest message given and the number of its first.
    open: Option<(i64, u32)>,
    /// The end of the latest period whose PeriodDecoded has come.
    decoded_to: i64,
    _folder: TestFolder,
}

impl Bench {
    /// FT8 without an activity, Auto off, Call 1st on, Hold Tx off, the repetition limit as the
    /// settings start with it.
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
        let mut start = Start {
            values: Values {
                mode: Ft8,
                activity: Activity::None,
                qso_exchange: None,
                auto_on: false,
                tx_power: None,
                propagation_mode: None,
                own_parity: Odd,
                last_transmission_start_ms: None,
                previous_rr73_ms: None,
                fox_verified_minute_ms: None,
                slice_live: true,
                dial_hz: Some(DIAL_HZ),
                free_slots: None,
                tx_offset_hz: TX_HZ,
                fox_answers: Vec::new(),
            },
            settings: vec![
                SettingChange::Callsign(OWN.into()),
                SettingChange::GridLocator(OWN_GRID.into()),
                SettingChange::CallFirst(true),
                SettingChange::HoldTx(false),
            ],
            contest: None,
            random_seed: 1,
            fox_verification: None,
        };
        change(&mut start);
        let folder = TestFolder::new();
        let clock = SharedMs::new(T0);
        let passed = SharedMs::new(5_000_000);
        let shack_time = real::shack_time(clock.clone());
        let values = each_setting_once(start.settings);
        let settings = RealSettings::start(shack_time.clone(), folder.path(), values);
        if let Some(contest) = start.contest {
            settings.select_contest(contest);
        }
        let values = Rc::new(RefCell::new(start.values));
        let context = Rc::new(RefCell::new(rx::APrioriContext {
            other_callsign: None,
            other_grid: None,
            step: 0,
            qso_active: false,
        }));
        let receive = below::receive(&shack_time, &settings, &values, &context, &passed);
        let said = Rc::new(below::Said::default());
        let log = below::shack_log(&shack_time, &settings, &folder, &said);
        let around = Around {
            calls: Rc::default(),
            values: values.clone(),
            settings: settings.clone(),
            shack_time,
            receive: Rc::new(RefCell::new(receive)),
            log: Rc::new(RefCell::new(log)),
            context_told: Rc::default(),
            random: Rc::new(Cell::new(start.random_seed)),
        };
        let qso = QSO::new(QSOSeams {
            settings: Box::new(around.clone()),
            station: Box::new(around.clone()),
            selector: Box::new(around.clone()),
            transmit: Box::new(around.clone()),
            receive: Box::new(around.clone()),
            shack_log: Box::new(around.clone()),
            shack_time: Box::new(around.clone()),
            fox_verification: match start.fox_verification {
                Some(link) => link,
                None => Box::new(around.clone()),
            },
            random: Box::new(around.clone()),
        });
        let mut bench = Bench {
            qso,
            calls: around.calls,
            handed_on: 0,
            values,
            settings,
            receive: around.receive,
            context,
            context_told: around.context_told,
            log: around.log,
            said,
            refused: Vec::new(),
            given: (None, None),
            clock,
            passed,
            messages: 0,
            open: None,
            decoded_to: 0,
            _folder: folder,
        };
        bench.run();
        bench
    }

    /// A QSO with HIS in this state, or a CQ, without an activity.
    pub fn in_state(state: State) -> Bench {
        Bench::in_state_with(state, |_| {})
    }

    pub fn in_state_with(state: State, change: impl FnOnce(&mut Start)) -> Bench {
        let mut b = Bench::with(change);
        match state {
            State::Calling => b.start_cq(),
            _ => b.call(state.start_message()),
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
        let new: Vec<Call> = self.calls.borrow()[self.handed_on..].to_vec();
        self.handed_on += new.len();
        for call in new {
            match call {
                Call::Message(message, other) => self.given = (message, other),
                Call::SetTxOffset(hz) => self.values.borrow_mut().tx_offset_hz = hz.round(),
                Call::SetRxOffset(frequency_hz) => {
                    let item = rx::SetRxOffset { frequency_hz };
                    self.receive.borrow_mut().set_rx_offset_by_qso(item);
                }
                Call::SerialSent(serial) => self.serial_sent(serial),
                Call::Completed(qso) => self.log.borrow_mut().completed_qso("A".into(), *qso),
                Call::OwnParity(_) | Call::Ended { .. } | Call::Query(..) => {}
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
        let now = (self.text(), self.qso.a_priori_context().other_callsign);
        assert_eq!(self.given, now, "transmit has the QSO's message to send");
        self.assert_count_given();
    }

    /// What holds at every moment ('CL-039-06'): the count is there exactly while a message is to
    /// be sent and Auto is off, with the limit as the setting stands. The repetition limit, and a
    /// limit of the Hound ('CL-111-10'), is reached only in an active QSO without a message to
    /// send, and never both.
    #[track_caller]
    fn assert_count_given(&self) {
        let counts = self.text().is_some() && !self.values.borrow().auto_on;
        let limit = self.count().map(|(_, limit)| limit);
        assert_eq!(limit, counts.then(|| self.repetition_limit()), "the count");
        let reached = (self.limit_reached(), self.hound_limit_reached());
        assert_ne!(reached, (true, true), "one limit is the cause");
        if reached != (false, false) {
            assert!(self.active(), "the limit reached in an active QSO");
            assert_eq!(self.text(), None, "the limit reached halts the sending");
        }
    }

    /// One start and its `run`, with the StartRefused that answers it. What holds at every start
    /// ('CL-111-02'): one refused leaves the QSO, or the CQ it calls, as it is, and none is refused
    /// during a QSO with a station; after one not refused a QSO or a CQ is active.
    #[track_caller]
    pub fn start(
        &mut self,
        start: impl FnOnce(&mut QSO) -> Option<StartRefused>,
    ) -> Option<StartRefused> {
        let before = (self.qso.a_priori_context(), self.text());
        let mut answer = None;
        self.only(|q| answer = start(q));
        match &answer {
            Some(StartRefused { reason }) => {
                assert_eq!(before.0.other_callsign, None, "{reason:?} during a QSO");
                let after = (self.qso.a_priori_context(), self.text());
                assert_eq!(after, before, "{reason:?} begins nothing");
                self.refused.push(*reason);
            }
            None => assert!(self.active(), "a start that begins nothing has its reason"),
        }
        self.run();
        answer
    }

    /// The reason of each StartRefused given since the last time.
    pub fn refused(&mut self) -> Vec<StartRefusal> {
        std::mem::take(&mut self.refused)
    }

    /// A station's QSO of the shack has sent this contest serial.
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

    /// The operator presses Free; the QSO's answer.
    pub fn press_free(&mut self) -> Result<(), NoFreeSlot> {
        let mut answer = None;
        self.tell(|q| answer = Some(q.move_to_free_slot(MoveToFreeSlot)));
        answer.expect("the QSO's answer")
    }

    /// A CallStation with this message, which the station decoded in the next even period.
    pub fn call(&mut self, message: DecodedMessage) {
        let period = self.next_period(Even);
        self.call_of(message, period);
    }

    /// A CallStation with this message of the period that starts at `period`, at its end; now for
    /// a period that has ended.
    pub fn call_of(&mut self, message: DecodedMessage, period: i64) {
        self.to((period + self.period_ms()).max(self.now()));
        self.end_period(period);
        let received_message = self.of_period(message, period);
        self.start(|q| q.call_station(CallStation { received_message }));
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
    /// without its PeriodDecoded: that follows by `end_period`, or as time passes its end.
    pub fn hear_now(&mut self, message: DecodedMessage, period: i64) {
        let message = self.of_period(message, period);
        if !matches!(self.open, Some((open, _)) if open == period) {
            self.open = Some((period, message.message_number));
        }
        self.tell(|q| q.decoded_message(message));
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

    pub fn set_qso_exchange(&mut self, qso_exchange: Option<&str>) {
        self.values.borrow_mut().qso_exchange = qso_exchange.map(String::from);
        self.tell(|q| q.station_changed(StationAttribute::QsoExchange));
    }

    pub fn set_auto(&mut self, auto_on: bool) {
        self.values.borrow_mut().auto_on = auto_on;
        self.tell(|q| q.station_changed(StationAttribute::AutoOn));
    }

    /// The operator saves this setting.
    pub fn save(&mut self, change: SettingChange) {
        let limit = matches!(change, SettingChange::RepetitionLimit(_));
        self.settings.save(vec![change]);
        match limit {
            true => self.tell(|q| q.settings_changed(SettingsAttribute::RepetitionLimit)),
            false => self.run(),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Time.

    pub fn now(&self) -> i64 {
        self.clock.get() - T0
    }

    /// Time passes until `ms` after T0, with a `run` at least every RUN_INTERVAL_MS and one at
    /// that moment.
    #[track_caller]
    pub fn to(&mut self, ms: i64) {
        assert!(ms >= self.now(), "inconclusive: time does not go back");
        while self.now() < ms {
            let step = (ms - self.now()).min(QSO::RUN_INTERVAL_MS as i64);
            self.clock.set(self.clock.get() + step);
            self.passed.set(self.passed.get() + step);
            self.periods_ended();
            self.run();
        }
    }

    /// The same in one step, for a QSO at rest: nothing runs meanwhile.
    #[track_caller]
    pub fn at_rest_to(&mut self, ms: i64) {
        assert!(!self.active(), "inconclusive: the QSO is at rest");
        let step = ms - self.now();
        assert!(step >= 0, "inconclusive: time does not go back");
        self.clock.set(self.clock.get() + step);
        self.passed.set(self.passed.get() + step);
        self.periods_ended();
        self.run();
    }

    pub fn period_ms(&self) -> i64 {
        match self.values.borrow().mode {
            Ft8 => rx::operating_mode_figures::FT8_PERIOD_MS,
            Ft4 => rx::operating_mode_figures::FT4_PERIOD_MS,
        }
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

    pub fn active(&self) -> bool {
        self.qso.a_priori_context().qso_active
    }

    pub fn other(&self) -> Option<String> {
        self.qso.a_priori_context().other_callsign
    }

    pub fn rx_offset_hz(&self) -> i64 {
        self.receive.borrow().rx_offset_hz()
    }

    pub fn repetition_limit(&self) -> i64 {
        self.settings.values(|v| v.repetition_limit)
    }

    /// repetitionCount as the QSO gives it the controls: transmissions and limit.
    pub fn count(&self) -> Option<(u32, i64)> {
        let count = self.qso.repetition_count()?;
        Some((count.transmissions, count.limit))
    }

    /// repetitionLimitReached as the QSO gives it the controls.
    pub fn limit_reached(&self) -> bool {
        self.qso.repetition_limit_reached()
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

/// Each setting with the last value given for it, in the place of its first: a SaveShack that
/// names one twice is refused. The display settings, which the QSO does not read, count as one.
fn each_setting_once(given: Vec<SettingChange>) -> Vec<SettingChange> {
    let mut once: Vec<SettingChange> = Vec::new();
    for change in given {
        let kind = discriminant(&change);
        match once.iter_mut().find(|c| discriminant(*c) == kind) {
            Some(earlier) => *earlier = change,
            None => once.push(change),
        }
    }
    once
}

/// A free slot status of FT8 whose grid offsets from `low` to `high` are free of decoded stations,
/// each at LOUD_DB but these at their own level.
pub fn free_slots(low: i64, high: i64, quieter: &[(i64, i32)]) -> rx::FreeSlotStatus {
    let offsets = (low..=high).step_by(rx::free_slot_limits::STEP_HZ as usize);
    let grid_offsets = offsets.map(|hz| {
        let own = quieter.iter().find(|(at, _)| *at == hz);
        rx::FreeSlotGridOffset {
            tx_offset_hz: hz,
            level_db: Some(own.map_or(LOUD_DB, |(_, level)| *level)),
            decoded: false,
        }
    });
    rx::FreeSlotStatus {
        slots: Vec::new(),
        grid_offsets: grid_offsets.collect(),
    }
}

/// The free slot status of FT8 without a counted period: every grid offset without a level and
/// without a decoded station.
pub fn uncounted_slots() -> rx::FreeSlotStatus {
    let range = rx::free_slot_range::FT8_LOW_HZ..=rx::free_slot_range::FT8_HIGH_HZ;
    let mut free = free_slots(*range.start(), *range.end(), &[]);
    for offset in &mut free.grid_offsets {
        offset.level_db = None;
    }
    free
}

/// The free slot status of a build in this mode, judged by the rule of 'CL-065-01' from the level
/// of each grid offset and the frequencies of the decoded stations: an offset is free with a level
/// of at most highestFreeLevelDb and its signal on no station's, and the slots are the union of the
/// free signals, overlapping ones joined and touching ones apart.
pub fn judged_slots(
    mode: OperatingMode,
    level_db: impl Fn(i64) -> i32,
    stations_hz: &[i64],
) -> rx::FreeSlotStatus {
    use rx::free_slot_limits::{FT4_SIGNAL_HZ, FT8_SIGNAL_HZ, HIGHEST_FREE_LEVEL_DB, STEP_HZ};
    use rx::free_slot_range::{FT4_HIGH_HZ, FT4_LOW_HZ, FT8_HIGH_HZ, FT8_LOW_HZ};
    let (low, high, width) = match mode {
        Ft8 => (FT8_LOW_HZ, FT8_HIGH_HZ, FT8_SIGNAL_HZ),
        Ft4 => (FT4_LOW_HZ, FT4_HIGH_HZ, FT4_SIGNAL_HZ),
    };
    let mut status = rx::FreeSlotStatus {
        slots: Vec::new(),
        grid_offsets: Vec::new(),
    };
    for hz in (low..=high).step_by(STEP_HZ as usize) {
        let decoded = stations_hz.iter().any(|at| (at - hz).abs() < width);
        let level = level_db(hz);
        status.grid_offsets.push(rx::FreeSlotGridOffset {
            tx_offset_hz: hz,
            level_db: Some(level),
            decoded,
        });
        if decoded || level > HIGHEST_FREE_LEVEL_DB {
            continue;
        }
        match status.slots.last_mut() {
            Some(slot) if hz < slot.hi_hz => slot.hi_hz = hz + width,
            _ => status.slots.push(rx::FreeSlot {
                lo_hz: hz,
                hi_hz: hz + width,
            }),
        }
    }
    status
}

/// The level of every offset of `free_slots` that the test does not name.
pub const LOUD_DB: i32 = 20;

/// The CompletedQSOs among these calls.
pub fn completed(calls: &[Call]) -> Vec<CompletedQSO> {
    let each = calls.iter().filter_map(|c| match c {
        Call::Completed(qso) => Some((**qso).clone()),
        _ => None,
    });
    each.collect()
}

/// The QSOEnded among these calls, each by its wasLogged.
pub fn ended(calls: &[Call]) -> Vec<bool> {
    let each = calls.iter().filter_map(|c| match c {
        Call::Ended { was_logged } => Some(*was_logged),
        _ => None,
    });
    each.collect()
}

/// The frequencies of the SetTxOffset among these calls.
pub fn tx_offsets(calls: &[Call]) -> Vec<f64> {
    let each = calls.iter().filter_map(|c| match c {
        Call::SetTxOffset(hz) => Some(*hz),
        _ => None,
    });
    each.collect()
}

/// The frequencies of the SetRxOffset among these calls.
pub fn rx_offsets(calls: &[Call]) -> Vec<f64> {
    let each = calls.iter().filter_map(|c| match c {
        Call::SetRxOffset(hz) => Some(*hz),
        _ => None,
    });
    each.collect()
}

/// The contest serials of the ContestSerialSent among these calls.
pub fn serials(calls: &[Call]) -> Vec<i64> {
    let each = calls.iter().filter_map(|c| match c {
        Call::SerialSent(serial) => Some(*serial),
        _ => None,
    });
    each.collect()
}
