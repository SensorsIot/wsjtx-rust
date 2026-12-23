//! TC-009-011: the Tune check, its steps in their order and what it clears ('CL-009-11').

mod common;

use common::radio::{Does, X};
use common::sound::{Opens, FLOAT_STEREO};
use common::{Event, Setup, World, A, B, DIAL_40M_FT8, OUT};
use wsjt_rust_radiocontroller::{ExchangeFailure, HaltCause, RadioAbility, RadioNotReady};
use wsjt_rust_transmit::TransmitterRefusal::{OtherStationTransmits, RadioNotReady as NotReady};
use wsjt_rust_transmit::TransmitterUse::{self, ForLevelFinding, ForMessage, ForTune};

const REFUSED: Does = Does::Fails(ExchangeFailure::Rejected);
/// The readings of every value the twins keep on a radio without a split.
const KEPT: [X; 5] = [
    X::ReadRadioMode,
    X::ReadFrequency,
    X::ReadSplit,
    X::ReadVox,
    X::ReadTransmitting,
];
const SETS: [X; 4] = [X::SetRadioMode, X::SetFrequency, X::SetSplit, X::SetVox];

fn linked() -> World {
    World::linked(Setup::cat().direct())
}

/// How the check of a request ended: whether it was approved.
#[track_caller]
fn check_ended(w: &mut World, mark: usize) -> bool {
    w.until("the end of the check", 15_000, |w| {
        !w.approvals(mark, A).is_empty() || !w.refusals(mark, A).is_empty()
    });
    !w.approvals(mark, A).is_empty()
}

/// The check of this request ends with its approval, and the radio is keyed for it.
#[track_caller]
fn passes(w: &mut World) {
    let mark = w.mark();
    w.request(A, ForTune);
    assert!(check_ended(w, mark), "approved");
    assert_eq!(w.not_ready(), []);
    w.until_keyed();
}

#[track_caller]
fn fails(w: &mut World) {
    let mark = w.mark();
    w.request(A, ForTune);
    assert!(!check_ended(w, mark), "refused");
    assert_eq!(w.refusals(mark, A), [NotReady]);
    w.run_ms(2000);
    assert_eq!(w.count(mark, X::Key), 0);
}

#[track_caller]
fn link_goes_missing(w: &mut World) {
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    w.until("the link closed", 5000, |w| {
        w.rc.link_closed() && w.rc.retry_after_ms().is_some()
    });
}

/// A linked radio that refused a key; the station made its own halt since.
#[track_caller]
fn key_not_confirmed() -> World {
    let mut w = linked();
    w.radio.once(X::Key, REFUSED);
    w.request(A, ForMessage);
    w.until("the fault", 5000, |w| {
        w.not_ready() == [RadioNotReady::KeyNotConfirmed]
    });
    w.run_ms(500);
    w.release(A, true);
    w
}

#[track_caller]
fn checks_the_release_and_every_kept_value(transmitter_use: TransmitterUse) {
    let mut w = linked();
    let mark = w.mark();
    w.request(A, transmitter_use);
    assert!(check_ended(&mut w, mark), "approved");
    w.until_keyed();
    let kinds = w.kinds(mark);
    let release = kinds.iter().position(|x| *x == X::Release);
    let release = release.expect("a release");
    let key = kinds.iter().position(|x| *x == X::Key).expect("a key");
    assert_eq!(kinds[release + 1], X::ReadTransmitting, "its confirmation");
    let readings = &kinds[release + 2..key];
    for reading in KEPT {
        let times = readings.iter().filter(|x| **x == reading).count();
        assert_eq!(times, 1, "{reading:?} in {kinds:?}");
    }
    assert_eq!(w.kinds_of(mark, &SETS), []);
    let approved = w.when(mark, &Event::Approval(A, true, 0))[0];
    assert!(approved <= w.times_of(mark, X::Key)[0]);
    assert_eq!(w.count(mark, X::Open), 0);
}

// Proves: TC-009-011-P
#[test]
fn a_tune_is_approved_after_one_release_and_one_reading_of_every_value() {
    checks_the_release_and_every_kept_value(ForTune);
}

// Factor: useAsked=forLevelFinding
// Proves: TC-009-011-P
#[test]
fn a_level_finding_is_checked_as_a_tune_is() {
    checks_the_release_and_every_kept_value(ForLevelFinding);
}

