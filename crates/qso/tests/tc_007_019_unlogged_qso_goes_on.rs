//! TC-007-019 "An unlogged QSO goes on". Base run: the earlier QSO, on his report, has sent Tx3 and
//! ended by the selector's HaltQSO; his same report in a later period, by a CallStation with Auto
//! off, lets it go on, with nothing else changed and nothing in between.
//!
//! The earlier QSO starts at 12:00:00, a QSO that begins at his later message not before 12:02:00,
//! so the start of the record says which of the two was completed.

mod common;

use common::*;
use wstx_bandpicture::DecodedMessage;
use wstx_qso::unlogged_qso_limits::KEPT_MINUTES;
use wstx_qso::DialogueEntry;
use wstx_settings::SettingChange;
use wstx_shacklog::CompletedQSO;

const KEPT_MS: i64 = KEPT_MINUTES * MINUTE_MS;
/// The end of the earlier QSO: KEPT_MS later one of his periods ends.
const END: i64 = 45_000;
/// The start of his period that ends KEPT_MS after END.
const LAST_PERIOD: i64 = END + KEPT_MS - 15_000;
/// The time of his later message in the runs within the time.
const LATER: i64 = 2 * MINUTE_MS;
/// `time_on` of the earlier QSO: one period before its Tx3.
const EARLIER_START: &str = "120000";
/// `time_on` of a new QSO whose first Tx3 answers his report of LATER.
const NEW_START: &str = "120200";

const TX3: &str = "K1ABC HB9BLA R-07";
const HIS_REPORT: &str = "HB9BLA K1ABC -12";

/// Two contests without a special activity.
const CONTEST: &str = "ft8_activity";
const OTHER_CONTEST: &str = "iaru_50_mgm";

fn entry(transmitted: bool, text: &str, period: i64) -> DialogueEntry {
    DialogueEntry {
        transmitted,
        text: text.into(),
        snr_db: (!transmitted).then_some(SNR),
        period_start_ms: T0 + period,
        count: 1,
    }
}

fn received(text: &str, period: i64) -> DialogueEntry {
    entry(false, text, period)
}

fn sent(text: &str, period: i64) -> DialogueEntry {
    entry(true, text, period)
}

fn counted(times: u32, of: DialogueEntry) -> DialogueEntry {
    DialogueEntry { count: times, ..of }
}

/// The dialogue of `earlier`.
fn earlier_dialogue() -> Vec<DialogueEntry> {
    vec![received(HIS_REPORT, 0), sent(TX3, 15_000)]
}

/// The same after his report has come again.
fn report_again() -> Vec<DialogueEntry> {
    vec![counted(2, received(HIS_REPORT, 0)), sent(TX3, 15_000)]
}

/// His report at 12:00:00 and Tx3 at 12:00:15; the QSO runs on.
fn earlier_running(change: impl FnOnce(&mut Start)) -> Bench {
    let mut b = Bench::with(change);
    b.call_of(to_me("-12"), 0);
    assert_eq!(b.text().as_deref(), Some(TX3), "inconclusive");
    assert_eq!(b.transmit(), 15_000, "inconclusive");
    assert_eq!(b.qso.dialogue(), earlier_dialogue(), "inconclusive");
    b
}

/// HaltQSO ends the QSO at this time, unlogged.
#[track_caller]
fn halt_at(b: &mut Bench, end: i64) {
    b.to(end);
    b.take();
    b.halt();
    assert_eq!(ended(&b.take()), [false], "inconclusive: ended unlogged");
}

fn earlier_ended_at(end: i64, change: impl FnOnce(&mut Start)) -> Bench {
    let mut b = earlier_running(change);
    halt_at(&mut b, end);
    b
}

/// The earlier QSO, ended at END.
fn earlier() -> Bench {
    earlier_with(|_| {})
}

fn earlier_with(change: impl FnOnce(&mut Start)) -> Bench {
    earlier_ended_at(END, change)
}

fn kept(b: &Bench) -> Vec<String> {
    let mut kept = b.qso.kept_callsigns();
    kept.sort();
    kept
}

/// A CallStation on this message of his, in the period of LATER.
#[track_caller]
fn call_later(b: &mut Bench, message: DecodedMessage) {
    b.at_rest_to(LATER);
    b.call_of(message, LATER);
}

/// The one CompletedQSO since the last take.
#[track_caller]
fn the_record(b: &mut Bench) -> CompletedQSO {
    let calls = b.take();
    let mut records = completed(&calls);
    assert_eq!(records.len(), 1, "{calls:?}");
    assert_eq!(ended(&calls), [true]);
    records.remove(0)
}

/// The QSO runs on to its completion, with what he has still to send to `me`; its record.
#[track_caller]
fn completed_with(b: &mut Bench, me: &str) -> CompletedQSO {
    b.take();
    while b.active() {
        let tail = match b.step() {
            1 | 2 => "-12",
            3 => "RR73",
            _ => "73",
        };
        b.transmit();
        if b.active() {
            b.hear(standard(me, HIS, tail));
        }
    }
    the_record(b)
}

#[track_caller]
fn complete(b: &mut Bench) -> CompletedQSO {
    completed_with(b, OWN)
}

/// The start, `rst_sent` and `rst_rcvd` of a record.
fn start_and_reports(record: &CompletedQSO) -> (&str, Option<&str>, Option<&str>) {
    (
        &record.time_on,
        record.rst_sent.as_deref(),
        record.rst_rcvd.as_deref(),
    )
}

