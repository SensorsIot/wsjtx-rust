//! The Bench of the tests of Auto: Auto over the real QSO, which the Bench of the QSO's own tests
//! runs with the real settings, ShackTime, Receive and ShackLog.
//!
//! A test gives the items and values Auto's ports take: each period's decoded messages and then its
//! PeriodDecoded, which the QSO gets first, as the shack gives them ('CL-008-03'), and the
//! RankedList made of them, which the QSO judges before Auto takes it ('CL-039-22'); the selection with the
//! keys of the test; and what the station binds. TestFakes stand at the station,
//! which is above Auto, and at transmit: a recorder that takes every SetTxOffset at once, so that
//! its place before the start it belongs to is seen.
//!
//! The real manual selector stands beside Auto. As the station does, the Bench gives a double-click
//! to Auto while it is on and else to the manual selector.

use std::cell::RefCell;
use std::rc::Rc;

use wsjt_rust_auto::*;
use wsjt_rust_bandpicture as bp;
use wsjt_rust_manualselector as ms;
use wsjt_rust_qso::{
    CallStation, Leaving, Message, QSOCounts, QSOEnd, QSOEnded, QSOExchange, SetTxOffset, StartCQ,
    StartRefused, TransmissionCompleted,
};
use wsjt_rust_ranking as rk;
use wsjt_rust_receive::{FreeSlotStatus, PeriodParity};
use wsjt_rust_settings::{
    builtin_operating_strategies, contest_table, Activity, AutoKeys, Contest, LeaveMode,
    OperatingMode, OperatingStrategy,
};

#[path = "../../../qso/tests/common/mod.rs"]
pub mod shack;

use crate::of_ranking::of_ranking;

pub use shack::{standard, HIS, OTHER, OWN, T0};
pub use wsjt_rust_receive::PeriodParity::{Even, Odd};

/// A station beside HIS and OTHER.
pub const THIRD: &str = "G4ABC";
/// The Tx offset at the start; it is a candidate of the Tx offset choice.
pub const TX: i64 = 1700;

/// What Auto asked of its ports, in the order of all of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// CallStation, by the text of its received message.
    Call(String),
    StartCq,
    TxOffset(f64),
}

/// The CallStation on the CQ `cq(callsign)`.
pub fn called(callsign: &str) -> Asked {
    Asked::Call(cq(callsign).message.content)
}

/// A decoded message with its place in the RankedList.
#[derive(Debug, Clone)]
pub struct Heard {
    pub message: bp::DecodedMessage,
    /// It has a rank.
    pub ranked: bool,
}

pub fn heard(message: bp::DecodedMessage) -> Heard {
    Heard {
        message,
        ranked: true,
    }
}

/// "CQ <callsign> FN42", with a rank.
pub fn cq(callsign: &str) -> Heard {
    heard(standard("CQ", callsign, "FN42"))
}

/// HIS message to the shack's callsign, with a rank.
pub fn to_me(tail: &str) -> Heard {
    heard(standard(OWN, HIS, tail))
}

impl Heard {
    pub fn unranked(mut self) -> Heard {
        self.ranked = false;
        self
    }
}

/// The keys of the tests: left after 3 unanswered calls; no move, no CQ.
pub fn keys() -> AutoKeys {
    AutoKeys {
        leave_mode: LeaveMode::Calls,
        leave_calls: Some(3),
        tx_changes: None,
        move_every_heard: 0,
        move_every_not_heard: 0,
        move_every_no_reports: 0,
        cq_when_idle: false,
        cq_wait_periods: 2,
        retry_minutes: 10,
        cq_quiet_periods: 2,
        cq_calls: 2,
    }
}

/// The keys with CQ when idle on.
pub fn cq_keys() -> AutoKeys {
    AutoKeys {
        cq_when_idle: true,
        ..keys()
    }
}

pub fn strategy(auto_keys: AutoKeys) -> OperatingStrategy {
    let mut strategy = builtin_operating_strategies().remove(0);
    strategy.auto_keys = auto_keys;
    strategy
}

