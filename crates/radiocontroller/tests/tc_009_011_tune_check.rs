//! TC-009-011: the Tune check, its steps in their order and what it clears ('CL-009-11').

mod common;

use common::radio::{Does, X};
use common::sound::{Opens, FLOAT_STEREO};
use common::{Event, Setup, World, A, B, DIAL_40M_FT8, IN, OUT, STEP_MS};
use wsjt_rust_radiocontroller::output_limits::OPEN_MAX_MS;
use wsjt_rust_radiocontroller::{
    cat_link, keying_limits, AudioCondition, AudioInputEvent, ExchangeFailure, HaltCause,
    RadioAbility, RadioNotReady,
};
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
    w.port_fails();
    w.until("the link closed", 100, |w| w.rc.link_closed());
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

/// A link made anew, with the slice still live, on which a reading of the first poll gets no
/// answer, `times` in a row. Gives the mark of the new link; the reading in work is the first of
/// these.
#[track_caller]
fn first_poll_unanswered(times: usize) -> (World, usize) {
    let mut w = linked();
    link_goes_missing(&mut w);
    let link = w.mark();
    // The attempt reads the dial once, and then the first poll does.
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(5));
    w.radio.times(X::ReadFrequency, Does::NoAnswer, times);
    w.until("the reading of the first poll", 10_000, |w| {
        w.count(link, X::ReadFrequency) == 2
    });
    assert_eq!(w.not_ready(), []);
    assert!(w.slice(A).slice_live, "live since the link before");
    (w, link)
}

// Factor: atCheck=firstPollUnanswered
// Proves: TC-009-011-P
#[test]
fn a_check_waits_for_the_end_of_a_first_poll_whose_reading_got_no_answer() {
    let (mut w, link) = first_poll_unanswered(1);
    let mark = w.mark();
    w.request(A, ForTune);
    assert!(check_ended(&mut w, mark), "approved");
    assert_eq!(w.not_ready(), []);
    let reads = w.ends_of(link, X::ReadFrequency);
    assert!(reads[1].1.is_err() && reads[2].1.is_ok(), "{reads:?}");
    let released = w.times_of(link, X::Release);
    assert_eq!(released.len(), 1);
    assert!(reads[2].0 <= released[0], "after the answer");
    for read in [X::ReadRadioMode, X::ReadSplit, X::ReadVox] {
        let ended = w.ends_of(link, read);
        assert!(ended[0].0 <= released[0], "{read:?}: the first poll ended");
    }
    assert_eq!(w.count(link, X::Open), 1);
    w.until_keyed();
}

// Factor: atCheck=firstPollUnanswered finding=faultFound; from the requirement
// Proves: TC-009-011-N
#[test]
fn a_link_that_goes_missing_in_the_first_poll_fails_the_check_that_waits() {
    let last = cat_link::FAILED_READINGS as usize;
    let (mut w, _) = first_poll_unanswered(last);
    let mark = w.mark();
    w.request(A, ForTune);
    assert!(!check_ended(&mut w, mark), "refused");
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    assert_eq!(w.ends_of(mark, X::ReadFrequency).len(), last);
    w.run_ms(10_000);
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), []);
    assert_eq!(w.halt_causes(mark), []);
}

/// The input AudioEndpoint goes missing, and no opening of it finds it again.
fn input_goes_missing(w: &mut World) {
    w.input.opens(IN, Opens::Missing);
    w.input.gives(AudioInputEvent::Missing);
}

