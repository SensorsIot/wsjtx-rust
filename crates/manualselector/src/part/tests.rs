//! The inside of the manual selector: which transmissions, starts and values of the station its
//! counts take.

use std::cell::RefCell;
use std::rc::Rc;

use wsjt_rust_auto::{LeaveCount, LeaveReason};
use wsjt_rust_qso::{Activity, HaltQSO, PeriodParity, StartCQ, StartRefusal, StartRefused};
use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DecodedMessage, PayloadFields, StandardFields,
};
use wsjt_rust_ranking::qso::{QSOExchange, QSOExchangeKind};
use wsjt_rust_ranking::receive::PeriodDecoded;
use wsjt_rust_ranking::{RankedList, RankedMessage};
use wsjt_rust_settings::{
    builtin_operating_strategies, Contest, LeaveMode, OperatingMode, OperatingStrategy,
};

use super::{ManualSelector, ManualSelectorSeams};
use crate::port::StationChosen;
use crate::seams::{
    ManualCQSeam, ManualChoiceSeam, QsoSeam, SettingsSeam, StationAttribute, StationSeam,
};

const PERIOD_MS: i64 = 15_000;

struct World {
    given: Vec<String>,
    refused: Vec<StartRefusal>,
    active: bool,
    other: Option<String>,
    message: Option<String>,
    /// What the QSO answers every start with.
    refuses: Option<StartRefusal>,
    /// The QSO answers a repeat after a logged QSO, which is no QSO.
    answers_only: bool,
    strategy: OperatingStrategy,
    activity: Activity,
    receive_ready: bool,
    last_transmission_start_ms: Option<i64>,
}

#[derive(Clone)]
struct Fake(Rc<RefCell<World>>);

impl QsoSeam for Fake {
    fn call_station(&mut self, received_message: DecodedMessage) -> Option<StartRefused> {
        let mut world = self.0.borrow_mut();
        world.given.push(received_message.content.clone());
        if let Some(reason) = world.refuses {
            return Some(StartRefused { reason });
        }
        world.active = !world.answers_only;
        world.other = world
            .active
            .then(|| wsjt_rust_auto::plain(received_message.content.trim_start_matches("CQ ")));
        world.message = Some("Tx1".to_owned());
        None
    }
    fn start_cq(&mut self, _start_cq: StartCQ) -> Option<StartRefused> {
        let mut world = self.0.borrow_mut();
        world.given.push("StartCQ".to_owned());
        world.active = true;
        world.other = None;
        world.message = Some("Tx6".to_owned());
        None
    }
    fn halt_qso(&mut self, _halt_qso: HaltQSO) {
        let mut world = self.0.borrow_mut();
        world.given.push("halt".to_owned());
        world.active = false;
        world.other = None;
        world.message = None;
    }
    fn qso_active(&self) -> bool {
        self.0.borrow().active
    }
    fn other_callsign(&self) -> Option<String> {
        self.0.borrow().other.clone()
    }
    fn message_to_send(&self) -> Option<String> {
        self.0.borrow().message.clone()
    }
    fn busy_with(&self) -> Option<String> {
        None
    }
}

impl ManualChoiceSeam for Fake {
    fn start_refused(&mut self, start_refused: StartRefused) {
        self.0.borrow_mut().refused.push(start_refused.reason);
    }
}

impl ManualCQSeam for Fake {
    fn start_refused(&mut self, start_refused: StartRefused) {
        self.0.borrow_mut().refused.push(start_refused.reason);
    }
}

impl SettingsSeam for Fake {
    fn selected_contest(&self) -> Option<Contest> {
        None
    }
    fn callsign(&self) -> String {
        "HB9BLA".to_owned()
    }
}

