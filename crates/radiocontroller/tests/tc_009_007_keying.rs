//! TC-009-007: the radio keyed for an approval, released after it, and each confirmed by the
//! radio ('CL-008-09').

mod common;

use common::radio::{Does, X};
use common::{Setup, World, A, B, STEP_MS};
use wsjt_rust_radiocontroller::{
    keying_limits, ExchangeFailure, FlexCommand, HaltCause, HamlibExchange, RadioAbility,
    RadioNotReady,
};
use wsjt_rust_transmit::TransmitterNeed::ForQso;
use wsjt_rust_transmit::TransmitterRefusal::RadioNotReady as NotReady;
use wsjt_rust_transmit::TransmitterUse::{ForMessage, ForTune};

const SETTLE_MS: i64 = keying_limits::SWITCH_SETTLE_MS;
const MAX_MS: i64 = keying_limits::SWITCH_MAX_MS;
const SWITCHES: [X; 3] = [X::Key, X::ReadTransmitting, X::Release];

/// The test gives the items of the station's transmit itself.
fn direct() -> World {
    World::linked(Setup::cat().direct())
}

/// The station asks for a message, and the radio is keyed.
#[track_caller]
fn keyed_for_a_message(w: &mut World) {
    w.request(A, ForMessage);
    w.until_keyed();
}

#[track_caller]
fn until_in_work(w: &mut World, of: X) {
    w.until("the exchange in work", 32_000, |w| w.radio.in_work(of));
}

#[track_caller]
fn until_closed(w: &mut World) {
    w.until("the link closed", 10_000, |w| w.rc.link_closed());
}

/// The exchanges begun since the mark up to the first Close: at a change of the radio settings the
/// search follows the close at once ('CL-008-04'), and its exchanges come after it.
#[track_caller]
fn to_the_close(w: &World, mark: usize) -> Vec<X> {
    let mut kinds = w.kinds(mark);
    let close = kinds.iter().position(|x| *x == X::Close);
    let close = close.unwrap_or_else(|| panic!("a Close in {kinds:?}"));
    kinds.truncate(close + 1);
    kinds
}

#[track_caller]
fn no_fault(w: &World, mark: usize) {
    assert_eq!(w.halt_causes(mark), []);
    assert!(!not_confirmed(w));
}

#[track_caller]
fn key_not_confirmed(w: &World, mark: usize) {
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioError]);
    assert!(not_confirmed(w));
}

fn not_confirmed(w: &World) -> bool {
    w.not_ready().contains(&RadioNotReady::KeyNotConfirmed)
}

// Proves: TC-009-007-P
#[test]
fn a_key_and_a_release_are_each_a_command_and_then_its_reading() {
    let mut w = direct();
    assert!(!w.slice(A).transmitter_keyed);
    let mark = w.mark();
    keyed_for_a_message(&mut w);
    assert!(w.radio.transmitting());
    assert!(w.slice(A).transmitter_keyed);
    w.run_ms(5000);
    w.release(A, false);
    w.until_released();
    assert!(!w.radio.transmitting());
    assert!(!w.slice(A).transmitter_keyed);

    let kinds = w.kinds(mark);
    let key = kinds.iter().position(|x| *x == X::Key).expect("a key");
    let course = [X::Key, X::ReadTransmitting, X::Release, X::ReadTransmitting];
    assert_eq!(
        kinds[key..key + 4],
        course,
        "nothing else from a keyed radio"
    );
    for command in [X::Key, X::Release] {
        let begun = w.times_of(mark, command)[0];
        let reading = w.times_of(mark, X::ReadTransmitting);
        let reading = reading.iter().find(|at| **at > begun).expect("a reading");
        let after = SETTLE_MS..=SETTLE_MS + 3 * STEP_MS;
        assert!(after.contains(&(reading - begun)), "{}", reading - begun);
    }
    no_fault(&w, mark);
}