// Factor: atCheck=firstPollUnanswered finding=faultFound; from the requirement
// Proves: TC-009-011-N
#[test]
fn an_input_that_goes_missing_in_the_first_poll_fails_the_check_that_waits_at_once() {
    let (mut w, _) = first_poll_unanswered(1);
    assert_eq!(w.twin().transmitting, Some(false), "confirmed released");
    let mark = w.mark();
    w.request(A, ForTune);
    w.run_ms(LATE_MS);
    assert_eq!(w.refusals(mark, A), [], "it waits for the first poll");
    input_goes_missing(&mut w);
    w.run_ms(LATE_MS);
    refused_at_first_step(&w, mark);
    assert!(w.radio.in_work(X::ReadFrequency), "the first poll runs on");
    w.run_ms(10_000);
    refused_at_first_step(&w, mark);
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
    assert_eq!(w.halt_causes(mark), []);
}

/// The other side of the edge: the first reading, which confirms the radio released, is in work
/// when the input goes missing.
// Factor: atCheck=whileConnecting finding=faultFound; from the requirement
// Proves: TC-009-011-E
#[test]
fn an_input_missing_before_the_radio_is_confirmed_released_fails_the_check_only_then() {
    let mut w = linked();
    link_goes_missing(&mut w);
    // The attempt reads the dial once, and then the first poll does.
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(5));
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    w.radio.once(X::ReadTransmitting, Does::AnswersAfter(500));
    w.until("the first reading", 10_000, |w| {
        w.radio.in_work(X::ReadTransmitting)
    });
    let mark = w.mark();
    w.request(A, ForTune);
    input_goes_missing(&mut w);
    w.until("the end of the first reading", 1000, |w| {
        assert!(!w.radio.in_work(X::ReadTransmitting) || w.refusals(mark, A).is_empty());
        !w.ends_of(mark, X::ReadTransmitting).is_empty()
    });
    w.run_ms(LATE_MS);
    refused_at_first_step(&w, mark);
    assert!(w.radio.in_work(X::ReadFrequency), "the first poll runs on");
}

/// The radio is found keyed on a new link while keyNotConfirmed lasts already: its release that
/// fails begins no fault, so no halt ends the check, and the link stays.
// Factor: atCheck=firstPollUnanswered finding=faultFound; from the requirement
// Proves: TC-009-011-N
#[test]
fn a_release_in_work_before_the_check_that_fails_in_the_first_poll_fails_it() {
    for fails in [REFUSED, Does::TakesOnly] {
        let mut w = key_not_confirmed();
        link_goes_missing(&mut w);
        w.radio.set(|r| r.transmitting = true);
        w.radio.once(X::Release, fails.clone());
        let link = w.mark();
        w.until("the release", 10_000, |w| w.radio.in_work(X::Release));
        let mark = w.mark();
        w.request(A, ForTune);
        assert!(w.radio.in_work(X::Release), "{fails:?}: before the check");
        assert_eq!(w.refusals(mark, A), [], "{fails:?}: it waits");
        assert!(!check_ended(&mut w, mark), "{fails:?}: refused");
        assert_eq!(w.ends_of(link, X::Release).len(), 1, "{fails:?}");
        assert_eq!(w.ends_of(link, X::ReadVox), [], "{fails:?}: the first poll");
        w.run_ms(10_000);
        assert_eq!(w.refusals(mark, A), [NotReady], "{fails:?}");
        assert!(w.approvals(mark, A).is_empty(), "{fails:?}");
        assert_eq!(w.count(mark, X::Key), 0, "{fails:?}");
        assert_eq!(w.halt_causes(link), [], "{fails:?}: no halt ended it");
        assert_eq!(w.count(link, X::Close), 0, "{fails:?}: the link stays");
        assert_eq!(w.not_ready(), [RadioNotReady::KeyNotConfirmed], "{fails:?}");
    }
}

