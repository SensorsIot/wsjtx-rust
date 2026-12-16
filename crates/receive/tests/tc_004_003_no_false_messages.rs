//! TC-004-003: no decoded message that is not a transmission, the same decoded messages for the
//! same decoder runs, and the memory of decoding (CL-007-07, CL-007-08, CL-007-04).
//!
//! The messages allowed in the noise are those jt9 printed for the same period; the budgets and
//! the tolerances are read from the SysmlModel.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::child;
use common::corpus::{self, *};
use common::model::number;
use common::signal::*;
use wstx_receive::DecodedMessage;
use wstx_receive::OperatingMode::{self, Ft4, Ft8};

fn other(mode: OperatingMode) -> OperatingMode {
    match mode {
        Ft8 => Ft4,
        Ft4 => Ft8,
    }
}

/// Silence, a transmission of the other mode and one with a wrong CRC.
fn without_transmission(mode: OperatingMode) -> Vec<(&'static str, Vec<f32>)> {
    let amplitude = number("NoTransmissionCorpus", "signalAmplitude");
    let cq = signal(CQ, 1500.0).amplitude(amplitude);
    let mut other_mode = Mix::silence(period_samples(mode));
    other_mode.add(other(mode), 0, &cq);
    vec![
        ("silence", vec![0.0; period_samples(mode)]),
        ("other mode", other_mode.audio()),
        ("wrong CRC", clean_period(mode, &[cq.undecodable()])),
    ]
}

#[track_caller]
fn assert_no_false_message(mode: OperatingMode) {
    for (name, audio) in without_transmission(mode) {
        let messages = corpus::decode(mode, &audio, |_| ());
        assert_eq!(messages, [], "{name}");
    }

    let allowed = noise_reference(mode);
    let periods = noise_periods();
    let indices: Vec<usize> = (0..periods.len()).collect();
    let false_ones = on_all_processors(&indices, |n| {
        let messages = corpus::decode(mode, &periods[*n].audio(mode), |_| ());
        let jt9 = allowed.get(&label(*n)).cloned().unwrap_or_default();
        let texts = messages.into_iter().map(|m| m.content);
        let beyond: Vec<String> = texts.filter(|t| !jt9.contains(t)).collect();
        (*n, beyond)
    });
    let false_ones: Vec<_> = false_ones
        .into_iter()
        .filter(|(_, b)| !b.is_empty())
        .collect();
    assert!(
        false_ones.is_empty(),
        "beyond jt9: {false_ones:?}; the call of noise period n is {}",
        noise_call(mode, 0)
    );

    let periods = all_with_signals(mode);
    let given = on_all_processors(&periods, |p| corpus::decode(mode, &p.audio(mode), |_| ()));
    for (period, messages) in periods.iter().zip(given) {
        let sent: Vec<&String> = period.signals.iter().map(|s| &s.text).collect();
        let other: Vec<&DecodedMessage> = messages
            .iter()
            .filter(|m| !sent.contains(&&m.content))
            .collect();
        assert!(other.is_empty(), "{:?}: {other:?}", period.signals);
    }
}

// Proves: TC-004-003-N
#[test]
fn ft8_audio_without_the_transmission_gives_no_message_beyond_jt9s() {
    assert_no_false_message(Ft8);
}

// Factor: stationOperatingMode=ft4
// Proves: TC-004-003-N
#[test]
fn ft4_audio_without_the_transmission_gives_no_message_beyond_jt9s() {
    assert_no_false_message(Ft4);
}

fn decode_sample(mode: OperatingMode) -> Vec<String> {
    let name = sample_recording(mode);
    let messages = corpus::decode(mode, &recording_audio(mode, &name), as_jt9);
    assert!(!messages.is_empty(), "{name}");
    messages.iter().map(child::line_of).collect()
}

fn repeat_hz(mode: OperatingMode) -> f64 {
    let name = match mode {
        Ft8 => "ft8RepeatToleranceHz",
        Ft4 => "ft4RepeatToleranceHz",
    };
    number("Repeatability", name)
}

// Factor: base run, the same decoder runs twice; from the requirement
// Factor: stationOperatingMode=ft4, the same decoder runs twice; from the requirement
// Proves: TC-004-003-P
#[test]
fn same_decoder_runs_give_the_same_messages_in_the_same_order() {
    let dt_s = number("Repeatability", "dtToleranceS");
    for mode in [Ft8, Ft4] {
        let (first, second) = (decode_sample(mode), decode_sample(mode));
        child::assert_same(&first, &second, dt_s, repeat_hz(mode));
    }
}

const MIB: f64 = 1024.0 * 1024.0;

#[test]
#[ignore = "the child of memory_of_decoding_stays_within_the_budgets"]
fn decoding_child() {
    let mode = match child::value().as_deref() {
        Some("ft8") => Ft8,
        Some("ft4") => Ft4,
        other => panic!("{other:?}"),
    };
    let name = sample_recording(mode);
    let audio = recording_audio(mode, &name);
    let idle = child::of_this_process("PagedMemorySize64");
    let messages = corpus::decode(mode, &audio, as_jt9);
    assert!(!messages.is_empty());
    let peak = child::of_this_process("PeakPagedMemorySize64");
    child::report(&format!("{idle}|{peak}"));
}

// Factor: base run, the memory of decoding; from the requirement
// Factor: stationOperatingMode=ft4, the memory of decoding; from the requirement
// Proves: TC-004-003-E
#[test]
fn memory_of_decoding_stays_within_the_budgets() {
    let worker = number("DecodeBudgets", "workerMemoryMaxMiB");
    let delta = number("DecodeBudgets", "processDeltaMaxMiB");
    for mode in ["ft8", "ft4"] {
        let report = child::run("decoding_child", mode, false);
        let [line] = &report[..] else {
            panic!("{report:?}");
        };
        let (idle, peak) = line.split_once('|').unwrap();
        let (idle, peak): (f64, f64) = (idle.parse().unwrap(), peak.parse().unwrap());
        assert!(peak / MIB <= worker, "{mode}: peak {} MiB", peak / MIB);
        let grown = (peak - idle) / MIB;
        assert!(grown <= delta, "{mode}: grown {grown} MiB");
    }
}
