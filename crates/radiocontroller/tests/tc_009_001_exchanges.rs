//! TC-009-001: one CAT exchange at a time, its bounds and its ends ('CL-008-06'). The TestFake of
//! the radio refuses an exchange begun in another one or before Hamlib's call has returned.

mod common;

use common::radio::{kind, Does, COM4, X};
use common::{Event, Setup, World, A, DIAL_20M_FT8, DIAL_40M_FT8, STEP_MS};
use wsjt_rust_radiocontroller::{
    audio_drive, cat_link, keying_limits, link_times, ExchangeFailure, ExchangeTimes,
    HamlibExchange, RadioAbility, RadioNotReady,
};

const MODEL_MS: i64 = 1000;
const CLOSING_MS: i64 = keying_limits::CLOSING_RELEASE_MAX_MS;
const FAILED_READINGS: usize = cat_link::FAILED_READINGS as usize;

/// When the next exchange of the kind since then began and ended.
fn course(w: &World, mark: usize, of: X) -> Option<(i64, i64)> {
    let begun = w.times_of(mark, of).first().copied()?;
    let ended = w.since(mark, |at, e| match e {
        Event::ExchangeEnd(exchange, _) if kind(exchange) == of && at >= begun => Some(at),
        _ => None,
    });
    Some((begun, *ended.first()?))
}

#[track_caller]
fn until_missing(w: &mut World) {
    w.until("the link missing", 10_000, |w| {
        w.rc.retry_after_ms().is_some()
    });
}

/// Each exchange of the kinds from the command on has for its end what is left of `max_ms` since
/// the command was begun, and for an answer at most that.
#[track_caller]
fn bounded_by_what_is_left(w: &World, mark: usize, of: &[X], max_ms: i64) {
    let begun = w.since(mark, |at, e| match e {
        Event::Exchange(exchange, times) if of.contains(&kind(exchange)) => Some((at, *times)),
        _ => None,
    });
    let (first, _) = begun[0];
    for (at, times) in begun {
        let left = max_ms - (at - first);
        let off = left - times.exchange_max_ms;
        assert!(
            (-STEP_MS..=STEP_MS).contains(&off),
            "{times:?}, left {left}"
        );
        assert!(times.answer_max_ms <= times.exchange_max_ms);
    }
}

// Proves: TC-009-001-P
#[test]
fn a_reading_of_a_poll_has_the_models_time_and_the_longest_end() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    w.run_ms(10_000);
    let bounds = w.bounds_of(mark, X::ReadFrequency);
    let times = ExchangeTimes {
        answer_max_ms: MODEL_MS,
        exchange_max_ms: link_times::CONNECT_MAX_MS,
    };
    assert!(bounds.iter().all(|b| *b == times), "{bounds:?}");
    assert!(bounds.len() > 10);
    assert_eq!(w.rc.retry_after_ms(), None);
}

// Factor: waits=true
// Proves: TC-009-001-P
#[test]
fn a_command_in_an_exchange_waits_for_its_end() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(300));
    let mark = w.mark();
    w.until("the reading", 1000, |w| {
        w.count(mark, X::ReadFrequency) == 1
    });
    w.run_ms(100);
    w.choose_band(A, "40m");
    w.until("the set", 2000, |w| w.count(mark, X::SetFrequency) == 1);
    let (_, ended) = course(&w, mark, X::ReadFrequency).expect("the reading's end");
    assert!(w.times_of(mark, X::SetFrequency)[0] >= ended);
}

// Factor: owner=change
// Proves: TC-009-001-P
#[test]
fn a_change_has_the_longest_end() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    w.choose_band(A, "40m");
    w.run_ms(1000);
    let times = ExchangeTimes {
        answer_max_ms: MODEL_MS,
        exchange_max_ms: link_times::CONNECT_MAX_MS,
    };
    assert_eq!(w.bounds_of(mark, X::SetFrequency), [times]);
}