/// The contest of the table with this id, with these keys.
pub fn contest(id: &str, auto_keys: AutoKeys) -> Contest {
    let mut table = contest_table().into_iter();
    let mut contest = table.find(|c| c.id == id).expect("a contest");
    contest.auto_keys = auto_keys;
    contest
}

/// A contest without a special activity.
pub const CONTEST: &str = "ft8_activity";

/// What the settings, the station and the band picture give Auto. The selection and whether receive is
/// ready the Bench gives the QSO too. What else both read stands in the values of the QSO's Bench: the
/// OperatingMode, the activity, the QSO exchange, the own parity, the Tx offset and who hears the
/// shack.
#[derive(Debug, Clone)]
pub struct Values {
    pub strategy: OperatingStrategy,
    pub contest: Option<Contest>,
    pub callsign: String,
    pub grid_locator: String,
    pub receive_ready: bool,
}

#[derive(Clone)]
struct Around {
    shack: Rc<RefCell<shack::Bench>>,
    values: Rc<RefCell<Values>>,
    asked: Rc<RefCell<Vec<Asked>>>,
    /// Every decoded message given.
    heard: Rc<RefCell<Vec<bp::DecodedMessage>>>,
    /// The StartRefused the manual selector gave, each with the list it went back to.
    refused: Rc<RefCell<Vec<(List, StartRefused)>>>,
}

/// The two lists the operator double-clicks in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum List {
    BandActivity,
    RxFrequency,
}

impl Around {
    fn ask(&self, asked: Asked) {
        self.asked.borrow_mut().push(asked);
    }
    fn start_with(&self, received: &rk::band_picture::DecodedMessage) -> Option<StartRefused> {
        let heard = self.heard.borrow();
        let same = |m: &&bp::DecodedMessage| {
            m.content == received.content && m.period_start_ms == received.period_start_ms
        };
        let found = heard.iter().find(same);
        let received_message = found.expect("a message of a list Auto was given").clone();
        let call = CallStation { received_message };
        self.shack.borrow_mut().start(|q| q.call_station(call))
    }
    fn of_qso<T>(&self, of: impl FnOnce(&wsjt_rust_qso::QSO) -> T) -> T {
        of(&self.shack.borrow().qso)
    }
    fn of_shack<T>(&self, of: impl FnOnce(&shack::Values) -> T) -> T {
        of(&self.shack.borrow().values.borrow())
    }
}

impl QsoSeam for Around {
    fn call_station(&mut self, received: rk::band_picture::DecodedMessage) -> Option<StartRefused> {
        self.ask(Asked::Call(received.content.clone()));
        self.start_with(&received)
    }
    fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused> {
        self.ask(Asked::StartCq);
        self.shack.borrow_mut().start(|q| q.start_cq(start_cq))
    }
    fn qso_active(&self) -> bool {
        self.of_qso(|q| q.qso_in_progress())
    }
    fn answer_waiting(&self) -> bool {
        self.of_qso(|q| q.answer_waiting())
    }
    fn other_callsign(&self) -> Option<String> {
        self.of_qso(|q| q.a_priori_context().other_callsign)
    }
    fn qso_exchange_rcvd(&self) -> Option<QSOExchange> {
        self.of_qso(|q| q.qso_exchange_rcvd().cloned())
    }
    fn qso_counts(&self) -> Option<QSOCounts> {
        self.of_qso(|q| q.qso_counts())
    }
}

impl SettingsSeam for Around {
    fn operating_strategies(&self) -> Vec<OperatingStrategy> {
        let selected = self.values.borrow().strategy.clone();
        let others = builtin_operating_strategies().into_iter();
        let mut all: Vec<_> = others.filter(|s| s.name != selected.name).collect();
        all.push(selected);
        all
    }
    fn contests(&self) -> Vec<Contest> {
        let selected = self.values.borrow().contest.clone();
        let is_selected = |c: &Contest| selected.as_ref().is_some_and(|s| s.id == c.id);
        let table = contest_table().into_iter();
        let mut all: Vec<_> = table.filter(|c| !is_selected(c)).collect();
        all.extend(selected.clone());
        all
    }
    fn selected_contest(&self) -> Option<Contest> {
        self.values.borrow().contest.clone()
    }
    fn callsign(&self) -> String {
        self.values.borrow().callsign.clone()
    }
    fn grid_locator(&self) -> String {
        self.values.borrow().grid_locator.clone()
    }
}

