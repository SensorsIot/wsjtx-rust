//! TC-009-007: the radio keyed for an approval, released after it, and each confirmed by the
//! radio ('CL-008-09').

mod common;

use common::radio::{Does, X};
use common::{Setup, World, A, B, DIAL_20M_FT8, DIAL_40M_FT8, STEP_MS};
use wsjt_rust_radiocontroller::{
    cat_link, keying_limits, ExchangeFailure, FlexCommand, HaltCause, HamlibExchange, RadioAbility,
    RadioNotReady,
};
use wsjt_rust_transmit::TransmitterNeed::ForQso;
use wsjt_rust_transmit::TransmitterRefusal::RadioNotReady as NotReady;
use wsjt_rust_transmit::TransmitterUse::{ForMessage, ForTune};

const SETTLE_MS: i64 = keying_limits::SWITCH_SETTLE_MS;
const MAX_MS: i64 = keying_limits::SWITCH_MAX_MS;
const SWITCHES: [X; 3] = [X::Key, X::ReadTransmitting, X::Release];

/// The test gives the items of the OwnStation's transmit itself.
fn direct() -> World {
    World::linked(Setup::cat().direct())
}

/// The OwnStation asks for a message, and the radio is keyed.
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

/// The exchanges begun since the mark up to the first Close: at a change of the RadioSettings the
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

// The OwnStation needs confirmation of both PTT changes to know when the radio can send and
// receive.
// Proves: TC-009-007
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

// Giving back an idle radio must avoid a needless PTT operation that can delay the next
// OwnStation.
// Proves: TC-009-007
#[test]
fn a_release_of_a_radio_confirmed_released_sends_nothing() {
    let mut w = direct();
    let mark = w.mark();
    w.release(A, false);
    w.run_ms(1000);
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), []);
}

// Withdrawing a queued request must prevent a late key after the operator has stopped.
// Proves: TC-009-007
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

// Another OwnStation must never cut off the message that holds the transmitter.
// Proves: TC-009-007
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

// A halt must withdraw approval and release PTT immediately to stop the signal.
// Proves: TC-009-007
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

// Changing RadioSettings must release the old radio before losing control of it.
// Proves: TC-009-007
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

// Shutdown must release PTT within its bound while the shack can still reach the radio.
// Proves: TC-009-007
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

// An unanswered final release must not trap shutdown in a loop of commands.
// Proves: TC-009-007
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

// A release without a link must not become a stray command on the next connection.
// Proves: TC-009-007
#[test]
fn a_release_without_a_link_sends_nothing() {
    let mut w = direct();
    w.port_fails();
    until_closed(&mut w);
    let mark = w.mark();
    w.release(A, false);
    w.until_ready();
    assert_eq!(w.count(mark, X::Release), 0);
    no_fault(&w, mark);
}

// A slow PTT switch deserves a second reading so a working radio does not trigger a false
// halt.
// Proves: TC-009-007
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

// A stuck key call must be followed by a release as soon as Hamlib can reach the radio
// again.
// Proves: TC-009-007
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

// A stop during key confirmation must give release priority over another PTT reading.
// Proves: TC-009-007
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

// Cancelling an unanswered key must still release the radio in case it did transmit.
// Proves: TC-009-007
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

// An unanswered closing release must warn the operator that the radio may still be keyed.
// Proves: TC-009-007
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

// A failed port must raise the alarm because the shack cannot release a keyed radio through
// it.
// Proves: TC-009-007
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

// An isolated poll failure must not delay a ready message until the next poll.
// Proves: TC-009-007
#[test]
fn a_key_that_waits_for_a_reading_of_a_poll_without_an_answer_goes_out_after_it() {
    let mut w = direct();
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    until_in_work(&mut w, X::ReadFrequency);
    let mark = w.mark();
    w.request(A, ForMessage);
    w.until_keyed();
    assert_eq!(w.ends_of(mark, X::ReadFrequency).len(), 1, "its end first");
    assert_eq!(w.kinds(mark)[0], X::Key, "before the reading made anew");
    assert_eq!(w.refusals(mark, A), []);
    w.release(A, false);
    w.until_released();
    w.run_ms(5000);
    assert_eq!(w.count(mark, X::Close), 0, "the link stays");
    assert_eq!(w.not_ready(), []);
    no_fault(&w, mark);
}

// A poll that loses the link must cancel a waiting key because PTT cannot be checked.
// Proves: TC-009-007
#[test]
fn a_key_that_waits_for_the_reading_that_ends_the_link_never_goes_out() {
    let mut w = direct();
    let last = cat_link::FAILED_READINGS as usize;
    w.radio.times(X::ReadFrequency, Does::NoAnswer, last);
    let polls = w.mark();
    w.until("the reading that fills the row", 10_000, |w| {
        w.count(polls, X::ReadFrequency) == last
    });
    let mark = w.mark();
    w.request(A, ForMessage);
    assert_eq!(w.approvals(mark, A).len(), 1);
    until_closed(&mut w);
    assert_eq!(w.kinds(mark), [X::Close]);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    no_fault(&w, mark);
}

