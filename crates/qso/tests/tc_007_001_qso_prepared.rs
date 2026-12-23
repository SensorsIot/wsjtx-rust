//! TC-007-001 "A QSO prepared". Base run: an FT8 CallStation, with no QSO active, whose received
//! message is another station's CQ with its grid locator; no activity, Auto off.

mod common;

use common::*;
use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_qso::DialogueEntry;
use wsjt_rust_settings::SettingChange;

// Proves: TC-007-001-P
#[test]
fn a_call_on_a_cq_prepares_the_qso_with_its_station_grid_and_tx1() {
    let mut b = Bench::new();
    b.call(his_cq());
    let context = b.qso.a_priori_context();
    assert_eq!(context.other_callsign.as_deref(), Some(HIS));
    assert_eq!(context.other_grid.as_deref(), Some("FN42"));
    assert!(context.qso_active);
    assert_eq!(context.step, State::Replying.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
    assert_eq!(b.qso.dialogue(), [], "the CQ is no message of the QSO");
    assert!(!b.qso.started());
    assert_eq!(b.qso.qso_exchange_rcvd(), None);
    assert_eq!(b.qso.qso_exchange_sent(), None);
    assert_eq!(b.qso.busy_with(), None);
    assert_eq!(ended(&b.take()), [false; 0]);
}

/// A CQ with Call 1st on, after its first transmission.
fn cq() -> Bench {
    let mut b = Bench::in_state(State::Calling);
    b.transmit();
    b.take();
    b
}

// Factor: trigger=byCallFirst
// Proves: TC-007-001-P
#[test]
fn the_first_station_that_answers_the_cq_becomes_the_other_station() {
    for (tail, state, text) in [
        ("FN42", State::SignalReport, "K1ABC HB9BLA -07"),
        ("-12", State::RogerSignalReport, "K1ABC HB9BLA R-07"),
    ] {
        let mut b = cq();
        b.hear(to_me(tail));
        assert_eq!(b.other().as_deref(), Some(HIS));
        assert_eq!(b.step(), state.step(), "{tail}");
        assert_eq!(b.text().as_deref(), Some(text));
        assert_eq!(ended(&b.take()), [false; 0], "the CQ ends no QSO");
    }
}

#[track_caller]
fn assert_still_calling(b: &mut Bench, why: &str) {
    assert_eq!(b.other(), None, "{why}");
    assert_eq!(b.text().as_deref(), Some("CQ HB9BLA JN47"), "{why}");
    assert!(b.active(), "{why}");
    assert_eq!(b.take(), [], "{why}");
}

// Factor: trigger=callFirstNoAnswer
// Proves: TC-007-001-N
#[test]
fn no_message_but_a_grid_or_report_to_the_shack_s_callsign_answers_the_cq() {
    let mut b = cq();
    let no_answers = [
        to_me(""),
        his_cq(),
        standard(OTHER, HIS, "FN42"),
        standard("<HB9BLA>", HIS, "FN42"),
        standard(OWN, "<PJ4/K1ABC>", "-12"),
        nonstandard("<HB9BLA> PJ4/K1ABC"),
        free_text("HB9BLA HELLO"),
    ];
    for message in no_answers {
        let text = message.content.clone();
        b.hear(message);
        assert_still_calling(&mut b, &text);
    }
}

/// Without a QSO with him that ended unlogged, his message leaves the CQ as it is.
fn continues_no_qso(tail: &str) {
    let mut b = cq();
    b.hear(to_me(tail));
    assert_still_calling(&mut b, tail);
}

// Factor: trigger=callFirstContinuing, addressee=toMeRogerSignalReport
// Proves: TC-007-001-N
#[test]
fn an_r_and_report_of_a_station_without_an_earlier_qso_answers_no_cq() {
    continues_no_qso("R-12");
}

// Factor: trigger=callFirstContinuing, addressee=toMeRr73
// Factor: trigger=callFirstContinuing, addressee=toMeRr73; his RRR and his 73 too, from the requirement
// Proves: TC-007-001-N
#[test]
fn an_rr73_rrr_or_73_of_a_station_without_an_earlier_qso_answers_no_cq() {
    for tail in ["RR73", "RRR", "73"] {
        continues_no_qso(tail);
    }
}

// Factor: trigger=callFirstNoAnswer; an answer in a period of the own parity, from the requirement
// Proves: TC-007-001-N
#[test]
fn an_answer_in_the_own_parity_is_not_taken() {
    let mut b = cq();
    let period = b.next_period(Odd);
    b.hear_of(to_me("FN42"), period);
    assert_still_calling(&mut b, "the own parity");
}

// Factor: trigger=callFirstNoAnswer; Call 1st off, Auto on, or the CQ halted at the repetition limit, from the requirement
// Proves: TC-007-001-N
#[test]
fn no_answer_is_taken_without_call_1st_under_auto_or_by_a_halted_cq() {
    let mut b = cq();
    b.save(SettingChange::CallFirst(false));
    b.hear(to_me("FN42"));
    assert_still_calling(&mut b, "Call 1st off");

    let mut b = cq();
    b.set_auto(true);
    b.hear(to_me("FN42"));
    assert_still_calling(&mut b, "Auto on");

    let mut b = cq();
    while b.text().is_some() {
        b.transmit();
    }
    b.hear(to_me("FN42"));
    assert_eq!(b.other(), None, "a CQ halted at the limit");
    assert_eq!(b.text(), None);
}

// Factor: trigger=callFirstOfTwo
// Proves: TC-007-001-P
#[test]
fn of_two_stations_that_answer_the_first_is_taken() {
    let mut b = cq();
    let period = b.next_period(Even);
    b.hear_all(period, vec![standard(OWN, OTHER, "EN37"), to_me("-12")]);
    assert_eq!(b.other().as_deref(), Some(OTHER));
    assert_eq!(b.text().as_deref(), Some("W9XYZ HB9BLA -07"));
}

// Factor: trigger=callFirstOfTwo; the first fails the checks of a CallStation, from the requirement
// Proves: TC-007-001-P
#[test]
fn a_station_whose_messages_cannot_be_made_passes_to_the_next_that_answers() {
    // With 11 characters of the own callsign, EU VHF leaves 5 to the other station's.
    let mut b = Bench::with(|s| {
        s.values.activity = Activity::EuVhf;
        s.settings[0] = SettingChange::Callsign("HB9BLA/QRP1".into());
    });
    b.start_cq();
    b.transmit();
    let period = b.next_period(Even);
    b.to(period + b.period_ms());
    b.hear_now(standard("HB9BLA/QRP1", "K1ABCD", "FN42"), period);
    assert_eq!(b.other(), None);
    b.hear_now(standard("HB9BLA/QRP1", HIS, "FN42"), period);
    assert_eq!(b.other().as_deref(), Some(HIS));
    b.end_period(period);
    assert_eq!(b.other().as_deref(), Some(HIS));
}

// Factor: before=inProgress
// Proves: TC-007-001-N
#[test]
fn a_call_during_a_qso_with_a_station_changes_nothing() {
    for state in State::WITH_A_STATION {
        let mut b = Bench::in_state(state);
        let (text, dialogue) = (b.text(), b.qso.dialogue().to_vec());
        b.call(standard("CQ", OTHER, "EN37"));
        assert_eq!(b.take(), [], "{state:?}");
        assert_eq!(b.other().as_deref(), Some(HIS));
        assert_eq!((b.text(), b.step()), (text, state.step()));
        assert_eq!(b.qso.dialogue(), dialogue);
    }
}

// Factor: before=inCalling
// Proves: TC-007-001-P
#[test]
fn a_call_during_a_cq_starts_the_qso_in_its_place() {
    for state in State::WITH_A_STATION {
        let mut b = cq();
        b.call(state.start_message());
        assert_eq!(b.other().as_deref(), Some(HIS));
        assert_eq!(b.step(), state.step(), "{state:?}");
        assert_eq!(ended(&b.take()), [false; 0]);
    }
}

/// The QSO that a CallStation on this message to the shack's callsign starts, by its step and its
/// message. The message is the first entry of its dialogue and is never counted again.
fn called_on(message: DecodedMessage) -> Bench {
    let mut b = Bench::new();
    let text = message.content.clone();
    b.call(message.clone());
    let dialogue = [DialogueEntry {
        transmitted: false,
        text,
        snr_db: Some(SNR),
        period_start_ms: T0,
        count: 1,
    }];
    assert_eq!(b.qso.dialogue(), dialogue);
    let (step, text) = (b.step(), b.text());
    b.take();
    b.hear_of(message, 0);
    assert_eq!(b.qso.dialogue(), dialogue, "not counted again");
    assert_eq!((b.step(), b.text()), (step, text));
    assert_eq!(b.take(), []);
    b
}

// Factor: addressee=toMeGrid
// Proves: TC-007-001-P
#[test]
fn a_call_on_his_grid_or_a_message_without_exchange_to_the_shack_gives_tx2() {
    for tail in ["FN42", ""] {
        let b = called_on(to_me(tail));
        assert_eq!(b.step(), 2);
        assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA -07"), "{tail}");
        assert_eq!(b.qso.qso_exchange_rcvd(), None);
    }
}

// Factor: addressee=toMeSignalReport
// Proves: TC-007-001-P
#[test]
fn a_call_on_his_signal_report_gives_tx3() {
    let b = called_on(to_me("-12"));
    assert_eq!(b.step(), 3);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    assert_eq!(b.qso.qso_exchange_rcvd(), Some(&report(-12)));
}

// Factor: addressee=toMeRogerSignalReport
// Proves: TC-007-001-P
#[test]
fn a_call_on_his_r_and_signal_report_gives_tx4() {
    let b = called_on(to_me("R-12"));
    assert_eq!(b.step(), 4);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA RRR"));
    assert_eq!(b.qso.qso_exchange_rcvd(), Some(&report(-12)));
}

// Factor: addressee=toMeRr73
// Proves: TC-007-001-P
#[test]
fn a_call_on_his_rr73_rrr_or_73_gives_tx5() {
    for tail in ["RR73", "RRR", "73"] {
        let b = called_on(to_me(tail));
        assert_eq!(b.step(), 5);
        assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"), "{tail}");
    }
}

// Factor: tx1Skipped=true
// Proves: TC-007-001-P
#[test]
fn a_call_under_a_contest_activity_gives_tx2_and_under_eu_vhf_tx1() {
    for (activity, exchange, step) in [
        (Activity::NaVhf, None, 2),
        (Activity::WwDigi, None, 2),
        (Activity::ArrlDigi, None, 2),
        (Activity::FieldDay, Some("1D DX"), 2),
        (Activity::Rtty, Some("DX"), 2),
        (Activity::EuVhf, None, 1),
    ] {
        let mut b = Bench::with(|s| {
            s.values.activity = activity;
            s.values.qso_exchange = exchange.map(String::from);
        });
        b.call(his_cq());
        assert_eq!(b.step(), step, "{activity:?}");
    }
}

// Factor: underAuto=true
// Proves: TC-007-001-P
#[test]
fn a_call_under_auto_prepares_the_same_qso() {
    let mut b = Bench::with(|s| s.values.auto_on = true);
    b.call(his_cq());
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.step(), 1);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
}