impl ReceiveSeam for Around {
    fn receive_ready(&self) -> bool {
        self.values.borrow().receive_ready
    }
    fn free_slot_status(&self) -> Option<FreeSlotStatus> {
        None
    }
}

impl TransmitSeam for Around {
    fn tx_offset_hz(&self) -> f64 {
        self.of_shack(|v| v.tx_offset_hz)
    }
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        self.ask(Asked::TxOffset(set_tx_offset.frequency_hz));
        let shack = self.shack.borrow();
        shack.values.borrow_mut().tx_offset_hz = set_tx_offset.frequency_hz;
    }
}

impl StationSeam for Around {
    fn selected_strategy(&self) -> OperatingStrategy {
        self.values.borrow().strategy.clone()
    }
    fn operating_mode(&self) -> OperatingMode {
        self.of_shack(|v| v.mode)
    }
    fn activity_in_force(&self) -> Activity {
        self.of_shack(|v| v.activity)
    }
    fn own_parity(&self) -> PeriodParity {
        self.of_shack(|v| v.own_parity)
    }
    fn qso_exchange(&self) -> Option<String> {
        self.of_shack(|v| v.qso_exchange.clone())
    }
    fn psk_spots_in_use(&self) -> bool {
        self.of_shack(|v| v.heard_by.is_some())
    }
    fn heard_by(&self) -> Vec<String> {
        self.of_shack(|v| v.heard_by.clone().unwrap_or_default())
    }
    fn sending_psk_spots(&self) -> Vec<String> {
        Vec::new()
    }
}

impl ms::QsoSeam for Around {
    fn call_station(&mut self, received: rk::band_picture::DecodedMessage) -> Option<StartRefused> {
        self.start_with(&received)
    }
    fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused> {
        self.shack.borrow_mut().start(|q| q.start_cq(start_cq))
    }
}

/// The end of the manual selector's port at one of the two lists.
struct AtList(List, Around);

impl ms::ManualChoiceSeam for AtList {
    fn start_refused(&mut self, start_refused: StartRefused) {
        let AtList(list, around) = self;
        around.refused.borrow_mut().push((*list, start_refused));
    }
}

impl ms::ManualCQSeam for Around {
    fn start_refused(&mut self, start_refused: StartRefused) {
        panic!("inconclusive: the operator's CQ is refused: {start_refused:?}");
    }
}

/// The journal, which no test of this bench reads.
impl JournalSeam for Around {
    fn wait_reason_changed(&mut self, _: Option<WaitReason>) {}
    fn auto_start(&mut self, _: AutoStart) {}
    fn next_station_waits(&mut self, _: NextStationWaits) {}
    fn next_station_dropped(&mut self, _: NextStationDropped) {}
}

/// How the list of a period comes.
#[derive(Debug, Clone, Copy)]
pub struct How {
    pub complete: bool,
    pub off_band: bool,
    /// The list comes before the QSO has taken the period's messages and its PeriodDecoded.
    pub before_the_qso: bool,
}

pub const AS_EVER: How = How {
    complete: true,
    off_band: false,
    before_the_qso: false,
};

/// Auto with the shack around it; its times are ms after T0, as in the QSO's Bench.
pub struct Bench {
    /// While Auto is off the last one, which is told nothing more.
    pub auto: Auto,
    auto_on: bool,
    manual_selector: ms::ManualSelector,
    pub shack: Rc<RefCell<shack::Bench>>,
    pub values: Rc<RefCell<Values>>,
    around: Around,
    numbers: u32,
    /// The list given last.
    last: Option<rk::RankedList>,
    /// The QSOEnded handed on since the last `ends`, each by whether its QSO was logged.
    ended: Vec<bool>,
}

