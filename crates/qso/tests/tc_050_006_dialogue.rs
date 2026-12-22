//! TC-050-006 "The dialogue". Base run: a counted message of the other station that no entry holds
//! yet.

mod common;

use common::*;
use wsjt_rust_qso::dialogue_limits::MAX_ENTRIES;
use wsjt_rust_qso::DialogueEntry;
use wsjt_rust_settings::SettingChange;

fn entry(transmitted: bool, text: &str, snr_db: Option<i32>, period: i64) -> DialogueEntry {
    DialogueEntry {
        transmitted,
        text: text.into(),
        snr_db,
        period_start_ms: T0 + period,
        count: 1,
    }
}

// Proves: TC-050-006-P
#[test]
fn a_counted_message_enters_the_dialogue_with_its_snr_and_period() {
    let mut b = Bench::in_state(State::Replying);
    let period = b.next_period(Even);
    b.hear_of(to_me("-12").snr(-15), period);
    let received = entry(false, "HB9BLA K1ABC -12", Some(-15), period);
    assert_eq!(b.qso.dialogue(), [received]);
    assert!(!b.qso.started(), "only he has sent");
}

// Factor: dialogueEntry=ownTransmissionStarted
// Proves: TC-050-006-P
#[test]
fn an_own_transmission_enters_at_its_start_also_while_calling_cq() {
    for (state, text) in [
        (State::Replying, "K1ABC HB9BLA JN47"),
        (State::Calling, "CQ HB9BLA JN47"),
    ] {
        let mut b = Bench::in_state(state);
        assert_eq!(b.qso.dialogue(), []);
        let period = b.transmit();
        assert_eq!(b.qso.dialogue(), [entry(true, text, None, period)]);
        assert!(!b.qso.started(), "only the station has sent");
    }
}

// Factor: dialogueEntry=ownTransmissionStarted; with a received entry the QSO is started, from the requirement
// Proves: TC-050-006-P
#[test]
fn the_qso_is_started_with_an_entry_of_each_direction() {
    let mut b = Bench::in_state(State::Replying);
    let own = b.transmit();
    let his = b.next_period(Even);
    b.hear_of(to_me("-12"), his);
    let expected = [
        entry(true, "K1ABC HB9BLA JN47", None, own),
        entry(false, "HB9BLA K1ABC -12", Some(SNR), his),
    ];
    assert_eq!(b.qso.dialogue(), expected, "the oldest first");
    assert!(b.qso.started());
    b.halt();
    assert!(!b.qso.started());
    assert_eq!(b.qso.dialogue(), []);
}

// Factor: repeat=equalToNewest
// Proves: TC-050-006-P
#[test]
fn a_repeated_message_counts_its_entry_up_with_the_first_period_and_the_latest_snr() {
    let mut b = Bench::in_state(State::Replying);
    let period = b.next_period(Even);
    b.hear_of(to_me("-12").snr(-15), period);
    let own = b.transmit();
    b.hear(to_me("-12").snr(-9));
    b.transmit();
    let received = DialogueEntry {
        count: 2,
        ..entry(false, "HB9BLA K1ABC -12", Some(-9), period)
    };
    let transmitted = DialogueEntry {
        count: 2,
        ..entry(true, "K1ABC HB9BLA R-07", None, own)
    };
    assert_eq!(b.qso.dialogue(), [received, transmitted]);
}

// Factor: repeat=equalToNewest; another message between two equal ones, from the requirement
// Proves: TC-050-006-N
#[test]
fn a_message_equal_to_an_older_entry_enters_anew() {
    let mut b = Bench::in_state(State::SignalReport);
    for tail in ["-12", "-13", "-12"] {
        b.hear(to_me(tail));
    }
    let texts: Vec<(String, u32)> = b.qso.dialogue()[1..]
        .iter()
        .map(|e| (e.text.clone(), e.count))
        .collect();
    let expected = ["-12", "-13", "-12"].map(|tail| (format!("HB9BLA K1ABC {tail}"), 1));
    assert_eq!(texts, expected);
}

// Factor: repeat=new; as many entries as are kept and one more, from the requirement
// Proves: TC-050-006-E
#[test]
fn the_oldest_entry_goes_when_one_more_comes_than_are_kept() {
    let mut b = Bench::with(|s| s.settings.push(SettingChange::RepetitionLimit(99)));
    b.call(to_me("-01"));
    for n in 2..=MAX_ENTRIES {
        b.hear(to_me(&format!("-{n:02}")));
    }
    let first = |b: &Bench| b.qso.dialogue()[0].text.clone();
    assert_eq!(b.qso.dialogue().len(), MAX_ENTRIES);
    assert_eq!(first(&b), "HB9BLA K1ABC -01");
    b.hear(to_me(&format!("-{:02}", MAX_ENTRIES + 1)));
    assert_eq!(b.qso.dialogue().len(), MAX_ENTRIES);
    assert_eq!(first(&b), "HB9BLA K1ABC -02");
}

// Factor: dialogueEntry=otherStationMessage; a message that does not count, from the requirement
// Proves: TC-050-006-N
#[test]
fn a_message_that_does_not_count_enters_no_dialogue() {
    let mut b = Bench::in_state(State::Replying);
    b.hear(standard(OTHER, HIS, "-12"));
    b.hear(standard(OWN, OTHER, "-12"));
    assert_eq!(b.qso.dialogue(), []);
}