/// The third step makes each reading once: a refused one leaves the link, and one without an answer
/// or not understood ends it at once, with no row of failed readings.
// Factor: finding=faultFound; from the requirement
// Proves: TC-009-011-N
#[test]
fn a_failed_reading_of_the_third_step_is_not_made_again() {
    let not_understood = Does::Fails(ExchangeFailure::Protocol);
    let ends = [
        (REFUSED, false),
        (Does::NoAnswer, true),
        (not_understood, true),
    ];
    for (does, ends_the_link) in ends {
        let mut w = linked();
        let mark = w.mark();
        w.request(A, ForTune);
        w.until("the second step", 1000, |w| w.count(mark, X::Release) == 1);
        w.radio.once(X::ReadVox, does.clone());
        assert!(!check_ended(&mut w, mark), "{does:?}: refused");
        assert_eq!(w.refusals(mark, A), [NotReady], "{does:?}");
        w.run_ms(100);
        assert_eq!(w.link_missing(), ends_the_link, "{does:?}");
        assert_eq!(w.count(mark, X::ReadVox), 1, "{does:?}");
        if ends_the_link {
            assert_eq!(w.halt_causes(mark), [], "{does:?}");
        }
        w.run_ms(2000);
        assert_eq!(w.count(mark, X::Key), 0, "{does:?}");
    }
}

/// The setting back of the fourth step is one as any other: a reading of it without an answer is
/// made again.
// Factor: atCheck=afterValueNotSetBack; from the requirement
// Proves: TC-009-011-E
#[test]
fn an_unanswered_reading_of_the_fourth_step_is_made_again_and_the_check_passes() {
    let mut w = linked();
    let mark = w.mark();
    w.radio.set(|r| r.vox = true);
    w.request(A, ForTune);
    w.until("the setting back", 5000, |w| w.count(mark, X::SetVox) == 1);
    w.radio.once(X::ReadVox, Does::NoAnswer);
    assert!(check_ended(&mut w, mark), "approved");
    assert_eq!(w.count(mark, X::SetVox), 1);
    assert_eq!(w.count(mark, X::Close), 0);
    assert_eq!(w.logged(mark).len(), 1, "the reading failed");
}

/// A check whose fourth step has set VOX back; the reading after it has ended without an answer, and
/// Hamlib's call of it runs on for `gone_ms` since. Gives the mark of the request and that of the
/// reading.
#[track_caller]
fn call_of_the_fourth_step_runs_on(gone_ms: i64) -> (World, usize, usize) {
    let mut w = linked();
    let mark = w.mark();
    w.radio.set(|r| r.vox = true);
    w.request(A, ForTune);
    w.until("the setting back", 5000, |w| w.count(mark, X::SetVox) == 1);
    w.radio.once(X::ReadVox, Does::CallHangs);
    w.until("its reading", 1000, |w| w.radio.in_work(X::ReadVox));
    let reading = w.mark();
    w.until("the end of the reading", 40_000, |w| {
        !w.ends_of(reading, X::ReadVox).is_empty()
    });
    w.run_ms(gone_ms);
    assert_eq!(w.refusals(mark, A), [], "the check runs");
    (w, mark, reading)
}

/// The check has ended without an approval, on a link that stays, and VOX was set once.
#[track_caller]
fn ended_and_keyed_nothing(w: &World, mark: usize, gone_ms: i64) {
    assert!(w.approvals(mark, A).is_empty(), "{gone_ms}");
    assert_eq!(w.count(mark, X::Key), 0, "{gone_ms}");
    assert_eq!(w.count(mark, X::SetVox), 1, "{gone_ms}");
    assert_eq!(w.count(mark, X::Close), 0, "{gone_ms}: the link stays");
    assert_eq!(w.halt_causes(mark), [], "{gone_ms}");
    assert_eq!(w.not_ready(), [], "{gone_ms}");
}

/// The moments at which the check is ended: before the new reading is due, when it is due, and well
/// after that.
const ENDED_AFTER_MS: [i64; 3] = [
    keying_limits::SWITCH_SETTLE_MS / 2,
    keying_limits::SWITCH_SETTLE_MS,
    5 * keying_limits::SWITCH_SETTLE_MS,
];