// Factor: switchEvent=releaseOnly
// Proves: TC-009-007-P
#[test]
fn a_release_of_a_radio_confirmed_released_sends_nothing() {
    let mut w = direct();
    let mark = w.mark();
    w.release(A, false);
    w.run_ms(1000);
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), []);
}

// Factor: switchEvent=releaseBeforeKeyOut
// Proves: TC-009-007-P
#[test]
fn a_key_whose_command_has_not_gone_out_is_dropped_by_the_release() {
    let mut w = direct();
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(300));
    until_in_work(&mut w, X::ReadFrequency);
    let mark = w.mark();
    w.request(A, ForMessage);
    assert_eq!(w.approvals(mark, A).len(), 1);
    w.run_ms(100);
    w.release(A, false);
    w.run_ms(2000);
    assert_eq!(w.count(mark, X::Key), 0);
    no_fault(&w, mark);
}

// Factor: switchEvent=releaseOfOtherStation
// Proves: TC-009-007-P
#[test]
fn a_release_of_another_station_leaves_the_radio_keyed() {
    let mut w = World::linked(Setup::flex(2).direct());
    w.need(A, Some(ForQso));
    keyed_for_a_message(&mut w);
    let mark = w.mark();
    w.release(B, false);
    w.run_ms(1000);
    assert!(w.flex.transmitting());
    assert!(w.approved(A));
    assert_eq!(w.refusals(mark, A), []);
    assert_eq!(w.flex_count(mark, |c| *c == FlexCommand::Release), 0);
}

// Factor: switchEvent=haltTransmitter
// Proves: TC-009-007-P
#[test]
fn a_halt_takes_the_approval_back_and_releases_at_once() {
    let mut w = World::linked(Setup::cat());
    w.on_the_air(A);
    let mark = w.mark();
    w.halt_transmitter();
    assert_eq!(w.refusals(mark, A), [NotReady]);
    w.until_released();
    assert_eq!(w.kinds(mark)[0], X::Release);
    assert_eq!(w.count(mark, X::Release), 1);
    assert!(!w.radio.transmitting());
    no_fault(&w, mark);
}

// Factor: switchEvent=radioSettingsChanged
// Proves: TC-009-007-P
#[test]
fn a_change_of_the_radio_settings_releases_a_radio_that_may_be_keyed_and_then_closes() {
    let mut w = World::linked(Setup::cat());
    w.on_the_air(A);
    let mark = w.mark();
    w.station_halts(A);
    w.change_radio_settings();
    until_closed(&mut w);
    let kinds = to_the_close(&w, mark);
    assert_eq!(kinds[kinds.len() - 2..], [X::Release, X::Close]);
    assert!(!w.radio.transmitting());
    assert!(!w.slice(A).transmitter_keyed);
    no_fault(&w, mark);
}

// Factor: switchEvent=shackEnds
// Proves: TC-009-007-P
#[test]
fn the_shacks_end_releases_the_radio_before_the_link_closes() {
    let mut w = World::linked(Setup::cat());
    w.on_the_air(A);
    let mark = w.mark();
    w.shack_ends();
    until_closed(&mut w);
    assert_eq!(w.kinds(mark), [X::Release, X::Close]);
    let release = w.bounds_of(mark, X::Release)[0];
    assert!(release.answer_max_ms <= keying_limits::CLOSING_RELEASE_MAX_MS);
    assert!(!w.radio.transmitting());
    no_fault(&w, mark);
}

// Factor: switchEvent=shackEndsReleaseUnanswered
// Proves: TC-009-007-P
#[test]
fn an_unanswered_release_at_the_shacks_end_is_no_fault_and_is_not_repeated() {
    let mut w = World::linked(Setup::cat());
    w.on_the_air(A);
    w.radio.once(X::Release, Does::NoAnswer);
    let mark = w.mark();
    w.shack_ends();
    until_closed(&mut w);
    assert_eq!(w.kinds(mark), [X::Release, X::Close]);
    no_fault(&w, mark);
}

