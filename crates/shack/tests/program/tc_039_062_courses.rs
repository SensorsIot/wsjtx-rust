//! TC-039-062 'Auto works the top line, one QSO after another': its courses, on the assembled
//! program with TestFakes at the OutsideThings and the test's clock. What holds in every course,
//! `common::course` checks at each step.

use wsjt_rust_qso::{LeaveCount, LeaveReason, Leaving};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{
    Activity, DXCCEntityEntry, DXCCEntityEntryKind, LeaveMode, OperatingMode, SettingChange,
};
use wsjt_rust_ui::{StationValue, StationValueName};

use crate::common::adif::field;
use crate::common::course::{contest_with_serial, rst_for, Course, Other};
use crate::common::program::{period_ms, taken, RadioSetup, Start};
use crate::common::signal::Signal;
use crate::common::TestFolder;

pub fn started(folder: &TestFolder) -> Course {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    Course::start(&start, OperatingMode::Ft4)
}

/// Auto calls this station on his CQ, he answers at once, and the QSO is logged; `also` is on the
/// band in both periods in which he sends.
#[track_caller]
pub fn works(course: &mut Course, other: &Other, also: &[Signal]) {
    works_on(course, other, &other.cq(""), also);
}

/// The same on this CQ of his.
#[track_caller]
fn works_on(course: &mut Course, other: &Other, cq: &Signal, also: &[Signal]) {
    let call = other.callsign;
    let report = course.report_for(&cq.text);
    course.sends(&format!("{call} K1ABC FN42"));
    course.hears_all(&with(other.says("-10"), also));
    course.sends(&format!("{call} K1ABC R{report}"));
    course.hears_all(&with(other.says("RR73"), also));
    course.logs(call);
    course.sends(&format!("{call} K1ABC 73"));
}

/// The rest of a QSO whose other station has called the shack, from the report on.
#[track_caller]
pub fn works_caller(course: &mut Course, other: &Other, also: &[Signal]) {
    let call = other.callsign;
    let report = course.report_for(&other.calls().text);
    course.sends(&format!("{call} K1ABC {report}"));
    course.hears_all(&with(other.says("R-10"), also));
    course.logs(call);
    course.sends(&format!("{call} K1ABC RR73"));
}

pub fn with(first: Signal, also: &[Signal]) -> Vec<Signal> {
    let mut signals = vec![first];
    signals.extend_from_slice(also);
    signals
}