/// A halt releases whether or not the radio may be keyed ('CL-008-09'), before any new reading.
// Factor: finding=faultFound; from the requirement
// Proves: TC-009-011-E
#[test]
fn a_halt_while_the_call_of_the_fourth_step_runs_on_ends_the_check_and_releases_next() {
    for gone_ms in ENDED_AFTER_MS {
        let (mut w, mark, reading) = call_of_the_fourth_step_runs_on(gone_ms);
        w.halt_transmitter();
        assert_eq!(w.refusals(mark, A), [NotReady], "{gone_ms}");
        w.run_ms(500);
        assert_eq!(w.kinds(reading), [], "{gone_ms}: the call runs on");
        w.radio.call_returns();
        w.run_ms(3000);
        let kinds = w.kinds(reading);
        let release = [X::Release, X::ReadTransmitting];
        assert_eq!(kinds[..2], release, "{gone_ms}: {kinds:?}");
        assert_eq!(w.count(reading, X::Release), 1, "{gone_ms}");
        ended_and_keyed_nothing(&w, mark, gone_ms);
    }
}

/// The second step has confirmed the radio released and nothing was keyed since, so the station's
/// release sends nothing ('CL-008-09').
// Factor: finding=faultFound; from the requirement
// Proves: TC-009-011-E
#[test]
fn a_release_while_the_call_of_the_fourth_step_runs_on_ends_the_check_and_sends_nothing() {
    for gone_ms in ENDED_AFTER_MS {
        let (mut w, mark, reading) = call_of_the_fourth_step_runs_on(gone_ms);
        w.release(A, false);
        w.run_ms(500);
        assert_eq!(w.kinds(reading), [], "{gone_ms}: the call runs on");
        w.radio.call_returns();
        w.run_ms(3000);
        assert_eq!(w.count(reading, X::Release), 0, "{gone_ms}");
        ended_and_keyed_nothing(&w, mark, gone_ms);
    }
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

/// How long a radio thread may take to act on what is due.
const LATE_MS: i64 = 50;
const OPENED: AudioInputEvent = AudioInputEvent::Opened(FLOAT_STEREO);

/// The shack in service with its link there, and its input is not open.
#[track_caller]
fn linked_without_input(setup: Setup, opens: Opens) -> World {
    let mut w = World::new(setup);
    w.input.opens(IN, opens);
    w.in_service();
    w.until("the link", 5000, |w| {
        w.not_ready() == [RadioNotReady::AudioInputMissing]
    });
    w.run_ms(600);
    w
}

/// An input whose opening has been in work for longer than a check waits for one.
#[track_caller]
fn input_being_opened() -> World {
    let mut w = linked_without_input(Setup::cat().direct(), Opens::Waits);
    w.run_ms(2 * OPEN_MAX_MS);
    assert_eq!(w.slice(A).audio_condition, AudioCondition::AudioOpening);
    w
}

/// An input that refused its format, and the station made its own halt since.
#[track_caller]
fn input_refused() -> World {
    let mut w = World::new(Setup::cat().direct());
    w.input.opens(IN, Opens::Refused);
    w.in_service();
    w.run_ms(5000);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkError]);
    assert_eq!(w.input.openings(), [IN]);
    w.release(A, true);
    w
}

/// The request was refused at the first step of its check: nothing was released or keyed.
#[track_caller]
fn refused_at_first_step(w: &World, mark: usize) {
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert!(w.approvals(mark, A).is_empty());
    assert_eq!(w.kinds_of(mark, &[X::Key, X::Release]), []);
}

/// The check of this request fails at once, and it begins no opening of the input.
#[track_caller]
fn fails_at_once(w: &mut World, transmitter_use: TransmitterUse) {
    let openings = w.input.openings();
    let mark = w.mark();
    let asked = w.clock.passed_ms();
    w.request(A, transmitter_use);
    assert!(!check_ended(w, mark), "refused");
    assert!(w.clock.passed_ms() - asked <= LATE_MS, "at once");
    w.run_ms(2000);
    refused_at_first_step(w, mark);
    assert_eq!(w.input.openings(), openings);
}

