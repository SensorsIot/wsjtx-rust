//! TC-057-002: the same decoded messages on one and on several logical processors (CL-057-02).
//!
//! The decoder runs on one processor are made by a child process that Windows keeps on the first
//! one; the messages are compared as CL-007-08 says, with the tolerances read from the SysmlModel.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::child;
use common::corpus::{self, as_jt9, recording_audio, sample_recording};
use common::model::number;
use common::reference;
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};

fn name(mode: OperatingMode) -> &'static str {
    match mode {
        Ft8 => "ft8",
        Ft4 => "ft4",
    }
}

fn decode(mode: OperatingMode) -> Vec<String> {
    let audio = recording_audio(mode, &sample_recording(mode));
    let messages = corpus::decode(mode, &audio, as_jt9);
    messages.iter().map(child::line_of).collect()
}

#[test]
#[ignore = "the child of the tests of this file"]
fn one_processor_child() {
    let mode = match child::value().as_deref() {
        Some("ft8") => Ft8,
        Some("ft4") => Ft4,
        other => panic!("{other:?}"),
    };
    child::report(&child::of_this_process("ProcessorAffinity"));
    for line in decode(mode) {
        child::report(&line);
    }
}

/// The messages of the decoder runs made on the first logical processor alone.
#[track_caller]
fn on_one_processor(mode: OperatingMode) -> Vec<String> {
    let mut report = child::run("one_processor_child", name(mode), true);
    assert_eq!(report.remove(0), "1", "the child's processors");
    report
}

fn tolerance_hz(mode: OperatingMode) -> f64 {
    let name = match mode {
        Ft8 => "ft8RepeatToleranceHz",
        Ft4 => "ft4RepeatToleranceHz",
    };
    number("Repeatability", name)
}

// Proves: TC-057-002-P
#[test]
fn several_processors_give_the_messages_one_processor_gives() {
    let processors = std::thread::available_parallelism().map_or(1, usize::from);
    assert!(processors > 1, "this PC has {processors} logical processor");
    let dt_s = number("Repeatability", "dtToleranceS");
    for mode in [Ft8, Ft4] {
        let several = decode(mode);
        assert!(!several.is_empty(), "{mode:?}");
        child::assert_same(&several, &on_one_processor(mode), dt_s, tolerance_hz(mode));
    }
}

// Factor: oneProcessor=true
// Proves: TC-057-002-P
#[test]
fn one_processor_gives_the_messages_in_the_order_jt9_prints_them() {
    for mode in [Ft8, Ft4] {
        let file = format!("recordings/jt9/{}.txt", sample_recording(mode));
        let written: Vec<String> = reference::jt9(&file).into_iter().map(|e| e.text).collect();
        let given: Vec<String> = on_one_processor(mode)
            .iter()
            .map(|l| l.split('|').next().unwrap().to_string())
            .collect();
        let both = |texts: &[String], others: &[String]| -> Vec<String> {
            texts
                .iter()
                .filter(|t| others.contains(t))
                .cloned()
                .collect()
        };
        let in_both = both(&written, &given);
        assert!(in_both.len() * 2 > written.len(), "{mode:?}: {given:?}");
        assert_eq!(both(&given, &written), in_both, "{mode:?}");
    }
}