// Factor: stationOperatingMode=ft4
// Proves: TC-007-001-P
#[test]
fn an_ft4_call_prepares_the_qso_in_the_other_parity_of_its_shorter_periods() {
    for (period, own_parity) in [(0, Odd), (1, Even)] {
        let mut b = Bench::ft4();
        b.call_of(his_cq(), period * b.period_ms());
        assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
        assert_eq!(b.values.borrow().own_parity, own_parity);
    }
}

// Factor: decodedMessageGrid=noValidGridNewOtherStation
// Proves: TC-007-001-P
#[test]
fn the_grid_of_the_station_before_is_not_the_next_one_s() {
    let mut b = Bench::in_state(State::Replying);
    b.halt();
    b.call(standard("CQ", OTHER, ""));
    let context = b.qso.a_priori_context();
    assert_eq!(context.other_callsign.as_deref(), Some(OTHER));
    assert_eq!(context.other_grid, None);
}

// Factor: addressee=toOther; every family that names a station, from the requirement
// Proves: TC-007-001-P
#[test]
fn a_message_of_every_family_with_a_callsign_names_its_station() {
    for message in [
        standard(OTHER, HIS, "R-12"),
        nonstandard("<W9XYZ> K1ABC RRR"),
        field_day(OTHER, HIS, false, "3A EMA"),
        rtty(OTHER, HIS, false, 579, "MA"),
        eu_vhf(OTHER, HIS, false, 57, 13, "FN42AX"),
        standard(OTHER, "<K1ABC>", "-12"),
    ] {
        let text = message.content.clone();
        let mut b = Bench::new();
        b.call(message);
        assert_eq!(b.other().as_deref(), Some(HIS), "{text}");
        assert_eq!(b.step(), 1, "{text}");
    }
}

