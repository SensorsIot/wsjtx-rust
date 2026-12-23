//! TC-008-007: the output AudioEndpoint kept open, its loss and its reopening ('CL-009-14').

mod common;

use common::sound::{Opens, FLOAT_STEREO};
use common::{Event, Setup, World, A, OUT};
use wsjt_rust_radiocontroller::{reopen_wait, AudioOutputState, HaltCause, RadioNotReady};
use wsjt_rust_transmit::TransmitterUse::{ForMessage, ForTune};

const OTHER: &str = "another output";
const NONE: [&str; 0] = [];

/// The shack in service, with an output that opens so, two seconds later.
#[track_caller]
fn in_service(opens: Opens) -> World {
    let mut w = World::new(Setup::cat().direct());
    w.output.opens(OUT, opens);
    w.in_service();
    w.run_ms(500);
    w
}

/// Its format was refused: a fault and a halt, and no opening by itself.
#[track_caller]
fn refused() -> World {
    let mut w = in_service(Opens::Refused);
    w.run_ms(30_000);
    assert_eq!(w.output.openings(), [OUT]);
    assert!(link_error(&w));
    assert_eq!(w.halt_causes(0), [HaltCause::RadioError]);
    w.output.opens(OUT, Opens::With(FLOAT_STEREO));
    w.release(A, true);
    w
}

fn link_error(w: &World) -> bool {
    w.not_ready().contains(&RadioNotReady::LinkError)
}

/// It is open, and the radio can transmit.
#[track_caller]
fn opened_again(w: &mut World) {
    w.until_ready();
    assert_eq!(w.output.openings(), [OUT, OUT]);
    assert_eq!(w.output.held(), [OUT]);
}

#[track_caller]
fn output_missing(w: &World) {
    assert_eq!(w.output.held(), NONE);
    assert!(w.not_ready().contains(&RadioNotReady::LinkMissing));
    assert!(!link_error(w));
    assert_eq!(w.halt_causes(0), []);
}

// Proves: TC-008-007-P
#[test]
fn the_output_named_is_opened_once_and_stays_open() {
    let mut w = World::new(Setup::cat().direct());
    assert_eq!(w.output.openings(), NONE, "not before the service");
    w.link();
    w.transmission(A);
    w.run_ms(60_000);
    assert_eq!(w.output.openings(), [OUT]);
    assert_eq!(w.output.held(), [OUT]);
    assert_eq!(w.not_ready(), []);
}

// Factor: outputNamed=false
// Proves: TC-008-007-P
#[test]
fn with_no_output_named_nothing_is_open_and_the_radio_is_not_ready() {
    let mut w = World::new(Setup::cat().with(|s| s.output_audio_endpoint = None));
    w.in_service();
    w.run_ms(20_000);
    assert_eq!(w.output.openings(), NONE);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    output_missing(&w);
}

// Factor: change=otherWhileOpen
// Proves: TC-008-007-P
#[test]
fn another_output_is_opened_in_place_of_the_open_one() {
    let mut w = World::linked(Setup::cat());
    w.name_output(Some(OTHER));
    w.run_ms(100);
    assert_eq!(w.output.openings(), [OUT, OTHER]);
    assert_eq!(w.output.held(), [OTHER]);
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.halt_causes(0), []);
}

// Factor: change=noneWhileOpen
// Proves: TC-008-007-P
#[test]
fn no_output_named_closes_the_open_one() {
    let mut w = World::linked(Setup::cat());
    w.name_output(None);
    w.run_ms(20_000);
    assert_eq!(w.output.openings(), [OUT]);
    output_missing(&w);
}

// Factor: change=otherWhileOpening
// Proves: TC-008-007-P
#[test]
fn the_answer_of_an_output_opening_before_the_change_counts_for_nothing() {
    for answer in [AudioOutputState::Refused, AudioOutputState::Missing] {
        let mut w = in_service(Opens::Waits);
        w.output.opens(OTHER, Opens::With(FLOAT_STEREO));
        w.name_output(Some(OTHER));
        w.output.at(0, |s| s.state = answer);
        w.until_ready();
        assert_eq!(w.output.openings(), [OUT, OTHER]);
        assert_eq!(w.output.held(), [OTHER]);
        assert_eq!(w.halt_causes(0), []);
    }
}