impl Bench {
    /// Auto switched on with these keys of its strategy, without a contest, while no QSO is active.
    pub fn new(auto_keys: AutoKeys) -> Bench {
        Bench::with(auto_keys, |_| {}, |_| {}, |_| {})
    }

    /// Auto switched on under this contest.
    pub fn under(contest: Contest) -> Bench {
        let activity = contest.contest_special_activity;
        Bench::with(
            keys(),
            |s| s.values.activity = activity,
            |v| v.contest = Some(contest),
            |_| {},
        )
    }

    /// The shack as `shack` makes it before the QSO starts and `values` before Auto is switched
    /// on, and what happens `before` that.
    pub fn with(
        auto_keys: AutoKeys,
        shack: impl FnOnce(&mut shack::Start),
        values: impl FnOnce(&mut Values),
        before: impl FnOnce(&mut shack::Bench),
    ) -> Bench {
        Bench::on(None, auto_keys, shack, values, before)
    }

    /// The same. `running`: the settings of an earlier Bench, as the QSO's Bench takes them.
    pub fn on(
        running: Option<Rc<shack::real::RealSettings>>,
        auto_keys: AutoKeys,
        shack: impl FnOnce(&mut shack::Start),
        values: impl FnOnce(&mut Values),
        before: impl FnOnce(&mut shack::Bench),
    ) -> Bench {
        let mut station = Values {
            strategy: strategy(auto_keys),
            contest: None,
            callsign: OWN.into(),
            grid_locator: shack::OWN_GRID.into(),
            receive_ready: true,
        };
        values(&mut station);
        let mut bench = shack::Bench::on(running, |s| {
            s.values.tx_offset_hz = TX as f64;
            s.values.strategy = station.strategy.clone();
            s.values.contest = station.contest.clone();
            s.values.receive_ready = station.receive_ready;
            shack(s);
        });
        before(&mut bench);
        bench.values.borrow_mut().auto_on = true;
        bench.take();
        let around = Around {
            shack: Rc::new(RefCell::new(bench)),
            values: Rc::new(RefCell::new(station)),
            asked: Rc::default(),
            heard: Rc::default(),
            refused: Rc::default(),
        };
        let mut b = Bench {
            auto: switched_on(&around),
            auto_on: true,
            manual_selector: manual_selector(&around),
            shack: around.shack.clone(),
            values: around.values.clone(),
            around,
            numbers: 0,
            last: None,
            ended: Vec::new(),
        };
        b.hand_on();
        b
    }

    // -----------------------------------------------------------------------------------------
    // Periods.

    fn period_ms(&self) -> i64 {
        self.shack.borrow().period_ms()
    }

    /// The start of the next whole period of either parity.
    pub fn next_start(&self) -> i64 {
        let shack = self.shack.borrow();
        shack.next_period(Even).min(shack.next_period(Odd))
    }

    /// The next period of either parity ends with this list; its start.
    pub fn list(&mut self, heard: Vec<Heard>) -> i64 {
        let start = self.next_start();
        self.list_of(start, heard, AS_EVER);
        start
    }

    /// The message to send goes on the air in the next own period, and the period after it ends
    /// with this list; its start.
    pub fn round(&mut self, heard: Vec<Heard>) -> i64 {
        self.round_as(heard, AS_EVER)
    }

    pub fn round_as(&mut self, heard: Vec<Heard>, how: How) -> i64 {
        self.transmit();
        let start = self.next_of_his_parity();
        self.list_of(start, heard, how);
        start
    }

    /// The message to send goes on the air in the next own period.
    pub fn transmit(&mut self) {
        self.shack.borrow_mut().transmit();
        self.hand_on();
    }

    /// The start of the next period of the parity opposite the own one.
    pub fn next_of_his_parity(&self) -> i64 {
        let shack = self.shack.borrow();
        let own = shack.values.borrow().own_parity;
        shack.next_period(if own == Even { Odd } else { Even })
    }