/// The identity of the first QSO of a Bench: the Benches of these tests draw the same random
/// numbers.
fn first_identity() -> String {
    complete(&mut earlier_running(|_| {})).app_wstxrust_contact_id
}

/// The QSO in progress is a new one with his report of `period` alone.
#[track_caller]
fn assert_new(b: &Bench, period: i64, why: &str) {
    assert_eq!(b.step(), State::RogerSignalReport.step(), "{why}");
    assert_eq!(
        b.qso.dialogue(),
        [received(HIS_REPORT, period)],
        "{why}: a new QSO"
    );
    assert!(!b.qso.started(), "{why}");
}

// Proves: TC-007-019-P
#[test]
fn his_report_again_lets_the_earlier_qso_go_on_with_tx3() {
    let mut b = earlier();
    b.assert_not_started();
    assert_eq!(b.qso.dialogue(), [], "at rest it has nothing of the QSO");
    assert_eq!(kept(&b), [HIS]);
    call_later(&mut b, to_me("-12").snr(-3));
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(
        b.text().as_deref(),
        Some("K1ABC HB9BLA R-03"),
        "the report of the message that started it"
    );
    // The entry counts up, with its first period and the latest SNR.
    let mut again = report_again();
    again[0].snr_db = Some(-3);
    assert_eq!(b.qso.dialogue(), again);
    assert!(b.qso.started());
    assert_eq!(b.qso.busy_with(), None);
    assert_eq!(kept(&b), [""; 0], "not kept while it is active");
    let record = complete(&mut b);
    let expected = (EARLIER_START, Some("-03"), Some("-12"));
    assert_eq!(start_and_reports(&record), expected);
    assert_eq!(record.app_wstxrust_contact_id, first_identity());
}

// Factor: callsAgainWith=otherReport
// Proves: TC-007-019-P
#[test]
fn another_report_of_his_takes_the_place_of_the_earlier_one() {
    let mut b = earlier();
    call_later(&mut b, to_me("-15"));
    assert_eq!(b.qso.qso_exchange_rcvd(), Some(&report(-15)));
    let mut dialogue = earlier_dialogue();
    dialogue.push(received("HB9BLA K1ABC -15", LATER));
    assert_eq!(b.qso.dialogue(), dialogue);
    let record = complete(&mut b);
    let expected = (EARLIER_START, Some("-07"), Some("-15"));
    assert_eq!(start_and_reports(&record), expected);
}