// Factor: switchEvent=releaseWithoutLink
// Proves: TC-009-007-P
#[test]
fn a_release_without_a_link_sends_nothing() {
    let mut w = direct();
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    w.until("the link missing", 5000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    until_closed(&mut w);
    let mark = w.mark();
    w.release(A, false);
    w.until_ready();
    assert_eq!(w.count(mark, X::Release), 0);
    no_fault(&w, mark);
}

// Factor: switchEvent=confirmedLater
// Proves: TC-009-007-P
#[test]
fn the_second_reading_confirms_a_key_and_a_release() {
    let mut w = direct();
    for command in [X::Key, X::Release] {
        w.radio
            .once(command, Does::ShowsAfter(SETTLE_MS + SETTLE_MS / 2));
    }
    let mark = w.mark();
    keyed_for_a_message(&mut w);
    w.release(A, false);
    w.until_released();
    let kinds = w.kinds_of(mark, &SWITCHES);
    let key = kinds.iter().position(|x| *x == X::Key).expect("a key");
    let read = X::ReadTransmitting;
    let course = [X::Key, read, read, X::Release, read, read];
    assert_eq!(kinds[key..key + 6], course);
    no_fault(&w, mark);
}

// Factor: switchEvent=keyNotAnswered
// Proves: TC-009-007-P
#[test]
fn after_an_unanswered_key_one_release_waits_for_hamlibs_call_and_the_link_closes() {
    let mut w = direct();
    w.radio.once(X::Key, Does::CallHangs);
    w.request(A, ForMessage);
    until_in_work(&mut w, X::Key);
    let mark = w.mark();
    w.run_ms(MAX_MS + 500);
    assert_eq!(w.kinds(mark), []);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    w.radio.call_returns();
    until_closed(&mut w);
    assert_eq!(w.kinds(mark), [X::Release, X::Close]);
    key_not_confirmed(&w, mark);
}

// Factor: switchEvent=releaseDuringKey
// Proves: TC-009-007-P
#[test]
fn a_release_ends_a_key_that_is_being_confirmed() {
    let mut w = direct();
    w.radio.once(X::Key, Does::TakesOnly);
    w.request(A, ForMessage);
    until_in_work(&mut w, X::Key);
    until_in_work(&mut w, X::ReadTransmitting);
    w.run_ms(50);
    let mark = w.mark();
    w.release(A, false);
    w.run_ms(2 * MAX_MS);
    assert_eq!(w.kinds(mark)[..2], [X::Release, X::ReadTransmitting]);
    assert_eq!(w.count(mark, X::Release), 1);
    no_fault(&w, mark);
}

// Factor: switchEvent=releaseWhileKeyUnanswered
// Proves: TC-009-007-P
#[test]
fn a_release_while_the_key_gets_no_answer_goes_out_once_and_is_no_fault() {
    let mut w = direct();
    w.radio.once(X::Key, Does::NoAnswer);
    w.request(A, ForMessage);
    until_in_work(&mut w, X::Key);
    let mark = w.mark();
    w.release(A, false);
    until_closed(&mut w);
    assert_eq!(w.kinds(mark), [X::Release, X::Close]);
    w.until_ready();
    no_fault(&w, mark);
}

// Factor: switchEvent=releaseUnanswered
// Proves: TC-009-007-P
#[test]
fn a_release_that_gets_no_answer_either_is_a_fault_and_is_not_repeated() {
    let mut w = direct();
    w.radio.once(X::Key, Does::NoAnswer);
    w.radio.once(X::Release, Does::NoAnswer);
    w.request(A, ForMessage);
    until_in_work(&mut w, X::Key);
    let mark = w.mark();
    w.release(A, false);
    until_closed(&mut w);
    w.step();
    assert_eq!(w.kinds(mark), [X::Release, X::Close]);
    key_not_confirmed(&w, mark);
}

// Factor: switchEvent=portFailsWhileKeyed
// Proves: TC-009-007-P
#[test]
fn a_port_that_fails_while_the_radio_is_keyed_lets_no_release_out() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    port_fails_while_keyed(&mut w);
    assert_eq!(w.count(mark, X::Release), 0);
    key_not_confirmed(&w, mark);
    assert!(!w.slice(A).transmitter_keyed, "after the close");
}

