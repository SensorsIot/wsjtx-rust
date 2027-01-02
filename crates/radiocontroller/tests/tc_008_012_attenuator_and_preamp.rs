//! TC-008-012: the attenuator and the preamp as the radio has them, a radio that does not tell them,
//! and a request for the attenuator that is not carried out ('CL-008-22', 'CL-008-23', 'CL-008-06',
//! 'CL-008-21').

mod common;

use common::radio::{Does, X};
use common::{Event, Setup, World, A, DIAL_40M_FT8};
use wsjt_rust_radiocontroller::{AttenuatorRefusal, ExchangeFailure, HamlibAnswer};
use wsjt_rust_transmit::TransmitterUse::ForMessage;

/// The longest a change at the radio takes to show.
const FOLLOWS_MS: i64 = 5000;
/// How often a radio that gives no usable answer is asked for a value on one link.
const ASKED_AT_MOST: usize = 3;
const QUESTIONS: [X; 2] = [X::ReadAttenuator, X::ReadPreamp];

/// The attenuator in dB and the number of the preamp the OwnStation has.
fn values(w: &World) -> (Option<i64>, Option<i64>) {
    let slice = w.slice(A);
    (slice.actual_attenuator_db, slice.actual_preamp)
}

/// The operator switches both at the radio, and the OwnStation follows in time.
#[track_caller]
fn followed(w: &mut World, attenuator_db: i64, preamp: i64) {
    w.radio.set(|r| {
        r.attenuator_db = attenuator_db;
        r.preamp = preamp;
    });
    let what = format!("ATT {attenuator_db} dB and preamp {preamp} shown");
    w.until(&what, FOLLOWS_MS, |w| {
        values(w) == (Some(attenuator_db), Some(preamp))
    });
}

// The operator must see within five seconds what is switched at the radio, or a forgotten attenuator
// goes on hiding weak OtherStations; and no question about it may disturb the control of the
// transmitter.
// Proves: TC-008-012
#[test]
fn the_values_follow_the_radio_while_it_receives_and_nothing_is_asked_while_it_is_keyed() {
    let mut w = World::linked(Setup::cat().direct());
    for (attenuator_db, preamp) in [(0, 0), (20, 0), (0, 0), (0, 1), (0, 2), (0, 0), (20, 2)] {
        followed(&mut w, attenuator_db, preamp);
    }

    // More answers are missed than end the questions to a radio that never tells the values, each
    // alone.
    for _ in 0..=ASKED_AT_MOST {
        let mark = w.mark();
        for question in QUESTIONS {
            w.radio.once(question, Does::NoAnswer);
        }
        w.until("the missed answers", 10_000, |w| {
            QUESTIONS.iter().all(|q| !w.ends_of(mark, *q).is_empty())
        });
        for question in QUESTIONS {
            assert!(w.ends_of(mark, question)[0].1.is_err(), "{question:?}");
        }
        assert_eq!(
            values(&w),
            (Some(20), Some(2)),
            "the last values stay after one missing answer"
        );
        followed(&mut w, 0, 1);
        followed(&mut w, 20, 2);
        assert_eq!(w.count(mark, X::Close), 0, "the link stays");
    }

    let mark = w.mark();
    w.keyed_for(A, ForMessage);
    w.radio.set(|r| (r.attenuator_db, r.preamp) = (0, 0));
    w.waveform(A, 12_000, 0);
    w.until("the end of the audio", 20_000, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });
    w.release(A, false);
    w.until_released();
    let kinds = w.kinds(mark);
    let place = |of: X| kinds.iter().position(|x| *x == of).expect("the command");
    let release = place(X::Release);
    let confirmed = kinds[release..]
        .iter()
        .position(|x| *x == X::ReadTransmitting)
        .expect("the reading that confirms the release");
    let keyed = &kinds[place(X::Key)..=release + confirmed];
    assert!(
        !keyed.iter().any(|x| QUESTIONS.contains(x)),
        "no question from the key to the confirmed release: {keyed:?}"
    );
    w.until("what was switched meanwhile shown", FOLLOWS_MS, |w| {
        values(w) == (Some(0), Some(0))
    });
    assert_eq!(w.halt_causes(0), []);
}

