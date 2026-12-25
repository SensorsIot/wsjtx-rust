use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use wsjt_rust_bandpicture::{
    CallsignField, CallsignFieldKind, FreeTextFields, QSOExchangeKind, StandardFields,
};
use wsjt_rust_receive::{FreeSlot, FreeSlotGridOffset, FreeSlotStatus};
use wsjt_rust_settings::{contest_table, Contest};
use wsjt_rust_shacklog::CompletedQSO;
use wsjt_rust_shacktime::CurrentTimeMs;

use super::*;
use crate::port::{FoxVerificationAnswer, FoxVerificationQuery, Message};

#[derive(Debug, Clone, PartialEq)]
enum Out {
    Transmit(Option<String>, Option<String>),
    Parity(PeriodParity),
    TxOffset(f64),
    RxOffset(f64),
    Context,
    Ended { was_logged: bool },
    Serial(i64),
    Completed(Box<CompletedQSO>),
    Query(FoxVerificationQuery),
}

struct State {
    out: Vec<Out>,
    now_ms: i64,
    mode: OperatingMode,
    activity: Activity,
    auto_on: bool,
    own_parity: PeriodParity,
    last_transmission_start_ms: Option<i64>,
    previous_rr73_ms: Option<i64>,
    fox_verified_minute_ms: Option<i64>,
    repetition_limit: i64,
    tx_offset_hz: f64,
    free_slot_status: Option<FreeSlotStatus>,
    contest_serial: i64,
    qso_exchange: Option<String>,
    answers: Vec<FoxVerificationAnswer>,
    call_first: bool,
    /// The selected contest and the moment of its selection.
    contest: Option<(Contest, String)>,
}

#[derive(Clone)]
struct World(Rc<RefCell<State>>);

impl World {
    fn set(&self) -> RefMut<'_, State> {
        self.0.borrow_mut()
    }

    fn give(&self, out: Out) {
        self.set().out.push(out);
    }

    /// What the QSO has given since the last call.
    fn taken(&self) -> Vec<Out> {
        std::mem::take(&mut self.set().out)
    }
}

impl SettingsSeam for World {
    fn callsign(&self) -> String {
        "HB9BLA".to_string()
    }
    fn grid_locator(&self) -> String {
        "JN47PM".to_string()
    }
    fn operator_callsign(&self) -> Option<String> {
        None
    }
    fn qso_comment(&self) -> Option<String> {
        None
    }
    fn call_first(&self) -> bool {
        self.0.borrow().call_first
    }
    fn hold_tx(&self) -> bool {
        false
    }
    fn repetition_limit(&self) -> i64 {
        self.0.borrow().repetition_limit
    }
    fn fox_verification_url(&self) -> String {
        String::new()
    }
    fn selected_contest(&self) -> Option<Contest> {
        self.0.borrow().contest.clone().map(|(contest, _)| contest)
    }
    fn contest_selected_at(&self) -> Option<String> {
        self.0.borrow().contest.clone().map(|(_, at)| at)
    }
}

impl StationSeam for World {
    fn operating_mode(&self) -> OperatingMode {
        self.0.borrow().mode
    }
    fn activity_in_force(&self) -> Activity {
        self.0.borrow().activity
    }
    fn qso_exchange(&self) -> Option<String> {
        self.0.borrow().qso_exchange.clone()
    }
    fn auto_on(&self) -> bool {
        self.0.borrow().auto_on
    }
    fn tx_power(&self) -> Option<String> {
        None
    }
    fn propagation_mode(&self) -> Option<String> {
        None
    }
    fn own_parity(&self) -> PeriodParity {
        self.0.borrow().own_parity
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.0.borrow().last_transmission_start_ms
    }
    fn previous_rr73_ms(&self) -> Option<i64> {
        self.0.borrow().previous_rr73_ms
    }
    fn fox_verified_minute_ms(&self) -> Option<i64> {
        self.0.borrow().fox_verified_minute_ms
    }
    fn set_own_parity(&mut self, own_parity: PeriodParity) {
        self.set().own_parity = own_parity;
    }
    fn set_last_transmission_start_ms(&mut self, start_ms: i64) {
        self.set().last_transmission_start_ms = Some(start_ms);
    }
    fn set_previous_rr73_ms(&mut self, rr73_ms: i64) {
        self.set().previous_rr73_ms = Some(rr73_ms);
    }
    fn set_fox_verified_minute_ms(&mut self, minute_ms: Option<i64>) {
        self.set().fox_verified_minute_ms = minute_ms;
    }
}

