//! TC-000-017 'An SWR fault and a PC clock far off shown, and nothing sent meanwhile': its courses,
//! on the assembled program with TestFakes at the OutsideThings and the test's clock. What holds in
//! every course, `common::course` checks at each step.

use wsjt_rust_radiocontroller::LevelWarning;
use wsjt_rust_receive::coarse_rule;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shacktime::ShackTimeCondition;
use wsjt_rust_transmit::{tune_tone, TransmissionRefusal, TransmitterRefusal};
use wsjt_rust_ui::{OffReason, ShackValue, ShackValueName, StationValue, StationValueName};

use crate::common::course::{Course, Other};
use crate::common::program::{period_ms, RadioSetup, Start, TestProgram, STEP_MS};
use crate::common::TestFolder;

const CQ: &str = "CQ K1ABC FN42";

fn swr_fault_shown(program: &TestProgram) -> bool {
    match program.shack_value(ShackValueName::Warnings) {
        Some(ShackValue::Warnings(warnings)) => warnings.contains(&LevelWarning::SwrFault),
        other => panic!("warnings: {other:?}"),
    }
}

/// An SWR fault late in a transmission halts the transmitter too, and nothing is sent until a Tune
/// has run clean: else the radio's final stage works into a broken antenna.
// Proves: TC-000-017
#[test]
fn an_swr_fault_with_auto_on_ends_all_sending_until_a_tune_runs_clean() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    course.sets_auto(true);
    course.hears("CQ W9XYZ EN37");
    course.begins("W9XYZ K1ABC FN42");
    // Late in the transmission: the shack reads the SWR to its end.
    course.run(2700);
    course.swr_rises();
    assert_eq!(
        course.program.station_value(A, StationValueName::OffReason),
        Some(StationValue::OffReason(Some(OffReason::OffByEmergencyHalt)))
    );
    assert!(swr_fault_shown(&course.program));

    // The antenna is right again, he answers, and the operator calls CQ.
    course.program.cat.set(|c| c.swr = 1.1);
    course.hears("K1ABC W9XYZ -10");
    course.sends_nothing(1);
    course.starts_cq();
    course.run(2 * period_ms(OperatingMode::Ft4));
    let refusal = course
        .program
        .station_value(A, StationValueName::TransmitterRefusal);
    let lasts = StationValue::TransmitterRefusal(Some(TransmitterRefusal::SwrFaultLasts));
    assert_eq!(refusal, Some(lasts));
    course.halts_qso();
    assert!(swr_fault_shown(&course.program), "no Tune yet");

    let tune_max = tune_tone::LIMIT_SECONDS * 1000;
    course.tunes_until("the fault cleared", tune_max, |p| !swr_fault_shown(p));
    // The Tune ended late in an own period, where a CQ would go out at once with its end alone.
    course.run(period_ms(OperatingMode::Ft4) / 2);
    course.starts_cq();
    course.sends(CQ);
    course.halts_qso();
    assert!(!course.program.auto_on(A), "Auto stays off");
    course.ends();
}

fn time_condition(program: &TestProgram) -> ShackTimeCondition {
    match program.shack_value(ShackValueName::TimeCondition) {
        Some(ShackValue::TimeCondition(condition)) => condition,
        other => panic!("timeCondition: {other:?}"),
    }
}

/// Beyond how far off a station is decoded in FT4 (DecoderWindow::ft4BoundMs), and less than half a
/// period, so that the nearer way round is the right one ('CL-043-04').
const PC_CLOCK_BEHIND_MS: i64 = 2000;

// After the PC clock was far off, the operator's CQ goes out only once the page shows the shack time as
// synchronized again; otherwise it would stay held back, or go out at the wrong time.
// Proves: TC-000-017
#[test]
fn with_the_pc_clock_far_off_a_cq_waits_until_the_shack_time_is_synchronized() {
    const ONE: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const TWO: Other = Other::new("N5KO", "EM12", 1900.0);

    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    course.pc_clock_is_behind(PC_CLOCK_BEHIND_MS);
    let cqs = [ONE.cq(""), TWO.cq("")];
    let periods = coarse_rule::UNDECODED_PERIODS as i64 + 2;
    course.on_the_band_until(&cqs, "not synchronized on the page", periods, |p| {
        time_condition(p) == ShackTimeCondition::Unsynchronized
    });
    for cq in &cqs {
        let heard = course.program.heard(A, &cq.text);
        assert_eq!(heard, None, "no station is decoded");
    }

    course.starts_cq();
    course.run(2 * period_ms(OperatingMode::Ft4));
    let program = &course.program;
    assert_eq!(program.message_to_send(A).as_deref(), Some(CQ));
    assert_eq!(
        program.station_value(A, StationValueName::Refusal),
        Some(StationValue::Refusal(Some(
            TransmissionRefusal::ShackTimeNotSynchronized
        )))
    );
    assert_eq!(time_condition(program), ShackTimeCondition::Unsynchronized);

    course.hears_all(&cqs);
    course.run_until("synchronized on the page", 5 * STEP_MS, |p| {
        time_condition(p) == ShackTimeCondition::Synchronized
    });
    course.sends(CQ);
    course.halts_qso();
    course.ends();
}