    /// The period that starts at `start` ends with this list, in this order.
    pub fn list_of(&mut self, start: i64, heard: Vec<Heard>, how: How) {
        self.to(start + self.period_ms());
        let messages = self.numbered(start, heard);
        let decoded = messages.iter().map(|each| each.message.clone()).collect();
        let list = self.list_made(start, &messages, how);
        if how.before_the_qso {
            self.around.heard.borrow_mut().extend(decoded);
            self.give(list.clone());
            self.qso_hears(start, messages.into_iter().map(|each| each.message));
        } else {
            self.list_of_ranking(start, decoded, list);
        }
    }

    /// The messages as those of the period that starts at `start`, with their numbers.
    fn numbered(&mut self, start: i64, heard: Vec<Heard>) -> Vec<Heard> {
        let mut messages = heard;
        for each in &mut messages {
            each.message.period_start_ms = T0 + start;
            each.message.message_number = self.numbers;
            self.numbers += 1;
        }
        messages
    }

    /// The list of these messages, the last ones numbered.
    fn list_made(&self, start: i64, messages: &[Heard], how: How) -> rk::RankedList {
        let first = messages.iter().map(|each| each.message.message_number);
        rk::RankedList {
            period_decoded: rk::receive::PeriodDecoded {
                period_start_ms: T0 + start,
                first_number: first.min().unwrap_or(self.numbers),
                next_number: self.numbers,
                complete: how.complete,
                transmit_period: false,
                decoded_late: false,
            },
            ranked_messages: ranked(messages),
            off_band: how.off_band,
            tally: None,
        }
    }

    // The end of a period step by step, for a test that has something happen in between.

    /// Time passes until `ms`.
    pub fn to(&mut self, ms: i64) {
        self.shack.borrow_mut().to(ms);
        self.hand_on();
    }

    /// This message of the period that starts at `start` is decoded; the message as given.
    pub fn hears(&mut self, start: i64, message: bp::DecodedMessage) -> bp::DecodedMessage {
        let message = self.numbered(start, vec![heard(message)]).remove(0).message;
        self.around.heard.borrow_mut().push(message.clone());
        self.shack.borrow_mut().hear_now(message.clone(), start);
        self.hand_on();
        message
    }

    /// The PeriodDecoded of the period that starts at `start`.
    pub fn end_period(&mut self, start: i64) {
        self.shack.borrow_mut().end_period(start);
        self.hand_on();
    }

    /// The list of the period that starts at `start` comes, of messages `hears` gave, in this order.
    pub fn ranks(&mut self, start: i64, messages: &[Heard], how: How) {
        let list = self.list_made(start, messages, how);
        self.give(list);
    }

    /// The transmission of this text starts in the period that starts at `start`.
    pub fn transmission_starts(&mut self, text: &str, start: i64) {
        self.shack.borrow_mut().transmit_of(text, start);
        self.hand_on();
    }

    /// The transmission of this text has gone out to its end.
    pub fn transmission_ends(&mut self, text: &str, start: i64) {
        let sent_message = Message {
            content: text.into(),
            frequency_hz: self.around.of_shack(|v| v.tx_offset_hz),
            period_start_ms: T0 + start,
            snr_db: None,
        };
        let completed = TransmissionCompleted { sent_message };
        let mut shack = self.shack.borrow_mut();
        shack.tell(|q| q.transmission_completed(completed));
        drop(shack);
        self.hand_on();
    }

    /// The period that starts at `start` ends with these messages, and with this list ranking has
    /// made of them.
    pub fn list_of_ranking(
        &mut self,
        start: i64,
        messages: Vec<bp::DecodedMessage>,
        list: rk::RankedList,
    ) {
        let end = start + self.period_ms();
        self.shack.borrow_mut().to(end);
        self.hand_on();
        self.around.heard.borrow_mut().extend(messages.clone());
        self.qso_hears(start, messages);
        self.give(list);
    }