impl SelectorSeam for World {
    fn qso_ended(&mut self, qso_ended: QSOEnded) {
        self.give(Out::Ended {
            was_logged: qso_ended.was_logged,
        });
    }
}

impl TransmitSeam for World {
    fn message_to_send_changed(&mut self, message: Option<String>, other: Option<String>) {
        self.give(Out::Transmit(message, other));
    }
    fn own_parity_changed(&mut self, own_parity: PeriodParity) {
        self.give(Out::Parity(own_parity));
    }
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        self.give(Out::TxOffset(set_tx_offset.frequency_hz));
    }
    fn tx_offset_hz(&self) -> f64 {
        self.0.borrow().tx_offset_hz
    }
}

impl ReceiveSeam for World {
    fn slice_live(&self) -> bool {
        true
    }
    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        Some(14_074_000.0)
    }
    fn free_slot_status(&self) -> Option<FreeSlotStatus> {
        self.0.borrow().free_slot_status.clone()
    }
    fn set_rx_offset(&mut self, set_rx_offset: SetRxOffset) {
        self.give(Out::RxOffset(set_rx_offset.frequency_hz));
    }
    fn a_priori_context_changed(&mut self) {
        self.give(Out::Context);
    }
}

impl ShackLogSeam for World {
    fn next_contest_serial(&self) -> i64 {
        self.0.borrow().contest_serial
    }
    fn contest_serial_sent(&mut self, sent: ContestSerialSent) {
        self.give(Out::Serial(sent.serial));
    }
    fn completed_qso(&mut self, completed_qso: CompletedQSO) {
        self.give(Out::Completed(Box::new(completed_qso)));
    }
}

impl ShackTimeSeam for World {
    fn current_time(&self) -> CurrentTimeMs {
        CurrentTimeMs(self.0.borrow().now_ms)
    }
}

impl FoxVerificationSeam for World {
    fn query(&mut self, url: &str, query: FoxVerificationQuery) {
        assert_eq!(url, ShackSettings::FOX_VERIFICATION_URL);
        self.give(Out::Query(query));
    }
    fn answers(&mut self) -> Vec<FoxVerificationAnswer> {
        std::mem::take(&mut self.set().answers)
    }
}

impl RandomSeam for World {
    fn random_u64(&mut self) -> u64 {
        7
    }
}

/// A QSO in starting at the shack time 0, in FT8 and odd own periods.
fn qso(activity: Activity) -> (QSO, World) {
    let world = World(Rc::new(RefCell::new(State {
        out: Vec::new(),
        now_ms: 0,
        mode: OperatingMode::Ft8,
        activity,
        auto_on: false,
        own_parity: PeriodParity::Odd,
        last_transmission_start_ms: None,
        previous_rr73_ms: None,
        fox_verified_minute_ms: None,
        repetition_limit: 3,
        tx_offset_hz: 1500.0,
        free_slot_status: None,
        contest_serial: 7,
        qso_exchange: None,
        answers: Vec::new(),
        call_first: true,
        contest: None,
    })));
    let qso = QSO::new(QSOSeams {
        settings: Box::new(world.clone()),
        station: Box::new(world.clone()),
        selector: Box::new(world.clone()),
        transmit: Box::new(world.clone()),
        receive: Box::new(world.clone()),
        shack_log: Box::new(world.clone()),
        shack_time: Box::new(world.clone()),
        fox_verification: Box::new(world.clone()),
        random: Box::new(world.clone()),
    });
    (qso, world)
}

fn decoded(content: &str, period_start_ms: i64, fields: PayloadFields) -> DecodedMessage {
    DecodedMessage {
        content: content.to_string(),
        frequency_hz: 1200.4,
        period_start_ms,
        snr_db: -5,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: Some(fields),
        message_number: 1,
        for_rx_frequency: false,
    }
}

/// A standard message "TO FROM WORD" of plain callsigns.
fn standard(content: &str, period_start_ms: i64) -> DecodedMessage {
    let mut words = content.split(' ');
    let mut callsign = || {
        let text = words.next().unwrap();
        CallsignField {
            callsign_kind: if text == "CQ" {
                CallsignFieldKind::IsToken
            } else {
                CallsignFieldKind::IsCallsign
            },
            text: Some(text.to_string()),
            hash_bits: None,
            hash_value: None,
        }
    };
    let (to_callsign, from_callsign) = (callsign(), callsign());
    let word = words.next().unwrap();
    let report = word.strip_prefix('R').unwrap_or(word).parse().ok();
    let (exchange_kind, text_value, numeric_value) = match (word, report) {
        ("RRR" | "RR73" | "73", _) => (QSOExchangeKind::RogerOr73, Some(word.to_string()), None),
        (_, Some(report_db)) => (QSOExchangeKind::Report, None, Some(report_db)),
        _ => (QSOExchangeKind::Grid, Some(word.to_string()), None),
    };
    decoded(
        content,
        period_start_ms,
        PayloadFields::Standard(StandardFields {
            to_callsign,
            from_callsign,
            ack: report.is_some() && word.starts_with('R'),
            exchange: QSOExchange {
                exchange_kind,
                text_value,
                numeric_value,
            },
        }),
    )
}