// Factor: addressee=toOther; a message that names no station or one the shack log refuses, from the requirement
// Proves: TC-007-001-N
#[test]
fn a_call_that_names_no_station_to_log_starts_nothing() {
    for message in [
        free_text("CQ K1ABC"),
        standard("CQ", "<...>", "FN42"),
        fox("W9XYZ", "K1ABC", "K8R", -8),
        nonstandard("CQ ABCDEFGH"),
    ] {
        let text = message.content.clone();
        let mut b = Bench::new();
        b.call(message);
        b.assert_not_started();
        assert_eq!(b.take(), [], "{text}");
    }
}

// Factor: before=notActive; a shack without callsign or grid locator, or an activity without its QSO exchange, from the requirement
// Proves: TC-007-001-N
#[test]
fn a_shack_that_cannot_make_its_messages_starts_nothing() {
    let without = |index: usize, change: SettingChange| {
        Bench::with(|s| {
            s.settings[index] = change;
        })
    };
    let benches = [
        without(0, SettingChange::Callsign(String::new())),
        without(1, SettingChange::GridLocator(String::new())),
        Bench::under(Activity::FieldDay),
        Bench::under(Activity::Rtty),
    ];
    for mut b in benches {
        b.call(his_cq());
        b.assert_not_started();
        assert_eq!(b.take(), []);
    }
}