// Factor: callsAgainWith=gridLocator
// Proves: TC-007-019-P
#[test]
fn his_grid_locator_gives_tx2_and_the_report_he_gave_before_stays() {
    let mut b = earlier();
    call_later(&mut b, to_me("FN42"));
    assert_eq!(b.step(), State::SignalReport.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA -07"));
    assert_eq!(b.qso.qso_exchange_rcvd(), Some(&report(-12)));
    b.transmit();
    b.hear(to_me("RR73"));
    let record = complete(&mut b);
    let expected = (EARLIER_START, Some("-07"), Some("-12"));
    assert_eq!(start_and_reports(&record), expected);
    assert_eq!(record.gridsquare.as_deref(), Some("FN42"));
}

// Factor: callsAgainWith=rogerReport
// Proves: TC-007-019-P
#[test]
fn his_r_and_report_gives_tx4() {
    let mut b = earlier();
    call_later(&mut b, to_me("R-12"));
    assert_eq!(b.step(), State::Rogers.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA RRR"));
    let record = complete(&mut b);
    let expected = (EARLIER_START, Some("-07"), Some("-12"));
    assert_eq!(start_and_reports(&record), expected);
}

/// His RRR, RR73 or 73 gives Tx5, whose start logs the earlier QSO.
fn signs_off(tail: &str) {
    let mut b = earlier();
    call_later(&mut b, to_me(tail));
    assert_eq!(b.step(), State::Signoff.step(), "{tail}");
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"));
    assert_eq!(completed(&b.take()), [], "not before Tx5 starts");
    b.transmit();
    let record = the_record(&mut b);
    let expected = (EARLIER_START, Some("-07"), Some("-12"));
    assert_eq!(start_and_reports(&record), expected, "{tail}");
    assert_eq!(record.app_wstxrust_contact_id, first_identity(), "{tail}");
}

// Factor: callsAgainWith=rrr
// Proves: TC-007-019-P
#[test]
fn his_rrr_gives_tx5_which_logs_the_earlier_qso() {
    signs_off("RRR");
}

// Factor: callsAgainWith=rr73
// Proves: TC-007-019-P
#[test]
fn his_rr73_gives_tx5_which_logs_the_earlier_qso() {
    signs_off("RR73");
}

// Factor: callsAgainWith=seventyThree
// Proves: TC-007-019-P
#[test]
fn his_73_gives_tx5_which_logs_the_earlier_qso() {
    signs_off("73");
}

// Factor: callsAgainWith=countedMessage
// Proves: TC-007-019-P
#[test]
fn a_call_on_the_message_counted_last_adds_nothing_to_the_dialogue() {
    let mut b = earlier();
    b.call_of(to_me("-12"), 0);
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(b.text().as_deref(), Some(TX3));
    assert_eq!(b.qso.dialogue(), earlier_dialogue());
    assert_eq!(complete(&mut b).time_on, EARLIER_START);
}

// Factor: callsAgainWith=hisCQ
// Proves: TC-007-019-N
#[test]
fn a_call_on_his_cq_begins_a_new_qso() {
    let mut b = earlier();
    call_later(&mut b, his_cq());
    assert_eq!(b.step(), State::Replying.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
    assert_eq!(b.qso.dialogue(), []);
    assert_eq!(b.qso.qso_exchange_rcvd(), None);
    assert_eq!(b.qso.qso_exchange_sent(), None);
}

// Factor: callsAgainWith=reportRepeated; from his callsign with /P, another callsign, from the requirement
// Proves: TC-007-019-N
#[test]
fn a_station_of_another_callsign_begins_a_new_qso() {
    let mut b = earlier();
    call_later(&mut b, standard(OWN, "K1ABC/P", "-12"));
    assert_eq!(b.other().as_deref(), Some("K1ABC/P"));
    assert_eq!(
        b.qso.dialogue(),
        [received("HB9BLA K1ABC/P -12", LATER)],
        "a new QSO"
    );
}

// --- How the earlier QSO ended.

// Factor: earlierEnd=haltByControls
// Proves: TC-007-019-P
#[test]
fn after_the_operator_s_halt_and_an_emergency_halt_it_goes_on() {
    let mut b = earlier();
    // The HaltQSO of an emergency halt while no QSO is active any more.
    b.halt();
    assert_eq!(b.take(), []);
    assert_eq!(kept(&b), [HIS]);
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.qso.dialogue(), report_again());
}

// Factor: earlierEnd=sliceNotLive
// Proves: TC-007-019-P
#[test]
fn after_a_slice_that_stopped_being_live_it_goes_on_once_the_slice_is_back_on_the_band() {
    let mut b = earlier_running(|_| {});
    b.values.borrow_mut().slice_live = false;
    b.values.borrow_mut().dial_hz = None;
    b.run();
    halt_at(&mut b, END);
    assert_eq!(kept(&b), [""; 0], "no dial frequency");
    b.values.borrow_mut().slice_live = true;
    b.values.borrow_mut().dial_hz = Some(DIAL_HZ);
    assert_eq!(kept(&b), [HIS], "the band it was on last");
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.qso.dialogue(), report_again());
    assert_eq!(complete(&mut b).time_on, EARLIER_START);
}

/// The earlier QSO logged at the start of Tx5.
fn earlier_logged() -> Bench {
    let mut b = earlier_running(|_| {});
    let record = complete(&mut b);
    assert_eq!(record.time_on, EARLIER_START, "inconclusive");
    assert_eq!(kept(&b), [""; 0], "a logged QSO is not kept");
    b
}

// Factor: earlierEnd=logged, callsAgainWith=reportRepeated
// Proves: TC-007-019-N
#[test]
fn after_a_logged_qso_his_report_begins_a_new_one() {
    let mut b = earlier_logged();
    call_later(&mut b, to_me("-12"));
    assert_new(&b, LATER, "logged before");
    let record = complete(&mut b);
    assert_eq!(record.time_on, NEW_START);
    assert_ne!(record.app_wstxrust_contact_id, first_identity());
}

// Factor: earlierEnd=logged, callsAgainWith=rr73, goesOnBy=byCallFirst
// Proves: TC-007-019-N
#[test]
fn after_a_logged_qso_his_rr73_answers_no_cq() {
    let mut b = earlier_logged();
    calls_cq(&mut b);
    b.hear(to_me("RR73"));
    assert_eq!(b.take(), []);
    assert_eq!(b.other(), None);
    assert_eq!(b.text().as_deref(), Some("CQ HB9BLA JN47"));
}

// Factor: earlierEnd=haltBySelector; a CQ without an other station, from the requirement
// Proves: TC-007-019-N
#[test]
fn a_cq_halted_is_not_kept() {
    let mut b = Bench::new();
    b.start_cq();
    b.transmit();
    halt_at(&mut b, END);
    assert_eq!(kept(&b), [""; 0]);
}

// Factor: underAuto=true
// Proves: TC-007-019-P
#[test]
fn under_auto_it_goes_on_too() {
    let mut b = earlier_with(|s| s.values.auto_on = true);
    assert_eq!(kept(&b), [HIS]);
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.qso.dialogue(), report_again());
    assert_eq!(complete(&mut b).time_on, EARLIER_START);
}

// --- What the earlier QSO had sent.

// Factor: earlierSent=onlyTx1
// Proves: TC-007-019-P
#[test]
fn with_only_tx1_sent_the_start_is_one_period_before_the_tx3_sent_after_it_goes_on() {
    let mut b = Bench::new();
    b.call_of(his_cq(), 0);
    b.transmit();
    halt_at(&mut b, END);
    call_later(&mut b, to_me("-12"));
    let dialogue = [
        sent("K1ABC HB9BLA JN47", 15_000),
        received(HIS_REPORT, LATER),
    ];
    assert_eq!(b.qso.dialogue(), dialogue);
    let record = complete(&mut b);
    assert_eq!(record.time_on, NEW_START, "one period before the first Tx3");
    assert_eq!(record.gridsquare.as_deref(), Some("FN42"), "from his CQ");
}

// Factor: earlierSent=nothing
// Proves: TC-007-019-P
#[test]
fn a_qso_that_has_sent_nothing_goes_on() {
    let mut b = Bench::new();
    b.call_of(to_me("-12"), 0);
    halt_at(&mut b, END);
    assert_eq!(kept(&b), [HIS]);
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.qso.dialogue(), [counted(2, received(HIS_REPORT, 0))]);
    assert!(!b.qso.started());
    assert_eq!(complete(&mut b).time_on, NEW_START);
}