fn call(qso: &mut QSO, content: &str, period_start_ms: i64) {
    qso.call_station(CallStation {
        received_message: standard(content, period_start_ms),
    });
}

/// The start of a transmission of a message in the period that holds the shack time.
fn transmit(qso: &mut QSO, world: &World, content: &str, period_start_ms: i64) {
    world.set().now_ms = period_start_ms + 500;
    qso.transmission_started(TransmissionStarted {
        sent_message: Message {
            content: content.to_string(),
            frequency_hz: 1500.0,
            period_start_ms,
            snr_db: None,
        },
    });
}

fn completed(out: &[Out]) -> Vec<&CompletedQSO> {
    out.iter()
        .filter_map(|out| match out {
            Out::Completed(record) => Some(record.as_ref()),
            _ => None,
        })
        .collect()
}

#[test]
fn his_73_before_the_rrr_went_out_takes_the_qso_to_its_73() {
    let (mut qso, world) = qso(Activity::None);
    call(&mut qso, "HB9BLA K1ABC FN42", 0);
    transmit(&mut qso, &world, "K1ABC HB9BLA -05", 15_000);
    qso.decoded_message(standard("HB9BLA K1ABC R-14", 30_000));
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA RRR"));
    // No transmission in 45 000; his 73 comes before the RRR went on the air.
    qso.decoded_message(standard("HB9BLA K1ABC 73", 60_000));
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA 73"));
    assert!(completed(&world.taken()).is_empty());
    transmit(&mut qso, &world, "K1ABC HB9BLA 73", 75_000);
    assert_eq!(completed(&world.taken()).len(), 1);
}

#[test]
fn a_report_after_his_rrr_in_the_same_period_steps_nothing_back() {
    let (mut qso, world) = qso(Activity::None);
    call(&mut qso, "HB9BLA K1ABC -08", 0);
    transmit(&mut qso, &world, "K1ABC HB9BLA R-05", 15_000);
    qso.decoded_message(standard("HB9BLA K1ABC RRR", 30_000));
    qso.decoded_message(standard("HB9BLA K1ABC -08", 30_000));
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA 73"));
    // In a later period his report steps it back.
    qso.decoded_message(standard("HB9BLA K1ABC -08", 60_000));
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA R-05"));
}

#[test]
fn a_qso_runs_from_the_call_to_the_log() {
    let (mut qso, world) = qso(Activity::None);
    call(&mut qso, "CQ K1ABC FN42", 0);
    let tx1 = "K1ABC HB9BLA JN47".to_string();
    // The Tx offset of 1500 Hz is clear of his signal at 1200 Hz and the nearest place: it stays.
    assert_eq!(
        world.taken(),
        [
            Out::RxOffset(1200.0),
            Out::Transmit(Some(tx1.clone()), Some("K1ABC".to_string())),
            Out::Context
        ]
    );
    transmit(&mut qso, &world, &tx1, 15_000);
    qso.decoded_message(standard("HB9BLA K1ABC -12", 30_000));
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA R-05"));
    transmit(&mut qso, &world, "K1ABC HB9BLA R-05", 45_000);
    qso.decoded_message(standard("HB9BLA K1ABC RR73", 60_000));
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA 73"));
    assert!(qso.started());
    world.taken();
    transmit(&mut qso, &world, "K1ABC HB9BLA 73", 75_000);

    let out = world.taken();
    let records = completed(&out);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].gridsquare.as_deref(), Some("FN42"));
    assert_eq!(records[0].rst_sent.as_deref(), Some("-05"));
    assert_eq!(records[0].rst_rcvd.as_deref(), Some("-12"));
    // One period before the first Tx3.
    assert_eq!(records[0].time_on, "000030");
    assert_eq!(records[0].time_off, "000115");
    assert_eq!(records[0].freq.as_deref(), Some("14.075500"));
    // Its neighbours know of the end before the selector can start the next one.
    assert_eq!(
        out[1..],
        [
            Out::Transmit(None, None),
            Out::Context,
            Out::Ended { was_logged: true }
        ]
    );
    assert!(!qso.a_priori_context().qso_active);
}

