//! TC-000-005 'The radio connected, lost and connected again': its course, on the assembled program
//! with TestFakes at the OutsideThings and the test's clock. What holds in every course,
//! `common::course` checks at each step. A key not confirmed is tested with the radio controller
//! (`tc_009_007_keying.rs`) and with Hamlib (`tc_009_019_exchanges.rs`).

use std::fs;

use wsjt_rust_radiocontroller::{link_times, radio_link_log, HaltCause, RadioNotReady};
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shack::UiChange;
use wsjt_rust_transmit::TransmitterRefusal;
use wsjt_rust_ui::{ShackValue, StationValue, StationValueName};

use crate::common::course::Course;
use crate::common::program::{period_ms, RadioSetup, Start, TestProgram, DIAL_20M_FT4, STEP_MS};
use crate::common::{wait_for, TestFolder};

const CQ: &str = "CQ K1ABC FN42";
/// Where the operator turns the dial of the radio.
const TURNED_HZ: f64 = 14_082_500.0;

/// The waits to the next attempt the page has shown, in order.
fn waits(program: &TestProgram) -> Vec<i64> {
    let shown = program.shown();
    let waits = shown.iter().filter_map(|change| match &**change {
        UiChange::ShackValue(ShackValue::RetryAfterMs(wait)) => *wait,
        _ => None,
    });
    waits.collect()
}

/// The OwnStation receives again on its dial, at the radio and on the page.
#[track_caller]
fn station_is_back(course: &Course) {
    let within = 10 * period_ms(OperatingMode::Ft4);
    course.run_until("the OwnStation back on its dial", within, |p| {
        p.slice_live(A)
            && p.receive_ready(A)
            && p.cat.get(|c| c.dial_hz) == DIAL_20M_FT4
            && p.dial_shown(A) == Some(DIAL_20M_FT4)
    });
}

/// The RadioLinkLog has one line for each exchange that has failed since the program's start, in
/// their order, and no other. It is written on a thread of its own, so its lines are waited for.
#[track_caller]
fn link_log_has_what_failed(program: &TestProgram) {
    let failed = program.cat.failures().into_iter();
    let expected: Vec<String> = failed.map(|line| line.text()).collect();
    let file = program.data_directory.join("Logs");
    let file = file.join(radio_link_log::FILE_NAME);
    let text = wait_for("a line for each failed exchange", || {
        let text = fs::read_to_string(&file).unwrap_or_default();
        (text.matches('\n').count() >= expected.len()).then_some(text)
    });
    assert_eq!(text.lines().collect::<Vec<_>>(), expected);
}

/// A radio whose sound or CAT link is lost on the air must not stay keyed, nothing goes out until what
/// is missing is back, and the page names what is missing: else the radio transmits without a signal,
/// or the operator looks for the fault in the wrong place.
// Proves: TC-000-005
#[test]
fn the_audio_then_the_cat_link_lost_on_the_air_end_the_tone_and_only_the_second_is_a_fault() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    let own_period = 2 * period_ms(OperatingMode::Ft4);

    course.starts_cq();
    course.begins(CQ);
    course.run(1000);
    course.audio_goes();
    course.run(own_period);
    assert_eq!(course.program.halt_cause(A), None, "released: no halt");
    // With the output alone missing, the CQ still to send waits: the course checks that none goes
    // out.
    course.input_comes_back();
    course.run_until("the output alone missing on the page", own_period, |p| {
        p.radio_not_ready() == [RadioNotReady::AudioOutputMissing]
    });
    course.run(own_period);
    course.audio_comes_back();
    station_is_back(&course);
    course.run_until("the transmitter ready", own_period, |p| {
        p.radio_not_ready().is_empty()
    });
    course.sends(CQ);
    course.halts_qso();
    course.hears("CQ W9XYZ EN37");

    course.starts_cq();
    course.begins(CQ);
    course.run(1000);
    let shown_before = waits(&course.program).len();
    let failed_before = course.program.cat.failures().len();
    course.cat_link_goes();
    course.fault_halts(HaltCause::RadioError, own_period);
    let reasons = course.program.radio_not_ready();
    assert!(reasons.contains(&RadioNotReady::KeyNotConfirmed));
    assert!(course.program.keyed(), "no release reaches the radio");
    course.program.cat.set(|c| c.dial_hz = TURNED_HZ);
    course.run_until("a second wait shown", own_period, |p| {
        waits(p).len() >= shown_before + 2
    });
    let first = link_times::FIRST_RETRY_SECONDS * 1000;
    let shown = waits(&course.program);
    assert_eq!(shown[shown_before..][..2], [first, 2 * first]);
    course.starts_cq();
    course.run(own_period);
    let refusal = course
        .program
        .station_value(A, StationValueName::TransmitterRefusal);
    let not_ready = StationValue::TransmitterRefusal(Some(TransmitterRefusal::RadioNotReady));
    assert_eq!(refusal, Some(not_ready.clone()));
    assert_eq!(course.program.cat.get(|c| c.dial_hz), TURNED_HZ);

    course.cat_link_comes_back();
    course.run_until("the radio released", 5 * STEP_MS, |p| !p.keyed());
    station_is_back(&course);
    let failed = course.program.cat.failures().len();
    assert!(failed > failed_before, "exchanges failed by the loss");
    link_log_has_what_failed(&course.program);
    // The OwnStation receives, and the fault holds back the CQ still to send.
    course.hears("CQ N5KO EM12");
    course.run(own_period);
    let left = course.program.radio_not_ready();
    assert_eq!(left, [RadioNotReady::KeyNotConfirmed]);
    course.halts_qso();
    course.tunes_until("the fault cleared", 5000, |p| {
        p.radio_not_ready().is_empty()
    });

    course.starts_cq();
    course.sends(CQ);
    assert_eq!(course.program.halt_cause(A), None, "the cause cleared");
    let keying = course.program.cat.keyings().pop().expect("keyed");
    assert_eq!(keying.dial_hz, DIAL_20M_FT4);
    course.halts_qso();
    course.ends();
}
