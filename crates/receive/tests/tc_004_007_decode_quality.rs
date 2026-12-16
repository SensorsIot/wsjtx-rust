//! TC-004-007: the decode quality on the corpus of DecodeQuality (CL-007-06).
//!
//! The messages expected are the texts transmitted, with their true DT, frequency and SNR, and for
//! the recorded periods what the baseline's own programs gave for them. The shares and the
//! tolerances are read from the SysmlModel.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::corpus::{self, *};
use common::model::quality;
use common::reference::{self, Expected};
use common::signal::{wav_audio, Signal};
use wstx_receive::DecodedMessage;
use wstx_receive::OperatingMode::{self, Ft4, Ft8};

fn decoded(mode: OperatingMode, periods: &[Period]) -> Vec<Vec<DecodedMessage>> {
    on_all_processors(periods, |p| corpus::decode(mode, &p.audio(mode), |_| ()))
}

fn pct(part: usize, whole: usize) -> f64 {
    assert!(whole > 0);
    part as f64 * 100.0 / whole as f64
}

/// The share of the signals that fulfil this, among them a decoded message of their text.
fn share(
    periods: &[Period],
    decoded: &[Vec<DecodedMessage>],
    which: impl Fn(&Period, &Signal) -> bool,
    holds: impl Fn(&Signal, &DecodedMessage) -> bool,
) -> f64 {
    let (mut part, mut whole) = (0, 0);
    for (period, messages) in periods.iter().zip(decoded) {
        for signal in period.signals.iter().filter(|s| which(period, s)) {
            whole += 1;
            let found = messages.iter().find(|m| m.content == signal.text);
            part += usize::from(found.is_some_and(|m| holds(signal, m)));
        }
    }
    pct(part, whole)
}

#[track_caller]
fn assert_levels(mode: OperatingMode) {
    let strong = level(of_mode(mode, "{mode}StrongSnrDb"), 10_000);
    let given = share(
        &strong,
        &decoded(mode, &strong),
        |_, _| true,
        |s, m| (f64::from(m.snr_db) - s.snr_db).abs() <= quality("strongAwgnSnrToleranceDb"),
    );
    assert!(given >= quality("strongDecodedPct"), "strong: {given} %");
    let weak = level(of_mode(mode, "{mode}WeakSnrDb"), 11_000);
    let given = share(&weak, &decoded(mode, &weak), |_, _| true, |_, _| true);
    assert!(given >= quality("weakDecodedPct"), "weak: {given} %");
}

#[track_caller]
fn assert_pairs(mode: OperatingMode) {
    let overlap = pairs(mode, 2.0, 0.0, 12_000);
    let messages = decoded(mode, &overlap);
    for n in 0..2 {
        let which = |p: &Period, s: &Signal| p.signals[n].text == s.text;
        let given = share(&overlap, &messages, which, |_, _| true);
        assert!(
            given >= quality("overlapDecodedPct"),
            "signal {n} of two spacings: {given} %"
        );
    }
    let near = pairs(mode, 1.0, quality("oneSpacingDifferenceDb"), 13_000);
    let messages = decoded(mode, &near);
    for (name, strong) in [
        ("oneSpacingStrongDecodedPct", true),
        ("oneSpacingWeakDecodedPct", false),
    ] {
        let which = |_: &Period, s: &Signal| (s.snr_db == quality("pairSnrDb")) == strong;
        let given = share(&near, &messages, which, |_, _| true);
        assert!(given >= quality(name), "{name}: {given} %");
    }
}

#[track_caller]
fn assert_accuracy(mode: OperatingMode) {
    let periods = accuracy();
    for (period, messages) in periods.iter().zip(decoded(mode, &periods)) {
        let signal = &period.signals[0];
        let found = messages.iter().find(|m| m.content == signal.text);
        let m = found.unwrap_or_else(|| panic!("{signal:?} is decoded"));
        let dt = (m.dt_s - signal.dt).abs();
        assert!(
            dt <= of_mode(mode, "{mode}DTToleranceS"),
            "{signal:?}: {m:?}"
        );
        let hz = (m.frequency_hz - signal.hz).abs();
        assert!(
            hz <= of_mode(mode, "{mode}FrequencyToleranceHz"),
            "{signal:?}: {m:?}"
        );
    }
}

/// The share of the references' messages decoded in the recorded periods.
#[track_caller]
fn assert_recordings(mode: OperatingMode, names: &[String], enable_ap: bool) {
    let found = on_all_processors(names, |name| {
        // AP off changes nothing in FT4: the reference is the same.
        let expected = if enable_ap || mode == Ft4 {
            reference::jt9(&format!("recordings/jt9/{name}.txt"))
        } else {
            reference::codec(&format!("recordings/codec-ap-off/{name}.jsonl"))
        };
        let samples = wav_audio(&reference::recording(name)).len();
        let expected: Vec<Expected> = expected
            .into_iter()
            .filter(|e| counts(mode, samples, e))
            .collect();
        let messages = corpus::decode(mode, &recording_audio(mode, name), |w| {
            as_jt9(w);
            w.enable_ap = enable_ap;
        });
        let missing: Vec<Expected> = expected
            .iter()
            .filter(|e| !messages.iter().any(|m| matches(e, m)))
            .cloned()
            .collect();
        (expected.len(), missing)
    });
    let whole: usize = found.iter().map(|(n, _)| n).sum();
    let missing: Vec<&Expected> = found.iter().flat_map(|(_, m)| m).collect();
    let given = pct(whole - missing.len(), whole);
    assert!(given >= quality("jt9MatchedPct"), "{given} %: {missing:?}");
}

/// The FT8 recordings.
fn ft8_recordings() -> Vec<String> {
    let sample = sample_recording(Ft4);
    let mut names = reference::recorded("recordings/jt9");
    names.retain(|n| *n != sample);
    assert_eq!(names.len(), 23, "the recordings CL-007-06 names");
    names
}

// Proves: TC-004-007-P
#[test]
fn ft8_signals_and_recordings_are_decoded_in_the_shares_promised() {
    assert_levels(Ft8);
    assert_pairs(Ft8);
    assert_accuracy(Ft8);
    assert_recordings(Ft8, &ft8_recordings(), true);
}

// Factor: stationOperatingMode=ft4
// Proves: TC-004-007-P
#[test]
fn ft4_signals_and_recording_are_decoded_in_the_shares_promised() {
    assert_levels(Ft4);
    assert_pairs(Ft4);
    assert_accuracy(Ft4);
    assert_recordings(Ft4, &[sample_recording(Ft4)], true);
}

// Factor: enableAPOn=false
// Factor: enableAPOn=false, stationOperatingMode=ft4; from the requirement
// Proves: TC-004-007-P
#[test]
fn recordings_are_decoded_in_the_share_promised_with_enable_ap_off() {
    assert_recordings(Ft8, &ft8_recordings(), false);
    assert_recordings(Ft4, &[sample_recording(Ft4)], false);
}