// A radio that does not tell its attenuator and its preamp works like any other: it must not lose its
// link, fill the log or begin its transmissions late because it is asked for them.
// Proves: TC-008-012
#[test]
fn a_radio_that_does_not_tell_them_keeps_its_link_and_is_soon_not_asked_any_more() {
    let not_told = [
        Does::Fails(ExchangeFailure::Unavailable),
        Does::Fails(ExchangeFailure::Rejected),
        Does::NoAnswer,
        Does::Fails(ExchangeFailure::Protocol),
    ];
    for does in not_told {
        let mut w = World::new(Setup::cat().direct());
        w.radio.set(|r| (r.attenuator_db, r.preamp) = (20, 2));
        for question in QUESTIONS {
            w.radio.always(question, does.clone());
        }
        w.link();
        w.run_ms(60_000);
        assert_eq!(values(&w), (None, None), "{does:?}");
        // The search before the link closes the port too.
        let kinds = w.kinds(0);
        let first = kinds.iter().position(|x| QUESTIONS.contains(x));
        let since = &kinds[first.expect("a question")..];
        assert!(!since.contains(&X::Close), "{does:?}: the link stays");
        assert_eq!(w.not_ready(), [], "{does:?}");
        assert_eq!(w.halt_causes(0), [], "{does:?}");
        assert!(!w.slice(A).value_not_set_back, "{does:?}");
        assert_eq!(w.logged(0), [], "{does:?}: no line in the radio link log");
        for question in QUESTIONS {
            let asked = w.count(0, question);
            let lacks_it = does == Does::Fails(ExchangeFailure::Unavailable);
            assert!(
                asked == ASKED_AT_MOST || lacks_it && asked < ASKED_AT_MOST,
                "{does:?}: {question:?} asked {asked} times"
            );
        }

        let mark = w.mark();
        w.keyed_for(A, ForMessage);
        assert_eq!(w.kinds_of(mark, &QUESTIONS), [], "{does:?}");
        w.release(A, false);
        w.until_released();
    }
}

// A radio switched off while its serial port stays must lose its link also when a question for one of
// these values is in work just then, or the page shows a radio that is off as connected without end.
// Proves: TC-008-012
#[test]
fn a_radio_switched_off_at_such_a_question_loses_its_link() {
    let [attenuator, preamp] = QUESTIONS;
    for (question, other) in [(attenuator, preamp), (preamp, attenuator)] {
        let mut w = World::linked(Setup::cat());
        followed(&mut w, 20, 2);
        // One missed answer to the other question brings the two apart, so that each falls due while
        // the other waits for its answer.
        let mark = w.mark();
        w.radio.once(other, Does::NoAnswer);
        w.until("the missed answer", FOLLOWS_MS, |w| {
            !w.ends_of(mark, other).is_empty()
        });
        w.until("the question in work", FOLLOWS_MS, |w| {
            w.radio.in_work(question)
        });
        w.radio.switch(false);
        let what = format!("the link missing after {question:?}");
        w.until(&what, 10_000, World::link_missing);
    }
}

/// Presses "on" at a radio that has it off and does not carry it out: the operator is told, and
/// nothing else changes. Gives how many commands went to the radio.
#[track_caller]
fn not_taken(w: &mut World, what: &str) -> usize {
    let mark = w.mark();
    w.set_attenuator(A, true);
    w.until(&format!("{what}: told"), 10_000, |w| {
        w.slice(A).attenuator_refusal.is_some()
    });
    w.run_ms(10_000);
    let slice = w.slice(A);
    let refusal = Some(AttenuatorRefusal::NotTaken);
    assert_eq!(slice.attenuator_refusal, refusal, "{what}");
    assert_eq!(slice.actual_attenuator_db, Some(0), "{what}");
    assert!(!slice.value_not_set_back, "{what}");
    assert_eq!(w.count(mark, X::Close), 0, "{what}: the link stays");
    assert_eq!(w.not_ready(), [], "{what}");
    assert_eq!(w.halt_causes(mark), [], "{what}");
    w.count(mark, X::SetAttenuator)
}