// Factor: atCheck=afterKeyNotConfirmed
// Proves: TC-009-011-P
#[test]
fn a_check_clears_a_key_not_confirmed() {
    let mut w = key_not_confirmed();
    passes(&mut w);
}

// Factor: atCheck=whileWaiting
// Proves: TC-009-011-P
#[test]
fn a_check_while_waiting_makes_one_attempt_at_once() {
    let mut w = linked();
    let port_failed = Does::Fails(ExchangeFailure::PortFailed);
    w.radio.times(X::Open, port_failed, 3);
    link_goes_missing(&mut w);
    w.until("a longer wait", 20_000, |w| {
        w.rc.retry_after_ms() >= Some(4000)
    });
    w.radio.cure();
    let mark = w.mark();
    let asked = w.clock.passed_ms();
    w.request(A, ForTune);
    assert!(check_ended(&mut w, mark), "approved");
    let opens = w.times_of(mark, X::Open);
    assert_eq!(opens.len(), 1);
    assert!(opens[0] - asked <= 100, "at once: {}", opens[0] - asked);
    assert_eq!(w.not_ready(), []);
}

// Factor: atCheck=afterValueNotSetBack
// Proves: TC-009-011-P
#[test]
fn a_check_sets_back_once_and_clears_a_value_not_set_back() {
    let mut w = linked();
    w.radio.set(|r| r.vox = true);
    w.radio.once(X::SetVox, REFUSED);
    w.until("the fault", 35_000, |w| {
        w.not_ready() == [RadioNotReady::ValueNotSetBack]
    });
    w.release(A, true);
    let mark = w.mark();
    passes(&mut w);
    assert_eq!(w.count(mark, X::SetVox), 1);
    assert!(!w.radio.state.borrow().vox);
}

// Factor: atCheck=afterLinkError
// Proves: TC-009-011-P
#[test]
fn a_check_opens_the_output_again_and_clears_a_link_error() {
    let mut w = World::new(Setup::cat().direct());
    w.output.opens(OUT, Opens::Refused);
    w.in_service();
    w.run_ms(5000);
    assert!(w.not_ready().contains(&RadioNotReady::LinkError));
    assert_eq!(w.output.openings(), [OUT]);
    w.output.opens(OUT, Opens::With(FLOAT_STEREO));
    w.release(A, true);
    passes(&mut w);
    assert_eq!(w.output.openings(), [OUT, OUT]);
}

// Factor: atCheck=whileConnecting
// Proves: TC-009-011-P
#[test]
fn a_check_while_connecting_takes_the_attempt_in_work() {
    let mut w = linked();
    w.radio.once(X::Open, Does::AnswersAfter(500));
    link_goes_missing(&mut w);
    w.until("the attempt", 5000, |w| w.radio.in_work(X::Open));
    let mark = w.mark();
    passes(&mut w);
    assert_eq!(w.count(mark, X::Open), 0);
}

// Factor: atCheck=whileCannotKey
// Proves: TC-009-011-P
#[test]
fn a_radio_that_cannot_be_keyed_fails_the_check_at_its_first_step() {
    let mut w = World::new(Setup::cat().direct());
    w.radio.set(|r| {
        let abilities = &mut r.capabilities.abilities;
        abilities.retain(|a| *a != RadioAbility::KeyOverLink);
    });
    w.in_service();
    w.run_ms(2000);
    assert_eq!(w.not_ready(), [RadioNotReady::CannotKey]);
    let mark = w.mark();
    fails(&mut w);
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), [NotReady, NotReady]);
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), []);
}

// Factor: atCheck=outputAudioEndpointNotOpen
// Proves: TC-009-011-P
#[test]
fn an_output_that_does_not_open_at_once_fails_the_check_before_its_release() {
    let mut w = World::new(Setup::cat().direct());
    w.output.opens(OUT, Opens::Missing);
    w.in_service();
    w.until("a longer wait", 10_000, |w| w.output.openings().len() == 4);
    w.run_ms(500);
    let mark = w.mark();
    w.request(A, ForTune);
    assert!(!check_ended(&mut w, mark), "refused");
    assert_eq!(w.output.openings().len(), 5);
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), []);
}