// Factor: earlierSent=tx4, callsAgainWith=rogerReport
// Proves: TC-007-019-P
#[test]
fn a_tx4_sent_before_counts_so_his_73_completes_before_the_next_tx4() {
    let mut b = Bench::new();
    b.call_of(to_me("R-12"), 0);
    b.transmit();
    halt_at(&mut b, END);
    call_later(&mut b, to_me("R-12"));
    assert_eq!(b.step(), State::Rogers.step());
    b.take();
    b.hear(to_me("73"));
    let record = the_record(&mut b);
    assert_eq!(record.time_on, "120015", "the first transmission, its Tx4");
    assert_eq!(b.text(), None);
}

/// A QSO of RTTY Roundup on his exchange, whose Tx3 has carried the contest serial 1; the shack
/// has sent serials up to 9 since.
fn earlier_with_serial() -> Bench {
    let mut b = Bench::exchanging(Activity::Rtty, "#");
    b.call_of(rtty(OWN, HIS, false, 579, "MA"), 0);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R 549 0001"));
    b.transmit();
    assert_eq!(serials(&b.take()), [1], "inconclusive");
    halt_at(&mut b, END);
    b.serial_sent(9);
    b.run();
    b
}

// Factor: earlierSent=contestSerial
// Proves: TC-007-019-P
#[test]
fn every_message_carries_the_contest_serial_sent_before_and_none_is_told_again() {
    let mut b = earlier_with_serial();
    call_later(&mut b, rtty(OWN, HIS, false, 579, "MA"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R 549 0001"));
    b.transmit();
    b.hear(to_me("FN42"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 549 0001"));
    b.transmit();
    assert_eq!(serials(&b.take()), [0i64; 0]);
}

// Factor: earlierSent=contestSerial, goesOnBy=inNewQSO, callsAgainWith=seventyThree; the new QSO has sent its own serial, from the requirement
// Proves: TC-007-019-P
#[test]
fn a_new_qso_that_goes_on_keeps_the_contest_serial_it_has_sent() {
    let mut b = earlier_with_serial();
    call_later(&mut b, his_cq());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 549 0010"));
    b.transmit();
    b.hear(to_me("73"));
    let record = complete(&mut b);
    assert_eq!(record.time_on, EARLIER_START);
    assert_eq!(record.stx.as_deref(), Some("0010"));
}

// Factor: earlierSent=tx3; at its repetition limit, from the requirement
// Proves: TC-007-019-P
#[test]
fn it_goes_on_with_a_new_count_of_the_repetition_limit_in_a_new_entry() {
    let mut b = earlier_with(|s| s.settings.push(SettingChange::RepetitionLimit(1)));
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.text().as_deref(), Some(TX3), "present again");
    let period = b.transmit();
    let mut dialogue = report_again();
    dialogue.push(sent(TX3, period));
    assert_eq!(b.qso.dialogue(), dialogue);
    assert_eq!(b.text(), None, "the limit of the new count");
}

// --- The time since its end.

// Factor: sinceEnd=exactlyKept
// Proves: TC-007-019-E
#[test]
fn at_exactly_the_end_of_the_time_it_goes_on() {
    let mut b = earlier();
    b.at_rest_to(LAST_PERIOD);
    b.call_of(to_me("-12"), LAST_PERIOD);
    assert_eq!(b.now(), END + KEPT_MS, "inconclusive");
    assert_eq!(b.qso.dialogue(), report_again());
    assert_eq!(complete(&mut b).time_on, EARLIER_START);
}

// Factor: sinceEnd=pastKept, goesOnBy=byCallStation
// Proves: TC-007-019-E
#[test]
fn a_millisecond_after_the_time_a_new_qso_begins() {
    let mut b = earlier_ended_at(END - 1, |_| {});
    b.at_rest_to(LAST_PERIOD);
    b.call_of(to_me("-12"), LAST_PERIOD);
    assert_eq!(b.now(), END - 1 + KEPT_MS + 1, "inconclusive");
    assert_new(&b, LAST_PERIOD, "past the time");
}

// Factor: sinceEnd=exactlyKept; keptCallsigns at the end of the time and past it, from the requirement
// Proves: TC-007-019-E
#[test]
fn his_callsign_leaves_the_kept_callsigns_when_the_time_has_passed() {
    let mut b = earlier();
    b.at_rest_to(END + KEPT_MS);
    assert_eq!(kept(&b), [HIS], "at the end of the time");
    b.at_rest_to(END + KEPT_MS + 1);
    assert_eq!(kept(&b), [""; 0]);
}

/// The earlier QSO ended at `end`; a new one on his CQ has sent Tx1, and his RR73 comes KEPT_MS
/// after END. Its record.
fn rr73_in_a_new_qso_at_the_end_of_the_time(end: i64) -> CompletedQSO {
    let mut b = earlier_ended_at(end, |_| {});
    let his_cq_at = LAST_PERIOD - 30_000;
    b.at_rest_to(his_cq_at);
    b.call_of(his_cq(), his_cq_at);
    b.transmit();
    b.hear_of(to_me("RR73"), LAST_PERIOD);
    assert_eq!(b.now(), END + KEPT_MS, "inconclusive");
    assert_eq!(b.step(), State::Signoff.step());
    complete(&mut b)
}

// Factor: sinceEnd=pastKept, goesOnBy=inNewQSO, callsAgainWith=rr73
// Factor: sinceEnd=exactlyKept, goesOnBy=inNewQSO, callsAgainWith=rr73; from the requirement
// Proves: TC-007-019-E
#[test]
fn a_new_qso_goes_on_as_the_earlier_one_only_when_his_message_comes_in_time() {
    let in_time = rr73_in_a_new_qso_at_the_end_of_the_time(END);
    let expected = (EARLIER_START, Some("-07"), Some("-12"));
    assert_eq!(start_and_reports(&in_time), expected);
    let past = rr73_in_a_new_qso_at_the_end_of_the_time(END - 1);
    let tx1 = (LAST_PERIOD - 15_000) / 1000;
    let tx1 = format!("12{:02}{:02}", tx1 / 60, tx1 % 60);
    assert_eq!(start_and_reports(&past), (tx1.as_str(), None, None));
}

// --- What is not as in the earlier QSO.

/// The earlier QSO ended as `before` made the shack; after `change` his report begins a new QSO.
#[track_caller]
fn otherwise(before: impl FnOnce(&mut Start), change: impl FnOnce(&mut Bench), why: &str) {
    let mut b = earlier_with(before);
    change(&mut b);
    assert_eq!(kept(&b), [""; 0], "{why}");
    call_later(&mut b, to_me("-12"));
    assert_new(&b, LATER, why);
    assert_eq!(complete(&mut b).time_on, NEW_START, "{why}");
}

fn dial(hz: Option<f64>) -> impl FnOnce(&mut Bench) {
    move |b| b.values.borrow_mut().dial_hz = hz
}

// Factor: otherwise=otherBand
// Proves: TC-007-019-N
#[test]
fn on_another_band_a_new_qso_begins() {
    otherwise(|_| {}, dial(Some(7_074_000.0)), "on 40m");
}

// Factor: otherwise=same; another dial frequency of the band, and back from another band, from the requirement
// Proves: TC-007-019-P
#[test]
fn anywhere_on_its_band_it_goes_on_also_after_another_band() {
    let mut b = earlier();
    b.values.borrow_mut().dial_hz = Some(7_074_000.0);
    b.to(b.now() + 1000);
    assert_eq!(kept(&b), [""; 0]);
    b.values.borrow_mut().dial_hz = Some(14_090_000.0);
    assert_eq!(kept(&b), [HIS]);
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.qso.dialogue(), report_again());
}

// Factor: otherwise=noDialAtStart
// Proves: TC-007-019-N
#[test]
fn without_a_dial_frequency_at_the_start_a_new_qso_begins() {
    otherwise(|_| {}, dial(None), "no dial frequency now");
}

// Factor: otherwise=noDialInEarlier
// Proves: TC-007-019-N
#[test]
fn when_the_earlier_qso_had_no_dial_frequency_a_new_one_begins() {
    let without = |s: &mut Start| s.values.dial_hz = None;
    otherwise(without, dial(Some(DIAL_HZ)), "no dial frequency then");
}

// Factor: otherwise=otherOperatingMode
// Proves: TC-007-019-N
#[test]
fn in_another_operating_mode_a_new_qso_begins() {
    let to_ft4 = |b: &mut Bench| b.values.borrow_mut().mode = Ft4;
    otherwise(|_| {}, to_ft4, "FT4");
}

// Factor: otherwise=otherActivity
// Proves: TC-007-019-N
#[test]
fn under_another_activity_a_new_qso_begins() {
    otherwise(|_| {}, |b| b.set_activity(Activity::NaVhf), "naVHF");
}

// Factor: otherwise=otherShackCallsign
// Proves: TC-007-019-N
#[test]
fn under_another_callsign_of_the_shack_a_new_qso_begins() {
    let mut b = earlier();
    b.save(SettingChange::Callsign("HB9XYZ".into()));
    assert_eq!(kept(&b), [""; 0]);
    call_later(&mut b, standard("HB9XYZ", HIS, "-12"));
    let dialogue = [received("HB9XYZ K1ABC -12", LATER)];
    assert_eq!(b.qso.dialogue(), dialogue, "a new QSO");
    assert_eq!(completed_with(&mut b, "HB9XYZ").time_on, NEW_START);
}

fn under_contest(s: &mut Start) {
    s.contest = Some(CONTEST);
}

// Factor: otherwise=same; under the same contest, from the requirement
// Proves: TC-007-019-P
#[test]
fn under_the_same_contest_selected_all_the_time_it_goes_on() {
    let mut b = earlier_with(under_contest);
    assert_eq!(kept(&b), [HIS]);
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.qso.dialogue(), report_again());
}

/// This contest is selected a second after now; the moment of a selection is kept in seconds.
fn select(b: &mut Bench, contest: &str) {
    b.to(b.now() + 1000);
    b.settings.select_contest(contest);
}

// Factor: otherwise=otherContest
// Factor: otherwise=otherContest; no contest was selected then, from the requirement
// Proves: TC-007-019-N
#[test]
fn under_another_contest_a_new_qso_begins() {
    let other = |b: &mut Bench| select(b, OTHER_CONTEST);
    otherwise(under_contest, other, "another contest");
    otherwise(|_| {}, other, "a contest after none");
}

// Factor: otherwise=contestAndBack
// Factor: otherwise=contestAndBack; the same contest selected anew at once, from the requirement
// Proves: TC-007-019-N
#[test]
fn after_its_contest_was_selected_anew_a_new_qso_begins() {
    let there_and_back = |b: &mut Bench| {
        select(b, OTHER_CONTEST);
        select(b, CONTEST);
    };
    otherwise(under_contest, there_and_back, "another in between");
    let ended_and_back = |b: &mut Bench| {
        b.settings.end_contest();
        select(b, CONTEST);
    };
    otherwise(under_contest, ended_and_back, "none in between");
}

// Factor: otherwise=contestEnded
// Proves: TC-007-019-N
#[test]
fn after_the_end_of_its_contest_a_new_qso_begins() {
    otherwise(under_contest, |b| b.settings.end_contest(), "no contest");
}

// --- What came between.

// Factor: between=anotherLogged
// Proves: TC-007-019-P
#[test]
fn a_qso_logged_with_another_station_leaves_it_kept() {
    let mut b = earlier();
    b.call(standard(OWN, OTHER, "R-12"));
    b.transmit();
    b.hear(standard(OWN, OTHER, "73"));
    assert_eq!(the_record(&mut b).call, OTHER);
    assert_eq!(kept(&b), [HIS]);
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.qso.dialogue(), report_again());
    assert_eq!(complete(&mut b).time_on, EARLIER_START);
}

