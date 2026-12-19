//! TC-044-012: a value is changed only where it differs, and confirmed by its readback
//! ('CL-044-09').

mod common;

use common::radio::{Does, LSB, X};
use common::{power, Setup, World, A, DIAL_20M_FT8, DIAL_40M_FT8};
use wstx_radiocontroller::{
    keying_limits, ExchangeFailure, HaltCause, HamlibAnswer, HamlibExchange, RadioNotReady,
    SetTxPower,
};

const REJECTED: Does = Does::Fails(ExchangeFailure::Rejected);
const POWER: [X; 2] = [X::ReadOutputPower, X::SetOutputPower];

fn set_power(w: &mut World, power_pct: i64) {
    let band = "20m".into();
    w.rc.set_tx_power(SetTxPower { band, power_pct });
    w.pump();
}

#[track_caller]
fn until_dial(w: &mut World, hz: f64) {
    w.until("the dial read back", 3000, |w| {
        w.slice(A).actual_dial_frequency_hz == Some(hz)
    });
}

#[track_caller]
fn until_power(w: &mut World, pct: i64) {
    w.until("the power read back", 3000, |w| {
        w.twin().actual_power_pct == Some(pct)
    });
}

/// The fault of a value that cannot be set back began once, and the link is there.
#[track_caller]
fn not_set_back(w: &World, mark: usize) {
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioDiffers]);
    assert_eq!(w.rc.retry_after_ms(), None);
    assert!(!w.not_ready().contains(&RadioNotReady::LinkMissing));
}