// Factor: finding=faultFound
// Proves: TC-009-011-P
#[test]
fn a_value_the_radio_does_not_take_fails_the_check() {
    let mut w = linked();
    w.radio.set(|r| r.vox = true);
    w.radio.always(X::SetVox, REFUSED);
    let mark = w.mark();
    fails(&mut w);
    assert_eq!(w.not_ready(), [RadioNotReady::ValueNotSetBack]);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioDiffers]);
    assert_eq!(w.count(mark, X::SetVox), 1);
}

// Factor: openRelease=true
// Proves: TC-009-011-P
#[test]
fn the_release_of_a_check_serves_every_release_that_waits() {
    let mut w = linked();
    w.request(A, ForMessage);
    w.until_keyed();
    let mark = w.mark();
    w.release(A, false);
    w.request(A, ForTune);
    assert!(check_ended(&mut w, mark), "approved");
    w.until_keyed();
    let switches = w.kinds_of(mark, &[X::Key, X::Release]);
    assert_eq!(switches, [X::Release, X::Key]);
}

// Factor: otherStationAsks=true
// Proves: TC-009-011-P
#[test]
fn another_station_is_refused_at_once_while_a_check_runs() {
    for transmitter_use in [ForMessage, ForTune] {
        let mut w = World::linked(Setup::flex(2).direct());
        let mark = w.mark();
        w.request(A, ForTune);
        w.step();
        assert!(w.approvals(mark, A).is_empty(), "the check runs");
        w.request(B, transmitter_use);
        assert_eq!(w.refusals(mark, B), [OtherStationTransmits]);
        assert!(check_ended(&mut w, mark), "approved");
        w.run_ms(1000);
        assert!(w.approvals(mark, B).is_empty());
    }
}

// Factor: finding=faultFound
// Proves: TC-009-011-N
#[test]
fn a_release_not_confirmed_ends_the_check_before_any_reading() {
    let mut w = linked();
    w.radio.once(X::Release, REFUSED);
    w.radio.set(|r| r.vox = true);
    let mark = w.mark();
    fails(&mut w);
    let first = w.times_of(mark, X::Release)[0];
    let halt = w.when(mark, &Event::Halt(HaltCause::RadioError));
    assert_eq!(halt.len(), 1);
    let before = w.since(mark, |at, e| match e {
        Event::Exchange(exchange, _) if (first..=halt[0]).contains(&at) => {
            Some(common::radio::kind(exchange))
        }
        _ => None,
    });
    assert!(!before.contains(&X::ReadVox), "{before:?}");
    assert!(w.not_ready().contains(&RadioNotReady::KeyNotConfirmed));
}

// Factor: atCheck=afterKeyNotConfirmed finding=faultFound
// Proves: TC-009-011-N
#[test]
fn a_reading_that_fails_ends_the_check_before_any_setting() {
    let mut w = key_not_confirmed();
    w.radio.once(X::ReadVox, REFUSED);
    let mark = w.mark();
    w.request(A, ForTune);
    w.until("the release", 1000, |w| w.count(mark, X::Release) == 1);
    w.radio.set(|r| r.dial_hz = DIAL_40M_FT8);
    assert!(!check_ended(&mut w, mark), "refused");
    assert_eq!(w.kinds_of(mark, &SETS), []);
    assert!(
        !w.not_ready().contains(&RadioNotReady::KeyNotConfirmed),
        "the step before has passed"
    );
}

// Proves: TC-009-011-N
#[test]
fn a_value_that_cannot_be_read_is_set_once_and_fails_no_check() {
    let mut w = World::new(Setup::cat().direct());
    let unavailable = Does::Fails(ExchangeFailure::Unavailable);
    w.radio.always(X::ReadVox, unavailable);
    w.link();
    let mark = w.mark();
    passes(&mut w);
    assert_eq!(w.count(mark, X::SetVox), 1);
}

// Proves: TC-009-011-N
#[test]
fn a_release_of_the_asking_station_ends_the_check() {
    let mut w = linked();
    let mark = w.mark();
    w.request(A, ForTune);
    w.until("the check", 1000, |w| w.count(mark, X::Release) == 1);
    w.release(A, false);
    w.run_ms(3000);
    assert!(w.approvals(mark, A).is_empty());
    assert_eq!(w.count(mark, X::Key), 0);
}