// Factor: between=anotherUnlogged
// Proves: TC-007-019-P
#[test]
fn two_unlogged_qsos_with_two_stations_each_go_on() {
    let mut b = earlier();
    let others = || standard(OWN, OTHER, "-15");
    b.call(others());
    let first = b.qso.dialogue()[0].clone();
    let tx3 = b.transmit();
    b.halt();
    assert_eq!(kept(&b), [HIS, OTHER]);
    b.call(others());
    let dialogue = [counted(2, first), sent("W9XYZ HB9BLA R-07", tx3)];
    assert_eq!(b.qso.dialogue(), dialogue);
    assert_eq!(kept(&b), [HIS]);
    b.halt();
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.qso.dialogue(), report_again());
    assert_eq!(kept(&b), [OTHER]);
}

/// After the earlier QSO, ended at `end`, a new one on his CQ sends Tx1 and is halted without a
/// message of his.
fn on_cq_without_answer(end: i64) -> Bench {
    let mut b = earlier_ended_at(end, |_| {});
    b.call(his_cq());
    b.transmit();
    b.halt();
    b.take();
    b
}

// Factor: between=onCQWithoutAnswer
// Factor: between=onCQWithoutAnswer, sinceEnd=exactlyKept; the time from its own end, from the requirement
// Proves: TC-007-019-P
#[test]
fn a_new_qso_without_a_message_of_his_leaves_the_earlier_one_kept_for_its_own_time() {
    let mut b = on_cq_without_answer(END);
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.qso.dialogue(), report_again());
    assert_eq!(complete(&mut b).time_on, EARLIER_START);

    let mut b = on_cq_without_answer(END);
    b.at_rest_to(LAST_PERIOD);
    b.call_of(to_me("-12"), LAST_PERIOD);
    assert_eq!(b.qso.dialogue(), report_again(), "at the end of the time");
}