// Auto must take everyone who asks for us, a CQ for our own continent among them, and never answer
// a CQ meant for another continent.
// Proves: TC-039-062
#[test]
fn auto_works_the_wanted_station_then_the_others_by_distance_and_calls_cq_when_nobody_is_left() {
    const WANTED: Other = Other::new("W3ABC", "FM19", 700.0);
    const NEAR: Other = Other::new("W9XYZ", "EN37", 1200.0);
    /// His CQ is for North America, the shack's own continent.
    const FAR: Other = Other {
        snr_db: -11.0,
        ..Other::new("K6ABC", "CM87", 2300.0)
    };
    /// The farthest of all, whose CQ is for Europe.
    const NOT_FOR_US: Other = Other::new("JA1ABC", "PM95", 1700.0);
    const ANSWERS: Other = Other::new("N5KO", "EM12", 1200.0);
    /// The operator's Tx offset, clear of every station heard.
    const OPERATORS_HZ: f64 = 2000.0;

    let folder = TestFolder::new();
    let mut course = started(&folder);
    let answer = course.program.save(vec![SettingChange::HoldTx(true)]);
    assert!(taken(&answer), "Hold Tx: {answer:?}");
    let answer = course.program.set_tx_offset(A, OPERATORS_HZ);
    assert!(taken(&answer), "the Tx offset: {answer:?}");
    course.program.strategy_changed(A, |strategy| {
        strategy.auto_keys.cq_when_idle = true;
        strategy.auto_keys.cq_wait_periods = 4;
    });
    course.program.wants(WANTED.callsign);
    course.sets_auto(true);

    let not_for_us = NOT_FOR_US.cq("EU ");
    let for_our_continent = FAR.cq("NA ");
    let others = [NEAR.cq(""), for_our_continent.clone(), not_for_us.clone()];
    course.hears_all(&with(WANTED.cq(""), &others));
    let number = |cq: &Signal| {
        let heard = course.program.heard(A, &cq.text).expect("heard");
        heard.message_number
    };
    let last = number(&for_our_continent);
    for other in [&WANTED, &NEAR] {
        assert!(number(&other.cq("")) < last, "{FAR:?} decoded last");
    }
    works(&mut course, &WANTED, &others);
    course.hears_all(&others);
    let left = [NEAR.cq(""), not_for_us.clone()];
    works_on(&mut course, &FAR, &for_our_continent, &left);
    course.hears_all(&left);
    works(&mut course, &NEAR, std::slice::from_ref(&not_for_us));
    for sent in course.program.sent_items(A) {
        assert_eq!(sent.frequency_hz, OPERATORS_HZ, "with Hold Tx: {sent:?}");
    }

    course.hears_all(&[not_for_us]);
    let cq = "CQ K1ABC FN42";
    let within = 10 * period_ms(OperatingMode::Ft4);
    course.run_until("Auto's CQ", within, |p| {
        p.message_to_send(A).as_deref() == Some(cq)
    });
    course.sends(cq);
    course.hears_all(&[ANSWERS.calls()]);
    works_caller(&mut course, &ANSWERS, &[]);
    course.sets_auto(false);
    course.ends();
}

