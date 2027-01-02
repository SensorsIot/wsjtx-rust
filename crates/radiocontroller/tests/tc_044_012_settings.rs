//! TC-044-012: a value is changed only where it differs, and confirmed by its readback
//! ('CL-044-09').

mod common;

use common::radio::{Does, X};
use common::{Setup, World, A, DIAL_40M_FT8, STEP_MS};
use wsjt_rust_radiocontroller::{
    cat_link, keying_limits, HamlibExchange, RadioNotReady, SetTxPower,
};

const POWER: [X; 2] = [X::ReadOutputPower, X::SetOutputPower];

fn set_power(w: &mut World, power_pct: i64) {
    let band = "20m".into();
    w.rc.set_tx_power(SetTxPower { band, power_pct });
    w.pump();
}

#[track_caller]
fn until_power(w: &mut World, pct: i64) {
    w.until("the power read back", 3000, |w| {
        w.twin().actual_power_pct == Some(pct)
    });
}

// The OwnStation must confirm the selected power at the radio even at either end of the allowed
// range.
// Proves: TC-044-012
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

#[track_caller]
fn until_dial(w: &mut World, hz: f64) {
    w.until("the dial read back", 3000, |w| {
        w.slice(A).actual_dial_frequency_hz == Some(hz)
    });
}

/// The setting of the 40 m dial, up to its set command; the readings after it are still to come.
#[track_caller]
fn until_dial_set(w: &mut World) -> usize {
    let mark = w.mark();
    w.choose_band(A, "40m");
    w.until("the set", 2000, |w| w.count(mark, X::SetFrequency) == 1);
    w.mark()
}

/// The link has gone missing without a fault.
#[track_caller]
fn missing_without_a_fault(w: &World, mark: usize) {
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
}

// A lost readback must repeat the read alone so the shack does not change the dial twice.
// Proves: TC-044-012
#[test]
fn a_readback_without_an_answer_is_made_again_and_confirms_the_value_set_once() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    let set = until_dial_set(&mut w);
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    until_dial(&mut w, DIAL_40M_FT8);
    let (failed, end) = w.ends_of(set, X::ReadFrequency)[0].clone();
    assert!(end.is_err());
    let set_at = w.times_of(mark, X::SetFrequency)[0];
    assert!(failed - set_at >= keying_limits::SWITCH_MAX_MS);
    let again = w.times_of(set, X::ReadFrequency)[1] - failed;
    let settle = keying_limits::SWITCH_SETTLE_MS;
    assert!((settle..=settle + 3 * STEP_MS).contains(&again), "{again}");
    w.run_ms(2000);
    assert_eq!(w.count(mark, X::SetFrequency), 1);
    assert_eq!(w.kinds_of(mark, &[X::Close, X::Open]), []);
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.halt_causes(mark), []);
}

// Repeated missing readbacks must force reconnection before the shack relies on an unknown
// frequency.
// Proves: TC-044-012
#[test]
fn a_readback_without_an_answer_three_times_in_a_row_ends_the_link_and_is_no_fault() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    let set = until_dial_set(&mut w);
    w.radio.always(X::ReadFrequency, Does::NoAnswer);
    let last = cat_link::FAILED_READINGS as usize;
    w.until("the last failed readback", 10_000, |w| {
        let failed = w.ends_of(set, X::ReadFrequency).len();
        assert_eq!(w.link_missing(), failed == last, "{failed}");
        failed == last
    });
    assert_eq!(w.count(mark, X::SetFrequency), 1);
    missing_without_a_fault(&w, mark);
}