// Proves: TC-044-012-P
#[test]
fn a_dial_that_differs_is_read_set_and_read_back() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    w.choose_band(A, "40m");
    until_dial(&mut w, DIAL_40M_FT8);
    w.run_ms(50);
    let exchanges = w.exchanges(mark);
    let set = HamlibExchange::SetFrequency(DIAL_40M_FT8);
    let at = exchanges.iter().position(|e| *e == set).expect("the set");
    assert_eq!(w.count(mark, X::SetFrequency), 1);
    assert_eq!(w.count(mark, X::SetRadioMode), 0);
    assert!(exchanges[..at].contains(&HamlibExchange::ReadFrequency));
    assert_eq!(exchanges[at + 1], HamlibExchange::ReadFrequency);
    let end = &exchanges[at + 2..];
    assert!(end.contains(&HamlibExchange::ReadRadioMode), "{end:?}");
    assert!(end.contains(&HamlibExchange::ReadFrequency), "{end:?}");
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: differs=false
// Proves: TC-044-012-P
#[test]
fn a_value_that_is_the_desired_one_is_not_set() {
    let mut w = World::linked(Setup::cat());
    w.radio.set(|r| r.dial_hz = DIAL_40M_FT8);
    let mark = w.mark();
    w.choose_band(A, "40m");
    until_dial(&mut w, DIAL_40M_FT8);
    w.run_ms(1000);
    assert_eq!(w.count(mark, X::SetFrequency), 0);
    assert!(!w.slice(A).value_not_set_back);
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-P
#[test]
fn the_output_power_is_read_set_and_read_back() {
    let mut w = World::linked(Setup::cat());
    for pct in [50, 1, 100] {
        let mark = w.mark();
        set_power(&mut w, pct);
        until_power(&mut w, pct);
        w.run_ms(50);
        let course = w.kinds_of(mark, &POWER);
        let read = X::ReadOutputPower;
        assert_eq!(course, [read, X::SetOutputPower, read], "{pct}");
        let set = HamlibExchange::SetOutputPower(pct as f64 / 100.0);
        assert!(w.exchanges(mark).contains(&set), "{pct}");
        assert_eq!(w.halt_causes(mark), []);
    }
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-E
#[test]
fn a_power_that_rounds_to_the_desired_one_confirms_it() {
    let mut w = World::linked(Setup::cat());
    w.radio
        .once(X::ReadOutputPower, Does::Says(HamlibAnswer::Level(1.0)));
    w.radio
        .once(X::ReadOutputPower, Does::Says(HamlibAnswer::Level(0.5019)));
    let mark = w.mark();
    set_power(&mut w, 50);
    until_power(&mut w, 50);
    w.run_ms(keying_limits::SWITCH_MAX_MS + 500);
    assert_eq!(w.count(mark, X::SetOutputPower), 1);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: readback=showsDesiredLater
// Proves: TC-044-012-P
#[test]
fn a_readback_that_shows_it_later_confirms_it() {
    let mut w = World::linked(Setup::cat());
    let later = keying_limits::SWITCH_SETTLE_MS / 2;
    w.radio.once(X::SetFrequency, Does::ShowsAfter(later));
    let mark = w.mark();
    w.choose_band(A, "40m");
    w.until("the set", 2000, |w| w.count(mark, X::SetFrequency) == 1);
    let set = w.mark();
    until_dial(&mut w, DIAL_40M_FT8);
    w.run_ms(50);
    let readbacks = w.times_of(set, X::ReadFrequency);
    let wait = readbacks[1] - readbacks[0];
    assert!(wait >= keying_limits::SWITCH_SETTLE_MS, "{wait}");
    assert_eq!(w.count(mark, X::SetFrequency), 1);
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: changedValue=outputPower readback=unavailable
// Proves: TC-044-012-P
#[test]
fn a_value_that_cannot_be_read_is_set_at_the_link_and_at_each_new_desired_value_only() {
    let mut w = World::new(Setup::cat().with(|s| {
        s.remember_tx_level = true;
        s.kept_tx_powers = vec![power("20m", 50)];
    }));
    let unavailable = Does::Fails(ExchangeFailure::Unavailable);
    w.radio.always(X::ReadOutputPower, unavailable);
    let mark = w.mark();
    w.link();
    w.run_ms(40_000);
    let sets = |w: &World| {
        let mut all = w.exchanges(mark);
        all.retain(|e| matches!(e, HamlibExchange::SetOutputPower(_)));
        all
    };
    assert_eq!(sets(&w), [HamlibExchange::SetOutputPower(0.5)]);
    set_power(&mut w, 60);
    w.run_ms(40_000);
    let both = [0.5, 0.6].map(HamlibExchange::SetOutputPower);
    assert_eq!(sets(&w), both);
    assert!(w.count(mark, X::ReadOutputPower) <= 1);
    assert_eq!(w.twin().actual_power_pct, None);
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-N
#[test]
fn a_refused_reading_ends_the_setting_also_where_the_value_is_the_desired_one() {
    for pct in [50, 100] {
        let mut w = World::linked(Setup::cat());
        w.radio.once(X::ReadOutputPower, REJECTED);
        let mark = w.mark();
        set_power(&mut w, pct);
        w.run_ms(3000);
        assert_eq!(w.count(mark, X::SetOutputPower), 0, "{pct}");
        assert!(w.not_ready().contains(&RadioNotReady::ValueNotSetBack));
        not_set_back(&w, mark);
    }
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-N
#[test]
fn a_refused_set_ends_the_setting() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::SetOutputPower, REJECTED);
    let mark = w.mark();
    set_power(&mut w, 50);
    w.run_ms(3000);
    let course = w.kinds_of(mark, &POWER);
    assert_eq!(course, [X::ReadOutputPower, X::SetOutputPower]);
    assert!(w.not_ready().contains(&RadioNotReady::ValueNotSetBack));
    not_set_back(&w, mark);
}

// Proves: TC-044-012-N
#[test]
fn a_readback_that_stays_wrong_ends_the_setting_after_its_time_and_not_before() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::SetFrequency, Does::TakesOnly);
    let mark = w.mark();
    w.choose_band(A, "40m");
    w.until("the fault", 5000, |w| w.slice(A).value_not_set_back);
    let set = w.times_of(mark, X::SetFrequency);
    let gone = w.clock.passed_ms() - set[0];
    let due = keying_limits::SWITCH_MAX_MS;
    assert!((due..due + 200).contains(&gone), "{gone}");
    assert_eq!(set.len(), 1);
    let slice = w.slice(A);
    assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_20M_FT8));
    not_set_back(&w, mark);
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-N
#[test]
fn a_readback_refused_or_not_answered_ends_the_link_and_is_no_fault() {
    for end in [REJECTED, Does::NoAnswer] {
        let mut w = World::linked(Setup::cat());
        w.radio.once(X::ReadOutputPower, Does::AnswersAfter(5));
        w.radio.once(X::ReadOutputPower, end.clone());
        let mark = w.mark();
        set_power(&mut w, 50);
        w.until("the link missing", 3000, |w| {
            w.rc.retry_after_ms().is_some()
        });
        assert_eq!(w.count(mark, X::SetOutputPower), 1, "{end:?}");
        assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing], "{end:?}");
        assert_eq!(w.halt_causes(mark), [], "{end:?}");
    }
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-E
#[test]
fn while_the_radio_transmits_nothing_is_set_before_the_confirmed_release() {
    let mut w = World::linked(Setup::cat());
    w.on_the_air(A);
    let mark = w.mark();
    set_power(&mut w, 40);
    w.until("the set", 20_000, |w| w.count(mark, X::SetOutputPower) == 1);
    let set = w.times_of(mark, X::SetOutputPower)[0];
    let release = w.times_of(mark, X::Release)[0];
    let confirmed = w
        .times_of(mark, X::ReadTransmitting)
        .into_iter()
        .find(|at| *at > release);
    assert!(confirmed.expect("the reading of the release") < set);
    until_power(&mut w, 40);
}

// Proves: TC-044-012-E
#[test]
fn a_radio_mode_lost_in_the_setting_of_the_dial_is_seen_at_its_end() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    w.choose_band(A, "40m");
    w.until("the set", 2000, |w| w.count(mark, X::SetFrequency) == 1);
    w.step();
    w.radio.set(|r| r.radio_mode = LSB);
    w.until("the fault", 3000, |w| w.slice(A).value_not_set_back);
    assert_eq!(w.slice(A).actual_radio_mode, Some(LSB));
    assert_eq!(w.count(mark, X::SetRadioMode), 0, "nothing is set twice");
    not_set_back(&w, mark);
}