// Factor: owner=keyOrRelease
// Proves: TC-009-001-P
#[test]
fn a_key_and_a_release_have_what_is_left_of_their_time() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::Key, Does::ShowsAfter(350));
    w.radio.once(X::Release, Does::ShowsAfter(350));
    w.send(A);
    w.until("the key", 32_000, |w| w.radio.in_work(X::Key));
    let mark = w.mark() - 1;
    w.until_keyed();
    let of_key = [X::Key, X::ReadTransmitting];
    assert!(w.kinds_of(mark, &of_key).len() >= 3);
    bounded_by_what_is_left(&w, mark, &of_key, keying_limits::SWITCH_MAX_MS);
    w.nothing_to_send(A);
    w.until("the release", 20_000, |w| w.radio.in_work(X::Release));
    let mark = w.mark() - 1;
    w.until_released();
    let of_release = [X::Release, X::ReadTransmitting];
    assert!(w.kinds_of(mark, &of_release).len() >= 3);
    bounded_by_what_is_left(&w, mark, &of_release, keying_limits::SWITCH_MAX_MS);
}

// Factor: owner=meterRead
// Proves: TC-009-001-P
#[test]
fn a_reading_of_the_meters_has_what_is_left_of_its_time() {
    let mut w = World::linked(Setup::cat());
    w.radio.times(X::ReadMeter, Does::AnswersAfter(100), 2);
    w.on_the_air(A);
    let mark = w.mark();
    w.until("the reading", 15_000, |w| w.count(mark, X::ReadMeter) == 3);
    let max_ms = audio_drive::METER_READ_MAX_MS;
    bounded_by_what_is_left(&w, mark, &[X::ReadMeter], max_ms);
}

// Factor: owner=search
// Proves: TC-009-001-P
#[test]
fn the_search_closes_each_port_that_does_not_answer_and_goes_on() {
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| r.answers_at = Some((COM4.into(), 38_400)));
    let mark = w.mark();
    w.in_service();
    w.until("the radio found", 20_000, |w| w.rc.radio_found().is_some());
    let asked = [X::Open, X::ReadFrequency, X::Close];
    let kinds = w.kinds(mark);
    assert_eq!(kinds[..3], asked);
    assert_eq!(kinds[3..6], asked);
    assert_eq!(kinds[6..8], asked[..2]);
    let closes = w.bounds_of(mark, X::Close);
    assert!(closes.iter().all(|b| b.answer_max_ms == CLOSING_MS));
    assert!(w.bounds_of(mark, X::Open)[0].exchange_max_ms <= link_times::CONNECT_MAX_MS);
}

// Factor: owner=attempt
// Proves: TC-009-001-P
#[test]
fn an_exchange_of_an_attempt_has_what_is_left_of_the_attempt() {
    let (model_ms, open_ms) = (3000, 2900);
    let mut w = World::linked(Setup::cat().model_time(model_ms));
    w.port_fails();
    w.radio.once(X::Open, Does::AnswersAfter(open_ms));
    let mark = w.mark();
    w.until_ready();
    let left = link_times::CONNECT_MAX_MS - open_ms;
    let read = w.bounds_of(mark, X::ReadFrequency)[0];
    assert!(
        (left - 50..=left).contains(&read.exchange_max_ms),
        "{read:?}"
    );
    assert_eq!(read.answer_max_ms, read.exchange_max_ms);
}

// Factor: ending=rejected, failedReadings=singleExchange
// Proves: TC-009-001-P
#[test]
fn a_refused_reading_of_a_poll_leaves_the_link_and_is_made_first_in_the_next_poll() {
    leaves_the_link(ExchangeFailure::Rejected);
}

// Factor: ending=protocol, failedReadings=singleExchange
// Proves: TC-009-001-P
#[test]
fn an_answer_of_a_poll_that_is_not_understood_leaves_the_link_and_is_asked_for_first_again() {
    leaves_the_link(ExchangeFailure::Protocol);
}

