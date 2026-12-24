//! TC-010-014 "The OtherStation's other QSO". Base run: the other station sends a signal report to
//! another callsign, which stands in the message, and stays busy; no Hound. busyWith is read after
//! the PeriodDecoded of the period of his messages, which the Bench gives after them. The controls
//! are given busyWith, whom he works, and otherCallsign, his own callsign.

mod common;

use common::*;
use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_qso::busy_other_station_limits::FREE_TEXT_HZ;

/// The controls are given his own callsign, HIS, and this one as whom he works.
#[track_caller]
fn assert_busy_with(b: &Bench, with: Option<&str>, what: &str) {
    let own = b.other();
    assert_eq!(
        (own.as_deref(), b.qso.busy_with()),
        (Some(HIS), with),
        "{what}"
    );
}

/// A QSO whose other station is busy with OTHER.
fn busy() -> Bench {
    let mut b = Bench::in_state(State::Replying);
    b.hear(standard(OTHER, HIS, "-12"));
    assert_busy_with(&b, Some(OTHER), "the QSO of the test");
    b
}

// Proves: TC-010-014-P
#[test]
fn he_is_busy_with_the_callsign_he_sends_a_report_to_and_the_qso_goes_on() {
    let mut b = Bench::in_state(State::Replying);
    let text = b.text();
    assert_busy_with(&b, None, "at the start");
    b.hear(standard(OTHER, HIS, "-12"));
    assert_busy_with(&b, Some(OTHER), "after his report to OTHER");
    assert!(b.active());
    assert_eq!((b.text(), b.step()), (text, 1));
    b.to(b.now() + 5 * MINUTE_MS);
    assert_busy_with(&b, Some(OTHER), "however long he is silent");
    b.hear(standard("G4ABC", HIS, "R-10"));
    assert_busy_with(&b, Some("G4ABC"), "a further station");
    b.halt();
    assert_eq!(b.qso.busy_with(), None, "it ends with the QSO");
    assert_eq!(b.other(), None, "it ends with the QSO");
}

// Factor: ender=stillBusy; each message that shows him busy, from the requirement
// Proves: TC-010-014-P
#[test]
fn each_exchange_with_another_callsign_shows_him_busy() {
    for message in [
        standard(OTHER, HIS, "FN42"),
        standard(OTHER, HIS, "-12"),
        standard(OTHER, HIS, "R-12"),
        standard(OTHER, HIS, "R FN42"),
        standard(OTHER, "<K1ABC>", "-12"),
    ] {
        let text = message.content.clone();
        let mut b = Bench::in_state(State::Replying);
        b.hear(message);
        assert_busy_with(&b, Some(OTHER), &text);
    }
    // A hashed callsign that is not the shack's is another; it stands as decoded.
    let mut b = Bench::in_state(State::Replying);
    b.hear(standard("<PJ4/W9XYZ>", HIS, "-12"));
    assert_eq!(b.qso.busy_with(), Some("<PJ4/W9XYZ>"));
}

// Factor: ender=stillBusy; messages that show nothing of him, from the requirement
// Proves: TC-010-014-N
#[test]
fn a_message_of_another_station_or_without_exchange_does_not_make_him_busy() {
    for message in [
        standard("G4ABC", OTHER, "-12"),
        standard(OTHER, HIS, "RR73"),
        standard(OTHER, HIS, "73"),
        his_cq(),
        to_me("-12"),
        standard("<HB9BLA>", HIS, "-12"),
    ] {
        let text = message.content.clone();
        let mut b = Bench::in_state(State::Replying);
        b.hear(message);
        assert_eq!(b.qso.busy_with(), None, "{text}");
    }
}

// Factor: ender=ended
// Proves: TC-010-014-P
#[test]
fn his_last_message_to_another_his_cq_his_free_text_or_a_message_to_the_shack_ends_it() {
    let enders: [DecodedMessage; 9] = [
        standard(OTHER, HIS, "RR73"),
        standard(OTHER, HIS, "RRR"),
        standard(OTHER, HIS, "73"),
        his_cq(),
        standard("QRZ", HIS, "FN42"),
        standard("DE", HIS, "FN42"),
        free_text("TNX BOB 73"),
        to_me("-12"),
        to_me(""),
    ];
    for message in enders {
        let text = message.content.clone();
        let mut b = busy();
        b.hear(message);
        assert_busy_with(&b, None, &text);
        assert!(b.active());
    }
}