// Factor: between=onCQWithoutAnswer, sinceEnd=pastKept; the time from its own end, from the requirement
// Proves: TC-007-019-N
#[test]
fn a_new_qso_without_a_message_of_his_gives_the_earlier_one_no_more_time() {
    let mut b = on_cq_without_answer(END - 1);
    b.at_rest_to(LAST_PERIOD);
    b.call_of(to_me("-12"), LAST_PERIOD);
    assert_new(&b, LAST_PERIOD, "past the earlier one's time");
}

// Factor: between=onCQWithAnswer
// Proves: TC-007-019-P
#[test]
fn a_new_qso_with_a_message_of_his_is_the_one_that_goes_on() {
    let mut b = earlier();
    b.call(his_cq());
    let tx1 = b.transmit();
    let his = b.next_period(Even);
    b.hear_of(to_me("-15"), his);
    b.halt();
    assert_eq!(kept(&b), [HIS]);
    b.call(to_me("-15"));
    let dialogue = [
        sent("K1ABC HB9BLA JN47", tx1),
        counted(2, received("HB9BLA K1ABC -15", his)),
    ];
    assert_eq!(b.qso.dialogue(), dialogue);
}

// Factor: between=onCQLogged
// Proves: TC-007-019-N
#[test]
fn a_new_qso_logged_drops_the_earlier_one() {
    let mut b = earlier();
    b.call(his_cq());
    assert_ne!(complete(&mut b).time_on, EARLIER_START, "the new QSO");
    assert_eq!(kept(&b), [""; 0]);
    let period = b.next_period(Even);
    b.call_of(to_me("-12"), period);
    assert_new(&b, period, "after a QSO with him logged");
}

// Factor: between=goneOnAndHalted
// Factor: between=goneOnAndHalted, sinceEnd=exactlyKept; from the requirement
// Proves: TC-007-019-P
#[test]
fn a_qso_that_went_on_and_was_halted_goes_on_again_by_the_time_from_that_end() {
    let mut b = earlier();
    call_later(&mut b, to_me("-12"));
    let end = b.now();
    halt_at(&mut b, end);
    let period = end + KEPT_MS - b.period_ms();
    b.at_rest_to(period);
    b.call_of(to_me("-12"), period);
    assert_eq!(b.now(), end + KEPT_MS, "inconclusive");
    let dialogue = [counted(3, received(HIS_REPORT, 0)), sent(TX3, 15_000)];
    assert_eq!(b.qso.dialogue(), dialogue);
    assert_eq!(complete(&mut b).time_on, EARLIER_START);
}