/// The radio is keyed, and its link goes missing without a release.
#[track_caller]
fn port_fails_while_keyed(w: &mut World) {
    w.radio
        .once(X::ReadMeter, Does::Fails(ExchangeFailure::PortFailed));
    w.on_the_air(A);
    w.until("the link missing", 15_000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    until_closed(w);
    w.step();
    assert!(w.radio.transmitting());
}

// Factor: switchEvent=pollUnansweredWhileKeyWaits
// Proves: TC-009-007-P
#[test]
fn a_key_that_waits_for_a_poll_without_an_answer_never_goes_out() {
    let mut w = direct();
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    until_in_work(&mut w, X::ReadFrequency);
    let mark = w.mark();
    w.request(A, ForMessage);
    until_closed(&mut w);
    assert_eq!(w.kinds(mark), [X::Close]);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    no_fault(&w, mark);
}

// Factor: switchEvent=haltTransmitter haltMoment=duringTuneCheck
// Proves: TC-009-007-P
#[test]
fn a_halt_ends_a_tune_check() {
    let mut w = direct();
    w.request(A, ForTune);
    until_in_work(&mut w, X::Release);
    let mark = w.mark();
    w.halt_transmitter();
    assert_eq!(w.refusals(mark, A), [NotReady]);
    w.run_ms(2000);
    assert!(w.approvals(mark, A).is_empty());
    assert_eq!(w.count(mark, X::Key), 0);
    no_fault(&w, mark);
}

// Factor: switchEvent=haltTransmitter haltMoment=beforeKeyOut
// Proves: TC-009-007-P
#[test]
fn a_halt_before_the_key_goes_out_releases_and_keys_nothing() {
    let mut w = direct();
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(300));
    until_in_work(&mut w, X::ReadFrequency);
    let mark = w.mark();
    w.request(A, ForMessage);
    w.halt_transmitter();
    assert_eq!(w.refusals(mark, A), [NotReady]);
    w.run_ms(2000);
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), [X::Release]);
    assert_eq!(w.kinds(mark)[0], X::Release);
    no_fault(&w, mark);
}

// Factor: switchEvent=haltTransmitter haltMoment=requestBeforeItsRelease
// Proves: TC-009-007-P
#[test]
fn after_a_halt_a_station_is_held_back_until_its_own_halt() {
    let mut w = direct();
    keyed_for_a_message(&mut w);
    w.halt_transmitter();
    let mark = w.mark();
    w.release(A, false);
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    w.run_ms(2000);
    assert_eq!(w.count(mark, X::Key), 0);
    w.release(A, true);
    w.request(A, ForMessage);
    assert_eq!(w.approvals(mark, A).len(), 1);
    w.until_keyed();
}

// Factor: switchEvent=shackEnds haltMoment=whileKeyInWork
// Proves: TC-009-007-P
#[test]
fn a_key_in_work_at_the_shacks_end_runs_out_and_one_release_follows() {
    let mut w = direct();
    w.radio.once(X::Key, Does::NoAnswer);
    w.request(A, ForMessage);
    until_in_work(&mut w, X::Key);
    let mark = w.mark();
    let begun = w.clock.passed_ms();
    w.shack_ends();
    until_closed(&mut w);
    assert_eq!(w.kinds(mark), [X::Release, X::Close]);
    let release = w.times_of(mark, X::Release)[0] - begun;
    let limit = MAX_MS + keying_limits::CLOSING_RELEASE_MAX_MS;
    assert!((MAX_MS - STEP_MS..=limit).contains(&release), "{release}");
    no_fault(&w, mark);
}