/// One failed reading ends its poll and changes nothing that is shown; the next poll, at its time,
/// makes that reading first and then the others.
#[track_caller]
fn leaves_the_link(failure: ExchangeFailure) {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::ReadFrequency, Does::Fails(failure));
    let mark = w.mark();
    w.until("the failed reading", 1000, |w| {
        !w.ends_of(mark, X::ReadFrequency).is_empty()
    });
    let failed = w.mark();
    let poll_ms = link_times::POLL_MS;
    w.run_ms(poll_ms / 2);
    assert_eq!(w.exchanges(failed), [], "the failure ends that poll");
    assert_eq!(w.not_ready(), []);
    let slice = w.slice(A);
    assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_20M_FT8));
    assert!(slice.slice_live);
    w.run_ms(poll_ms);
    let next = w.kinds(failed);
    assert_eq!(next[0], X::ReadFrequency, "{next:?}");
    for other in [X::ReadTransmitting, X::ReadRadioMode] {
        assert!(next[1..].contains(&other), "{other:?} in {next:?}");
    }
    let read = w.times_of(mark, X::ReadFrequency);
    let apart = read[1] - read[0];
    let at_its_time = poll_ms - 5 * STEP_MS..=poll_ms + 5 * STEP_MS;
    assert!(at_its_time.contains(&apart), "{apart}");
    w.run_ms(10_000);
    assert_eq!(w.kinds_of(mark, &[X::Close, X::Open]), []);
    assert_eq!(w.rc.retry_after_ms(), None);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: ending=portFailed
// Proves: TC-009-001-P
#[test]
fn a_port_that_fails_under_a_poll_ends_the_link_and_is_closed() {
    let mut w = World::linked(Setup::cat());
    let port_failed = Does::Fails(ExchangeFailure::PortFailed);
    w.radio.once(X::ReadFrequency, port_failed);
    let mark = w.mark();
    until_missing(&mut w);
    let first = link_times::FIRST_RETRY_SECONDS * 1000;
    assert_eq!(w.rc.retry_after_ms(), Some(first));
    w.until("the close", 1000, |w| w.rc.link_closed());
    assert_eq!(w.kinds(mark).last(), Some(&X::Close));
    assert_eq!(
        w.count(mark, X::ReadFrequency),
        1,
        "no exchange is repeated"
    );
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: ending=timeout, failedReadings=singleExchange
// Proves: TC-009-001-P
#[test]
fn a_reading_of_a_poll_without_an_answer_ends_at_the_models_time_and_leaves_the_link() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    let mark = w.mark();
    w.run_ms(10_000);
    let (begun, ended) = course(&w, mark, X::ReadFrequency).expect("the reading");
    assert_eq!(ended - begun, MODEL_MS);
    stayed(&w, mark);
}

