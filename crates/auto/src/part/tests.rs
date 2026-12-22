//! The inside of Auto: the order in which lists, QSOEnded and the values of other threads can
//! reach it, and the counts of its work. The Tx offset choice is the QSO's; a plain one stands in.

use std::cell::RefCell;
use std::rc::Rc;

use wsjt_rust_qso::{
    Activity, ChoicePurpose, HaltQSO, PeriodParity, QSOEnded, QSOExchange, SetTxOffset, StartCQ,
    TxChoice,
};
use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DecodedMessage, PayloadFields, StandardFields,
};
use wsjt_rust_ranking::qso::QSOExchangeKind;
use wsjt_rust_ranking::receive::PeriodDecoded;
use wsjt_rust_ranking::{RankedList, RankedMessage, RankingResultKind};
use wsjt_rust_receive::FreeSlotStatus;
use wsjt_rust_settings::{
    builtin_operating_strategies, contest_table, Contest, LeaveMode, OperatingMode,
    OperatingStrategy,
};

use super::{Auto, AutoSeams};
use crate::port::{LeaveCount, LeaveReason, WaitReason};
use crate::seams::{
    QsoSeam, ReceiveSeam, SettingsAttribute, SettingsSeam, StationSeam, TransmitSeam,
};

const PERIOD_MS: i64 = 15_000;
const CALL_HZ: f64 = 1500.0;

struct World {
    given: Vec<String>,
    active: bool,
    started: bool,
    other: Option<String>,
    message: Option<String>,
    busy: Option<String>,
    starts_nothing: Vec<String>,
    strategy: OperatingStrategy,
    contest: Option<Contest>,
    receive_ready: bool,
    /// The Tx offset transmit has published; a SetTxOffset shows at `publish`.
    tx_offset_hz: f64,
    asked_hz: Option<f64>,
    last_transmission_start_ms: Option<i64>,
    heard_by: Vec<String>,
    kept_callsigns: Vec<String>,
}

#[derive(Clone)]
struct Fake(Rc<RefCell<World>>);

impl QsoSeam for Fake {
    fn call_station(&mut self, received_message: DecodedMessage) {
        let mut world = self.0.borrow_mut();
        let callsign = crate::message::sender(&received_message).expect("a station is called");
        world.given.push(format!("call {callsign}"));
        if !world.starts_nothing.contains(&callsign) {
            world.active = true;
            world.other = Some(callsign);
            world.message = Some("Tx1".to_owned());
        }
    }
    fn start_cq(&mut self, _start_cq: StartCQ) {
        let mut world = self.0.borrow_mut();
        world.given.push("cq".to_owned());
        world.active = true;
        world.other = None;
        world.message = Some("Tx6".to_owned());
    }
    fn halt_qso(&mut self, _halt_qso: HaltQSO) {
        let mut world = self.0.borrow_mut();
        world.given.push("halt".to_owned());
        world.end();
    }
    fn qso_active(&self) -> bool {
        self.0.borrow().active
    }
    fn started(&self) -> bool {
        self.0.borrow().started
    }
    fn other_callsign(&self) -> Option<String> {
        self.0.borrow().other.clone()
    }
    fn message_to_send(&self) -> Option<String> {
        self.0.borrow().message.clone()
    }
    fn busy_with(&self) -> Option<String> {
        self.0.borrow().busy.clone()
    }
    fn qso_exchange_rcvd(&self) -> Option<QSOExchange> {
        None
    }
}

impl SettingsSeam for Fake {
    fn operating_strategies(&self) -> Vec<OperatingStrategy> {
        vec![self.0.borrow().strategy.clone()]
    }
    fn contests(&self) -> Vec<Contest> {
        self.0.borrow().contest.iter().cloned().collect()
    }
    fn selected_contest(&self) -> Option<Contest> {
        self.0.borrow().contest.clone()
    }
    fn callsign(&self) -> String {
        "HB9BLA".to_owned()
    }
    fn grid_locator(&self) -> String {
        "JN47".to_owned()
    }
}

impl ReceiveSeam for Fake {
    fn receive_ready(&self) -> bool {
        self.0.borrow().receive_ready
    }
    fn free_slot_status(&self) -> Option<FreeSlotStatus> {
        None
    }
}

impl TransmitSeam for Fake {
    fn tx_offset_hz(&self) -> f64 {
        self.0.borrow().tx_offset_hz
    }
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        let mut world = self.0.borrow_mut();
        world
            .given
            .push(format!("offset {}", set_tx_offset.frequency_hz));
        world.asked_hz = Some(set_tx_offset.frequency_hz);
    }
}

