//! TC-005-013: the radio gets the dial of its OwnStation's band before the slice is live
//! ('CL-005-15').

mod common;

use common::radio::{kind, Does, LSB, X};
use common::{
    working_frequency, Event, Setup, World, A, DIAL_20M_FT8, DIAL_20M_FT8_OTHER, DIAL_40M_FT8,
    DIAL_80M_FT8,
};
use wsjt_rust_radiocontroller::FlexCommand;
use wsjt_rust_settings::OperatingMode::{Ft4, Ft8};

/// Runs until the OwnStation's slice becomes live, and stops there.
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

/// Runs until the OwnStation's slice becomes live on a link begun since the mark, and stops there.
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

// An OwnStation on a FlexRadio must start on its own dial so it cannot receive the wrong band as
// its own.
// Proves: TC-005-013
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

// CAT must restore the dial of the OwnStation before startup finishes so the first caller is on the
// right band.
// Proves: TC-005-013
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

// A missed dial reading must keep the OwnStation waiting until its frequency is known.
// Proves: TC-005-013
#[test]
fn a_slice_is_not_live_before_a_first_poll_with_a_failed_dial_reading_has_ended() {
    let mut w = World::new(Setup::cat());
    // The search and the attempt read the dial once each, and then the first poll does.
    w.radio.times(X::ReadFrequency, Does::AnswersAfter(5), 2);
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    let mark = w.mark();
    w.in_service();
    w.until("the failed reading", 10_000, |w| {
        w.ends_of(mark, X::ReadFrequency).len() == 3
    });
    let failed = w.mark();
    assert!(w.not_ready().is_empty(), "the link is there");
    let first_poll = [X::ReadFrequency, X::ReadRadioMode, X::ReadSplit, X::ReadVox];
    w.until("the readings of the first poll", 5000, |w| {
        let ended = first_poll.iter().all(|x| !w.ends_of(failed, *x).is_empty());
        assert!(ended || !w.slice(A).slice_live, "live before its end");
        ended
    });
    assert_eq!(w.kinds(failed)[0], X::ReadFrequency, "the failed one first");
    w.until("the slice live", 200, |w| w.slice(A).slice_live);
    assert_eq!(w.count(mark, X::Open), 2, "a search, one attempt");
}

// Reconnecting must apply an edited frequency so the OwnStation does not return to a deleted
// channel.
// Proves: TC-005-013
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

/// The RadioSettings change while the radio itself stands on another band: the OwnStation's band
/// and desired DialFrequency stay as they were, and the radio has that dial when its slice is live.
#[track_caller]
fn keeps_its_dial_at_a_change_of_the_radio_settings(w: &mut World, band: &str, dial_hz: f64) {
    let mark = w.mark();
    w.change_radio_settings();
    w.radio.set(|r| r.dial_hz = DIAL_80M_FT8);
    until_live_on_a_new_link(w, mark);
    let slice = w.slice(A);
    assert_eq!(slice.band.as_deref(), Some(band));
    assert_eq!(slice.desired_dial_frequency_hz, Some(dial_hz));
    assert_eq!(slice.actual_dial_frequency_hz, Some(dial_hz));
    assert_eq!(keys(w, mark), 0);
}

// Reconnecting must preserve a chosen frequency so the operator keeps hearing the same
// callers.
// Proves: TC-005-013
#[test]
fn a_change_of_the_radio_settings_keeps_the_frequency_chosen() {
    for setup in [Setup::flex(1), Setup::cat()] {
        let other = working_frequency(Ft8, "20m", DIAL_20M_FT8_OTHER);
        let mut w = World::linked(setup.with(|s| s.working_frequencies.push(other)));
        w.choose_frequency(A, "20m", DIAL_20M_FT8_OTHER);
        w.run_ms(1000);
        keeps_its_dial_at_a_change_of_the_radio_settings(&mut w, "20m", DIAL_20M_FT8_OTHER);
    }
}

// Adding a preferred channel must leave an explicit choice alone so the OwnStation stays with
// its callers.
// Proves: TC-005-013
#[test]
fn a_preferred_frequency_added_by_an_edit_does_not_move_the_station() {
    /// A frequency of the operator's own: WSJT-X's default list does not have it.
    const OWN: f64 = 14_076_000.0;
    for setup in [Setup::flex(1), Setup::cat()] {
        let own = working_frequency(Ft8, "20m", OWN);
        let mut w = World::linked(setup.with(|s| s.working_frequencies = vec![own]));
        let desired = w.slice(A).desired_dial_frequency_hz;
        assert_eq!(desired, Some(OWN));
        let preferred = working_frequency(Ft8, "20m", DIAL_20M_FT8);
        w.change(|s| s.working_frequencies.insert(0, preferred));
        keeps_its_dial_at_a_change_of_the_radio_settings(&mut w, "20m", OWN);
    }
}

// A mode without a frequency on this band must leave the dial alone so the OwnStation stays on
// the band.
// Proves: TC-005-013
#[test]
fn a_band_without_a_frequency_for_the_mode_keeps_its_dial_at_a_change_of_the_radio_settings() {
    for setup in [Setup::flex(1), Setup::cat()] {
        let mut w = World::linked(setup);
        w.choose_band(A, "40m");
        w.station_changes(A, |s| s.operating_mode = Ft4);
        w.run_ms(1000);
        keeps_its_dial_at_a_change_of_the_radio_settings(&mut w, "40m", DIAL_40M_FT8);
    }
}

// An already correct dial needs no command that could disturb reception.
// Proves: TC-005-013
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

// Without a band the shack has no target and must leave the operator's dial alone.
// Proves: TC-005-013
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