/// A missing input, just after an opening that the longest wait follows.
#[track_caller]
fn input_between_two_openings() -> World {
    let mut w = linked_without_input(Setup::cat().direct(), Opens::Missing);
    w.until("a longer wait", 20_000, |w| w.input.openings().len() == 4);
    w.run_ms(100);
    assert_eq!(w.slice(A).audio_condition, AudioCondition::AudioMissing);
    w
}

// Factor: atCheck=inputAudioEndpointNotOpen
// Proves: TC-009-011-P
#[test]
fn a_missing_input_fails_the_check_at_once_and_is_not_opened_for_it() {
    let mut w = input_between_two_openings();
    fails_at_once(&mut w, ForTune);
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
    assert_eq!(w.halt_causes(0), []);
}

// Factor: atCheck=inputAudioEndpointNotOpen useAsked=forLevelFinding
// Proves: TC-009-011-N
#[test]
fn a_level_finding_is_refused_while_the_input_is_missing() {
    let mut w = input_between_two_openings();
    fails_at_once(&mut w, ForLevelFinding);
    assert!(!w.twin().finding);
}

// Factor: atCheck=inputAudioEndpointNotOpen
// Proves: TC-009-011-N
#[test]
fn with_no_input_named_the_check_fails_at_once() {
    let setup = Setup::cat().with(|s| s.input_audio_endpoint = None);
    let mut w = linked_without_input(setup.direct(), Opens::With(FLOAT_STEREO));
    fails_at_once(&mut w, ForTune);
}

// Factor: atCheck=inputAudioEndpointBeingOpened
// Proves: TC-009-011-P
#[test]
fn a_check_waits_for_an_opening_of_the_input_in_work_and_passes() {
    let mut w = input_being_opened();
    let mark = w.mark();
    w.request(A, ForTune);
    w.run_ms(OPEN_MAX_MS / 2);
    assert_eq!(w.refusals(mark, A), []);
    assert_eq!(w.count(mark, X::Release), 0, "it waits at its first step");
    w.input.gives(OPENED);
    assert!(check_ended(&mut w, mark), "approved");
    w.until_keyed();
    assert_eq!(w.input.openings(), [IN]);
    assert_eq!(w.not_ready(), []);
}

/// The wait counts from the check, not from the opening's begin.
// Factor: atCheck=inputAudioEndpointBeingOpened
// Proves: TC-009-011-E
#[test]
fn an_opening_just_within_its_longest_time_passes_and_a_longer_one_fails_the_check() {
    let mut w = input_being_opened();
    let mark = w.mark();
    w.request(A, ForTune);
    w.run_ms(OPEN_MAX_MS - 2 * STEP_MS);
    w.input.gives(OPENED);
    assert!(check_ended(&mut w, mark), "approved");

    let mut w = input_being_opened();
    let mark = w.mark();
    let asked = w.clock.passed_ms();
    w.request(A, ForTune);
    assert!(!check_ended(&mut w, mark), "refused");
    let waited = w.clock.passed_ms() - asked;
    let at_limit = OPEN_MAX_MS..=OPEN_MAX_MS + LATE_MS;
    assert!(at_limit.contains(&waited), "{waited}");
    w.input.gives(OPENED);
    w.run_ms(2000);
    refused_at_first_step(&w, mark);
    assert_eq!(w.not_ready(), [], "the input is open, and no fault began");
}