impl StationSeam for Fake {
    fn selected_strategy(&self) -> OperatingStrategy {
        self.0.borrow().strategy.clone()
    }
    fn operating_mode(&self) -> OperatingMode {
        OperatingMode::Ft8
    }
    fn band(&self) -> Option<String> {
        Some("20m".to_owned())
    }
    fn activity_in_force(&self) -> Activity {
        Activity::None
    }
    fn own_parity(&self) -> PeriodParity {
        PeriodParity::Odd
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.0.borrow().last_transmission_start_ms
    }
    fn qso_exchange(&self) -> Option<String> {
        None
    }
    fn psk_spots_in_use(&self) -> bool {
        true
    }
    fn heard_by(&self) -> Vec<String> {
        self.0.borrow().heard_by.clone()
    }
    fn sending_psk_spots(&self) -> Vec<String> {
        Vec::new()
    }
    fn kept_callsigns(&self) -> Vec<String> {
        self.0.borrow().kept_callsigns.clone()
    }
}

impl World {
    fn end(&mut self) {
        self.active = false;
        self.started = false;
        self.other = None;
        self.message = None;
        self.busy = None;
    }
}

fn choice(
    _status: Option<&FreeSlotStatus>,
    _mode: OperatingMode,
    tx_offset_hz: f64,
    _signals_hz: &[i64],
    purpose: ChoicePurpose,
) -> Option<TxChoice> {
    let tx_offset_hz = match purpose {
        ChoicePurpose::ForMove => tx_offset_hz as i64 + 200,
        _ => CALL_HZ as i64,
    };
    Some(TxChoice {
        tx_offset_hz,
        level_db: None,
    })
}

struct Bench {
    auto: Auto,
    world: Rc<RefCell<World>>,
}

impl Bench {
    fn new(strategy: impl FnOnce(&mut OperatingStrategy)) -> Self {
        Self::with(strategy, |_| {})
    }

    fn with(strategy: impl FnOnce(&mut OperatingStrategy), world: impl FnOnce(&mut World)) -> Self {
        let mut selected = builtin_operating_strategies().remove(0);
        // Unless a test says otherwise no move comes between its calls.
        selected.auto_keys.move_every_no_reports = 0;
        strategy(&mut selected);
        let mut start = World {
            given: Vec::new(),
            active: false,
            started: false,
            other: None,
            message: None,
            busy: None,
            starts_nothing: Vec::new(),
            strategy: selected,
            contest: None,
            receive_ready: true,
            tx_offset_hz: CALL_HZ,
            asked_hz: None,
            last_transmission_start_ms: None,
            heard_by: Vec::new(),
            kept_callsigns: Vec::new(),
        };
        world(&mut start);
        let world = Rc::new(RefCell::new(start));
        let fake = || Box::new(Fake(world.clone()));
        let auto = Auto::with_choice(
            AutoSeams {
                qso: fake(),
                settings: fake(),
                receive: fake(),
                transmit: fake(),
                station: fake(),
            },
            choice,
        );
        Self { auto, world }
    }

    fn list(&mut self, period: i64, ranked_messages: Vec<RankedMessage>) {
        self.auto.ranked_list(list(period, ranked_messages));
        self.publish();
    }

    /// The station transmits in a period, whose list is then taken.
    fn transmit(&mut self, period: i64) {
        self.world.borrow_mut().last_transmission_start_ms = Some(period * PERIOD_MS);
        self.list(period, Vec::new());
    }

    fn publish(&mut self) {
        let mut world = self.world.borrow_mut();
        if let Some(hz) = world.asked_hz.take() {
            world.tx_offset_hz = hz;
        }
    }

    fn ended(&mut self, was_logged: bool) {
        self.auto.qso_ended(QSOEnded { was_logged });
    }

    fn given(&self) -> Vec<String> {
        std::mem::take(&mut self.world.borrow_mut().given)
    }
}

fn list(period: i64, ranked_messages: Vec<RankedMessage>) -> RankedList {
    RankedList {
        period_decoded: PeriodDecoded {
            period_start_ms: period * PERIOD_MS,
            first_number: 0,
            next_number: 0,
            complete: true,
            transmit_period: false,
            decoded_late: false,
        },
        ranked_messages,
        off_band: false,
        tally: None,
    }
}