#[test]
fn a_transmission_of_the_message_before_is_entered_and_completes_nothing() {
    let (mut qso, world) = qso(Activity::None);
    call(&mut qso, "HB9BLA K1ABC R-05", 0);
    qso.decoded_message(standard("HB9BLA K1ABC RR73", 30_000));
    assert_eq!(qso.a_priori_context().step, 5);
    transmit(&mut qso, &world, "K1ABC HB9BLA RRR", 45_000);
    assert!(qso.a_priori_context().qso_active);
    assert_eq!(qso.dialogue().last().unwrap().text, "K1ABC HB9BLA RRR");
    transmit(&mut qso, &world, "W1AW HB9BLA 73", 45_000);
    assert_eq!(qso.dialogue().len(), 3);
}

#[test]
fn a_message_decoded_twice_counts_once() {
    let (mut qso, _world) = qso(Activity::None);
    call(&mut qso, "CQ K1ABC FN42", 0);
    for _ in 0..2 {
        qso.decoded_message(standard("HB9BLA K1ABC -12", 30_000));
    }
    assert_eq!(qso.dialogue()[0].count, 1);
    qso.decoded_message(standard("HB9BLA K1ABC -12", 60_000));
    assert_eq!(qso.dialogue()[0].count, 2);
    // In the own parity nothing of his counts.
    qso.decoded_message(standard("HB9BLA K1ABC RR73", 75_000));
    assert_eq!(qso.a_priori_context().step, 3);
}

#[test]
fn a_halted_sending_begins_again_only_where_the_state_changes() {
    let (mut qso, world) = qso(Activity::None);
    world.set().repetition_limit = 1;
    call(&mut qso, "HB9BLA K1ABC -12", 0);
    transmit(&mut qso, &world, "K1ABC HB9BLA R-05", 15_000);
    assert_eq!(qso.message_to_send(), None);
    qso.decoded_message(standard("HB9BLA K1ABC -12", 30_000));
    qso.run();
    assert_eq!(qso.message_to_send(), None);
    qso.decoded_message(standard("HB9BLA K1ABC RRR", 60_000));
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA 73"));
}

#[test]
fn the_contest_serial_stays_with_the_qso_once_it_is_sent() {
    let (mut qso, world) = qso(Activity::Rtty);
    world.set().qso_exchange = Some("DX".to_string());
    call(&mut qso, "CQ K1ABC FN42", 0);
    world.set().contest_serial = 8;
    qso.run();
    let sent = "K1ABC HB9BLA 559 0008";
    assert_eq!(qso.message_to_send(), Some(sent));
    world.taken();
    transmit(&mut qso, &world, sent, 15_000);
    world.set().contest_serial = 9;
    qso.run();
    transmit(&mut qso, &world, sent, 45_000);
    assert_eq!(qso.message_to_send(), Some(sent));
    assert_eq!(world.taken(), [Out::Serial(8)]);
}

#[test]
fn a_halted_qso_goes_on_at_his_rr73_and_is_logged_whole() {
    let (mut qso, world) = qso(Activity::None);
    call(&mut qso, "CQ K1ABC FN42", 0);
    transmit(&mut qso, &world, "K1ABC HB9BLA JN47", 15_000);
    qso.decoded_message(standard("HB9BLA K1ABC -12", 30_000));
    transmit(&mut qso, &world, "K1ABC HB9BLA R-05", 45_000);
    qso.halt_qso(HaltQSO);
    assert!(!qso.started());
    // Another station is worked between.
    call(&mut qso, "CQ W1AW FN31", 60_000);
    qso.halt_qso(HaltQSO);

    world.set().now_ms = 600_000;
    call(&mut qso, "HB9BLA K1ABC RR73", 600_000);
    assert!(qso.started());
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA 73"));
    world.taken();
    transmit(&mut qso, &world, "K1ABC HB9BLA 73", 615_000);
    let out = world.taken();
    let records = completed(&out);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].gridsquare.as_deref(), Some("FN42"));
    assert_eq!(records[0].rst_sent.as_deref(), Some("-05"));
    assert_eq!(records[0].rst_rcvd.as_deref(), Some("-12"));
    assert_eq!(records[0].time_on, "000030");

    // Logged, it goes on no more.
    call(&mut qso, "HB9BLA K1ABC RR73", 630_000);
    assert_eq!(qso.dialogue().len(), 1);
    assert_eq!(qso.qso_exchange_rcvd(), None);
}