// Proves: TC-039-062
#[test]
fn a_caller_comes_first_also_before_a_station_that_does_not_answer_who_is_else_given_up() {
    const ANSWERS: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const CALLER: Other = Other::new("DL1XYZ", "JN58", 700.0);
    /// Farther than the caller, and does not answer.
    const SILENT: Other = Other::new("JA1ABC", "PM95", 1700.0);
    /// Of the excluded DXCCEntity as the caller is, and calls CQ.
    const EXCLUDED: Other = Other::new("DK5AB", "JO62", 2300.0);
    /// Does not answer either.
    const SILENT_TOO: Other = Other::new("VK3ABC", "QF22", 1200.0);
    const CALLS_MEANWHILE: Other = Other::new("G4ABC", "IO91", 700.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.program.strategy_changed(A, |strategy| {
        let germany = DXCCEntityEntry {
            kind: DXCCEntityEntryKind::DxccEntity,
            value: "Fed. Rep. of Germany".into(),
            bands: None,
        };
        strategy.ranking_keys.dxcc_entities.excluded.push(germany);
    });
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    assert!(!keys.cq_when_idle);
    course.sets_auto(true);

    let excluded = EXCLUDED.cq("");
    course.hears_all(&[ANSWERS.cq(""), excluded.clone()]);
    let on_the_band = [CALLER.calls(), SILENT.cq(""), excluded.clone()];
    works(&mut course, &ANSWERS, &on_the_band);
    course.hears_all(&on_the_band);
    let silent = [SILENT.cq(""), excluded.clone()];
    works_caller(&mut course, &CALLER, &silent);

    for _ in 0..keys.leave_calls.expect("leaveCalls") {
        course.hears_all(&silent);
        course.sends("JA1ABC K1ABC FN42");
    }
    course.hears_all(&silent);
    course.sends_nothing(1);
    given_up(&course, &SILENT);
    course.hears_all(&silent);
    course.sends_nothing(1);

    course.hears_all(&[SILENT.calls(), excluded.clone()]);
    works_caller(&mut course, &SILENT, std::slice::from_ref(&excluded));

    let silent_too = [SILENT_TOO.cq(""), excluded.clone()];
    course.hears_all(&silent_too);
    course.sends("VK3ABC K1ABC FN42");
    course.hears_all(&with(CALLS_MEANWHILE.calls(), &silent_too));
    works_caller(
        &mut course,
        &CALLS_MEANWHILE,
        std::slice::from_ref(&excluded),
    );
    course.hears_all(&[excluded]);
    course.ends();
}

/// The controls name this station as given up after its unanswered calls.
#[track_caller]
pub fn given_up(course: &Course, other: &Other) {
    let left = Leaving {
        other_callsign: other.callsign.into(),
        leave_reason: LeaveReason::Repetitions,
    };
    assert_eq!(
        course.program.station_value(A, StationValueName::Left),
        Some(StationValue::Left(Some(left)))
    );
}

// A contest log with a serial used twice or left out costs the operator points.
// Proves: TC-039-062
#[test]
fn in_a_contest_auto_works_the_caller_then_the_new_multiplier_and_the_serial_goes_up() {
    const CALLER: Other = Other::new("W6ABC", "CM87", 700.0);
    const NEW_MULTIPLIER: Other = Other::new("N5KO", "EM12", 1200.0);
    /// Farther, so of more points, but in the caller's field.
    const MORE_POINTS: Other = Other::new("K6XYZ", "CM95", 1700.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    let program = &course.program;
    let answer = program.set_special_activity(A, Activity::None, Some("DX"));
    assert!(taken(&answer), "the QSO exchange: {answer:?}");
    program.contest_selected(A, contest_with_serial());
    course.sets_auto(true);

    let cqs = [NEW_MULTIPLIER.cq("RU "), MORE_POINTS.cq("RU ")];
    let mut rsts = Vec::new();
    // He calls again: the report goes again, and the contest serial with it is the same.
    for _ in 0..2 {
        course.hears_all(&with(CALLER.calls(), &cqs));
        let rst = rst_for(&course, &CALLER.calls().text);
        course.sends(&format!("W6ABC K1ABC {rst} 0001"));
        rsts.push(rst);
    }
    course.hears_all(&with(CALLER.says("R 579 0012"), &cqs));
    course.logs(CALLER.callsign);
    course.sends("W6ABC K1ABC RR73");

    for (other, his, ours, also) in [
        (NEW_MULTIPLIER, "0013", "0002", &cqs[1..]),
        (MORE_POINTS, "0014", "0003", &[]),
    ] {
        let call = other.callsign;
        course.hears_all(&with(other.cq("RU "), also));
        // Under rtty a call begins with Tx2 (crates/qso/src/messages.rs, skips_tx1).
        let rst = rst_for(&course, &other.cq("RU ").text);
        course.sends(&format!("{call} K1ABC {rst} {ours}"));
        rsts.push(rst);
        course.hears_all(&with(other.says(&format!("R 579 {his}")), also));
        course.logs(call);
        course.sends(&format!("{call} K1ABC RR73"));
    }

    let records = course.records();
    let expected = [
        (&rsts[1], "0001", "0012"),
        (&rsts[2], "0002", "0013"),
        (&rsts[3], "0003", "0014"),
    ];
    assert_eq!(records.len(), expected.len());
    for (record, (rst, ours, his)) in records.iter().zip(expected) {
        for (name, value) in [
            ("rst_sent", rst.as_str()),
            ("rst_rcvd", "579"),
            ("stx", ours),
            ("srx", his),
        ] {
            assert_eq!(field(record, name), Some(value), "{name}: {record:?}");
        }
    }
    course.ends();
}

// Proves: TC-039-062
#[test]
fn auto_switched_off_lets_an_answered_qso_run_to_its_end_and_a_call_go_on_until_he_is_given_up() {
    const ANSWERS: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const NEXT: Other = Other::new("N5KO", "EM12", 1700.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    course.sets_auto(true);
    course.hears_all(&[ANSWERS.cq("")]);
    course.sends("W9XYZ K1ABC FN42");
    course.hears_all(&[ANSWERS.says("-10"), NEXT.cq("")]);
    course.sets_auto(false);
    let report = course.report_for("CQ W9XYZ EN37");
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    course.hears_all(&[ANSWERS.says("RR73"), NEXT.cq("")]);
    course.logs(ANSWERS.callsign);
    course.sends("W9XYZ K1ABC 73");
    for _ in 0..2 {
        course.hears_all(&[NEXT.cq("")]);
        course.sends_nothing(1);
    }

    course.sets_auto(true);
    course.hears_all(&[NEXT.cq("")]);
    course.begins("N5KO K1ABC FN42");
    course.run(1000);
    course.sets_auto(false);
    course.transmission_ends();
    for _ in 1..keys.leave_calls.expect("leaveCalls") {
        course.hears_all(&[NEXT.cq("")]);
        course.sends("N5KO K1ABC FN42");
    }
    for _ in 0..2 {
        course.hears_all(&[NEXT.cq("")]);
        course.sends_nothing(1);
        given_up(&course, &NEXT);
    }
    course.ends();
}

/// The station called works W6ABC instead of answering.
const WORKS_ANOTHER: Other = Other::new("JA1ABC", "PM95", 1700.0);

/// Auto calls a station on his CQ, and he is heard working a third one: after our first call, and
/// after our further calls too where `in_every_period`. He gets the four calls of the limit, the page
/// tells whom he works and how many calls are left, and Auto goes on to the next station. His new CQ
/// within the retry pause is not answered.
#[track_caller]
fn works_another_and_is_given_up(in_every_period: bool) {
    const LIMIT: i64 = 4;
    const NEXT: Other = Other::new("W9XYZ", "EN37", 1200.0);
    let to_another = WORKS_ANOTHER.sends("W6ABC JA1ABC -10");

    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.program.strategy_changed(A, |strategy| {
        assert_eq!(strategy.auto_keys.leave_mode, LeaveMode::Calls);
        strategy.auto_keys.leave_calls = Some(LIMIT);
    });
    course.sets_auto(true);

    course.hears_all(&[WORKS_ANOTHER.cq(""), NEXT.cq("")]);
    for call in 1..=LIMIT {
        course.begins("JA1ABC K1ABC FN42");
        let works = (call > 1).then(|| "W6ABC".to_owned());
        assert_eq!(
            course.program.station_value(A, StationValueName::BusyWith),
            Some(StationValue::BusyWith(works)),
            "whom he works, on the page at call {call}"
        );
        let left = LeaveCount {
            remaining: LIMIT + 1 - call,
            staying: false,
        };
        assert_eq!(
            course
                .program
                .station_value(A, StationValueName::LeaveCount),
            Some(StationValue::LeaveCount(Some(left))),
            "the calls left, on the page at call {call}: each unanswered call counts, also to a \
             station that works another"
        );
        course.transmission_ends();
        let mut heard = vec![NEXT.cq("")];
        if call == 1 || in_every_period {
            heard.push(to_another.clone());
        }
        course.hears_all(&heard);
    }

    let also = if in_every_period {
        vec![to_another]
    } else {
        Vec::new()
    };
    works(&mut course, &NEXT, &also);
    for _ in 0..2 {
        course.hears_all(&[WORKS_ANOTHER.cq("")]);
        course.sends_nothing(1);
    }
    assert!(course.program.auto_on(A), "Auto stays on");
    course.ends();
}

/// Else the transmitter calls without end a station that went to another one and is gone.
// Proves: TC-039-062
#[test]
fn a_station_heard_once_working_another_and_then_no_more_is_given_up_and_the_next_one_called() {
    works_another_and_is_given_up(false);
}

/// Else the transmitter calls without end a station that goes on working another one.
// Proves: TC-039-062
#[test]
fn a_station_heard_working_another_in_every_period_is_given_up_and_the_next_one_called() {
    works_another_and_is_given_up(true);
}