/// The link was there all the time since the mark, and no fault began.
#[track_caller]
fn stayed(w: &World, mark: usize) {
    assert_eq!(w.kinds_of(mark, &[X::Close, X::Open]), []);
    assert_eq!(w.rc.retry_after_ms(), None);
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: ending=timeout, failedReadings=two
// Proves: TC-009-001-P
#[test]
fn two_readings_of_a_poll_without_an_answer_leave_the_link() {
    let mut w = World::linked(Setup::cat());
    let fail = FAILED_READINGS - 1;
    w.radio.times(X::ReadFrequency, Does::NoAnswer, fail);
    let mark = w.mark();
    w.run_ms(10_000);
    let ends = w.ends_of(mark, X::ReadFrequency);
    assert!(ends[..fail].iter().all(|(_, end)| end.is_err()));
    assert!(ends.len() > fail && ends[fail..].iter().all(|(_, end)| end.is_ok()));
    stayed(&w, mark);
}

// Factor: ending=timeout, failedReadings=three
// Proves: TC-009-001-P
#[test]
fn the_third_reading_of_a_poll_in_a_row_without_an_answer_ends_the_link() {
    let mut w = World::linked(Setup::cat());
    w.radio.always(X::ReadFrequency, Does::NoAnswer);
    let mark = w.mark();
    w.until("the last failed reading", 10_000, |w| {
        let failed = w.ends_of(mark, X::ReadFrequency).len();
        assert_eq!(w.link_missing(), failed == FAILED_READINGS, "{failed}");
        failed == FAILED_READINGS
    });
    let first = link_times::FIRST_RETRY_SECONDS * 1000;
    w.until("the close", 1000, |w| w.rc.link_closed());
    assert_eq!(w.rc.retry_after_ms(), Some(first));
    assert_eq!(w.count(mark, X::ReadFrequency), FAILED_READINGS);
    assert_eq!(w.kinds(mark).last(), Some(&X::Close));
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: ending=timeout, failedReadings=answeredBetween
// Proves: TC-009-001-P
#[test]
fn an_answered_reading_begins_the_row_of_failed_ones_anew() {
    let mut w = World::linked(Setup::cat());
    let fail = FAILED_READINGS - 1;
    w.radio.times(X::ReadFrequency, Does::NoAnswer, fail);
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(5));
    w.radio.times(X::ReadFrequency, Does::NoAnswer, fail);
    let mark = w.mark();
    w.run_ms(10_000);
    let ends = w.ends_of(mark, X::ReadFrequency);
    let failed: Vec<bool> = ends.iter().map(|(_, end)| end.is_err()).collect();
    assert_eq!(failed[..6], [true, true, false, true, true, false]);
    stayed(&w, mark);
}

/// Refused, not understood and not answered count alike in the row.
// Factor: failedReadings=three; from the requirement
// Proves: TC-009-001-E
#[test]
fn failed_readings_of_different_ends_count_in_one_row() {
    let mut w = World::linked(Setup::cat());
    for failure in [ExchangeFailure::Rejected, ExchangeFailure::Protocol] {
        w.radio.once(X::ReadFrequency, Does::Fails(failure));
    }
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    let mark = w.mark();
    until_missing(&mut w);
    assert_eq!(w.count(mark, X::ReadFrequency), FAILED_READINGS);
    assert_eq!(w.halt_causes(mark), []);
}

/// The link ends with two failed readings in its row, and the next one begins with none.
// Factor: failedReadings=two; from the requirement
// Proves: TC-009-001-E
#[test]
fn a_new_link_begins_its_row_of_failed_readings_anew() {
    let mut w = World::linked(Setup::cat());
    let fail = FAILED_READINGS - 1;
    w.radio.times(X::ReadFrequency, Does::NoAnswer, fail);
    w.port_fails();
    w.radio.times(X::ReadTransmitting, Does::NoAnswer, fail);
    let mark = w.mark();
    w.until_ready();
    w.run_ms(10_000);
    let ends = w.ends_of(mark, X::ReadTransmitting);
    assert!(ends[..fail].iter().all(|(_, end)| end.is_err()));
    assert_eq!(w.count(mark, X::Open), 1, "the new link stayed");
}

/// The first poll goes on with the reading that failed, also on a radio that cannot be keyed over
/// its link and is keyed by hand, so that it does not count as released.
// Factor: failedReadings=singleExchange; from the requirement
// Proves: TC-009-001-E
#[test]
fn a_first_poll_goes_on_with_its_failed_reading_also_on_a_radio_keyed_by_hand() {
    for by_hand in [false, true] {
        let mut w = World::new(Setup::cat());
        w.radio.set(|r| {
            if by_hand {
                let abilities = &mut r.capabilities.abilities;
                abilities.retain(|a| *a != RadioAbility::KeyOverLink);
                r.transmitting = true;
            }
        });
        // The search and the attempt read the dial once each, and then the first poll does.
        w.radio.times(X::ReadFrequency, Does::AnswersAfter(5), 2);
        w.radio.once(X::ReadFrequency, Does::NoAnswer);
        let mark = w.mark();
        w.in_service();
        w.until("the failed reading", 10_000, |w| {
            w.ends_of(mark, X::ReadFrequency).len() == 3
        });
        let failed = w.mark();
        w.run_ms(2000);
        let next = w.kinds(failed);
        assert_eq!(next[0], X::ReadFrequency, "by hand {by_hand}: {next:?}");
        assert_eq!(w.count(failed, X::Close), 0, "by hand {by_hand}");
        assert_eq!(w.count(mark, X::Release), 0, "by hand {by_hand}");
    }
}

/// Neither a setting taken nor a refused reading of a setting back is a reading of the row: one
/// between the failed readings neither ends it nor adds to it.
// Factor: failedReadings=three; from the requirement
// Proves: TC-009-001-E
#[test]
fn a_refused_reading_of_a_setting_is_none_of_the_row() {
    let mut w = World::linked(Setup::cat());
    let fail = FAILED_READINGS - 1;
    w.radio.times(X::ReadFrequency, Does::NoAnswer, fail);
    let refused = Does::Fails(ExchangeFailure::Rejected);
    w.radio.once(X::ReadOutputPower, refused);
    let mark = w.mark();
    w.until("the last failure before the link would end", 10_000, |w| {
        w.ends_of(mark, X::ReadFrequency).len() == fail
    });
    w.set_power("20m", 50);
    w.until("the refused reading", 1000, |w| {
        w.ends_of(mark, X::ReadOutputPower).len() == 1
    });
    w.run_ms(STEP_MS);
    assert!(!w.link_missing(), "it adds nothing to the row");
    let port_answers = w.ends_of(mark, X::ReadFrequency).len();
    assert_eq!(port_answers, fail, "no reading of the poll came between");
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    w.until("the link missing", 3000, |w| w.link_missing());
    assert_eq!(w.count(mark, X::ReadFrequency), FAILED_READINGS);
}

// Factor: owner=keyOrRelease ending=timeout
// Proves: TC-009-001-P
#[test]
fn no_answer_to_a_key_or_a_release_has_longer_than_until_its_end() {
    for command in [X::Key, X::Release] {
        let mut w = World::linked(Setup::cat().model_time(2000));
        w.radio.once(command, Does::CallHangs);
        let mark = w.mark();
        w.send(A);
        w.until("the command", 50_000, |w| w.radio.in_work(command));
        w.nothing_to_send(A);
        w.run_ms(3000);
        let bounds = w.bounds_of(mark, command)[0];
        assert_eq!(bounds.exchange_max_ms, keying_limits::SWITCH_MAX_MS);
        assert_eq!(bounds.answer_max_ms, keying_limits::SWITCH_MAX_MS);
        let held = w.mark();
        w.run_ms(1000);
        assert_eq!(w.exchanges(held), [], "{command:?}: the call runs on");
        w.radio.call_returns();
        w.run_ms(100);
        assert_eq!(w.kinds(held)[0], X::Release, "{command:?}");
    }
}

// Factor: owner=meterRead ending=timeout
// Proves: TC-009-001-P
#[test]
fn no_answer_to_a_reading_of_the_meters_has_longer_than_until_its_end() {
    let mut w = World::linked(Setup::cat().model_time(2000));
    w.radio.once(X::ReadMeter, Does::NoAnswer);
    w.on_the_air(A);
    let mark = w.mark();
    w.until("the failed reading", 15_000, |w| w.twin().meter_read_failed);
    let (begun, ended) = course(&w, mark, X::ReadMeter).expect("the reading");
    assert_eq!(ended - begun, audio_drive::METER_READ_MAX_MS);
    w.run_ms(2000);
    assert_eq!(w.count(mark, X::ReadMeter), 1);
    assert_eq!(w.rc.retry_after_ms(), None);
    assert!(w.radio.transmitting(), "the transmission goes on");
}

// Factor: owner=attempt ending=timeout
// Proves: TC-009-001-P
#[test]
fn no_answer_in_an_attempt_has_longer_than_until_the_attempts_end() {
    let mut w = World::linked(Setup::cat().model_time(3000));
    w.port_fails();
    w.radio.once(X::Open, Does::AnswersAfter(2900));
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    let mark = w.mark();
    w.until("the reading", 20_000, |w| {
        course(w, mark, X::ReadFrequency).is_some()
    });
    let (begun, _) = course(&w, mark, X::Open).expect("the attempt");
    let (_, ended) = course(&w, mark, X::ReadFrequency).expect("its reading");
    let attempt = ended - begun;
    let due = link_times::CONNECT_MAX_MS;
    assert!((due - 100..=due + STEP_MS).contains(&attempt), "{attempt}");
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: waits=true, ending=callReturnsLate
// Proves: TC-009-001-P
#[test]
fn what_a_call_returns_after_the_end_counts_for_nothing_and_the_link_stays() {
    let mut w = World::linked(Setup::cat());
    w.radio.set(|r| r.dial_hz = 14_200_000.0);
    w.radio.once(X::ReadFrequency, Does::CallHangs);
    let mark = w.mark();
    w.until("the reading", 1000, |w| {
        w.count(mark, X::ReadFrequency) == 1
    });
    w.choose_band(A, "40m");
    w.until("its end", link_times::CONNECT_MAX_MS + 100, |w| {
        !w.ends_of(mark, X::ReadFrequency).is_empty()
    });
    w.run_ms(link_times::CONNECT_MAX_MS / 2);
    let held = w.exchanges(mark);
    assert_eq!(held.last(), Some(&HamlibExchange::ReadFrequency));
    let slice = w.slice(A);
    assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_20M_FT8));
    w.radio.call_returns();
    w.step();
    let slice = w.slice(A);
    assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_20M_FT8));
    w.until("the dial set", 2000, |w| {
        w.slice(A).actual_dial_frequency_hz == Some(DIAL_40M_FT8)
    });
    stayed(&w, mark);
}