// Factor: change=noneWhileOpening
// Proves: TC-008-007-P
#[test]
fn an_opening_whose_output_is_no_longer_named_opens_nothing() {
    let mut w = in_service(Opens::Waits);
    w.name_output(None);
    w.output
        .at(0, |s| s.state = AudioOutputState::Open(FLOAT_STEREO));
    w.run_ms(20_000);
    assert_eq!(w.output.openings(), [OUT]);
    output_missing(&w);
}

// Factor: change=otherWhileMissing
// Proves: TC-008-007-P
#[test]
fn another_output_is_opened_at_once_while_one_is_missing() {
    let mut w = in_service(Opens::Missing);
    w.until("a longer wait", 10_000, |w| w.output.openings().len() == 3);
    w.run_ms(100);
    w.name_output(Some(OTHER));
    w.run_ms(50);
    assert_eq!(w.output.openings(), [OUT, OUT, OUT, OTHER]);
    assert_eq!(w.output.held(), [OTHER]);
    w.until_ready();
}

// Factor: change=noneWhileMissing
// Proves: TC-008-007-P
#[test]
fn no_output_named_ends_the_openings_of_a_missing_one() {
    let mut w = in_service(Opens::Missing);
    w.name_output(None);
    let openings = w.output.openings().len();
    w.run_ms(20_000);
    assert_eq!(w.output.openings().len(), openings);
    output_missing(&w);
}

// Factor: attempt=tuneCheck
// Proves: TC-008-007-P
#[test]
fn a_tune_check_opens_a_refused_output_again() {
    let mut w = refused();
    let mark = w.mark();
    w.request(A, ForTune);
    w.until("the approval", 10_000, |w| !w.approvals(mark, A).is_empty());
    opened_again(&mut w);
}

// Factor: attempt=sameNamedAgain
// Proves: TC-008-007-P
#[test]
fn the_same_output_named_again_is_opened_again() {
    let mut w = refused();
    w.name_output(Some(OUT));
    w.run_ms(50);
    opened_again(&mut w);
    let mark = w.mark();
    w.request(A, ForMessage);
    assert_eq!(w.approvals(mark, A).len(), 1);
}

// Factor: attempt=radioSettingsChanged
// Proves: TC-008-007-P
#[test]
fn a_change_of_the_radio_settings_opens_a_refused_output_again() {
    let mut w = refused();
    w.change_radio_settings();
    opened_again(&mut w);
}

// Proves: TC-008-007-P
#[test]
fn a_missing_output_is_opened_again_after_longer_and_longer_waits() {
    let mut w = in_service(Opens::Missing);
    w.until("six openings", 60_000, |w| w.output.openings().len() == 6);
    let times = w.when(0, &Event::OutputOpens(OUT.into()));
    let mut wait = reopen_wait::FIRST_RETRY_MS;
    for pair in times.windows(2) {
        let waited = pair[1] - pair[0];
        assert!((wait..=wait + 50).contains(&waited), "{times:?}");
        wait = (2 * wait).min(reopen_wait::MAX_RETRY_MS);
    }
    output_missing(&w);
    w.output.opens(OUT, Opens::With(FLOAT_STEREO));
    w.until_ready();
}

// Proves: TC-008-007-N
#[test]
fn a_change_that_names_no_output_opens_a_refused_one_not_again() {
    let mut w = refused();
    w.change(|s| s.remember_tune_level = true);
    w.name_input(Some("another input"));
    w.run_ms(5000);
    assert_eq!(w.output.openings(), [OUT]);
    assert!(link_error(&w));
}

// Proves: TC-008-007-N
#[test]
fn the_output_in_use_named_again_stays_as_it_is() {
    let mut w = World::linked(Setup::cat());
    w.name_output(Some(OUT));
    w.run_ms(1000);
    assert_eq!(w.output.openings(), [OUT]);
    assert_eq!(w.not_ready(), []);
}