fn standard(to: &str, from: &str, tail: &str, period: i64, frequency_hz: f64) -> DecodedMessage {
    let field = |kind, text: &str| CallsignField {
        callsign_kind: kind,
        text: Some(text.to_owned()),
        hash_bits: None,
        hash_value: None,
    };
    let to_kind = if to == "CQ" {
        CallsignFieldKind::IsToken
    } else {
        CallsignFieldKind::IsCallsign
    };
    DecodedMessage {
        content: format!("{to} {from} {tail}").trim().to_owned(),
        frequency_hz,
        period_start_ms: period * PERIOD_MS,
        snr_db: 0,
        dt_s: 0.0,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: Some(PayloadFields::Standard(StandardFields {
            to_callsign: field(to_kind, to),
            from_callsign: field(CallsignFieldKind::IsCallsign, from),
            ack: false,
            exchange: wsjt_rust_ranking::qso::QSOExchange {
                exchange_kind: QSOExchangeKind::Blank,
                text_value: None,
                numeric_value: None,
            },
        })),
        message_number: 1,
        for_rx_frequency: false,
    }
}

pub(crate) fn cq(from: &str, period: i64, frequency_hz: f64) -> DecodedMessage {
    standard("CQ", from, "", period, frequency_hz)
}

pub(crate) fn ranked(decoded_message: DecodedMessage, rank: u32) -> RankedMessage {
    RankedMessage {
        rank: Some(rank),
        result_kind: Some(RankingResultKind::Candidate),
        ..unranked(decoded_message)
    }
}

fn unranked(decoded_message: DecodedMessage) -> RankedMessage {
    RankedMessage {
        decoded_message,
        dxpedition_addressee: None,
        rank: None,
        result_kind: None,
        grey: false,
        why: None,
        contest_result: None,
        dxcc_entity: None,
        grid_distance: None,
        flags: Vec::new(),
        callsign_standing: None,
        highlight: None,
    }
}

#[test]
fn the_station_left_at_a_list_is_followed_by_the_next_of_that_list() {
    let mut bench = Bench::new(|s| s.auto_keys.leave_calls = Some(1));
    bench.list(0, vec![ranked(cq("K1ABC", 0, 800.0), 0)]);
    bench.transmit(1);
    bench.list(
        2,
        vec![
            ranked(cq("K1ABC", 2, 800.0), 0),
            ranked(cq("W9XYZ", 2, 900.0), 1),
        ],
    );
    assert_eq!(bench.given(), ["call K1ABC", "halt"]);
    let left = bench.auto.left().expect("a station is left");
    assert_eq!(left.leave_reason, LeaveReason::Repetitions);
    bench.ended(false);
    assert_eq!(bench.given(), ["call W9XYZ"]);
    assert_eq!(bench.auto.retry_pauses().len(), 1);
}

/// "HB9BLA <from> RR73".
fn rr73(from: &str, period: i64) -> DecodedMessage {
    let mut message = standard("HB9BLA", from, "RR73", period, 800.0);
    let Some(PayloadFields::Standard(fields)) = &mut message.fields else {
        panic!("a standard message");
    };
    fields.exchange.exchange_kind = QSOExchangeKind::RogerOr73;
    fields.exchange.text_value = Some("RR73".to_owned());
    message
}

#[test]
fn the_rr73_of_a_kept_station_is_answered_in_his_retry_pause() {
    for kept in [false, true] {
        let mut bench = Bench::new(|s| s.auto_keys.leave_calls = Some(1));
        bench.list(0, vec![ranked(cq("K1ABC", 0, 800.0), 0)]);
        bench.transmit(1);
        bench.list(2, Vec::new());
        assert_eq!(bench.given(), ["call K1ABC", "halt"]);
        bench.ended(false);
        if kept {
            bench.world.borrow_mut().kept_callsigns = vec!["K1ABC".to_owned()];
        }
        bench.list(4, vec![ranked(rr73("K1ABC", 4), 0)]);
        let expected: &[&str] = if kept { &["call K1ABC"] } else { &[] };
        assert_eq!(bench.given(), expected);
    }
}

#[test]
fn a_silent_station_is_left_for_the_rr73_of_a_kept_one() {
    for kept in [false, true] {
        let mut bench = Bench::new(|s| {
            s.auto_keys.leave_calls = Some(9);
            s.auto_keys.leave_for_calling_stations = true;
        });
        bench.list(0, vec![ranked(cq("W9XYZ", 0, 900.0), 0)]);
        bench.transmit(1);
        bench.given();
        if kept {
            bench.world.borrow_mut().kept_callsigns = vec!["K1ABC".to_owned()];
        }
        bench.list(2, vec![ranked(rr73("K1ABC", 2), 0)]);
        let expected: &[&str] = if kept { &["halt"] } else { &[] };
        assert_eq!(bench.given(), expected);
    }
}