/// Runs until the call of this exchange, which hangs, has ended its exchange, and gives when.
#[track_caller]
fn until_its_end(w: &mut World, mark: usize, of: X) -> i64 {
    w.until("the end of the exchange", 40_000, |w| {
        !w.ends_of(mark, of).is_empty()
    });
    w.ends_of(mark, of)[0].0
}

// Factor: ending=callNeverReturns
// Proves: TC-009-001-P
#[test]
fn a_call_that_never_returns_ends_the_link_its_longest_time_after_the_exchange() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::ReadFrequency, Does::CallHangs);
    let mark = w.mark();
    until_its_end(&mut w, mark, X::ReadFrequency);
    let held = w.mark();
    w.run_ms(link_times::CONNECT_MAX_MS - 2 * STEP_MS);
    assert_eq!(w.not_ready(), []);
    w.run_ms(4 * STEP_MS);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    w.run_ms(2 * link_times::CONNECT_MAX_MS);
    assert_eq!(w.exchanges(held), [], "the call runs on");
    assert_eq!(w.halt_causes(mark), []);
    w.radio.call_returns();
    w.run_ms(2 * STEP_MS);
    assert_eq!(w.kinds(held), [X::Close], "at once when the call returned");
}

/// Whatever the exchange was: also a reading of the meters, whose failure leaves the link.
// Factor: owner=meterRead, ending=callNeverReturns; from the requirement
// Proves: TC-009-001-E
#[test]
fn a_call_that_never_returns_ends_the_link_also_after_a_reading_of_the_meters() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::ReadMeter, Does::CallHangs);
    let mark = w.mark();
    w.send(A);
    until_its_end(&mut w, mark, X::ReadMeter);
    w.run_ms(link_times::CONNECT_MAX_MS - 2 * STEP_MS);
    assert!(!w.link_missing());
    w.run_ms(4 * STEP_MS);
    assert!(w.link_missing());
}

