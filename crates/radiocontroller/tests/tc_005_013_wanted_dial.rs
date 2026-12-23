//! TC-005-013: the radio gets the dial of its station's band before the slice is live
//! ('CL-005-15').

mod common;

use common::radio::{kind, LSB, X};
use common::{working_frequency, Event, Setup, World, A, DIAL_20M_FT8, DIAL_40M_FT8, DIAL_80M_FT8};
use wsjt_rust_radiocontroller::FlexCommand;
use wsjt_rust_settings::OperatingMode::Ft8;

/// Runs until the station's slice becomes live, and stops there.
#[track_caller]
fn until_live(w: &mut World, mark: usize) {
    w.until("a slice that is live", 10_000, |w| {
        let live = w.since(mark, |_, e| match e {
            Event::SliceAudio(A, values) => Some(values.slice_live),
            _ => None,
        });
        live.last() == Some(&true)
    });
    assert!(w.slice(A).slice_live);
}

/// Runs until the station's slice becomes live on a link begun since the mark, and stops there.
#[track_caller]
fn until_live_on_a_new_link(w: &mut World, mark: usize) {
    w.until("a slice that is live on the new link", 10_000, |w| {
        let seen = w.since(mark, |_, e| match e {
            Event::Exchange(exchange, _) if kind(exchange) == X::Open => Some(None),
            Event::FlexAttempt(_) => Some(None),
            Event::SliceAudio(A, values) => Some(Some(values.slice_live)),
            _ => None,
        });
        let attempt = seen.iter().rposition(Option::is_none);
        attempt.and_then(|at| seen[at + 1..].last().copied()) == Some(Some(true))
    });
    assert!(w.slice(A).slice_live);
}

fn dials_set(w: &World, mark: usize) -> Vec<f64> {
    let dial = |c: &FlexCommand| match c {
        FlexCommand::TuneSlice {
            dial_frequency_hz, ..
        } => *dial_frequency_hz,
        _ => None,
    };
    w.flex_commands(mark).iter().filter_map(dial).collect()
}

fn keys(w: &World, mark: usize) -> usize {
    w.flex_count(mark, |c| *c == FlexCommand::Key) + w.count(mark, X::Key)
}

// Proves: TC-005-013-P
#[test]
fn a_flex_radio_has_the_wanted_dial_before_its_slice_is_live() {
    let mut w = World::new(Setup::flex(1));
    let mark = w.mark();
    w.in_service();
    until_live(&mut w, mark);
    let slice = w.flex.slice('A').expect("the slice");
    assert_eq!(slice.dial_hz, DIAL_20M_FT8);
    assert_eq!(dials_set(&w, mark), [DIAL_20M_FT8]);
    assert_eq!(w.slice(A).band.as_deref(), Some("20m"));
    assert_eq!(keys(&w, mark), 0);
}

// Factor: radioKind=cat
// Proves: TC-005-013-P
#[test]
fn a_radio_over_cat_has_the_wanted_dial_before_its_slice_is_live() {
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| {
        r.dial_hz = DIAL_80M_FT8;
        r.radio_mode = LSB;
    });
    let mark = w.mark();
    w.in_service();
    until_live(&mut w, mark);
    assert_eq!(w.radio.state.borrow().dial_hz, DIAL_20M_FT8);
    assert_eq!(w.slice(A).band.as_deref(), Some("20m"));
    assert_eq!(keys(&w, mark), 0);
}

// Factor: startMoment=radioSettingsChanged
// Proves: TC-005-013-P
#[test]
fn a_change_of_the_radio_settings_gives_the_edited_dial() {
    for setup in [Setup::flex(1), Setup::cat()] {
        let mut w = World::linked(setup);
        w.choose_band(A, "40m");
        w.run_ms(1000);
        let edited = DIAL_40M_FT8 + 6000.0;
        let frequencies = vec![
            working_frequency(Ft8, "20m", DIAL_20M_FT8),
            working_frequency(Ft8, "40m", edited),
        ];
        w.change(|s| s.working_frequencies = frequencies);
        w.run_ms(1000);
        let desired = w.slice(A).desired_dial_frequency_hz;
        assert_eq!(desired, Some(DIAL_40M_FT8));
        let mark = w.mark();
        w.change_radio_settings();
        until_live_on_a_new_link(&mut w, mark);
        let slice = w.slice(A);
        assert_eq!(slice.desired_dial_frequency_hz, Some(edited));
        assert_eq!(slice.actual_dial_frequency_hz, Some(edited));
        assert_eq!(slice.band.as_deref(), Some("40m"));
        assert_eq!(keys(&w, mark), 0);
    }
}

// Factor: dialBefore=wanted
// Proves: TC-005-013-P
#[test]
fn a_dial_already_there_is_not_set() {
    let mut w = World::new(Setup::flex(1));
    w.flex.set(|f| f.new_slice.dial_hz = DIAL_20M_FT8);
    let mark = w.mark();
    w.in_service();
    until_live(&mut w, mark);
    assert!(dials_set(&w, mark).is_empty());
    assert_eq!(w.slice(A).actual_dial_frequency_hz, Some(DIAL_20M_FT8));
}

// Factor: dialBefore=noBand
// Proves: TC-005-013-P
#[test]
fn without_a_band_the_dial_of_the_radio_stays() {
    let setup = Setup::flex(1).with(|s| s.working_frequencies = Vec::new());
    let mut w = World::new(setup);
    let mark = w.mark();
    w.in_service();
    until_live(&mut w, mark);
    w.run_ms(1000);
    assert!(dials_set(&w, mark).is_empty());
    assert_eq!(w.slice(A).band, None);
}