// Factor: switchEvent=radioSettingsChanged haltMoment=whileReleaseInWork
// Proves: TC-009-007-P
#[test]
fn a_release_in_work_when_the_closing_begins_counts_for_nothing() {
    let mut w = direct();
    keyed_for_a_message(&mut w);
    let refused = Does::Fails(ExchangeFailure::Rejected);
    w.radio.once(X::Release, refused);
    w.release(A, false);
    until_in_work(&mut w, X::Release);
    let mark = w.mark();
    w.change_radio_settings();
    until_closed(&mut w);
    assert_eq!(to_the_close(&w, mark), [X::Release, X::Close]);
    assert!(!w.radio.transmitting());
    no_fault(&w, mark);
}

// Factor: firstReading=transmittingWithoutKey
// Proves: TC-009-007-P
#[test]
fn a_radio_found_transmitting_is_released_and_never_keyed_for_it() {
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| r.transmitting = true);
    let mark = w.mark();
    w.link();
    let switches = [X::ReadTransmitting, X::Release, X::ReadTransmitting];
    assert_eq!(w.kinds_of(mark, &SWITCHES)[..3], switches);
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), [X::Release]);
    assert!(!w.radio.transmitting());
    no_fault(&w, mark);
}

// Factor: firstReading=transmittingAfterLinkMissing
// Proves: TC-009-007-P
#[test]
fn the_next_link_releases_a_radio_left_keyed() {
    let mut w = World::linked(Setup::cat());
    port_fails_while_keyed(&mut w);
    let mark = w.mark();
    w.until("the link there", 10_000, |w| {
        !w.not_ready().contains(&RadioNotReady::LinkMissing)
    });
    assert!(
        !w.radio.transmitting(),
        "missing until the radio is released"
    );
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), [X::Release]);
}

// Factor: firstReading=transmittingAfterLinkMissing switchEvent=radioSettingsChanged
// Proves: TC-009-007-P
#[test]
fn a_change_during_the_first_release_sends_one_more_before_the_close() {
    let mut w = World::linked(Setup::cat());
    port_fails_while_keyed(&mut w);
    w.radio.once(X::Release, Does::AnswersAfter(200));
    until_in_work(&mut w, X::Release);
    let mark = w.mark();
    w.change_radio_settings();
    until_closed(&mut w);
    assert_eq!(to_the_close(&w, mark), [X::Release, X::Close]);
    assert!(!w.radio.transmitting());
}

// Factor: firstReading=cannotBeAsked
// Proves: TC-009-007-P
#[test]
fn a_radio_that_cannot_be_asked_confirms_by_taking_the_command() {
    let mut w = World::new(Setup::cat().direct());
    let unavailable = Does::Fails(ExchangeFailure::Unavailable);
    w.radio.always(X::ReadTransmitting, unavailable);
    let mark = w.mark();
    w.link();
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), [X::Release]);
    let mark = w.mark();
    w.request(A, ForMessage);
    w.until("the key", 1000, |w| w.radio.transmitting());
    w.run_ms(1000);
    assert!(w.approved(A));
    assert!(w.slice(A).transmitter_keyed);
    w.release(A, false);
    w.run_ms(2 * MAX_MS);
    assert!(!w.slice(A).transmitter_keyed);
    assert_eq!(
        w.kinds_of(mark, &[X::Key, X::Release]),
        [X::Key, X::Release]
    );
    assert_eq!(w.twin().transmitting, None);
    assert_eq!(w.not_ready(), []);
    no_fault(&w, mark);
}

// Factor: firstReading=cannotBeKeyed switchEvent=haltTransmitter
// Proves: TC-009-007-P
#[test]
fn a_radio_that_cannot_be_keyed_is_sent_nothing_also_at_a_halt() {
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| {
        let abilities = &mut r.capabilities.abilities;
        abilities.retain(|a| *a != RadioAbility::KeyOverLink);
        r.transmitting = true;
    });
    let mark = w.mark();
    w.in_service();
    w.until("the radio asked", 10_000, |w| {
        w.twin().transmitting == Some(true)
    });
    w.run_ms(1000);
    w.emergency_halt();
    w.run_ms(1000);
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), []);
    assert!(w.radio.transmitting());
    // Keyed by hand, it does not count as released (CL-008-09), so linkMissing holds as well
    // (CL-009-09).
    let reasons = w.not_ready();
    assert!(reasons.contains(&RadioNotReady::CannotKey), "{reasons:?}");
    assert!(reasons.contains(&RadioNotReady::LinkMissing), "{reasons:?}");
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    no_fault(&w, mark);
}