// Factor: between=startedNothing
// Proves: TC-007-019-P
#[test]
fn a_call_that_starts_nothing_leaves_it_for_the_next_one() {
    let mut b = earlier();
    b.save(SettingChange::GridLocator(String::new()));
    b.call(to_me("-12"));
    b.assert_not_started();
    b.save(SettingChange::GridLocator(OWN_GRID.into()));
    assert_eq!(kept(&b), [HIS]);
    call_later(&mut b, to_me("-12"));
    assert_eq!(b.qso.dialogue(), report_again(), "his report counted once");
    assert_eq!(complete(&mut b).time_on, EARLIER_START);
}

// --- By which way it goes on.

/// The station calls CQ and has sent it once.
fn calls_cq(b: &mut Bench) {
    b.at_rest_to(LATER);
    b.start_cq();
    b.transmit();
    assert_eq!(b.qso.dialogue().len(), 1, "inconclusive: the CQ is in it");
    b.take();
}

// Factor: goesOnBy=byCallStationDuringCQ
// Proves: TC-007-019-P
#[test]
fn a_call_during_a_cq_lets_it_go_on_without_the_cq_in_its_dialogue() {
    let mut b = earlier();
    calls_cq(&mut b);
    b.call(to_me("-12"));
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(b.qso.dialogue(), report_again());
    assert_eq!(ended(&b.take()), [false; 0], "the CQ ends no QSO");
    assert_eq!(complete(&mut b).time_on, EARLIER_START);
}

/// Call 1st takes this message of his at a CQ: the earlier QSO goes on in this state.
fn by_call_first(message: DecodedMessage, state: State, rst_rcvd: &str) {
    let text = message.content.clone();
    let mut b = earlier();
    calls_cq(&mut b);
    let period = b.next_period(Even);
    b.hear_of(message, period);
    assert_eq!(b.other().as_deref(), Some(HIS), "{text}");
    assert_eq!(b.step(), state.step(), "{text}");
    let dialogue = match text == HIS_REPORT {
        true => report_again(),
        false => [earlier_dialogue(), vec![received(&text, period)]].concat(),
    };
    assert_eq!(b.qso.dialogue(), dialogue, "{text}: no CQ in it");
    let record = complete(&mut b);
    let expected = (EARLIER_START, Some("-07"), Some(rst_rcvd));
    assert_eq!(start_and_reports(&record), expected, "{text}");
}

// Factor: goesOnBy=byCallFirst, callsAgainWith=reportRepeated
// Proves: TC-007-019-P
#[test]
fn call_1st_takes_his_report() {
    by_call_first(to_me("-12"), State::RogerSignalReport, "-12");
}

// Factor: goesOnBy=byCallFirst, callsAgainWith=rogerReport
// Proves: TC-007-019-P
#[test]
fn call_1st_takes_his_r_and_report() {
    by_call_first(to_me("R-15"), State::Rogers, "-15");
}

// Factor: goesOnBy=byCallFirst, callsAgainWith=rrr
// Proves: TC-007-019-P
#[test]
fn call_1st_takes_his_rrr() {
    by_call_first(to_me("RRR"), State::Signoff, "-12");
}

// Factor: goesOnBy=byCallFirst, callsAgainWith=rr73
// Factor: goesOnBy=byCallFirst, callsAgainWith=rr73; his callsign as a hash filled in, from the requirement
// Proves: TC-007-019-P
#[test]
fn call_1st_takes_his_rr73() {
    by_call_first(to_me("RR73"), State::Signoff, "-12");
    by_call_first(standard(OWN, "<K1ABC>", "RR73"), State::Signoff, "-12");
}

// Factor: goesOnBy=byCallFirst, callsAgainWith=seventyThree
// Proves: TC-007-019-P
#[test]
fn call_1st_takes_his_73() {
    by_call_first(to_me("73"), State::Signoff, "-12");
}

// Factor: goesOnBy=byCallFirst, callsAgainWith=rr73; Call 1st off, or Auto on, from the requirement
// Proves: TC-007-019-N
#[test]
fn without_call_1st_and_under_auto_no_message_of_his_ends_the_cq() {
    type Change = fn(&mut Bench);
    let cases: [(&str, Change); 2] = [
        ("Call 1st off", |b| b.save(SettingChange::CallFirst(false))),
        ("Auto on", |b| b.set_auto(true)),
    ];
    for (why, change) in cases {
        let mut b = earlier();
        calls_cq(&mut b);
        change(&mut b);
        b.hear(to_me("RR73"));
        assert_eq!(b.other(), None, "{why}");
        assert_eq!(b.text().as_deref(), Some("CQ HB9BLA JN47"), "{why}");
        assert_eq!(kept(&b), [HIS], "{why}");
    }
}

/// After the earlier QSO a new one on his CQ has sent Tx1.
fn in_a_new_qso() -> Bench {
    let mut b = earlier();
    call_later(&mut b, his_cq());
    assert_eq!(b.transmit(), LATER + 15_000, "inconclusive");
    assert_eq!(b.qso.dialogue(), [new_tx1()], "a new QSO");
    b.take();
    b
}

fn new_tx1() -> DialogueEntry {
    sent("K1ABC HB9BLA JN47", LATER + 15_000)
}

