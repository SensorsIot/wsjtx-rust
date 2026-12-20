//! The Bench of the tests of Auto: Auto over the real QSO, which the Bench of the QSO's own tests
//! runs with the real settings, ShackTime, Receive and ShackLog.
//!
//! A test gives the items and values Auto's ports take: each period's decoded messages, which the
//! QSO gets first, as the shack gives them, and the RankedList made of them; the selection with the
//! keys of the test; the free slots; and what the station binds. TestFakes stand at the station,
//! which is above Auto, and at transmit: a recorder that takes every SetTxOffset at once, so that
//! its place before the start it belongs to is seen.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wstx_auto::*;
use wstx_bandpicture as bp;
use wstx_qso::{CallStation, HaltQSO, QSOEnded, QSOExchange, SetTxOffset, StartCQ};
use wstx_ranking as rk;
use wstx_receive::{FreeSlotStatus, PeriodParity};
use wstx_settings::{
    builtin_operating_strategies, contest_table, Activity, AutoKeys, Contest, LeaveMode,
    OperatingMode, OperatingStrategy,
};

#[path = "../../../qso/tests/common/mod.rs"]
pub mod shack;

pub use shack::{fox, free_slots, standard, HIS, HZ, LOUD_DB, MINUTE_MS, OTHER, OWN, T0};
pub use wstx_receive::PeriodParity::{Even, Odd};
pub use wstx_settings::OperatingMode::{Ft4, Ft8};

/// A station beside HIS and OTHER.
pub const THIRD: &str = "G4ABC";
pub const BAND: &str = "20m";
/// The Tx offset at the start; it is a candidate of the Tx offset choice.
pub const TX: i64 = 1700;
pub const MINUTES: i64 = MINUTE_MS;

/// What Auto asked of its ports, in the order of all of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// CallStation, by the text of its received message.
    Call(String),
    StartCq,
    Halt,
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
    pub contest_result: Option<rk::ContestRankingResult>,
}