// A missed first reading must delay a waiting key until the dial has been restored.
// Proves: TC-009-007
#[test]
fn a_key_waits_for_the_end_of_a_first_poll_whose_reading_gets_no_answer() {
    let mut w = direct();
    w.port_fails();
    w.radio.set(|r| r.dial_hz = DIAL_40M_FT8);
    let link = w.mark();
    // The attempt reads the dial once, and then the first poll does.
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(5));
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    w.until("the first reading", 10_000, |w| {
        !w.ends_of(link, X::ReadTransmitting).is_empty()
    });
    w.until("a radio that is ready", 100, |w| w.not_ready().is_empty());
    assert!(w.slice(A).slice_live, "live since the link before");
    let mark = w.mark();
    w.request(A, ForMessage);
    assert_eq!(w.approvals(mark, A).len(), 1);
    w.until_keyed();
    let reads = w.ends_of(link, X::ReadFrequency);
    assert!(reads[1].1.is_err() && reads[2].1.is_ok(), "{reads:?}");
    let key = w.times_of(mark, X::Key)[0];
    for read in [X::ReadRadioMode, X::ReadSplit, X::ReadVox] {
        let ended = w.ends_of(mark, read);
        assert!(!ended.is_empty() && ended[0].0 <= key, "{read:?}");
    }
    let kinds = w.kinds_of(mark, &[X::SetFrequency, X::Key]);
    assert_eq!(kinds, [X::SetFrequency, X::Key], "set back before it");
    assert_eq!(w.radio.state.borrow().dial_hz, DIAL_20M_FT8);
    assert_eq!(w.count(link, X::Open), 1);
    assert_eq!(w.refusals(mark, A), []);
    no_fault(&w, mark);
}

/// The next link of a radio whose release before the last close was not taken: it still transmits,
/// and the first reading of the new link gets no answer. The OwnStation has made its own halt
/// since. Gives the end of that first reading.
#[track_caller]
fn first_reading_fails_with_a_release_owed(does: Does, release: Option<Does>) -> (World, usize) {
    let mut w = direct();
    keyed_for_a_message(&mut w);
    // The key is ended by a release the radio does not answer, which ends the link, and the one
    // before the close is not answered either.
    w.radio.times(X::Release, Does::NoAnswer, 2);
    w.release(A, false);
    until_closed(&mut w);
    w.until("the fault", 100, not_confirmed);
    assert!(w.radio.transmitting());
    w.radio.cure();
    w.release(A, true);
    w.radio.once(X::ReadTransmitting, does);
    if let Some(release) = release {
        w.radio.once(X::Release, release);
    }
    let link = w.mark();
    w.until("the first reading", 10_000, |w| {
        !w.ends_of(link, X::ReadTransmitting).is_empty()
    });
    let mark = w.mark();
    (w, mark)
}

// A missed first PTT report must give an outstanding release priority over all other work.
// Proves: TC-009-007
#[test]
fn an_owed_release_goes_out_next_when_the_first_reading_gets_no_answer() {
    let (mut w, mark) = first_reading_fails_with_a_release_owed(Does::NoAnswer, None);
    w.until("the radio confirmed released", 1000, |w| {
        w.twin().transmitting == Some(false)
    });
    let release = [X::Release, X::ReadTransmitting];
    assert_eq!(w.kinds(mark)[..2], release, "before any other reading");
    assert!(not_confirmed(&w), "the fault lasts from the earlier close");
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    let tune = w.mark();
    w.request(A, ForTune);
    w.until_keyed();
    assert_eq!(w.approvals(tune, A).len(), 1);
    w.release(A, false);
    w.until_released();
    let switches = [X::Release, X::Release, X::Key, X::Release];
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), switches);
    assert_eq!(w.count(mark, X::Close), 0, "on the same link");
    assert_eq!(w.halt_causes(mark), []);
    assert_eq!(w.not_ready(), []);
}

// A failed recovery release must get the same protection as a failed release during
// operation.
// Proves: TC-009-007
#[test]
fn an_owed_release_that_fails_is_judged_like_any_other() {
    let refused = Does::Fails(ExchangeFailure::Rejected);
    let owed = first_reading_fails_with_a_release_owed(Does::NoAnswer, Some(refused));
    let (mut w, mark) = owed;
    w.until("the radio confirmed released", 2000, |w| {
        w.twin().transmitting == Some(false)
    });
    let course = [X::Release, X::Release, X::ReadTransmitting];
    assert_eq!(w.kinds(mark)[..3], course);
    assert_eq!(w.count(mark, X::Close), 0);

    let owed = first_reading_fails_with_a_release_owed(Does::NoAnswer, Some(Does::NoAnswer));
    let (mut w, mark) = owed;
    until_closed(&mut w);
    assert!(w.link_missing());
    let course = [X::Release, X::Release, X::Close];
    assert_eq!(w.kinds(mark), course, "and one release before the close");
    assert!(!w.radio.transmitting(), "the last one is taken");
}