#[test]
fn a_transmission_counts_when_the_next_one_has_started_before_the_list() {
    let mut bench = Bench::new(|s| s.auto_keys.leave_calls = Some(3));
    bench.list(0, vec![ranked(cq("K1ABC", 0, 800.0), 0)]);
    bench.transmit(1);
    bench.world.borrow_mut().last_transmission_start_ms = Some(3 * PERIOD_MS);
    bench.list(2, Vec::new());
    let remaining = bench.auto.leave_count().map(|count| count.remaining);
    assert_eq!(remaining, Some(2));
}

#[test]
fn a_list_given_again_is_taken_once() {
    let mut bench = Bench::new(|s| {
        s.auto_keys.cq_when_idle = true;
        s.auto_keys.cq_wait_periods = 2;
    });
    bench.list(0, Vec::new());
    bench.list(0, vec![ranked(cq("K1ABC", 0, 800.0), 0)]);
    assert!(bench.given().is_empty());
    bench.list(1, Vec::new());
    assert_eq!(bench.given(), ["cq"]);
}

#[test]
fn the_list_of_the_completing_message_is_taken_at_the_qso_ended() {
    let completing = || {
        vec![
            ranked(cq("W9XYZ", 2, 900.0), 0),
            unranked(standard("HB9BLA", "K1ABC", "73", 2, 800.0)),
        ]
    };
    let in_qso = || {
        let mut bench = Bench::new(|_| {});
        bench.list(0, vec![ranked(cq("K1ABC", 0, 800.0), 0)]);
        bench.transmit(1);
        bench.given();
        bench
    };

    let mut list_before_the_end = in_qso();
    list_before_the_end.list(2, completing());
    list_before_the_end.world.borrow_mut().end();
    list_before_the_end.ended(true);
    assert_eq!(list_before_the_end.given(), ["call W9XYZ"]);

    let mut list_between_the_end_and_its_item = in_qso();
    list_between_the_end_and_its_item.world.borrow_mut().end();
    list_between_the_end_and_its_item.list(2, completing());
    assert!(list_between_the_end_and_its_item.given().is_empty());
    list_between_the_end_and_its_item.ended(true);
    assert_eq!(list_between_the_end_and_its_item.given(), ["call W9XYZ"]);

    let mut completed_by_a_transmission = in_qso();
    completed_by_a_transmission.list(2, completing());
    {
        let mut world = completed_by_a_transmission.world.borrow_mut();
        world.last_transmission_start_ms = Some(3 * PERIOD_MS);
        world.end();
    }
    completed_by_a_transmission.ended(true);
    assert!(completed_by_a_transmission.given().is_empty());
}

#[test]
fn an_offset_asked_for_counts_before_transmit_has_published_it() {
    let mut bench = Bench::with(
        |_| {},
        |world| {
            world.tx_offset_hz = 700.0;
            world.starts_nothing = vec!["K1ABC".to_owned()];
        },
    );
    bench.list(
        0,
        vec![
            ranked(cq("K1ABC", 0, 800.0), 0),
            ranked(cq("W9XYZ", 0, 900.0), 1),
        ],
    );
    assert_eq!(bench.given(), ["offset 1500", "call K1ABC", "call W9XYZ"]);
}

#[test]
fn a_busy_station_is_moved_off_and_his_paused_calls_count_nothing() {
    let mut bench = Bench::new(|s| s.auto_keys.move_every_no_reports = 1);
    bench.list(0, vec![ranked(cq("K1ABC", 0, 800.0), 0)]);
    bench.transmit(1);
    bench.given();
    bench.world.borrow_mut().busy = Some("G4ABC".to_owned());
    let to_another = |period, hz| vec![unranked(standard("G4ABC", "K1ABC", "-05", period, hz))];
    bench.list(2, to_another(2, 800.0));
    assert!(bench.given().is_empty());
    bench.transmit(3);
    bench.list(4, to_another(4, 1480.0));
    assert_eq!(bench.given(), ["offset 1700"]);
    let count = bench.auto.leave_count().expect("a QSO is in progress");
    assert_eq!(count.remaining, 4);

    bench.world.borrow_mut().busy = None;
    bench.transmit(5);
    bench.list(6, Vec::new());
    assert_eq!(bench.given(), ["offset 1900"]);
}