pub fn heard(message: bp::DecodedMessage) -> Heard {
    Heard {
        message,
        ranked: true,
        contest_result: None,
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
    pub fn at(mut self, hz: f64) -> Heard {
        self.message.frequency_hz = hz;
        self
    }
    pub fn worth(mut self, new_multiplier: bool, points: u32) -> Heard {
        self.contest_result = Some(rk::ContestRankingResult {
            duplicate_qso: false,
            new_multiplier,
            points: Some(points),
        });
        self
    }
}

/// The keys of the tests: left after 3 unanswered calls, 5 while he hears the station; no move, no
/// CQ.
pub fn keys() -> AutoKeys {
    AutoKeys {
        leave_mode: LeaveMode::Calls,
        leave_calls: Some(3),
        leave_calls_heard: Some(5),
        gone_minutes: None,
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

/// The keys of a contest: left at the third change point, one at every second unanswered call.
pub fn contest_keys() -> AutoKeys {
    AutoKeys {
        leave_mode: LeaveMode::Contest,
        leave_calls: None,
        leave_calls_heard: None,
        tx_changes: Some(2),
        move_every_heard: 2,
        move_every_not_heard: 2,
        move_every_no_reports: 2,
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

/// Two contests without a special activity.
pub const CONTEST: &str = "ft8_activity";
pub const OTHER_CONTEST: &str = "iaru_50_mgm";

/// What the settings, the station and the band picture give Auto. What the QSO reads too stands in
/// the values of its Bench: the OperatingMode, the activity, the QSO exchange, the own parity, the
/// last transmission, the Tx offset and the free slots.
#[derive(Debug, Clone)]
pub struct Values {
    pub strategy: OperatingStrategy,
    pub contest: Option<Contest>,
    pub callsign: String,
    pub grid_locator: String,
    pub band: Option<String>,
    pub receive_ready: bool,
    pub psk_spots_in_use: bool,
    pub heard_by: Vec<String>,
    pub sending_psk_spots: Vec<String>,
}

#[derive(Clone)]
struct Around {
    shack: Rc<RefCell<shack::Bench>>,
    values: Rc<RefCell<Values>>,
    asked: Rc<RefCell<Vec<Asked>>>,
    /// Every decoded message given.
    heard: Rc<RefCell<Vec<bp::DecodedMessage>>>,
    sends_no_more: Rc<Cell<bool>>,
}

impl Around {
    fn ask(&self, asked: Asked) {
        self.asked.borrow_mut().push(asked);
    }
    fn of_qso<T>(&self, of: impl FnOnce(&wstx_qso::QSO) -> T) -> T {
        of(&self.shack.borrow().qso)
    }
    fn of_shack<T>(&self, of: impl FnOnce(&shack::Values) -> T) -> T {
        of(&self.shack.borrow().values.borrow())
    }
}

impl QsoSeam for Around {
    fn call_station(&mut self, received: rk::band_picture::DecodedMessage) {
        self.ask(Asked::Call(received.content.clone()));
        let heard = self.heard.borrow();
        let same = |m: &&bp::DecodedMessage| {
            m.content == received.content && m.period_start_ms == received.period_start_ms
        };
        let found = heard.iter().find(same);
        let received_message = found.expect("a message of a list Auto was given").clone();
        let call = CallStation { received_message };
        self.shack.borrow_mut().tell(|q| q.call_station(call));
    }
    fn start_cq(&mut self, start_cq: StartCQ) {
        self.ask(Asked::StartCq);
        self.shack.borrow_mut().tell(|q| q.start_cq(start_cq));
    }
    fn halt_qso(&mut self, halt_qso: HaltQSO) {
        self.ask(Asked::Halt);
        self.sends_no_more.set(false);
        self.shack.borrow_mut().tell(|q| q.halt_qso(halt_qso));
    }
    fn qso_active(&self) -> bool {
        self.of_qso(|q| q.a_priori_context().qso_active)
    }
    fn started(&self) -> bool {
        self.of_qso(|q| q.started())
    }
    fn other_callsign(&self) -> Option<String> {
        self.of_qso(|q| q.a_priori_context().other_callsign)
    }
    fn message_to_send(&self) -> Option<String> {
        if self.sends_no_more.get() {
            return None;
        }
        self.of_qso(|q| q.message_to_send().map(String::from))
    }
    fn busy_with(&self) -> Option<String> {
        self.of_qso(|q| q.busy_with().map(String::from))
    }
    fn qso_exchange_rcvd(&self) -> Option<QSOExchange> {
        self.of_qso(|q| q.qso_exchange_rcvd().cloned())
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
        self.of_shack(|v| v.free_slots.clone())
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
    fn band(&self) -> Option<String> {
        self.values.borrow().band.clone()
    }
    fn activity_in_force(&self) -> Activity {
        self.of_shack(|v| v.activity)
    }
    fn own_parity(&self) -> PeriodParity {
        self.of_shack(|v| v.own_parity)
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.of_shack(|v| v.last_transmission_start_ms)
    }
    fn qso_exchange(&self) -> Option<String> {
        self.of_shack(|v| v.qso_exchange.clone())
    }
    fn psk_spots_in_use(&self) -> bool {
        self.values.borrow().psk_spots_in_use
    }
    fn heard_by(&self) -> Vec<String> {
        self.values.borrow().heard_by.clone()
    }
    fn sending_psk_spots(&self) -> Vec<String> {
        self.values.borrow().sending_psk_spots.clone()
    }
}

/// How the list of a period comes.
#[derive(Debug, Clone, Copy)]
pub struct How {
    pub complete: bool,
    pub off_band: bool,
    /// The list comes before the QSO has taken the period's messages.
    pub before_the_qso: bool,
}

pub const AS_EVER: How = How {
    complete: true,
    off_band: false,
    before_the_qso: false,
};

/// Auto with the shack around it; its times are ms after T0, as in the QSO's Bench.
pub struct Bench {
    pub auto: Auto,
    pub shack: Rc<RefCell<shack::Bench>>,
    pub values: Rc<RefCell<Values>>,
    around: Around,
    numbers: u32,
    /// The QSOEnded handed on since the last `ends`, each by its wasLogged.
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
        let mut station = Values {
            strategy: strategy(auto_keys),
            contest: None,
            callsign: OWN.into(),
            grid_locator: shack::OWN_GRID.into(),
            band: Some(BAND.into()),
            receive_ready: true,
            psk_spots_in_use: false,
            heard_by: Vec::new(),
            sending_psk_spots: Vec::new(),
        };
        values(&mut station);
        let mut bench = shack::Bench::with(|s| {
            s.values.tx_offset_hz = TX as f64;
            shack(s);
        });
        before(&mut bench);
        bench.set_auto(true);
        bench.take();
        let around = Around {
            shack: Rc::new(RefCell::new(bench)),
            values: Rc::new(RefCell::new(station)),
            asked: Rc::default(),
            heard: Rc::default(),
            sends_no_more: Rc::default(),
        };
        let mut b = Bench {
            auto: switched_on(&around),
            shack: around.shack.clone(),
            values: around.values.clone(),
            around,
            numbers: 0,
            ended: Vec::new(),
        };
        b.hand_on();
        b
    }

    /// Auto is switched off, and on again at once.
    pub fn off_and_on(&mut self) {
        self.auto = switched_on(&self.around);
        self.hand_on();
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

    /// The next whole period of the own parity ends with this list.
    pub fn own_list(&mut self, heard: Vec<Heard>) {
        let own = self.shack.borrow().values.borrow().own_parity;
        let start = self.shack.borrow().next_period(own);
        self.list_of(start, heard, AS_EVER);
    }

    /// The period that starts at `start` ends with this list, in this order.
    pub fn list_of(&mut self, start: i64, heard: Vec<Heard>, how: How) {
        let end = start + self.period_ms();
        self.shack.borrow_mut().to(end);
        self.hand_on();
        let first_number = self.numbers;
        let mut messages = Vec::new();
        for mut each in heard {
            each.message.period_start_ms = T0 + start;
            each.message.message_number = self.numbers;
            self.numbers += 1;
            self.around.heard.borrow_mut().push(each.message.clone());
            messages.push(each);
        }
        let list = rk::RankedList {
            period_decoded: rk::receive::PeriodDecoded {
                period_start_ms: T0 + start,
                first_number,
                next_number: self.numbers,
                complete: how.complete,
                transmit_period: false,
                decoded_late: false,
            },
            ranked_messages: ranked(&messages),
            off_band: how.off_band,
            tally: None,
        };
        if how.before_the_qso {
            self.give(list.clone());
        }
        for each in messages {
            let mut shack = self.shack.borrow_mut();
            shack.hear_now(each.message, start);
            drop(shack);
            self.hand_on();
        }
        if !how.before_the_qso {
            self.give(list);
        }
    }

    fn give(&mut self, list: rk::RankedList) {
        self.auto.ranked_list(list);
        self.hand_on();
    }

    /// Hands each QSOEnded of the QSO on to Auto, its selector.
    fn hand_on(&mut self) {
        loop {
            let ended = shack::ended(&self.shack.borrow_mut().take());
            if ended.is_empty() {
                return;
            }
            for was_logged in ended {
                self.ended.push(was_logged);
                self.auto.qso_ended(QSOEnded { was_logged });
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Changes.

    /// The operator halts the QSO.
    pub fn operator_halts(&mut self) {
        self.shack.borrow_mut().halt();
        self.hand_on();
    }

    /// The condition the real QSO cannot be made to show while Auto is on: its message to send is
    /// absent until its end.
    pub fn qso_sends_no_more(&mut self) {
        self.around.sends_no_more.set(true);
    }

    pub fn set_receive_ready(&mut self, receive_ready: bool) {
        self.values.borrow_mut().receive_ready = receive_ready;
        self.auto.receive_ready_changed();
        self.hand_on();
    }

    /// The settings change and tell Auto of this attribute.
    pub fn settings(&mut self, attribute: SettingsAttribute, change: impl FnOnce(&mut Values)) {
        change(&mut self.values.borrow_mut());
        self.auto.settings_changed(attribute);
        self.hand_on();
    }

    pub fn select_contest(&mut self, contest: Option<Contest>) {
        self.settings(SettingsAttribute::SelectedContest, |v| v.contest = contest);
    }

    /// The strategy selected is given with these keys.
    pub fn change_keys(&mut self, auto_keys: AutoKeys) {
        self.values.borrow_mut().strategy.auto_keys = auto_keys;
        self.auto
            .station_changed(StationAttribute::SelectedStrategy);
        self.hand_on();
    }

    pub fn set_activity(&mut self, activity: Activity) {
        self.shack.borrow_mut().set_activity(activity);
        self.auto.station_changed(StationAttribute::ActivityInForce);
        self.hand_on();
    }

    pub fn set_qso_exchange(&mut self, qso_exchange: Option<&str>) {
        self.shack.borrow_mut().set_qso_exchange(qso_exchange);
        self.auto.station_changed(StationAttribute::QsoExchange);
        self.hand_on();
    }

    pub fn set_free_slots(&mut self, free: FreeSlotStatus) {
        let shack = self.shack.borrow();
        shack.values.borrow_mut().free_slots = Some(free);
    }

    /// He hears the station by PSK Reporter's spots, or does not and sends spots.
    pub fn psk(&mut self, hears: bool) {
        let mut values = self.values.borrow_mut();
        values.psk_spots_in_use = true;
        values.heard_by = if hears { vec![HIS.into()] } else { vec![] };
        values.sending_psk_spots = vec![HIS.into()];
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

    pub fn tx_offset(&self) -> i64 {
        self.shack.borrow().values.borrow().tx_offset_hz as i64
    }

    /// remaining of the leave count.
    #[track_caller]
    pub fn remaining(&self) -> i64 {
        self.auto.leave_count().expect("a leave count").remaining
    }
}

fn switched_on(around: &Around) -> Auto {
    Auto::new(AutoSeams {
        qso: Box::new(around.clone()),
        settings: Box::new(around.clone()),
        receive: Box::new(around.clone()),
        transmit: Box::new(around.clone()),
        station: Box::new(around.clone()),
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
            contest_result: each.contest_result,
            dxcc_entity: None,
            grid_distance: None,
            flags: Vec::new(),
            callsign_standing: None,
            highlight: None,
        });
    }
    messages
}

/// The decoded message as ranking gives it.
fn of_ranking(message: &bp::DecodedMessage) -> rk::band_picture::DecodedMessage {
    use rk::band_picture as rp;
    let (family, fields) = match message.fields.as_ref().expect("a message with fields") {
        bp::PayloadFields::Standard(f) => (
            rp::MessageFamily::Standard,
            rp::PayloadFields::Standard(rp::StandardFields {
                to_callsign: callsign(&f.to_callsign),
                from_callsign: callsign(&f.from_callsign),
                ack: f.ack,
                exchange: exchange(&f.exchange),
            }),
        ),
        bp::PayloadFields::Dxpedition(f) => (
            rp::MessageFamily::Dxpedition,
            rp::PayloadFields::Dxpedition(rp::DXpeditionFields {
                first_callsign: callsign(&f.first_callsign),
                second_callsign: callsign(&f.second_callsign),
                hashed_callsign: callsign(&f.hashed_callsign),
                report_db: f.report_db,
            }),
        ),
        other => panic!("no test of Auto gives {other:?}"),
    };
    rp::DecodedMessage {
        content: message.content.clone(),
        frequency_hz: message.frequency_hz,
        period_start_ms: message.period_start_ms,
        snr_db: message.snr_db,
        dt_s: message.dt_s,
        a_priori: message.a_priori,
        low_confidence: message.low_confidence,
        family: Some(family),
        fields: Some(fields),
        message_number: message.message_number,
        for_rx_frequency: message.for_rx_frequency,
    }
}

fn callsign(field: &bp::CallsignField) -> rk::band_picture::CallsignField {
    use rk::band_picture::CallsignFieldKind as Kind;
    rk::band_picture::CallsignField {
        callsign_kind: match field.callsign_kind {
            bp::CallsignFieldKind::IsCallsign => Kind::IsCallsign,
            bp::CallsignFieldKind::IsToken => Kind::IsToken,
            bp::CallsignFieldKind::IsHash => Kind::IsHash,
        },
        text: field.text.clone(),
        hash_bits: field.hash_bits,
        hash_value: field.hash_value,
    }
}

fn exchange(of: &bp::QSOExchange) -> rk::qso::QSOExchange {
    use bp::QSOExchangeKind as From;
    use rk::qso::QSOExchangeKind as To;
    rk::qso::QSOExchange {
        exchange_kind: match of.exchange_kind {
            From::Blank => To::Blank,
            From::Grid => To::Grid,
            From::Report => To::Report,
            From::RogerOr73 => To::RogerOr73,
            From::StateOrProvince => To::StateOrProvince,
            From::Serial => To::Serial,
        },
        text_value: of.text_value.clone(),
        numeric_value: of.numeric_value,
    }
}