// Factor: ending=unavailable
// Proves: TC-009-001-P
#[test]
fn a_value_that_cannot_be_asked_is_asked_once_on_a_link() {
    let mut w = World::new(Setup::cat());
    w.radio
        .always(X::ReadVox, Does::Fails(ExchangeFailure::Unavailable));
    let mark = w.mark();
    w.link();
    w.run_ms(40_000);
    assert_eq!(w.count(mark, X::ReadVox), 1);
    assert_eq!(w.count(mark, X::Close), w.count(mark, X::Open) - 1);
    assert_eq!(w.twin().actual_vox, None);
    assert_eq!(w.not_ready(), []);
    w.port_fails();
    w.until_ready();
    w.run_ms(20_000);
    assert_eq!(w.count(mark, X::ReadVox), 2, "the next link asks again");
}

// Factor: ending=cancelled
// Proves: TC-009-001-P
#[test]
fn an_exchange_in_work_when_the_closing_begins_runs_out_and_counts_for_nothing() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(300));
    let mark = w.mark();
    w.until("the reading", 1000, |w| {
        w.count(mark, X::ReadFrequency) == 1
    });
    w.radio.set(|r| r.dial_hz = 14_200_000.0);
    w.shack_ends();
    w.until("the link closed", 2000, |w| w.rc.link_closed());
    let (begun, ended) = course(&w, mark, X::ReadFrequency).expect("the reading");
    assert!(ended - begun >= 300);
    let kinds = w.kinds(mark);
    assert_eq!(kinds[kinds.len() - 2..], [X::ReadFrequency, X::Close]);
    let slice = w.slice(A);
    assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_20M_FT8));
}