/// His message, the first counted in the new QSO, makes it go on as the earlier one.
fn goes_on_in_a_new_qso(tail: &str, state: State, rst_rcvd: &str) {
    let mut b = in_a_new_qso();
    b.hear_of(to_me(tail), LATER + 30_000);
    assert_eq!(b.step(), state.step(), "{tail}");
    let his = received(&format!("HB9BLA K1ABC {tail}"), LATER + 30_000);
    let dialogue = [earlier_dialogue(), vec![new_tx1(), his]].concat();
    assert_eq!(b.qso.dialogue(), dialogue, "{tail}");
    let calls = b.take();
    assert_eq!((completed(&calls), ended(&calls)), (vec![], vec![]));
    let record = complete(&mut b);
    let expected = (EARLIER_START, Some("-07"), Some(rst_rcvd));
    assert_eq!(start_and_reports(&record), expected, "{tail}");
    assert_eq!(record.gridsquare.as_deref(), Some("FN42"), "its own grid");
    assert_eq!(record.app_wstxrust_contact_id, first_identity(), "{tail}");
}

// Factor: goesOnBy=inNewQSO, callsAgainWith=rogerReport
// Proves: TC-007-019-P
#[test]
fn in_a_new_qso_his_r_and_report_goes_on_as_the_earlier_one() {
    goes_on_in_a_new_qso("R-15", State::Rogers, "-15");
}

// Factor: goesOnBy=inNewQSO, callsAgainWith=rrr
// Proves: TC-007-019-P
#[test]
fn in_a_new_qso_his_rrr_goes_on_as_the_earlier_one() {
    goes_on_in_a_new_qso("RRR", State::Signoff, "-12");
}

// Factor: goesOnBy=inNewQSO, callsAgainWith=rr73
// Proves: TC-007-019-P
#[test]
fn in_a_new_qso_his_rr73_goes_on_as_the_earlier_one() {
    goes_on_in_a_new_qso("RR73", State::Signoff, "-12");
}

// Factor: goesOnBy=inNewQSO, callsAgainWith=seventyThree
// Proves: TC-007-019-P
#[test]
fn in_a_new_qso_his_73_goes_on_as_the_earlier_one() {
    goes_on_in_a_new_qso("73", State::Signoff, "-12");
}

/// His message, the first counted in the new QSO, leaves it the new one in this state.
fn stays_new(tail: &str, state: State) -> Bench {
    let mut b = in_a_new_qso();
    b.hear_of(to_me(tail), LATER + 30_000);
    assert_eq!(b.step(), state.step(), "{tail}");
    let his = received(&format!("HB9BLA K1ABC {tail}"), LATER + 30_000);
    assert_eq!(b.qso.dialogue(), [new_tx1(), his], "{tail}");
    b
}

// Factor: goesOnBy=inNewQSO, callsAgainWith=reportRepeated
// Proves: TC-007-019-N
#[test]
fn in_a_new_qso_his_report_leaves_it_the_new_one() {
    stays_new("-12", State::RogerSignalReport);
}

// Factor: goesOnBy=inNewQSO, callsAgainWith=gridLocator
// Proves: TC-007-019-N
#[test]
fn in_a_new_qso_his_grid_locator_leaves_it_the_new_one() {
    let b = stays_new("FN42", State::SignalReport);
    assert_eq!(b.qso.qso_exchange_rcvd(), None);
}

// Factor: callsAgainWith=reportThenRr73, goesOnBy=inNewQSO
// Proves: TC-007-019-N
#[test]
fn in_a_new_qso_his_rr73_after_his_report_leaves_it_the_new_one() {
    let mut b = stays_new("-12", State::RogerSignalReport);
    b.hear(to_me("RR73"));
    assert_eq!(b.step(), State::Signoff.step());
    assert_eq!(b.qso.dialogue()[0], new_tx1());
    let record = complete(&mut b);
    assert_eq!(record.time_on, "120215", "its Tx1");
    assert_ne!(record.app_wstxrust_contact_id, first_identity());
}

// Factor: goesOnBy=inNewQSOWithTx2, callsAgainWith=seventyThree
// Proves: TC-007-019-P
#[test]
fn a_new_qso_that_has_sent_tx2_goes_on_with_its_own_report() {
    let mut b = Bench::exchanging(Activity::Rtty, "CT");
    b.call_of(rtty(OWN, HIS, false, 579, "MA"), 0);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R 549 CT"));
    b.transmit();
    halt_at(&mut b, END);
    call_later(&mut b, his_cq().snr(18));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 599 CT"));
    b.transmit();
    b.hear(to_me("73"));
    assert_eq!(b.step(), State::Signoff.step(), "his 73 in signalReport");
    let record = complete(&mut b);
    let expected = (EARLIER_START, Some("599"), Some("579"));
    assert_eq!(start_and_reports(&record), expected);
    assert_eq!(record.state.as_deref(), Some("MA"), "from the earlier QSO");
}

// Factor: goesOnBy=inNewQSOAsHound, callsAgainWith=rr73
// Proves: TC-007-019-P
#[test]
fn the_fox_s_rr73_in_replying_completes_the_earlier_qso() {
    let mut b = earlier_with(|s| s.values.activity = Activity::Hound);
    call_later(&mut b, his_cq());
    assert_eq!(b.step(), State::Replying.step());
    b.transmit();
    b.take();
    b.hear(to_me("RR73"));
    let record = the_record(&mut b);
    let expected = (EARLIER_START, Some("-07"), Some("-12"));
    assert_eq!(start_and_reports(&record), expected);
    assert_eq!(record.app_wstxrust_contact_id, first_identity());
}