// Factor: atCheck=inputAudioEndpointBeingOpened
// Proves: TC-009-011-N
#[test]
fn an_opening_that_ends_without_an_open_input_fails_the_check_at_once() {
    let ends = [
        (AudioInputEvent::Missing, RadioNotReady::AudioInputMissing),
        (AudioInputEvent::Refused, RadioNotReady::LinkError),
    ];
    for (end, reason) in ends {
        let mut w = input_being_opened();
        let mark = w.mark();
        w.request(A, ForTune);
        w.run_ms(OPEN_MAX_MS / 2);
        assert_eq!(w.refusals(mark, A), []);
        w.input.gives(end);
        w.run_ms(LATE_MS);
        assert_eq!(w.refusals(mark, A), [NotReady], "{reason:?}");
        assert_eq!(w.count(mark, X::Key), 0);
        assert_eq!(w.not_ready(), [reason]);
    }
}

// Factor: atCheck=afterLinkError
// Proves: TC-009-011-E
#[test]
fn an_input_opened_for_the_check_that_takes_too_long_fails_it_and_the_link_error_stays() {
    let mut w = input_refused();
    w.input.opens(IN, Opens::Waits);
    let mark = w.mark();
    w.request(A, ForTune);
    w.run_ms(OPEN_MAX_MS - 2 * STEP_MS);
    assert_eq!(w.input.openings(), [IN, IN]);
    let reasons = w.not_ready();
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert!(reasons.contains(&RadioNotReady::LinkError));
    assert!(reasons.contains(&RadioNotReady::AudioInputMissing));
    w.input.gives(OPENED);
    assert!(check_ended(&mut w, mark), "approved");
    assert_eq!(w.not_ready(), []);

    let mut w = input_refused();
    w.input.opens(IN, Opens::Waits);
    let mark = w.mark();
    w.request(A, ForTune);
    w.run_ms(OPEN_MAX_MS + LATE_MS);
    refused_at_first_step(&w, mark);
    w.input.gives(OPENED);
    w.run_ms(2000);
    refused_at_first_step(&w, mark);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkError]);
}

// Factor: atCheck=afterLinkError finding=faultFound
// Proves: TC-009-011-N
#[test]
fn an_input_that_refuses_its_format_again_fails_the_check() {
    let mut w = input_refused();
    let mark = w.mark();
    w.request(A, ForTune);
    assert!(!check_ended(&mut w, mark), "refused");
    w.run_ms(2000);
    assert_eq!(w.input.openings(), [IN, IN]);
    assert_eq!(w.count(mark, X::Key), 0);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkError]);
}

// Factor: atCheck=inputAudioEndpointLost
// Proves: TC-009-011-P
#[test]
fn an_input_lost_after_the_first_step_fails_the_check() {
    let mut w = linked();
    let mark = w.mark();
    w.request(A, ForTune);
    w.until("the second step", 1000, |w| w.count(mark, X::Release) == 1);
    w.input.opens(IN, Opens::Missing);
    w.input.gives(AudioInputEvent::Missing);
    assert!(!check_ended(&mut w, mark), "refused");
    w.run_ms(2000);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert_eq!(w.count(mark, X::Key), 0);
    assert_eq!(w.halt_causes(mark), []);
}

/// The input is lost after the first step and opened again by itself before the last one ends:
/// what counts is whether it is open at that moment.
// Factor: atCheck=inputAudioEndpointLost
// Proves: TC-009-011-E
#[test]
fn an_input_lost_and_open_again_at_the_approval_passes_and_one_still_opening_fails() {
    for (reopens, passes) in [(Opens::With(FLOAT_STEREO), true), (Opens::Waits, false)] {
        let mut w = linked();
        for reading in [X::ReadSplit, X::ReadVox] {
            w.radio.once(reading, Does::AnswersAfter(900));
        }
        let mark = w.mark();
        w.request(A, ForTune);
        w.until("the second step", 2000, |w| w.count(mark, X::Release) == 1);
        w.input.opens(IN, reopens);
        w.input.gives(AudioInputEvent::Missing);
        assert_eq!(check_ended(&mut w, mark), passes, "{reopens:?}");
        assert_eq!(w.input.openings(), [IN, IN], "opened again by itself");
    }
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