// Factor: owner=search ending=portFailed
// Proves: TC-009-001-P
#[test]
fn a_port_that_cannot_be_opened_is_asked_once_in_a_search() {
    let mut setup = Setup::cat();
    setup.serial_ports = vec![COM4, "COM5"];
    let mut w = World::new(setup);
    w.radio.set(|r| {
        r.ports_that_open = ["COM5".to_owned()].into();
        r.answers_at = Some(("COM5".into(), 115_200));
    });
    let mark = w.mark();
    w.in_service();
    w.until("the radio found", 5000, |w| w.rc.radio_found().is_some());
    let ports = w.since(mark, |_, e| match e {
        Event::Exchange(HamlibExchange::Open { serial_port, .. }, _) => Some(serial_port.clone()),
        _ => None,
    });
    assert_eq!(ports[..2], [COM4, "COM5"]);
    assert_eq!(ports.iter().filter(|p| *p == COM4).count(), 1);
}

// Proves: TC-009-001-E
#[test]
fn a_close_gives_each_answer_the_closing_time_where_the_models_is_longer() {
    for (model_ms, answer_ms) in [
        (CLOSING_MS + 1, CLOSING_MS),
        (CLOSING_MS, CLOSING_MS),
        (CLOSING_MS - 1, CLOSING_MS - 1),
    ] {
        let mut w = World::linked(Setup::cat().model_time(model_ms));
        let mark = w.mark();
        w.shack_ends();
        w.until("the link closed", 2000, |w| w.rc.link_closed());
        let close = w.bounds_of(mark, X::Close)[0];
        assert_eq!(close.answer_max_ms, answer_ms, "{model_ms}");
        assert!(close.exchange_max_ms <= link_times::CONNECT_MAX_MS);
    }
}

// Factor: owner=keyOrRelease
// Proves: TC-009-001-N
#[test]
fn a_key_that_is_refused_leaves_the_link_and_one_not_understood_ends_it() {
    use ExchangeFailure::{Protocol, Rejected, Unavailable};
    for (failure, ends) in [(Rejected, false), (Unavailable, false), (Protocol, true)] {
        let mut w = World::linked(Setup::cat());
        w.radio.once(X::Key, Does::Fails(failure));
        let mark = w.mark();
        w.send(A);
        w.until("the key", 32_000, |w| w.count(mark, X::Key) == 1);
        w.run_ms(500);
        let closed = w.count(mark, X::Close) == 1;
        assert_eq!(closed, ends, "{failure:?}");
        let missing = w.not_ready().contains(&RadioNotReady::LinkMissing);
        assert_eq!(missing, ends, "{failure:?}");
    }
}