#[test]
fn the_contest_leave_mode_stays_then_counts_its_change_points() {
    let mut bench = Bench::new(|s| {
        s.auto_keys.leave_mode = LeaveMode::Contest;
        s.auto_keys.tx_changes = Some(1);
        s.auto_keys.move_every_no_reports = 1;
        s.auto_keys.move_every_heard = 1;
    });
    bench.world.borrow_mut().heard_by = vec!["K1ABC".to_owned()];
    bench.list(0, vec![ranked(cq("K1ABC", 0, 800.0), 0)]);
    bench.given();
    let count = |bench: &Bench| bench.auto.leave_count();
    bench.transmit(1);
    bench.list(2, vec![ranked(cq("K1ABC", 2, 800.0), 0)]);
    let staying = LeaveCount {
        remaining: 1,
        staying: true,
    };
    assert_eq!(count(&bench), Some(staying));
    bench.transmit(3);
    bench.list(
        4,
        vec![
            ranked(cq("W9XYZ", 4, 900.0), 0),
            ranked(cq("K1ABC", 4, 800.0), 1),
        ],
    );
    let changed = LeaveCount {
        remaining: 0,
        staying: false,
    };
    assert_eq!(count(&bench), Some(changed));
    assert_eq!(bench.given(), ["offset 1700"]);
    bench.transmit(5);
    bench.list(6, Vec::new());
    assert_eq!(bench.given(), ["halt"]);
    let left = bench.auto.left().expect("a station is left");
    assert_eq!(left.leave_reason, LeaveReason::TxChangesUsed);
}

#[test]
fn until_logged_leaves_after_the_minutes_without_a_decode() {
    let mut bench = Bench::new(|s| {
        s.auto_keys.leave_mode = LeaveMode::UntilLogged;
        s.auto_keys.gone_minutes = Some(1);
    });
    bench.list(0, vec![ranked(cq("K1ABC", 0, 800.0), 0)]);
    bench.list(2, Vec::new());
    let remaining = bench.auto.leave_count().map(|count| count.remaining);
    assert_eq!(remaining, Some(1));
    assert_eq!(bench.given(), ["call K1ABC"]);
    bench.list(4, Vec::new());
    assert_eq!(bench.given(), ["halt"]);
}

#[test]
fn the_cq_ends_at_its_calls_and_the_pause_takes_the_place_of_the_wait() {
    let mut bench = Bench::new(|s| {
        s.auto_keys.cq_when_idle = true;
        s.auto_keys.cq_wait_periods = 1;
        s.auto_keys.cq_calls = 1;
        s.auto_keys.cq_quiet_periods = 2;
    });
    bench.list(0, Vec::new());
    bench.transmit(1);
    bench.list(2, Vec::new());
    assert_eq!(bench.given(), ["cq", "halt"]);
    assert_eq!(bench.auto.cq_pause_left(), Some(2));
    bench.ended(false);
    bench.list(3, Vec::new());
    assert_eq!(bench.auto.cq_pause_left(), Some(1));
    bench.list(4, Vec::new());
    assert_eq!(bench.auto.cq_pause_left(), None);
    assert!(bench.given().is_empty());
    bench.list(5, Vec::new());
    assert_eq!(bench.given(), ["cq"]);
}

#[test]
fn a_qso_found_while_receive_is_not_ready_is_halted_at_once() {
    let bench = Bench::with(
        |_| {},
        |world| {
            world.receive_ready = false;
            world.active = true;
            world.other = Some("K1ABC".to_owned());
            world.message = Some("Tx1".to_owned());
        },
    );
    assert_eq!(bench.given(), ["halt"]);
    assert_eq!(bench.auto.wait_reason(), Some(WaitReason::NoReceive));
}

#[test]
fn the_end_of_the_contest_restarts_the_counts_of_a_started_qso() {
    let mut contest = contest_table().remove(0);
    contest.auto_keys.leave_mode = LeaveMode::Calls;
    contest.auto_keys.leave_calls = Some(4);
    let mut bench = Bench::with(|_| {}, |world| world.contest = Some(contest));
    bench.list(0, vec![ranked(cq("K1ABC", 0, 800.0), 0)]);
    bench.transmit(1);
    bench.list(2, Vec::new());
    bench.given();
    {
        let mut world = bench.world.borrow_mut();
        world.contest = None;
        world.started = true;
    }
    bench
        .auto
        .settings_changed(SettingsAttribute::SelectedContest);
    assert!(bench.given().is_empty());
    assert_eq!(bench.auto.leave_count(), None);
    bench.transmit(3);
    let remaining = bench.auto.leave_count().map(|count| count.remaining);
    assert_eq!(remaining, Some(4));
}