impl StationSeam for Fake {
    fn selected_strategy(&self) -> OperatingStrategy {
        self.0.borrow().strategy.clone()
    }
    fn operating_mode(&self) -> OperatingMode {
        OperatingMode::Ft8
    }
    fn activity_in_force(&self) -> Activity {
        self.0.borrow().activity
    }
    fn own_parity(&self) -> PeriodParity {
        PeriodParity::Odd
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.0.borrow().last_transmission_start_ms
    }
    fn receive_ready(&self) -> bool {
        self.0.borrow().receive_ready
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

struct Bench {
    selector: ManualSelector,
    world: Rc<RefCell<World>>,
}

impl Bench {
    /// The strategy leaves a station and ends a CQ after `calls` calls.
    fn new(calls: i64) -> Self {
        let mut strategy = builtin_operating_strategies().remove(0);
        strategy.auto_keys.leave_mode = LeaveMode::Calls;
        strategy.auto_keys.leave_calls = Some(calls);
        strategy.auto_keys.cq_calls = calls;
        let world = Rc::new(RefCell::new(World {
            given: Vec::new(),
            refused: Vec::new(),
            active: false,
            other: None,
            message: None,
            refuses: None,
            answers_only: false,
            strategy,
            activity: Activity::None,
            receive_ready: true,
            last_transmission_start_ms: None,
        }));
        let fake = || Box::new(Fake(world.clone()));
        let selector = ManualSelector::new(ManualSelectorSeams {
            qso: fake(),
            manual_choice: fake(),
            rx_frequency_choice: fake(),
            manual_cq: fake(),
            settings: fake(),
            station: fake(),
        });
        Self { selector, world }
    }

    /// The station transmits in a period, and the list of the period after it is taken.
    fn transmit(&mut self, period: i64) {
        self.world.borrow_mut().last_transmission_start_ms = Some(period * PERIOD_MS);
        self.selector.transmission_started();
        self.selector.ranked_list(&empty_list(period + 1));
    }

    fn change(&mut self, attribute: StationAttribute, change: impl FnOnce(&mut World)) {
        change(&mut self.world.borrow_mut());
        self.selector.station_changed(attribute);
    }

    fn given(&self) -> Vec<String> {
        std::mem::take(&mut self.world.borrow_mut().given)
    }

    fn remaining(&self) -> Option<i64> {
        self.selector
            .leave_count()
            .map(|LeaveCount { remaining, .. }| remaining)
    }
}

fn empty_list(period: i64) -> RankedList {
    RankedList {
        period_decoded: PeriodDecoded {
            period_start_ms: period * PERIOD_MS,
            first_number: 0,
            next_number: 0,
            complete: true,
            transmit_period: false,
            decoded_late: false,
        },
        ranked_messages: Vec::new(),
        off_band: false,
        tally: None,
    }
}

fn cq_of(callsign: &str) -> StationChosen {
    let field = |kind, text: &str| CallsignField {
        callsign_kind: kind,
        text: Some(text.to_owned()),
        hash_bits: None,
        hash_value: None,
    };
    let decoded_message = DecodedMessage {
        content: format!("CQ {callsign}"),
        frequency_hz: 1000.0,
        period_start_ms: 0,
        snr_db: 0,
        dt_s: 0.0,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: Some(PayloadFields::Standard(StandardFields {
            to_callsign: field(CallsignFieldKind::IsToken, "CQ"),
            from_callsign: field(CallsignFieldKind::IsCallsign, callsign),
            ack: false,
            exchange: QSOExchange {
                exchange_kind: QSOExchangeKind::Blank,
                text_value: None,
                numeric_value: None,
            },
        })),
        message_number: 1,
        for_rx_frequency: false,
    };
    StationChosen {
        ranked_message: RankedMessage {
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
        },
    }
}

#[test]
fn a_transmission_before_the_click_is_no_unanswered_call_of_the_station_clicked() {
    let mut bench = Bench::new(2);
    bench.selector.station_chosen(cq_of("K1ABC"));
    bench.world.borrow_mut().last_transmission_start_ms = Some(PERIOD_MS);
    bench.selector.transmission_started();
    bench.selector.station_chosen(cq_of("W9XYZ"));
    bench.selector.ranked_list(&empty_list(2));
    assert_eq!(bench.remaining(), Some(2));
    bench.transmit(3);
    assert_eq!(bench.remaining(), Some(1));
    bench.transmit(5);
    assert_eq!(bench.given(), ["CQ K1ABC", "CQ W9XYZ", "halt"]);
    let left = bench.selector.left().expect("a station is left");
    assert_eq!(left.other_callsign, "W9XYZ");
    assert_eq!(left.leave_reason, LeaveReason::Repetitions);
}

#[test]
fn a_refused_click_leaves_the_counts_of_the_qso_in_progress() {
    let mut bench = Bench::new(3);
    bench.selector.station_chosen(cq_of("K1ABC"));
    bench.transmit(1);
    bench.world.borrow_mut().refuses = Some(StartRefusal::AlreadyLogged);
    bench.selector.station_chosen(cq_of("W9XYZ"));
    assert_eq!(bench.world.borrow().refused, [StartRefusal::AlreadyLogged]);
    assert_eq!(bench.remaining(), Some(2));
}

#[test]
fn an_answer_after_a_logged_qso_is_counted_as_no_qso() {
    let mut bench = Bench::new(1);
    bench.world.borrow_mut().answers_only = true;
    bench.selector.station_chosen(cq_of("K1ABC"));
    assert_eq!(bench.selector.leave_count(), None);
    bench.transmit(1);
    assert_eq!(bench.given(), ["CQ K1ABC"]);
    assert_eq!(bench.selector.left(), None);
}

#[test]
fn only_another_selection_starts_the_counts_anew() {
    let mut bench = Bench::new(3);
    bench.selector.station_chosen(cq_of("K1ABC"));
    bench.transmit(1);
    bench.change(StationAttribute::SelectedStrategy, |_| {});
    assert_eq!(bench.remaining(), Some(2));
    bench.change(StationAttribute::SelectedStrategy, |world| {
        world.strategy.name = "another".to_owned();
    });
    assert_eq!(bench.remaining(), Some(3));
}

#[test]
fn nothing_is_counted_as_hound_and_the_counts_start_anew_after_it() {
    let mut bench = Bench::new(2);
    bench.selector.station_chosen(cq_of("K1ABC"));
    bench.transmit(1);
    bench.change(StationAttribute::ActivityInForce, |world| {
        world.activity = Activity::Hound;
    });
    assert_eq!(bench.selector.leave_count(), None);
    bench.transmit(3);
    bench.transmit(5);
    assert_eq!(bench.given(), ["CQ K1ABC"]);
    bench.change(StationAttribute::ActivityInForce, |world| {
        world.activity = Activity::None;
    });
    assert_eq!(bench.remaining(), Some(2));
}

#[test]
fn receive_not_ready_ends_a_qso_and_no_cq_and_refuses_a_click() {
    let mut bench = Bench::new(3);
    bench.selector.station_chosen(cq_of("K1ABC"));
    bench.change(StationAttribute::ReceiveReady, |world| {
        world.receive_ready = false;
    });
    assert_eq!(bench.given(), ["CQ K1ABC", "halt"]);

    bench.selector.start_cq(StartCQ);
    bench
        .selector
        .station_changed(StationAttribute::ReceiveReady);
    bench.selector.station_chosen(cq_of("W9XYZ"));
    assert_eq!(bench.given(), ["StartCQ"]);
    assert_eq!(
        bench.world.borrow().refused,
        [StartRefusal::ReceiveNotReady]
    );
}

#[test]
fn a_cq_ends_at_its_calls_and_a_second_start_cq_does_not_count_anew() {
    let mut bench = Bench::new(2);
    bench.selector.start_cq(StartCQ);
    bench.transmit(1);
    bench.selector.start_cq(StartCQ);
    bench.transmit(3);
    assert_eq!(bench.given(), ["StartCQ", "StartCQ", "halt"]);
}