#[test]
fn a_message_counted_before_the_halt_enters_nothing_again() {
    let (mut qso, world) = qso(Activity::None);
    call(&mut qso, "HB9BLA K1ABC -12", 0);
    transmit(&mut qso, &world, "K1ABC HB9BLA R-05", 15_000);
    qso.halt_qso(HaltQSO);
    call(&mut qso, "HB9BLA K1ABC -12", 0);
    let counts = |qso: &QSO| qso.dialogue().iter().map(|e| e.count).collect::<Vec<_>>();
    assert_eq!(counts(&qso), [1, 1]);
    // The start is a new count of the message sent before.
    transmit(&mut qso, &world, "K1ABC HB9BLA R-05", 45_000);
    assert_eq!(counts(&qso), [1, 1, 1]);
}

#[test]
fn a_halted_qso_goes_on_at_call_first_without_the_cq() {
    let (mut qso, world) = qso(Activity::None);
    call(&mut qso, "HB9BLA K1ABC -12", 0);
    transmit(&mut qso, &world, "K1ABC HB9BLA R-05", 15_000);
    qso.halt_qso(HaltQSO);
    qso.start_cq(StartCQ);
    let cq = qso.message_to_send().unwrap().to_string();
    transmit(&mut qso, &world, &cq, 45_000);
    qso.decoded_message(standard("HB9BLA K1ABC -10", 60_000));
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA R-05"));
    let texts: Vec<_> = qso.dialogue().iter().map(|e| e.text.as_str()).collect();
    assert_eq!(
        texts,
        ["HB9BLA K1ABC -12", "K1ABC HB9BLA R-05", "HB9BLA K1ABC -10"]
    );
}

#[test]
fn a_new_qso_begins_on_his_cq_and_the_halted_one_stays_kept() {
    let (mut qso, world) = qso(Activity::None);
    call(&mut qso, "HB9BLA K1ABC -12", 0);
    transmit(&mut qso, &world, "K1ABC HB9BLA R-05", 15_000);
    qso.halt_qso(HaltQSO);
    call(&mut qso, "CQ K1ABC FN42", 60_000);
    assert!(qso.dialogue().is_empty());
    assert_eq!(qso.qso_exchange_rcvd(), None);
    qso.halt_qso(HaltQSO);
    call(&mut qso, "HB9BLA K1ABC RRR", 120_000);
    assert_eq!(qso.dialogue().len(), 3);
}

#[test]
fn a_halted_qso_goes_on_with_the_contest_serial_it_sent() {
    let (mut qso, world) = qso(Activity::Rtty);
    world.set().qso_exchange = Some("DX".to_string());
    call(&mut qso, "CQ K1ABC FN42", 0);
    let sent = qso.message_to_send().unwrap().to_string();
    transmit(&mut qso, &world, &sent, 15_000);
    world.set().contest_serial = 9;
    qso.halt_qso(HaltQSO);
    world.taken();
    call(&mut qso, "HB9BLA K1ABC FN42", 60_000);
    assert_eq!(qso.message_to_send(), Some(sent.as_str()));
    qso.run();
    transmit(&mut qso, &world, &sent, 75_000);
    assert!(!world
        .taken()
        .iter()
        .any(|out| matches!(out, Out::Serial(_))));
}

/// A QSO with K1ABC that is halted after his report and the R and signal report.
fn halted_qso(activity: Activity) -> (QSO, World) {
    let (mut qso, world) = qso(activity);
    call(&mut qso, "HB9BLA K1ABC -12", 0);
    transmit(&mut qso, &world, "K1ABC HB9BLA R-05", 15_000);
    qso.halt_qso(HaltQSO);
    (qso, world)
}

/// What each message that goes on with a QSO makes the QSO send.
const GOING_ON: [(&str, &str); 4] = [
    ("HB9BLA K1ABC R-10", "K1ABC HB9BLA RRR"),
    ("HB9BLA K1ABC RRR", "K1ABC HB9BLA 73"),
    ("HB9BLA K1ABC RR73", "K1ABC HB9BLA 73"),
    ("HB9BLA K1ABC 73", "K1ABC HB9BLA 73"),
];