/// Before and after these messages of his, in this order in one period of his: busyWith at that
/// period's PeriodDecoded, from not busy and from busy with OTHER.
#[track_caller]
fn one_period(messages: [DecodedMessage; 2]) -> [Option<String>; 2] {
    [Bench::in_state(State::Replying), busy()].map(|mut b| {
        let period = b.next_period(Even);
        b.hear_all(period, messages.to_vec());
        assert!(b.active());
        assert_eq!(b.other().as_deref(), Some(HIS));
        b.qso.busy_with().map(String::from)
    })
}

// Factor: ender=toShackThenOther
// Proves: TC-010-014-P
#[test]
fn his_message_to_the_shack_then_one_to_another_in_one_period_leave_him_not_busy() {
    let busy_with = one_period([to_me("-12"), standard("G4ABC", HIS, "-12")]);
    assert_eq!(busy_with, [None, None]);
}

// Factor: ender=otherThenToShack
// Proves: TC-010-014-P
#[test]
fn his_message_to_another_then_one_to_the_shack_in_one_period_leave_him_not_busy() {
    let busy_with = one_period([standard("G4ABC", HIS, "-12"), to_me("-12")]);
    assert_eq!(busy_with, [None, None]);
}

// Factor: ender=stillBusy; of a period without a message to the shack the last that begins or ends a busy decides, from the requirement
// Proves: TC-010-014-P
#[test]
fn of_his_messages_of_one_period_the_last_that_begins_or_ends_a_busy_decides() {
    let ends_then_begins = [standard(OTHER, HIS, "RR73"), standard("G4ABC", HIS, "-12")];
    let g4abc = Some("G4ABC".to_string());
    assert_eq!(one_period(ends_then_begins), [g4abc.clone(), g4abc]);
    let begins_then_ends = [
        standard("G4ABC", HIS, "-12"),
        standard("G4ABC", HIS, "RR73"),
    ];
    assert_eq!(one_period(begins_then_ends), [None, None]);
}

// Factor: ender=ended; a free text at the edges of what counts as his, from the requirement
// Proves: TC-010-014-E
#[test]
fn a_free_text_ends_it_only_near_his_last_message_and_in_his_parity() {
    let near = FREE_TEXT_HZ as f64;
    for (hz, with) in [
        (HZ + near, None),
        (HZ - near, None),
        (HZ + near + 1.0, Some(OTHER)),
        (HZ - near - 1.0, Some(OTHER)),
    ] {
        let mut b = busy();
        b.hear(free_text("TNX BOB 73").hz(hz));
        assert_eq!(b.qso.busy_with(), with, "{hz} Hz");
    }
    let mut b = busy();
    let period = b.next_period(Odd);
    b.hear_of(free_text("TNX BOB 73"), period);
    assert_eq!(b.qso.busy_with(), Some(OTHER), "the other parity");
}

// Factor: otherCallsign=unresolvedHash
// Proves: TC-010-014-P
#[test]
fn an_unresolved_hash_is_another_callsign_shown_as_such() {
    let mut b = Bench::in_state(State::Replying);
    b.hear(standard("<...>", HIS, "-12"));
    assert_busy_with(&b, Some("<...>"), "an unresolved hash");
}

// Factor: activity=hound
// Proves: TC-010-014-N
#[test]
fn a_fox_is_never_busy_under_the_hound() {
    let mut b = Bench::under(Activity::Hound);
    b.call(his_cq());
    b.hear(standard(OTHER, HIS, "-12"));
    assert!(b.active());
    assert_busy_with(&b, None, "the Fox");
}

// Factor: ender=stillBusy; no QSO with an other station, from the requirement
// Proves: TC-010-014-N
#[test]
fn nobody_is_busy_without_an_other_station() {
    for mut b in [Bench::new(), Bench::in_state(State::Calling)] {
        b.hear(standard(OTHER, HIS, "-12"));
        assert_eq!(b.qso.busy_with(), None);
        assert_eq!(b.other(), None);
    }
}