// Proves: TC-009-007-P
#[test]
fn the_key_is_that_of_the_data_input_where_hamlib_offers_both() {
    for data_input in [true, false] {
        let mut w = World::new(Setup::cat().direct());
        w.radio
            .set(|r| r.capabilities.ptt_mic_and_data = data_input);
        w.link();
        let mark = w.mark();
        keyed_for_a_message(&mut w);
        let keys = w.exchanges(mark);
        assert!(keys.contains(&HamlibExchange::Key { data_input }));
        assert_eq!(w.count(mark, X::Key), 1);
    }
}

// Factor: switchEvent=confirmedLater
// Proves: TC-009-007-E
#[test]
fn a_key_fails_only_once_its_longest_time_has_passed() {
    for (shows_after, confirmed) in [(MAX_MS - 200, true), (MAX_MS + 200, false)] {
        let mut w = direct();
        w.radio.once(X::Key, Does::ShowsAfter(shows_after));
        let mark = w.mark();
        w.request(A, ForMessage);
        until_in_work(&mut w, X::Key);
        let begun = w.clock.passed_ms();
        w.run_ms(MAX_MS - 5 * STEP_MS);
        no_fault(&w, mark);
        w.run_ms(10 * STEP_MS);
        assert_eq!(not_confirmed(&w), !confirmed, "{shows_after}");
        if !confirmed {
            let halts = w.since(mark, |at, e| {
                matches!(e, common::Event::Halt(_)).then_some(at - begun)
            });
            assert!(halts[0] >= MAX_MS - STEP_MS, "{halts:?}");
        }
    }
}

// Proves: TC-009-007-N
#[test]
fn a_key_the_radio_refuses_is_released_without_a_reading_and_the_link_stays() {
    let mut w = direct();
    let refused = Does::Fails(ExchangeFailure::Rejected);
    w.radio.once(X::Key, refused);
    w.request(A, ForMessage);
    until_in_work(&mut w, X::Key);
    let mark = w.mark();
    w.run_ms(1000);
    assert_eq!(w.kinds(mark)[0], X::Release);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert_eq!(w.count(mark, X::Close), 0);
    key_not_confirmed(&w, mark);
}

// Proves: TC-009-007-N
#[test]
fn a_release_that_fails_is_repeated_one_at_a_time_until_confirmed() {
    let refused = Does::Fails(ExchangeFailure::Rejected);
    for (fails, longest_ms) in [(refused, 100), (Does::TakesOnly, MAX_MS + 100)] {
        let mut w = direct();
        keyed_for_a_message(&mut w);
        w.radio.times(X::Release, fails.clone(), 2);
        let mark = w.mark();
        w.release(A, false);
        w.until_released();
        assert_eq!(w.count(mark, X::Release), 3, "{fails:?}");
        assert!(!w.radio.transmitting());
        key_not_confirmed(&w, mark);
        let times = w.times_of(mark, X::Release);
        assert!(times[1] - times[0] <= longest_ms, "{fails:?}: {times:?}");
        assert_eq!(w.count(mark, X::Close), 0);
    }
}

// Factor: switchEvent=haltTransmitter
// Proves: TC-009-007-N
#[test]
fn a_transmission_without_the_twins_key_is_released_while_the_link_is_there() {
    let mut w = direct();
    let mark = w.mark();
    w.radio.set(|r| r.transmitting = true);
    w.until("the release", 32_000, |w| !w.radio.transmitting());
    w.until_released();
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), [X::Release]);
    no_fault(&w, mark);
}