// A failed outstanding release must prevent Tune from keying a radio in an unknown state.
// Proves: TC-009-007
#[test]
fn an_owed_release_that_fails_ends_the_tune_check_that_waits() {
    let refused = Does::Fails(ExchangeFailure::Rejected);
    for release in [refused, Does::NoAnswer] {
        let does = release.clone();
        let owed = first_reading_fails_with_a_release_owed(Does::NoAnswer, Some(does));
        let (mut w, mark) = owed;
        w.request(A, ForTune);
        w.until("the end of the check", 3000, |w| {
            !w.refusals(mark, A).is_empty()
        });
        assert_eq!(w.refusals(mark, A), [NotReady], "{release:?}");
        assert_eq!(w.ends_of(mark, X::Release).len(), 1, "{release:?}");
        w.run_ms(10_000);
        assert!(w.approvals(mark, A).is_empty(), "{release:?}");
        assert_eq!(w.count(mark, X::Key), 0, "{release:?}");
    }
}

// A halt must cancel a pending TuneCheck so the tone cannot start afterwards.
// Proves: TC-009-007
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

// A halt must cancel a key still waiting for CAT so the radio cannot start transmitting
// later.
// Proves: TC-009-007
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

// A halt must put release ahead of a delayed readback so a stuck call cannot postpone it
// again.
// Proves: TC-009-007
#[test]
fn a_halt_while_the_call_of_a_setting_back_runs_on_releases_before_the_new_reading() {
    for halt_after in [SETTLE_MS / 2, SETTLE_MS, 5 * SETTLE_MS] {
        let mut w = direct();
        let setting = w.mark();
        w.choose_band(A, "40m");
        until_in_work(&mut w, X::SetFrequency);
        w.radio.once(X::ReadFrequency, Does::CallHangs);
        until_in_work(&mut w, X::ReadFrequency);
        let reading = w.mark();
        w.until("the end of the reading", 40_000, |w| {
            !w.ends_of(reading, X::ReadFrequency).is_empty()
        });
        w.run_ms(halt_after);
        w.halt_transmitter();
        w.run_ms(5 * SETTLE_MS);
        assert_eq!(w.kinds(reading), [], "{halt_after}: the call runs on");
        w.radio.call_returns();
        w.until("the dial read anew", 2000, |w| {
            !w.ends_of(reading, X::ReadFrequency)[1..].is_empty()
        });
        let kinds = w.kinds(reading);
        let release = [X::Release, X::ReadTransmitting];
        assert_eq!(kinds[..2], release, "{halt_after}: {kinds:?}");
        w.run_ms(2000);
        assert_eq!(w.count(reading, X::Release), 1, "{halt_after}");
        assert_eq!(w.count(setting, X::SetFrequency), 1, "{halt_after}");
        let dial = w.slice(A).actual_dial_frequency_hz;
        assert_eq!(dial, Some(DIAL_40M_FT8), "{halt_after}");
        assert_eq!(
            w.count(setting, X::Close),
            0,
            "{halt_after}: the link stays"
        );
        assert_eq!(w.not_ready(), [], "{halt_after}");
        no_fault(&w, setting);
    }
}

// An OwnStation must acknowledge its halt before another request can put it back on air.
// Proves: TC-009-007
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

// Shutdown must follow an unfinished key with a release because the radio may have taken the
// key.
// Proves: TC-009-007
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

// Closing must send its own release because an earlier release in progress can still fail.
// Proves: TC-009-007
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

// A radio found transmitting must be released before the shack takes control.
// Proves: TC-009-007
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

// Reconnection must release a radio left on air before the OwnStation can send another message.
// Proves: TC-009-007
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

// Changing settings during recovery must still release the old radio before closing its
// port.
// Proves: TC-009-007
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

// A rig without PTT readback must accept a release before the shack can rely on it.
// Proves: TC-009-007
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

// Without control of PTT the shack must leave a manually keyed radio to its operator.
// Proves: TC-009-007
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

// A radio with separate PTT inputs must use the data input so microphone audio stays off
// air.
// Proves: TC-009-007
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

// A slow key must have time to settle but a missing confirmation must stop transmission.
// Proves: TC-009-007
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

// A refused key needs an immediate release in case the rig changed state despite the
// refusal.
// Proves: TC-009-007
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

// A failed release must be retried one at a time so the radio cannot stay keyed through a
// transient fault.
// Proves: TC-009-007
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

// Unexpected PTT during operation must be released to protect the radio from an unattended
// carrier.
// Proves: TC-009-007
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