#[test]
fn call_first_takes_a_halted_qso_up_at_every_message_that_goes_on_with_it() {
    for (his, sent) in GOING_ON {
        let (mut qso, world) = halted_qso(Activity::None);
        qso.start_cq(StartCQ);
        let cq = qso.message_to_send().unwrap().to_string();
        transmit(&mut qso, &world, &cq, 45_000);
        // Of a station without a halted QSO the same message changes nothing.
        qso.decoded_message(standard(&his.replace("K1ABC", "W1AW"), 60_000));
        assert_eq!(qso.message_to_send(), Some(cq.as_str()), "{his}");
        qso.decoded_message(standard(his, 60_000));
        assert_eq!(qso.message_to_send(), Some(sent), "{his}");
        let texts: Vec<_> = qso.dialogue().iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["HB9BLA K1ABC -12", "K1ABC HB9BLA R-05", his]);
        assert!(qso.kept_callsigns().is_empty());
    }
}

#[test]
fn call_first_takes_a_hashed_callsign_only_of_a_halted_qso() {
    let hashed = || {
        let mut message = standard("HB9BLA K1ABC RR73", 60_000);
        let Some(PayloadFields::Standard(fields)) = &mut message.fields else {
            panic!("a standard message");
        };
        fields.from_callsign.callsign_kind = CallsignFieldKind::IsHash;
        fields.from_callsign.text = Some("<K1ABC>".to_string());
        message
    };
    let (mut kept, _world) = halted_qso(Activity::None);
    let (mut none_kept, _world) = qso(Activity::None);
    for qso in [&mut kept, &mut none_kept] {
        qso.start_cq(StartCQ);
        qso.decoded_message(hashed());
    }
    assert_eq!(kept.message_to_send(), Some("K1ABC HB9BLA 73"));
    assert_eq!(none_kept.a_priori_context().other_callsign, None);
}

#[test]
fn a_new_qso_on_his_cq_becomes_the_halted_one_when_he_goes_on_with_it() {
    for (his, sent) in GOING_ON {
        let (mut qso, world) = halted_qso(Activity::None);
        call(&mut qso, "CQ K1ABC FN42", 60_000);
        transmit(&mut qso, &world, "K1ABC HB9BLA JN47", 75_000);
        assert_eq!(qso.kept_callsigns(), ["K1ABC"]);
        qso.decoded_message(standard(his, 90_000));
        assert_eq!(qso.message_to_send(), Some(sent), "{his}");
        let texts: Vec<_> = qso.dialogue().iter().map(|e| e.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "HB9BLA K1ABC -12",
                "K1ABC HB9BLA R-05",
                "K1ABC HB9BLA JN47",
                his
            ]
        );
        assert!(qso.kept_callsigns().is_empty());
        if sent.ends_with("73") {
            world.taken();
            transmit(&mut qso, &world, sent, 105_000);
            let out = world.taken();
            let records = completed(&out);
            assert_eq!(records[0].rst_sent.as_deref(), Some("-05"));
            assert_eq!(records[0].rst_rcvd.as_deref(), Some("-12"));
            assert_eq!(records[0].gridsquare.as_deref(), Some("FN42"));
            assert_eq!(records[0].time_on, "000000");
        }
    }
}

#[test]
fn a_new_qso_on_his_cq_stays_new_after_his_signal_report() {
    let (mut qso, _world) = halted_qso(Activity::None);
    call(&mut qso, "CQ K1ABC FN42", 60_000);
    qso.decoded_message(standard("HB9BLA K1ABC -10", 90_000));
    qso.decoded_message(standard("HB9BLA K1ABC RR73", 120_000));
    assert_eq!(qso.dialogue().len(), 2);
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA 73"));
}

#[test]
fn a_new_qso_on_his_cq_without_a_halted_one_counts_his_73_as_nothing() {
    let (mut qso, _world) = qso(Activity::None);
    call(&mut qso, "CQ K1ABC FN42", 0);
    qso.decoded_message(standard("HB9BLA K1ABC 73", 30_000));
    assert_eq!(qso.message_to_send(), Some("K1ABC HB9BLA JN47"));
}

#[test]
fn a_hounds_new_qso_is_logged_as_the_halted_one_at_the_rr73() {
    let (mut qso, world) = halted_qso(Activity::Hound);
    call(&mut qso, "CQ K1ABC FN42", 60_000);
    world.taken();
    world.set().now_ms = 105_000;
    qso.decoded_message(standard("HB9BLA K1ABC RR73", 90_000));
    let out = world.taken();
    let records = completed(&out);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].rst_rcvd.as_deref(), Some("-12"));
    assert_eq!(records[0].time_on, "000000");
}