    fn qso_hears(&mut self, start: i64, messages: impl IntoIterator<Item = bp::DecodedMessage>) {
        for message in messages {
            self.shack.borrow_mut().hear_now(message, start);
            self.hand_on();
        }
        self.shack.borrow_mut().end_period(start);
        self.hand_on();
    }

    /// Ranking gives the list of the last period again ('CL-039-02'): the same messages, in this
    /// order and with these ranks.
    pub fn list_again(&mut self, heard: Vec<Heard>) {
        let mut list = self.last.clone().expect("a list given before");
        let mut again = ranked(&heard);
        assert_eq!(again.len(), list.ranked_messages.len(), "the same messages");
        for each in &mut again {
            let content = &each.decoded_message.content;
            let mut before = list.ranked_messages.iter();
            let same = before.find(|b| b.decoded_message.content == *content);
            each.decoded_message = same.expect("a message of the list").decoded_message.clone();
        }
        list.ranked_messages = again;
        self.give(list);
    }

    fn give(&mut self, list: rk::RankedList) {
        self.last = Some(list.clone());
        self.shack.borrow_mut().tell(|q| q.ranked_list(&list));
        if self.auto_on {
            self.auto.ranked_list(list);
        }
        self.hand_on();
    }

    /// Hands each QSOEnded of the QSO on to Auto.
    fn hand_on(&mut self) {
        loop {
            let ends: Vec<QSOEnded> = shack::ends(&self.shack.borrow_mut().take());
            if ends.is_empty() {
                return;
            }
            for qso_ended in ends {
                self.ended.push(qso_ended.how_ended == QSOEnd::Logged);
                if self.auto_on {
                    self.auto.qso_ended(qso_ended);
                }
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Changes.

    /// The operator switches Auto on: the station makes a new one.
    pub fn switch_auto_on(&mut self) {
        self.set_auto_on(true);
        self.auto = switched_on(&self.around);
        self.hand_on();
    }

    /// The operator switches Auto off: the station lets it go.
    pub fn switch_auto_off(&mut self) {
        self.set_auto_on(false);
        self.auto.switched_off();
        self.hand_on();
    }

    fn set_auto_on(&mut self, on: bool) {
        self.auto_on = on;
        self.shack.borrow().values.borrow_mut().auto_on = on;
    }

    /// The operator double-clicks this message, one given before; the StartRefused that goes back
    /// to that list.
    pub fn double_click(
        &mut self,
        list: List,
        message: &bp::DecodedMessage,
    ) -> Option<StartRefused> {
        let ranked_message = ranked(&[heard(message.clone())]).remove(0);
        let station_chosen = ms::StationChosen { ranked_message };
        let refused = if self.auto_on {
            self.auto.station_chosen(station_chosen)
        } else {
            match list {
                List::BandActivity => self.manual_selector.station_chosen(station_chosen),
                List::RxFrequency => self
                    .manual_selector
                    .station_chosen_in_rx_frequency(station_chosen),
            }
            let given = std::mem::take(&mut *self.around.refused.borrow_mut());
            let mut to_this_list = given.into_iter().filter(|(to, _)| *to == list);
            to_this_list.next().map(|(_, refused)| refused)
        };
        self.hand_on();
        refused
    }

    /// The operator calls CQ, which he can while Auto is off.
    pub fn operator_calls_cq(&mut self) {
        assert!(!self.auto_on, "inconclusive: the page holds the CQ back");
        self.manual_selector.start_cq(StartCQ);
        self.hand_on();
    }

    /// The operator cancels the next station.
    pub fn operator_cancels(&mut self) {
        if self.auto_on {
            self.auto.drop_next_station(DropNextStation);
        }
        self.hand_on();
    }

    /// The operator's Halt QSO as the page gives it: while Auto is on the DropNextStation first.
    pub fn halt_qso(&mut self) {
        self.operator_cancels();
        self.operator_halts();
    }

    /// The operator halts the QSO.
    pub fn operator_halts(&mut self) {
        self.shack.borrow_mut().halt();
        self.hand_on();
    }

    pub fn set_receive_ready(&mut self, receive_ready: bool) {
        self.values.borrow_mut().receive_ready = receive_ready;
        self.shack.borrow_mut().set_receive_ready(receive_ready);
        self.auto.receive_ready_changed();
        self.hand_on();
    }

    /// The settings change and tell Auto of this attribute.
    pub fn settings(&mut self, attribute: SettingsAttribute, change: impl FnOnce(&mut Values)) {
        change(&mut self.values.borrow_mut());
        self.auto.settings_changed(attribute);
        self.hand_on();
    }

    pub fn set_activity(&mut self, activity: Activity) {
        self.shack.borrow_mut().set_activity(activity);
        self.auto.station_changed(StationAttribute::ActivityInForce);
        self.hand_on();
    }

    // -----------------------------------------------------------------------------------------
    // What is seen.

    /// What Auto asked since the last time.
    pub fn asked(&mut self) -> Vec<Asked> {
        std::mem::take(&mut *self.around.asked.borrow_mut())
    }

    /// The QSOEnded handed on since the last time.
    pub fn ends(&mut self) -> Vec<bool> {
        std::mem::take(&mut self.ended)
    }

    /// The other station of the QSO in progress.
    pub fn other(&self) -> Option<String> {
        self.shack.borrow().other()
    }

    pub fn active(&self) -> bool {
        self.shack.borrow().active()
    }

    pub fn is_auto_on(&self) -> bool {
        self.auto_on
    }

    /// nextStation, as the page has it from Auto; none while Auto is off.
    pub fn next_station(&self) -> Option<NextStation> {
        self.auto.next_station().filter(|_| self.auto_on)
    }

    /// waitReason, as the page has it from Auto; none while Auto is off.
    pub fn wait_reason(&self) -> Option<WaitReason> {
        self.auto.wait_reason().filter(|_| self.auto_on)
    }

    /// The message transmit has to send.
    pub fn to_send(&self) -> Option<String> {
        self.shack.borrow().text()
    }

    /// The callsign of the last record in the shack log.
    pub fn logged_last(&self) -> Option<String> {
        let shack = self.shack.borrow();
        let log = shack.log.borrow();
        log.station_logged_last().map(|last| last.callsign.clone())
    }

    /// Whom the QSO gave up last, and why.
    pub fn left(&self) -> Option<Leaving> {
        self.around.of_qso(|q| q.left().cloned())
    }

    /// remaining of the QSO's leave count.
    #[track_caller]
    pub fn remaining(&self) -> i64 {
        let leave_count = self.around.of_qso(|q| q.leave_count());
        leave_count.expect("a leave count").remaining
    }
}

fn manual_selector(around: &Around) -> ms::ManualSelector {
    ms::ManualSelector::new(ms::ManualSelectorSeams {
        qso: Box::new(around.clone()),
        manual_choice: Box::new(AtList(List::BandActivity, around.clone())),
        rx_frequency_choice: Box::new(AtList(List::RxFrequency, around.clone())),
        manual_cq: Box::new(around.clone()),
    })
}

fn switched_on(around: &Around) -> Auto {
    Auto::new(AutoSeams {
        qso: Box::new(around.clone()),
        settings: Box::new(around.clone()),
        receive: Box::new(around.clone()),
        transmit: Box::new(around.clone()),
        station: Box::new(around.clone()),
        journal: Box::new(around.clone()),
    })
}

// ---------------------------------------------------------------------------------------------
// The RankedList.

fn ranked(heard: &[Heard]) -> Vec<rk::RankedMessage> {
    let mut rank = 0;
    let mut messages = Vec::new();
    for each in heard {
        if each.ranked {
            rank += 1;
        }
        let to_own = each.message.content.starts_with(OWN);
        messages.push(rk::RankedMessage {
            decoded_message: of_ranking(&each.message),
            dxpedition_addressee: None,
            rank: each.ranked.then_some(rank),
            result_kind: each.ranked.then_some(match to_own {
                true => rk::RankingResultKind::CallsOwnCallsign,
                false => rk::RankingResultKind::Candidate,
            }),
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
        });
    }
    messages
}
