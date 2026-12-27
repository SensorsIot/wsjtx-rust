//! TC-007-019 "What an unlogged QSO that goes on keeps". The earlier QSO starts at 12:00:00 on his
//! first message to the shack and has sent Tx3 at 12:00:15; what comes later shows whether it goes
//! on or a new one begins.

mod common;

use common::*;
use wsjt_rust_shacklog::CompletedQSO;

/// The end of the earlier QSO.
const END: i64 = 45_000;
/// The time of his later message.
const LATER: i64 = 2 * MINUTE_MS;
/// `time_on` of the earlier QSO: one period before its Tx3.
const EARLIER_START: &str = "120000";
/// `time_on` of a new QSO whose first Tx3 answers his report of LATER.
const NEW_START: &str = "120200";

const TX3: &str = "K1ABC HB9BLA R-07";

/// Two contests without a special activity.
const CONTEST: &str = "ft8_activity";
const OTHER_CONTEST: &str = "iaru_50_mgm";

/// His report at 12:00:00 and Tx3 at 12:00:15; the QSO runs on.
fn earlier_running(change: impl FnOnce(&mut Start)) -> Bench {
    let mut b = Bench::with(change);
    b.call_of(to_me("-12"), 0);
    assert_eq!(b.text().as_deref(), Some(TX3), "inconclusive");
    assert_eq!(b.transmit(), 15_000, "inconclusive");
    b.take();
    b
}

/// HaltQSO ends the QSO at END, unlogged.
#[track_caller]
fn halt_at_end(b: &mut Bench) {
    b.to(END);
    b.take();
    b.halt();
    assert_eq!(ended(&b.take()), [false], "inconclusive: ended unlogged");
}

/// The one CompletedQSO since the last take.
#[track_caller]
fn the_record(b: &mut Bench) -> CompletedQSO {
    let calls = b.take();
    let mut records = completed(&calls);
    assert_eq!(records.len(), 1, "{calls:?}");
    assert_eq!(ended(&calls), [true], "one end, of the completed QSO");
    records.remove(0)
}

/// The texts of the dialogue, each with its count.
fn dialogue(b: &Bench) -> Vec<(&str, u32)> {
    let entries = b.qso.dialogue().iter();
    entries.map(|e| (e.text.as_str(), e.count)).collect()
}

// Proves: TC-007-019
#[test]
fn a_call_on_his_message_during_the_qso_with_him_keeps_that_qso() {
    let mut b = earlier_running(|_| {});
    b.hear_of(to_me("RR73"), 30_000);
    b.call_of(to_me("RR73"), 30_000);
    assert_eq!(b.refused(), []);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"));
    let expected = [
        ("HB9BLA K1ABC -12", 1),
        (TX3, 1),
        ("HB9BLA K1ABC RR73", 1),
    ];
    assert_eq!(dialogue(&b), expected);
    b.transmit();
    let record = the_record(&mut b);
    assert_eq!(record.time_on, EARLIER_START);
    assert_eq!(record.rst_sent.as_deref(), Some("-07"));
    assert_eq!(record.rst_rcvd.as_deref(), Some("-12"));
}

// Proves: TC-007-019
#[test]
fn every_message_carries_the_contest_serial_sent_before_and_none_is_told_again() {
    let mut b = Bench::exchanging(Activity::Rtty, "#");
    b.call_of(rtty(OWN, HIS, false, 579, "MA"), 0);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R 549 0001"));
    b.transmit();
    assert_eq!(serials(&b.take()), [1], "inconclusive");
    halt_at_end(&mut b);
    // The shack has sent serials up to 9 since.
    b.serial_sent(9);
    b.run();
    b.at_rest_to(LATER);
    b.call_of(rtty(OWN, HIS, false, 579, "MA"), LATER);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R 549 0001"));
    b.transmit();
    b.hear(to_me("FN42"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 549 0001"));
    b.transmit();
    assert_eq!(serials(&b.take()), [0i64; 0]);
}

// Proves: TC-007-019
#[test]
fn under_another_contest_a_new_qso_begins() {
    let mut b = earlier_running(|s| s.contest = Some(CONTEST));
    halt_at_end(&mut b);
    let kept = |b: &Bench| -> Vec<String> {
        let kept = b.qso.kept_callsigns().into_iter();
        kept.map(|k| k.callsign).collect()
    };
    assert_eq!(kept(&b), [HIS], "inconclusive: kept under its contest");
    // The moment of a selection is kept in seconds.
    b.to(b.now() + 1000);
    b.settings.select_contest(OTHER_CONTEST);
    assert_eq!(kept(&b), [""; 0]);
    b.at_rest_to(LATER);
    b.call_of(to_me("-12"), LATER);
    assert_eq!(dialogue(&b), [("HB9BLA K1ABC -12", 1)], "a new QSO");
    b.transmit();
    b.hear(to_me("RR73"));
    b.transmit();
    assert_eq!(the_record(&mut b).time_on, NEW_START);
}