#[test]
fn a_halted_qso_goes_on_with_auto_on_and_off() {
    for auto_on in [false, true] {
        let (mut qso, world) = halted_qso(Activity::None);
        world.set().auto_on = auto_on;
        call(&mut qso, "HB9BLA K1ABC RR73", 60_000);
        assert_eq!(qso.dialogue().len(), 3, "Auto {auto_on}");
    }
}

#[test]
fn after_the_limit_each_step_goes_on_by_itself() {
    let steps = [
        ("CQ K1ABC FN42", "HB9BLA K1ABC FN42", "K1ABC HB9BLA -05"),
        ("CQ K1ABC FN42", "HB9BLA K1ABC -12", "K1ABC HB9BLA R-05"),
        ("HB9BLA K1ABC FN42", "HB9BLA K1ABC R-12", "K1ABC HB9BLA RRR"),
        ("HB9BLA K1ABC -12", "HB9BLA K1ABC RRR", "K1ABC HB9BLA 73"),
        ("HB9BLA K1ABC -12", "HB9BLA K1ABC RR73", "K1ABC HB9BLA 73"),
        ("HB9BLA K1ABC -12", "HB9BLA K1ABC 73", "K1ABC HB9BLA 73"),
    ];
    for call_first in [true, false] {
        for (start, his, sent) in steps {
            let (mut qso, world) = qso(Activity::None);
            world.set().call_first = call_first;
            world.set().repetition_limit = 1;
            call(&mut qso, start, 0);
            let first = qso.message_to_send().unwrap().to_string();
            transmit(&mut qso, &world, &first, 15_000);
            assert_eq!(qso.message_to_send(), None, "{start}");
            assert!(qso.a_priori_context().qso_active);
            qso.decoded_message(standard(his, 30_000));
            assert_eq!(qso.message_to_send(), Some(sent), "{start}, {his}");
        }
    }
}

#[test]
fn his_73_after_the_limit_of_the_rrr_logs_the_qso() {
    let (mut qso, world) = qso(Activity::None);
    world.set().repetition_limit = 1;
    call(&mut qso, "HB9BLA K1ABC R-12", 0);
    transmit(&mut qso, &world, "K1ABC HB9BLA RRR", 15_000);
    assert_eq!(qso.message_to_send(), None);
    qso.decoded_message(standard("HB9BLA K1ABC 73", 30_000));
    assert_eq!(completed(&world.taken()).len(), 1);
}

#[test]
fn a_halted_qso_does_not_go_on_after_another_contest_was_selected() {
    let selected = |place: usize, at: &str| Some((contest_table().remove(place), at.to_string()));
    let (first, again) = ("2026-12-01T00:00:00Z", "2026-12-02T00:00:00Z");
    for (at_end, at_start, goes_on) in [
        (None, None, true),
        (selected(0, first), selected(0, first), true),
        (selected(0, first), selected(1, again), false),
        (selected(0, first), selected(0, again), false),
        (selected(0, first), None, false),
        (None, selected(0, first), false),
    ] {
        let (mut qso, world) = qso(Activity::None);
        world.set().contest = at_end;
        call(&mut qso, "HB9BLA K1ABC -12", 0);
        transmit(&mut qso, &world, "K1ABC HB9BLA R-05", 15_000);
        qso.halt_qso(HaltQSO);
        world.set().contest = at_start;
        assert_eq!(qso.kept_callsigns().len(), usize::from(goes_on));
        call(&mut qso, "HB9BLA K1ABC RR73", 60_000);
        assert_eq!(qso.dialogue().len(), if goes_on { 3 } else { 1 });
    }
}

#[test]
fn the_kept_callsigns_follow_the_time_and_the_station() {
    let (qso, world) = halted_qso(Activity::None);
    let ended_ms = world.set().now_ms;
    assert_eq!(qso.kept_callsigns(), ["K1ABC"]);
    world.set().mode = OperatingMode::Ft4;
    assert!(qso.kept_callsigns().is_empty());
    world.set().mode = OperatingMode::Ft8;
    let kept_ms = crate::limits::unlogged_qso_limits::KEPT_MINUTES * MINUTE_MS;
    world.set().now_ms = ended_ms + kept_ms;
    assert_eq!(qso.kept_callsigns(), ["K1ABC"]);
    world.set().now_ms += 1;
    assert!(qso.kept_callsigns().is_empty());
}

