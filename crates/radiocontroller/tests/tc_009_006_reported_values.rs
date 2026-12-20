//! TC-009-006: each twin reports only what the radio has reported ('CL-008-05').

mod common;

use common::{Event, Setup, World, A, DIAL_40M_FT8, STEP_MS};
use wstx_radiocontroller::{
    keying_limits, HamlibAnswer, HamlibExchange, RadioMode, RadioNotReady, SessionEnd,
};

/// What the radio has reported since the last Open of its link.
#[derive(Debug, Default, PartialEq)]
struct Reported {
    dial_hz: Option<f64>,
    radio_mode: Option<RadioMode>,
    split: Option<bool>,
    transmitting: Option<bool>,
    vox: Option<bool>,
    power_pct: Option<i64>,
}

fn reported(w: &World) -> Reported {
    let mut now = Reported::default();
    w.since(0, |_, e| match e {
        Event::ExchangeEnd(exchange, Ok(answer)) => Some((exchange.clone(), answer.clone())),
        _ => None,
    })
    .into_iter()
    .for_each(|(exchange, answer)| match (exchange, answer) {
        (HamlibExchange::Open { .. }, _) => now = Reported::default(),
        (HamlibExchange::ReadFrequency, HamlibAnswer::Frequency(hz)) => now.dial_hz = Some(hz),
        (_, HamlibAnswer::RadioMode(mode)) => now.radio_mode = Some(mode),
        (HamlibExchange::ReadSplit, HamlibAnswer::Switch(on)) => now.split = Some(on),
        (HamlibExchange::ReadTransmitting, HamlibAnswer::Switch(on)) => now.transmitting = Some(on),
        (HamlibExchange::ReadVox, HamlibAnswer::Switch(on)) => now.vox = Some(on),
        (HamlibExchange::ReadOutputPower, HamlibAnswer::Level(level)) => {
            now.power_pct = Some((level * 100.0).round() as i64);
        }
        _ => {}
    });
    now
}

fn shown(w: &World) -> Reported {
    let (slice, twin) = (w.slice(A), w.twin());
    Reported {
        dial_hz: slice.actual_dial_frequency_hz,
        radio_mode: slice.actual_radio_mode,
        split: slice.actual_split,
        transmitting: twin.transmitting,
        vox: twin.actual_vox,
        power_pct: twin.actual_power_pct,
    }
}

// Proves: TC-009-006-P
#[test]
fn a_new_link_starts_with_the_dial_alone_and_each_report_adds_its_own_value() {
    let mut w = World::new(Setup::cat().with(|s| s.remember_tx_level = true));
    w.settings.kept_tx_powers = vec![common::power("20m", 100)];
    let settings = w.settings.clone();
    w.change(|s| *s = settings);
    // Each exchange outlasts a step, so that a step sees at most one answer.
    w.radio.set(|r| r.exchange_ms = 3 * STEP_MS);
    w.in_service();
    w.until("the link", 10_000, |w| shown(w).dial_hz.is_some());
    let at_first = Reported {
        dial_hz: shown(&w).dial_hz,
        ..Reported::default()
    };
    assert_eq!(
        reported(&w),
        at_first,
        "the dial is the link's first report"
    );
    assert_eq!(shown(&w), at_first);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    for _ in 0..200 {
        w.step();
        assert_eq!(shown(&w), reported(&w));
    }
    assert!(shown(&w).radio_mode.is_some() && shown(&w).vox.is_some());
}

// Factor: reportEvent=settingBegun
// Proves: TC-009-006-P
#[test]
fn a_setting_the_radio_takes_is_not_its_report() {
    let mut w = World::linked(Setup::cat());
    w.choose_band(A, "40m");
    for _ in 0..50 {
        assert_eq!(shown(&w).dial_hz, reported(&w).dial_hz);
        let slice = w.slice(A);
        assert_eq!(slice.desired_dial_frequency_hz, Some(DIAL_40M_FT8));
        w.step();
    }
    assert_eq!(shown(&w).dial_hz, Some(DIAL_40M_FT8));
}

// Factor: reportEvent=settingBegun
// Proves: TC-009-006-P
#[test]
fn a_key_the_radio_takes_is_not_its_report() {
    let mut w = World::linked(Setup::cat());
    w.send(A);
    w.until("the key taken", 32_000, |w| w.radio.transmitting());
    while reported(&w).transmitting == Some(false) {
        assert_eq!(shown(&w).transmitting, Some(false));
        w.step();
    }
    assert_eq!(shown(&w).transmitting, Some(true));
    w.run_ms(keying_limits::SWITCH_MAX_MS);
    assert_eq!(shown(&w), reported(&w));
}

// Proves: TC-009-006-E
#[test]
fn the_next_link_starts_anew() {
    let mut w = World::linked(Setup::flex(1));
    assert!(w.slice(A).actual_radio_mode.is_some());
    assert_eq!(w.twin().transmitting, Some(false));
    w.flex.ends(SessionEnd::TransportLost);
    w.until("the next link", 5000, |w| {
        w.twin().transmitting.is_none() && w.audio_ready(A)
    });
    w.until_ready();
    assert_eq!(w.twin().transmitting, Some(false));
}