// A press the radio does not carry out must be told to the operator, or he takes strong signals for
// dampened that are not; and it must not cost the link, for a comfort is not worth a QSO.
// Proves: TC-008-012
#[test]
fn a_press_the_radio_does_not_carry_out_is_told_and_the_link_stays() {
    let not_carried_out = [
        Does::Fails(ExchangeFailure::Rejected),
        Does::Fails(ExchangeFailure::Unavailable),
        Does::NoAnswer,
        Does::TakesOnly,
    ];
    for does in not_carried_out {
        let mut w = World::linked(Setup::cat().direct());
        followed(&mut w, 0, 0);
        w.radio.once(X::SetAttenuator, does.clone());
        let what = format!("{does:?}");
        assert_eq!(not_taken(&mut w, &what), 1, "{what}: asked once");

        w.set_attenuator(A, true);
        w.until("on at the next press", FOLLOWS_MS, |w| {
            values(w).0 == Some(20)
        });
        w.run_ms(1000);
        assert_eq!(w.slice(A).attenuator_refusal, None, "{what}: carried out");
    }

    let mut w = World::new(Setup::cat().direct());
    w.radio
        .set(|r| r.capabilities.smallest_attenuator_db = None);
    w.link();
    followed(&mut w, 0, 0);
    let what = "a model without an attenuator";
    assert_eq!(not_taken(&mut w, what), 0, "{what}: nothing is sent");
}

// A press the link did not carry out must be told and forgotten: carried out on a later link, it
// would switch the radio at a moment when nobody asked for it.
// Proves: TC-008-012
#[test]
fn a_press_without_a_link_or_waiting_at_its_loss_is_told_and_never_carried_out_later() {
    let no_link = Some(AttenuatorRefusal::NoLink);
    let mut w = World::linked(Setup::cat().direct());
    followed(&mut w, 0, 0);
    w.keyed_for(A, ForMessage);
    w.set_attenuator(A, true);
    w.run_ms(500);
    assert_eq!(w.slice(A).attenuator_refusal, None, "the press waits");
    let port_failed = Does::Fails(ExchangeFailure::PortFailed);
    w.radio.once(X::Release, port_failed);
    w.release(A, false);
    w.until("the link missing", 10_000, World::link_missing);
    assert_eq!(w.slice(A).attenuator_refusal, no_link, "the link is lost");

    w.set_attenuator(A, true);
    assert_eq!(w.slice(A).attenuator_refusal, no_link, "there is no link");

    w.until("the link back", 30_000, |w| !w.link_missing());
    w.choose_band(A, "40m");
    w.until("the change of band", 10_000, |w| {
        w.slice(A).actual_dial_frequency_hz == Some(DIAL_40M_FT8)
    });
    w.run_ms(10_000);
    assert_eq!(values(&w).0, Some(0));
    assert_eq!(w.count(0, X::SetAttenuator), 0, "never sent");
}

// A port that fails or a call that is stuck at such a question must cost the link like at any other
// reading, or a blocked radio still counts as connected.
// Proves: TC-008-012
#[test]
fn a_failed_port_or_a_stuck_call_at_such_a_question_ends_the_link_which_comes_back() {
    let port_failed = Does::Fails(ExchangeFailure::PortFailed);
    for question in QUESTIONS {
        for does in [port_failed.clone(), Does::CallHangs] {
            let mut w = World::linked(Setup::cat());
            followed(&mut w, 20, 2);
            w.radio.once(question, does.clone());
            let mark = w.mark();
            w.until("the link missing", 60_000, World::link_missing);
            let failed = w.ends_of(mark, question);
            assert!(
                failed.last().is_some_and(|(_, end)| end.is_err()),
                "{question:?}, {does:?}: {failed:?}"
            );
            if does == Does::CallHangs {
                w.radio.call_returns();
            }
            w.until("the port closed", 10_000, |w| w.count(mark, X::Close) == 1);
            w.until_ready();
            assert_eq!(w.count(mark, X::Open), 1, "{question:?}, {does:?}");
            assert_eq!(w.halt_causes(mark), [], "{question:?}, {does:?}");
            let link = w.mark();
            followed(&mut w, 0, 1);
            let told = w.ends_of(link, question);
            assert!(
                told.iter()
                    .any(|(_, end)| matches!(end, Ok(HamlibAnswer::Number(_)))),
                "{question:?}, {does:?}: asked again on the new link"
            );
        }
    }
}