#[test]
fn a_hound_is_moved_up_once_for_each_time_it_is_low() {
    let (mut qso, world) = qso(Activity::Hound);
    world.set().tx_offset_hz = 700.0;
    call(&mut qso, "CQ KH7Z BL11", 0);
    qso.run();
    let moves = |world: &World| {
        let is_move = |out: &&Out| matches!(out, Out::TxOffset(_));
        world.taken().iter().filter(is_move).cloned().collect()
    };
    let moved: Vec<Out> = moves(&world);
    assert_eq!(moved, [Out::TxOffset(1007.0)]);
    world.set().tx_offset_hz = 1007.0;
    qso.run();
    world.set().tx_offset_hz = 998.0;
    qso.run();
    qso.run();
    let moved: Vec<Out> = moves(&world);
    assert_eq!(moved, [Out::TxOffset(1007.0)]);
}

/// Free pressed after the Hound has asked for an offset and before transmit shows it.
#[test]
fn a_free_slot_taken_after_the_hounds_own_offset_replaces_it() {
    for (free_hz, moved_again) in [(600, true), (1700, false)] {
        let (mut qso, world) = qso(Activity::Hound);
        world.set().tx_offset_hz = 700.0;
        call(&mut qso, "CQ KH7Z BL11", 0);
        world.taken();
        world.set().free_slot_status = Some(FreeSlotStatus {
            slots: vec![FreeSlot {
                lo_hz: free_hz,
                hi_hz: free_hz + 50,
            }],
            grid_offsets: vec![FreeSlotGridOffset {
                tx_offset_hz: free_hz,
                level_db: Some(0),
                decoded: false,
            }],
        });
        assert_eq!(qso.move_to_free_slot(MoveToFreeSlot), Ok(()));
        assert_eq!(world.taken(), [Out::TxOffset(free_hz as f64)]);
        qso.run();
        let expected: &[Out] = if moved_again {
            &[Out::TxOffset(1007.0)]
        } else {
            &[]
        };
        assert_eq!(world.taken(), expected, "{free_hz} Hz");
    }
}

#[test]
fn a_fox_is_asked_for_once_and_not_listened_to_after_the_hound() {
    let (mut qso, world) = qso(Activity::Hound);
    let code = || {
        let fields = PayloadFields::FreeText(FreeTextFields {
            value: "K8R.920749".to_string(),
        });
        decoded("K8R.920749", 30_000, fields)
    };
    world.set().now_ms = 45_000;
    qso.decoded_message(code());
    let asked = world.taken();
    let [Out::Query(query)] = asked.as_slice() else {
        panic!("one query, not {asked:?}");
    };
    let answer = FoxVerificationAnswer {
        query: query.clone(),
        status: 200,
        body: "K8R VERIFIED".to_string(),
    };
    world.set().answers.push(answer.clone());
    qso.run();
    assert!(qso.hound_verified());
    qso.decoded_message(code());
    assert_eq!(world.taken(), []);
    world.set().now_ms = 119_999;
    assert!(qso.hound_verified());
    world.set().now_ms = 120_000;
    assert!(!qso.hound_verified());

    world.set().activity = Activity::None;
    world.set().answers.push(answer);
    qso.station_changed(StationAttribute::ActivityInForce);
    qso.run();
    assert_eq!(world.set().fox_verified_minute_ms, None);
    assert_eq!(qso.fox_verification_result().len(), 1);
}

#[test]
fn a_free_text_near_him_ends_his_other_qso() {
    let (mut qso, _world) = qso(Activity::None);
    call(&mut qso, "CQ K1ABC FN42", 0);
    qso.decoded_message(standard("W1AW K1ABC -12", 30_000));
    period_decoded(&mut qso, 30_000);
    assert_eq!(qso.busy_with(), Some("W1AW"));
    let free_text = |frequency_hz| {
        let fields = PayloadFields::FreeText(FreeTextFields {
            value: "TNX BOB".to_string(),
        });
        DecodedMessage {
            frequency_hz,
            ..decoded("TNX BOB", 60_000, fields)
        }
    };
    qso.decoded_message(free_text(1211.0));
    period_decoded(&mut qso, 60_000);
    assert_eq!(qso.busy_with(), Some("W1AW"));
    qso.decoded_message(free_text(1210.0));
    assert_eq!(
        qso.busy_with(),
        Some("W1AW"),
        "only its PeriodDecoded settles it"
    );
    period_decoded(&mut qso, 60_000);
    assert_eq!(qso.busy_with(), None);
}

/// The PeriodDecoded of the period that starts at `period_start_ms`.
fn period_decoded(qso: &mut QSO, period_start_ms: i64) {
    qso.period_decoded(PeriodDecoded {
        period_start_ms,
        first_number: 0,
        next_number: 0,
        complete: true,
        transmit_period: false,
        decoded_late: false,
    });
}
