//! TC-039-062 'Auto works the top line, one QSO after another': its courses, on the assembled
//! program with TestFakes at the OutsideThings and the test's clock. What holds in every course,
//! `common::course` checks at each step.

use wsjt_rust_auto::WaitReason;
use wsjt_rust_qso::{LeaveCount, LeaveReason, Leaving};
use wsjt_rust_ranking::{IgnoreCommand, RankingClass};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{
    contest_table, Activity, AnswerCallers, Contest, LeaveMode, OperatingMode, SettingChange,
};
use wsjt_rust_ui::{StationAct, StationValue, StationValueName};

use crate::common::adif::field;
use crate::common::course::{contest_with_serial, rst_for, Course, Other};
use crate::common::program::{period_ms, taken, RadioSetup, Start, CALLSIGN};
use crate::common::signal::Signal;
use crate::common::TestFolder;
use crate::tc_000_020_courses::{count, imported, qso};
use crate::tc_039_074_courses::ranking_of;

pub fn started(folder: &TestFolder) -> Course {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    Course::start(&start, OperatingMode::Ft4)
}

/// Auto calls this OtherStation on his CQ, he answers at once, and the QSO is logged; `also` is on
/// the band in both periods in which he sends.
#[track_caller]
pub fn works(course: &mut Course, other: &Other, also: &[Signal]) {
    works_on(course, other, &other.cq(""), also);
}

/// The same on this CQ of his.
#[track_caller]
fn works_on(course: &mut Course, other: &Other, cq: &Signal, also: &[Signal]) {
    course.sends(&format!("{} K1ABC FN42", other.callsign));
    works_called(course, other, cq, also);
}

/// The rest of a QSO whose OtherStation has been called on this CQ, from his answer on.
#[track_caller]
fn works_called(course: &mut Course, other: &Other, cq: &Signal, also: &[Signal]) {
    let call = other.callsign;
    let report = course.report_for(&cq.text);
    course.hears_all(&with(other.says("-10"), also));
    course.sends(&format!("{call} K1ABC R{report}"));
    course.logs(call);
    course.hears_all(&with(other.says("RR73"), also));
    course.sends(&format!("{call} K1ABC 73"));
}

/// The rest of a QSO whose OtherStation has called the shack, from the report on.
#[track_caller]
pub fn works_caller(course: &mut Course, other: &Other, also: &[Signal]) {
    let call = other.callsign;
    let report = course.report_for(&other.calls().text);
    course.sends(&format!("{call} K1ABC {report}"));
    course.hears_all(&with(other.says("R-10"), also));
    course.logs(call);
    course.sends(&format!("{call} K1ABC RR73"));
}

/// Both have called the shack, and the first is decoded with the lower SNR.
#[track_caller]
pub fn is_heard_weaker(course: &Course, weak: &Other, strong: &Other) {
    let snr_db = |other: &Other| {
        let heard = course.program.heard(A, &other.calls().text);
        heard.expect("heard before").snr_db
    };
    assert!(
        snr_db(weak) < snr_db(strong),
        "inconclusive: {weak:?} is not decoded weaker than {strong:?}"
    );
}

pub fn with(first: Signal, also: &[Signal]) -> Vec<Signal> {
    let mut signals = vec![first];
    signals.extend_from_slice(also);
    signals
}

// Auto must take everyone who asks for us, the farthest first as the operator's strategy wants it, a
// CQ for our own continent among them, and never answer a CQ meant for another continent. Of two that
// answer its own CQ the far one comes first too, though the near one is stronger, and then the other.
// Proves: TC-039-062
#[test]
fn auto_works_the_stations_by_distance_and_calls_cq_when_nobody_is_left() {
    /// Farther than FAR.
    const FARTHEST: Other = Other::new("PY2ABC", "GG66", 700.0);
    const NEAR: Other = Other::new("W9XYZ", "EN37", 1200.0);
    /// His CQ is for North America, the shack's own continent.
    const FAR: Other = Other {
        snr_db: -11.0,
        ..Other::new("K6ABC", "CM87", 2300.0)
    };
    /// Farther still, but his CQ is for Europe.
    const NOT_FOR_US: Other = Other::new("JA1ABC", "PM95", 1700.0);
    const NEAR_ANSWERS: Other = Other::new("N5KO", "EM12", 1200.0);
    /// Answers the same CQ, farther, so that the strategy prefers him, and weaker.
    const FAR_ANSWERS: Other = Other {
        snr_db: -11.0,
        ..Other::new("VK3ABC", "QF22", 700.0)
    };
    /// The operator's Tx offset, clear of every OtherStation heard.
    const OPERATORS_HZ: f64 = 2000.0;

    let folder = TestFolder::new();
    let mut course = started(&folder);
    let answer = course.program.set_tx_offset(A, OPERATORS_HZ);
    assert!(taken(&answer), "the Tx offset: {answer:?}");
    course.program.strategy_changed(A, |strategy| {
        strategy.auto_keys.cq_when_idle = true;
        strategy.auto_keys.cq_wait_periods = 4;
    });
    course.sets_auto(true);

    let not_for_us = NOT_FOR_US.cq("EU ");
    let for_our_continent = FAR.cq("NA ");
    let others = [NEAR.cq(""), for_our_continent.clone(), not_for_us.clone()];
    course.hears_all(&with(FARTHEST.cq(""), &others));
    let number = |cq: &Signal| {
        let heard = course.program.heard(A, &cq.text).expect("heard");
        heard.message_number
    };
    let last = number(&for_our_continent);
    for other in [&FARTHEST, &NEAR] {
        assert!(number(&other.cq("")) < last, "{FAR:?} decoded last");
    }
    works(&mut course, &FARTHEST, &others);
    course.hears_all(&others);
    let left = [NEAR.cq(""), not_for_us.clone()];
    works_on(&mut course, &FAR, &for_our_continent, &left);
    course.hears_all(&left);
    works(&mut course, &NEAR, std::slice::from_ref(&not_for_us));
    for sent in course.program.sent_items(A) {
        assert_eq!(
            sent.frequency_hz, OPERATORS_HZ,
            "clear, so it stays: {sent:?}"
        );
    }

    course.hears_all(&[not_for_us]);
    let cq = "CQ K1ABC FN42";
    let within = 10 * period_ms(OperatingMode::Ft4);
    course.run_until("Auto's CQ", within, |p| {
        p.message_to_send(A).as_deref() == Some(cq)
    });
    course.sends(cq);
    course.hears_all(&[NEAR_ANSWERS.calls(), FAR_ANSWERS.calls()]);
    is_heard_weaker(&course, &FAR_ANSWERS, &NEAR_ANSWERS);
    works_caller(&mut course, &FAR_ANSWERS, &[]);
    course.hears_all(&[FAR_ANSWERS.says("73")]);
    works_caller(&mut course, &NEAR_ANSWERS, &[]);
    course.sets_auto(false);
    course.ends();
}

// Auto must answer a caller before spending another period on an UnansweredCall, and two callers
// one after the other in the order of the operator's strategy.
// Proves: TC-039-062
#[test]
fn a_caller_comes_first_also_before_a_station_that_does_not_answer_who_is_else_given_up() {
    const ANSWERS: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const CALLER: Other = Other::new("DL1XYZ", "JN58", 700.0);
    /// Calls with the caller, farther, so that the strategy prefers him, and weaker.
    const FAR_CALLER: Other = Other {
        snr_db: -11.0,
        ..Other::new("ZL1ABC", "RF73", 2000.0)
    };
    /// Farther than the caller, and does not answer.
    const SILENT: Other = Other::new("JA1ABC", "PM95", 1700.0);
    /// Worked before as the caller is, and calls CQ.
    const WORKED_BEFORE: Other = Other::new("DK5AB", "JO62", 2300.0);
    /// Does not answer either.
    const SILENT_TOO: Other = Other::new("VK3ABC", "QF22", 1200.0);
    const CALLS_MEANWHILE: Other = Other::new("G4ABC", "IO91", 700.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    let in_the_log = [WORKED_BEFORE, CALLER]
        .map(|other| qso(OperatingMode::Ft4, CALLSIGN, other.callsign, "120000"));
    let added = imported(&mut course, &format!("<eoh>\n{}", in_the_log.concat()));
    assert_eq!(added, [count(CALLSIGN, 2, 0)], "inconclusive: the log");
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    assert!(!keys.cq_when_idle);
    course.sets_auto(true);

    let not_called = WORKED_BEFORE.cq("");
    course.hears_all(&[ANSWERS.cq(""), not_called.clone()]);
    let silent = [SILENT.cq(""), not_called.clone()];
    let still_calls = with(CALLER.calls(), &silent);
    let on_the_band = with(FAR_CALLER.calls(), &still_calls);
    works(&mut course, &ANSWERS, &on_the_band);
    course.hears_all(&on_the_band);
    is_heard_weaker(&course, &FAR_CALLER, &CALLER);
    works_caller(&mut course, &FAR_CALLER, &still_calls);
    course.hears_all(&still_calls);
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

    course.hears_all(&[SILENT.calls(), not_called.clone()]);
    works_caller(&mut course, &SILENT, std::slice::from_ref(&not_called));

    let silent_too = [SILENT_TOO.cq(""), not_called.clone()];
    course.hears_all(&silent_too);
    course.sends("VK3ABC K1ABC FN42");
    course.hears_all(&with(CALLS_MEANWHILE.calls(), &silent_too));
    works_caller(
        &mut course,
        &CALLS_MEANWHILE,
        std::slice::from_ref(&not_called),
    );
    course.hears_all(&[not_called]);
    course.ends();
}

/// The controls name this OtherStation as given up after its UnansweredCalls.
#[track_caller]
pub fn given_up(course: &Course, other: &Other) {
    left_for(course, other, LeaveReason::Repetitions);
}

/// The controls name this OtherStation as left for this reason.
#[track_caller]
pub fn left_for(course: &Course, other: &Other, leave_reason: LeaveReason) {
    let left = Leaving {
        other_callsign: other.callsign.into(),
        leave_reason,
    };
    assert_eq!(
        course.program.station_value(A, StationValueName::Left),
        Some(StationValue::Left(Some(left)))
    );
}

/// The operator has put this OtherStation on the ignore list to have no QSO with it.
#[track_caller]
pub fn ignores(course: &Course, other: &Other) {
    changes_ignore_list(course, other.callsign, true);
}

/// The operator puts this entry on the ignore list, or takes it off.
#[track_caller]
pub fn changes_ignore_list(course: &Course, entry: &str, ignore: bool) {
    let command = IgnoreCommand {
        ignore_entry: entry.into(),
        ignore,
    };
    let answer = course
        .program
        .station_act(A, StationAct::IgnoreCommand(command));
    assert!(taken(&answer), "{entry} on the ignore list: {answer:?}");
}

/// Else an OtherStation the operator wants no QSO with gets one as soon as nobody else is there.
// Proves: TC-039-062
#[test]
fn an_ignored_caller_is_never_called_though_the_station_called_is_silent_and_nobody_else_calls() {
    const SILENT: Other = Other::new("JA1ABC", "PM95", 1700.0);
    const IGNORED: Other = Other::new("K6XYZ", "CM95", 700.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_after_four_calls(&course);
    ignores(&course, &IGNORED);
    course.sets_auto(true);
    course.hears_all(&[SILENT.cq(""), IGNORED.calls()]);
    for _ in 0..4 {
        course.sends(&format!("{} K1ABC FN42", SILENT.callsign));
        course.hears_all(&[IGNORED.calls()]);
    }
    course.sends_nothing(1);
    given_up(&course, &SILENT);
    for _ in 0..2 {
        course.hears_all(&[IGNORED.calls()]);
        course.sends_nothing(1);
    }
    course.ends();
}

/// A contest that counts on this band alone, without a special activity, so that its QSOs are as any
/// other.
pub fn contest_on(band: &str) -> Contest {
    let mut table = contest_table().into_iter();
    let mut contest = table.find(|c| c.id == "ft8_activity").expect("shipped");
    assert_eq!(contest.contest_special_activity, Activity::None);
    contest.bands = vec![band.into()];
    contest
}

/// The bands of a contest say where a QSO counts. Else Auto transmits by itself where nothing is won
/// by it, or lets somebody wait there who calls the operator, for an OtherStation that never
/// answered; or it breaks off a QSO there for the next caller.
// Proves: TC-039-062
#[test]
fn off_the_bands_of_the_contest_auto_works_who_calls_one_after_the_other_and_sends_nothing_else() {
    const ELSEWHERE: &str = "40m";
    /// Periods without a call, before Auto calls CQ on a band of the contest.
    const CQ_WAIT: i64 = 2;
    const CALLS_CQ: Other = Other::new("JA1ABC", "PM95", 1700.0);
    const FIRST: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const MISSED_ONCE: Other = Other::new("K6ABC", "CM87", 700.0);
    const CALLS_MEANWHILE: Other = Other::new("N5KO", "EM12", 2300.0);
    const CALLS_LATER: Other = Other::new("W3ABC", "FM19", 2000.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    let band = course.program.band_of(A);
    assert!(
        band.is_some_and(|band| band != ELSEWHERE),
        "inconclusive: the band"
    );
    let mut contest = contest_on(ELSEWHERE);
    contest.auto_keys.cq_when_idle = true;
    contest.auto_keys.cq_wait_periods = CQ_WAIT;
    course.program.contest_selected(A, contest);
    course.sets_auto(true);

    let cq = [CALLS_CQ.cq("")];
    let nobody_is_called = |course: &Course| {
        for _ in 0..=CQ_WAIT {
            course.hears_all(&cq);
            course.sends_nothing(1);
        }
        assert_eq!(
            course
                .program
                .station_value(A, StationValueName::WaitReason),
            Some(StationValue::WaitReason(Some(WaitReason::OffBand))),
            "the page says why Auto waits"
        );
    };
    nobody_is_called(&course);

    course.hears_all(&with(FIRST.calls(), &cq));
    works_caller(&mut course, &FIRST, &cq);
    course.hears_all(&with(MISSED_ONCE.calls(), &cq));
    let report = course.report_for(&MISSED_ONCE.calls().text);
    course.sends(&format!("K6ABC K1ABC {report}"));
    course.hears_all(&with(CALLS_MEANWHILE.calls(), &cq));
    works_caller(&mut course, &MISSED_ONCE, &cq);
    course.hears_all(&cq);
    works_caller(&mut course, &CALLS_MEANWHILE, &cq);
    nobody_is_called(&course);

    // The operator chooses an OtherStation himself, and it does not answer.
    course.hears_all(&cq);
    course.double_clicks(&cq[0].text);
    course.sends("JA1ABC K1ABC FN42");
    course.hears_all(&with(CALLS_LATER.calls(), &cq));
    works_caller(&mut course, &CALLS_LATER, &cq);
    nobody_is_called(&course);
    course.ends();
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
    // He calls again: the report goes again, and the ContestSerial with it is the same.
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

// Switching Auto off must leave the current contact and its normal stopping rules intact.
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
    course.logs(ANSWERS.callsign);
    course.hears_all(&[ANSWERS.says("RR73"), NEXT.cq("")]);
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

/// Else the transmitter calls a silent OtherStation longer than the operator has set, only because
/// he has switched something on the page meanwhile.
// Proves: TC-039-062
#[test]
fn a_silent_station_gets_the_calls_of_the_strategy_selected_last_whatever_is_switched_meanwhile() {
    const SILENT: Other = Other::new("JA1ABC", "PM95", 1700.0);
    const CALL: &str = "JA1ABC K1ABC FN42";
    const TEN_CALLS: &str = "New DXCC on Band and Mode";

    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.program.strategy_selected(A, TEN_CALLS);
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    assert_eq!(keys.leave_calls, Some(10));
    course.program.strategy_selected(A, "Default");
    leaves_after_four_calls(&course);

    let cq = [SILENT.cq("")];
    course.hears_ranked(&SILENT);
    course.double_clicks(&cq[0].text);
    for left in [4, 3, 2] {
        course.begins(CALL);
        calls_left(&course, left);
        course.transmission_ends();
        course.hears_all(&cq);
    }

    // Three calls are unanswered, and the next one is on the air: the first of the seven left.
    course.begins(CALL);
    calls_left(&course, 1);
    course.program.strategy_selected(A, TEN_CALLS);
    // At once: a few steps of the clock, long before the list of his next period.
    course.run(500);
    calls_left(&course, 7);
    course.sets_auto(true);
    calls_left(&course, 7);
    course.transmission_ends();
    for (left, auto) in [
        (6, Some(false)),
        (5, Some(true)),
        (4, None),
        (3, None),
        (2, None),
        (1, None),
    ] {
        course.hears_all(&cq);
        course.begins(CALL);
        calls_left(&course, left);
        if let Some(on) = auto {
            course.sets_auto(on);
            calls_left(&course, left);
        }
        course.transmission_ends();
    }
    course.hears_all(&cq);
    course.sends_nothing(1);
    given_up(&course, &SILENT);
    course.ends();
}

/// The OtherStation called works W6ABC instead of answering.
const WORKS_ANOTHER: Other = Other::new("JA1ABC", "PM95", 1700.0);

/// The next OtherStation of the list.
const NEXT: Other = Other::new("W9XYZ", "EN37", 1200.0);

/// The operating strategy selected gives an OtherStation up after four UnansweredCalls, and not
/// because it works another one.
#[track_caller]
pub fn leaves_after_four_calls(course: &Course) {
    course.program.strategy_changed(A, |strategy| {
        assert_eq!(strategy.auto_keys.leave_mode, LeaveMode::Calls);
        strategy.auto_keys.leave_calls = Some(4);
        strategy.auto_keys.leave_when_working_another = false;
    });
}

/// The operating strategy selected is "Default" as shipped, which leaves an OtherStation that works
/// another one.
#[track_caller]
pub fn leaves_who_works_another(course: &Course) {
    let strategy = course.program.selected_strategy(A);
    assert_eq!(strategy.name, "Default");
    assert!(strategy.auto_keys.leave_when_working_another);
}

/// The page shows this many calls left before the OtherStation called is given up.
#[track_caller]
fn calls_left(course: &Course, remaining: i64) {
    let left = LeaveCount { remaining };
    assert_eq!(
        course
            .program
            .station_value(A, StationValueName::LeaveCount),
        Some(StationValue::LeaveCount(Some(left))),
        "the calls left, on the page: one goes for each period in which he could have answered"
    );
}

/// The page shows whom the OtherStation called works.
#[track_caller]
fn busy_with(course: &Course, other: Option<&str>) {
    assert_eq!(
        course.program.station_value(A, StationValueName::BusyWith),
        Some(StationValue::BusyWith(other.map(str::to_owned))),
        "whom he works, on the page"
    );
}

/// The shack, whose limit is four calls, is about to call this OtherStation on his CQ. He works
/// three others one after the other instead, each over three periods: every call goes out, and the
/// calls left go down only when he begins with a new one. Then he is heard beginning with the
/// fourth. `also` is on the band in each of his periods.
#[track_caller]
pub fn works_four_others(course: &mut Course, him: &Other, also: &[Signal]) {
    let call = format!("{} K1ABC FN42", him.callsign);
    let to = |other: &str, end: &str| him.sends(&format!("{other} {} {end}", him.callsign));
    course.begins(&call);
    calls_left(course, 4);
    busy_with(course, None);
    course.transmission_ends();
    for (other, left) in [("W6ABC", 3), ("K7XYZ", 2), ("N5KO", 1)] {
        for end in ["-10", "-10", "RR73"] {
            course.hears_all(&with(to(other, end), also));
            course.begins(&call);
            calls_left(course, left);
            // His RR73 ends his QSO with that OtherStation.
            busy_with(course, (end != "RR73").then_some(other));
            course.transmission_ends();
        }
    }
    course.hears_all(&with(to("VE3ABC", "-10"), also));
}

/// WORKS_ANOTHER is given up: Auto works the next OtherStation, with `also` on the band, and does
/// not answer his new CQ, which comes within his retry pause.
#[track_caller]
fn the_next_one_is_worked(mut course: Course, also: &[Signal]) {
    works(&mut course, &NEXT, also);
    for _ in 0..2 {
        course.hears_all(&[WORKS_ANOTHER.cq("")]);
        course.sends_nothing(1);
    }
    assert!(course.program.auto_on(A), "Auto stays on");
    course.ends();
}

/// Else the shack leaves an OtherStation that it could have worked between two of his QSOs, or
/// calls without end one that never answers.
// Proves: TC-039-062
#[test]
fn a_station_that_works_others_is_called_until_he_begins_with_the_fourth_and_then_the_next_one() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_after_four_calls(&course);
    course.sets_auto(true);
    course.hears_all(&[WORKS_ANOTHER.cq(""), NEXT.cq("")]);
    works_four_others(&mut course, &WORKS_ANOTHER, &[NEXT.cq("")]);
    the_next_one_is_worked(course, &[WORKS_ANOTHER.sends("VE3ABC JA1ABC RR73")]);
}

/// Else the transmitter calls without end an OtherStation that went to another one and is gone.
// Proves: TC-039-062
#[test]
fn a_station_heard_once_working_another_and_then_no_more_is_given_up_and_the_next_one_called() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_after_four_calls(&course);
    course.sets_auto(true);
    let next = [NEXT.cq("")];
    course.hears_all(&with(WORKS_ANOTHER.cq(""), &next));
    course.begins("JA1ABC K1ABC FN42");
    calls_left(&course, 4);
    course.transmission_ends();
    course.hears_all(&with(WORKS_ANOTHER.sends("W6ABC JA1ABC -10"), &next));
    for left in [3, 2, 1] {
        course.begins("JA1ABC K1ABC FN42");
        calls_left(&course, left);
        busy_with(&course, Some("W6ABC"));
        course.transmission_ends();
        course.hears_all(&next);
    }
    the_next_one_is_worked(course, &[]);
}

/// On a slow PC the last list comes after the next own period has begun. Else the radio is keyed
/// there twice, first for the OtherStation given up, or the next one is called a period later.
// Proves: TC-039-062
#[test]
fn a_late_list_that_gives_a_station_up_keys_the_radio_once_for_the_next_one_in_that_period() {
    /// The farther of the two, so called first; he is heard no more.
    const SILENT: Other = Other::new("JA1ABC", "PM95", 1700.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_after_four_calls(&course);
    course.sets_auto(true);
    let next = [NEXT.cq("")];
    course.hears_all(&with(SILENT.cq(""), &next));
    for _ in 1..4 {
        course.sends("JA1ABC K1ABC FN42");
        course.hears_all(&next);
    }
    course.sends("JA1ABC K1ABC FN42");
    // Let go as the own period begins: a call that is ready is keyed now, and has no tone yet.
    let own_period = course.decoded_late(&next, 0);
    course.sends("W9XYZ K1ABC FN42");
    course.sent_in(own_period);
    course.keyed_for_the_messages_only();
    works_called(&mut course, &NEXT, &next[0], &[]);
    course.sets_auto(false);
    course.ends();
}

/// The shack sends this message in the own period right behind that of this message, heard before.
#[track_caller]
fn sends_at_once(course: &mut Course, message: &str, heard: &Signal) {
    let heard = course.program.heard(A, &heard.text).expect("heard before");
    course.sends(message);
    course.sent_in(heard.period_start_ms + period_ms(OperatingMode::Ft4));
}

/// Else Auto loses four periods on an OtherStation that works somebody else, or loses the
/// OtherStation itself, which is free again a moment later, to the retry pause.
// Proves: TC-039-062
#[test]
fn a_station_that_works_another_is_left_at_once_and_called_again_as_soon_as_it_is_free() {
    const CALL: &str = "JA1ABC K1ABC FN42";

    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_who_works_another(&course);
    course.sets_auto(true);
    course.hears_all(&[WORKS_ANOTHER.cq(""), NEXT.cq("")]);
    course.sends(CALL);
    let busy = WORKS_ANOTHER.sends("W6ABC JA1ABC -10");
    course.hears_all(&[busy.clone(), NEXT.cq("")]);
    sends_at_once(&mut course, "W9XYZ K1ABC FN42", &busy);

    // The next one begins with somebody else too, and the first calls CQ in the same period.
    let free = WORKS_ANOTHER.cq("");
    course.hears_all(&[NEXT.sends("K7XYZ W9XYZ -10"), free.clone()]);
    sends_at_once(&mut course, CALL, &free);

    // He begins with another once more, and nobody else is there while he works that one.
    for _ in 0..2 {
        course.hears_all(&[WORKS_ANOTHER.sends("VE3ABC JA1ABC -10")]);
        course.sends_nothing(1);
        left_for(&course, &WORKS_ANOTHER, LeaveReason::WorksAnother);
    }
    let free = WORKS_ANOTHER.sends("VE3ABC JA1ABC RR73");
    course.hears_all(std::slice::from_ref(&free));
    sends_at_once(&mut course, CALL, &free);
    course.keyed_for_the_messages_only();
    works_called(&mut course, &WORKS_ANOTHER, &free, &[]);
    course.ends();
}

/// On a slow PC the list comes after the next own period has begun. Else the radio is keyed there
/// twice, first for the OtherStation that works another one, or the next one is called a period
/// later.
// Proves: TC-039-062
#[test]
fn a_late_list_with_the_station_working_another_keys_the_radio_once_for_the_next_one() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_who_works_another(&course);
    course.sets_auto(true);
    let next = NEXT.cq("");
    course.hears_all(&[WORKS_ANOTHER.cq(""), next.clone()]);
    course.sends("JA1ABC K1ABC FN42");
    // Let go as the own period begins: a call that is ready is keyed now, and has no tone yet.
    let busy = WORKS_ANOTHER.sends("W6ABC JA1ABC -10");
    let own_period = course.decoded_late(&[busy, next.clone()], 0);
    course.sends("W9XYZ K1ABC FN42");
    course.sent_in(own_period);
    course.keyed_for_the_messages_only();
    works_called(&mut course, &NEXT, &next, &[]);
    course.sets_auto(false);
    course.ends();
}

/// The page shows this message with this class, which is not grey.
#[track_caller]
fn shown_as(course: &Course, message: &Signal, class: RankingClass) {
    assert_eq!(
        course.program.class_of(A, &message.text),
        Some((Some(class), false)),
        "{}",
        message.text
    );
}

/// The operator sees whom he cannot reach now, and Auto does not disturb that QSO. Once it is free
/// it is called, and once it is in the log it is not called again, though the QSO is not confirmed.
// Proves: TC-039-062
#[test]
fn a_station_in_qso_with_another_is_called_at_its_cq_and_not_again_once_it_is_worked() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.sets_auto(true);
    let busy = WORKS_ANOTHER.sends("W6ABC JA1ABC -10");
    course.hears_all(std::slice::from_ref(&busy));
    course.sends_nothing(1);
    shown_as(&course, &busy, RankingClass::Wait);

    let cq = WORKS_ANOTHER.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    works(&mut course, &WORKS_ANOTHER, &[]);
    course.hears_all(std::slice::from_ref(&cq));
    course.sends_nothing(1);
    shown_as(&course, &cq, RankingClass::WorkedBefore);
    course.ends();
}

/// Else Auto calls the OtherStation again at once that the operator has just stopped calling, or
/// that does not hear us; or it forgets for the whole evening an OtherStation that still calls CQ.
// Proves: TC-039-062
#[test]
fn a_station_halted_and_one_given_up_are_called_again_at_their_cq_only_after_10_minutes() {
    const MINUTE_MS: i64 = 60_000;
    const CALL: &str = "W9XYZ K1ABC FN42";

    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_after_four_calls(&course);
    course.sets_auto(true);
    let cq = [NEXT.cq("")];
    let waits_10_minutes = |course: &Course| {
        for passed in [0, 8 * MINUTE_MS] {
            course.run(passed);
            course.hears_all(&cq);
            course.sends_nothing(1);
            shown_as(course, &cq[0], RankingClass::Wait);
        }
        course.run(2 * MINUTE_MS);
        course.hears_all(&cq);
    };

    course.hears_all(&cq);
    course.sends(CALL);
    course.halts_qso();
    left_for(&course, &NEXT, LeaveReason::HaltQsoGiven);
    waits_10_minutes(&course);

    for _ in 0..4 {
        course.sends(CALL);
        course.hears_all(&cq);
    }
    course.sends_nothing(1);
    given_up(&course, &NEXT);
    waits_10_minutes(&course);
    works(&mut course, &NEXT, &[]);
    course.ends();
}

/// Else Auto calls an OtherStation again at once that has just fallen silent, and the page shows it
/// as worth a call, only because somebody else was answered in the moment it was given up.
// Proves: TC-039-062
#[test]
fn a_station_given_up_as_a_caller_is_answered_waits_10_minutes_too_before_auto_calls_it() {
    const SILENT: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const CALLER: Other = Other::new("N5KO", "EM12", 900.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    assert!(!course.program.auto_on(A), "inconclusive: Auto is off");
    let always = SettingChange::AnswerCallers(AnswerCallers::Always);
    let answer = course.program.save(vec![always]);
    assert!(taken(&answer), "Answer callers: {answer:?}");
    course.program.strategy_changed(A, |strategy| {
        assert_eq!(strategy.auto_keys.leave_mode, LeaveMode::Calls);
        strategy.auto_keys.leave_calls = Some(2);
    });

    let cq = SILENT.cq("");
    course.hears_ranked(&SILENT);
    course.double_clicks(&cq.text);
    let report = course.report_for(&cq.text);
    course.sends("W9XYZ K1ABC FN42");
    course.hears_all(&[SILENT.says("-10")]);
    let unanswered = format!("W9XYZ K1ABC R{report}");
    for _ in 0..2 {
        course.sends(&unanswered);
        course.hears_all(&[CALLER.calls()]);
    }
    // At the limit: the caller gets his report in the very next own period.
    works_caller(&mut course, &CALLER, &[]);
    course.hears_all(&[CALLER.says("73")]);
    course.sends_nothing(1);

    let waits = |course: &Course| {
        course.hears_all(std::slice::from_ref(&cq));
        course.sends_nothing(1);
        shown_as(course, &cq, RankingClass::Wait);
        let row = course.program.ranking_of(A, &cq.text).expect("his row");
        assert_eq!(
            row.highlight, None,
            "an OtherStation that waits has no colour"
        );
    };
    waits(&course);
    course.sets_auto(true);
    waits(&course);

    course.run(10 * 60_000);
    course.hears_all(std::slice::from_ref(&cq));
    course.sends("W9XYZ K1ABC FN42");
    course.hears_all(&[SILENT.says("-10")]);
    // The QSO taken up again keeps the report it has sent ('CL-010-12').
    course.sends(&unanswered);
    course.logs(SILENT.callsign);
    course.hears_all(&[SILENT.says("RR73")]);
    course.sends("W9XYZ K1ABC 73");
    course.ends();
}

/// Under Default a new DXCC entity goes before a farther OtherStation, or the operator misses it.
/// And a callsign he has worked here is not called again, whether its entity is confirmed or not:
/// else Auto transmits to the same OtherStations all evening.
// Proves: TC-039-062
#[test]
fn under_default_auto_calls_the_nearer_new_entity_then_the_farther_station_and_no_worked_callsign()
{
    /// His entity is worked on 40 m, and on this band in FT8.
    const NEAR_NEW_ENTITY: Other = Other::new("DL1ABC", "JO51", 700.0);
    const FAR_WORKED_ENTITY: Other = Other::new("JA1ABC", "PM95", 1200.0);
    /// The only OtherStation of his entity in the log.
    const WORKED: Other = Other::new("VK3ABC", "QF22", 1700.0);
    /// His entity is confirmed here by another OtherStation.
    const WORKED_IN_CONFIRMED: Other = Other::new("G4ABC", "IO91", 2300.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    let worked = |call: &str, time_on: &str| qso(OperatingMode::Ft4, CALLSIGN, call, time_on);
    let log = [
        worked("DK5AB", "120000").replace("<band:3>20m", "<band:3>40m"),
        qso(OperatingMode::Ft8, CALLSIGN, "DK5AB", "120100"),
        worked("JH8XYZ", "120200"),
        worked(WORKED.callsign, "120300"),
        worked(WORKED_IN_CONFIRMED.callsign, "120400"),
        worked("G3XYZ", "120500").replace("<eor>", "<lotw_qsl_rcvd:1>Y<eor>"),
    ];
    let added = imported(&mut course, &format!("<eoh>\n{}", log.concat()));
    assert_eq!(added, [count(CALLSIGN, 6, 0)], "inconclusive: the log");
    assert_eq!(course.program.selected_strategy(A).name, "Default");
    course.sets_auto(true);

    let not_called = [WORKED.cq(""), WORKED_IN_CONFIRMED.cq("")];
    let far = with(FAR_WORKED_ENTITY.cq(""), &not_called);
    let rows = ranking_of(&course, &with(NEAR_NEW_ENTITY.cq(""), &far));
    let rows = rows.iter().map(|(content, class, _)| (content, *class));
    let expected = [
        (&NEAR_NEW_ENTITY.cq("").text, Some(RankingClass::CallsCQ)),
        (&far[0].text, Some(RankingClass::CallsCQ)),
        (&not_called[0].text, Some(RankingClass::WorkedBefore)),
        (&not_called[1].text, Some(RankingClass::WorkedBefore)),
    ];
    assert_eq!(rows.collect::<Vec<_>>(), expected, "from the top");
    works(&mut course, &NEAR_NEW_ENTITY, &far);
    course.hears_all(&far);
    works(&mut course, &FAR_WORKED_ENTITY, &not_called);
    for _ in 0..2 {
        course.hears_all(&not_called);
        course.sends_nothing(1);
    }
    for cq in &not_called {
        shown_as(&course, cq, RankingClass::WorkedBefore);
    }
    course.ends();
}

/// Who collects DXCC entities gets each one he lacks on this band and in this mode, and sees which he
/// has worked and which he has confirmed. Auto does not call for an entity already worked, but the
/// operator still can, because that QSO may never be confirmed.
// Proves: TC-039-062
#[test]
fn for_new_dxcc_auto_calls_the_entity_never_worked_here_and_the_operator_the_unconfirmed_one() {
    const NEW: Other = Other::new("VK3ABC", "QF22", 700.0);
    const UNCONFIRMED: Other = Other::new("JA1ABC", "PM95", 1200.0);
    const CONFIRMED: Other = Other::new("DK5AB", "JO62", 1700.0);
    /// His entity is confirmed on 40 m alone.
    const CONFIRMED_ELSEWHERE: Other = Other::new("G4ABC", "IO91", 2300.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    // Each entity was worked with another callsign than the one heard now.
    let worked = |call: &str, time_on: &str| qso(OperatingMode::Ft4, CALLSIGN, call, time_on);
    let confirmed = |record: String| record.replace("<eor>", "<lotw_qsl_rcvd:1>Y<eor>");
    let on_40m = |record: String| record.replace("<band:3>20m", "<band:3>40m");
    let log = [
        worked("JH8XYZ", "120000"),
        confirmed(worked("DL1XYZ", "120100")),
        confirmed(on_40m(worked("G3XYZ", "120200"))),
        worked("G3ZZZ", "120300"),
    ];
    let added = imported(&mut course, &format!("<eoh>\n{}", log.concat()));
    assert_eq!(added, [count(CALLSIGN, 4, 0)], "inconclusive: the log");
    course
        .program
        .strategy_selected(A, "New DXCC on Band and Mode");
    course.sets_auto(true);

    let worked_here = [
        UNCONFIRMED.cq(""),
        CONFIRMED.cq(""),
        CONFIRMED_ELSEWHERE.cq(""),
    ];
    course.hears_all(&with(NEW.cq(""), &worked_here));
    shown_as(&course, &NEW.cq(""), RankingClass::CallsCQ);
    shown_as(&course, &worked_here[0], RankingClass::WorkedBefore);
    assert_eq!(
        course.program.class_of(A, &worked_here[1].text),
        Some((Some(RankingClass::Confirmed), true)),
        "the confirmed entity is grey"
    );
    shown_as(&course, &worked_here[2], RankingClass::WorkedBefore);
    works(&mut course, &NEW, &worked_here);
    course.hears_all(&worked_here);
    course.sends_nothing(1);

    course.double_clicks(&worked_here[0].text);
    works(&mut course, &UNCONFIRMED, &[]);
    course.ends();
}

/// Else an OtherStation called at the end of its QSO is left because it repeats a message of that
/// QSO.
// Proves: TC-039-062
#[test]
fn a_station_that_goes_on_with_the_one_it_worked_is_called_on_until_it_begins_with_another() {
    const CALL: &str = "JA1ABC K1ABC FN42";

    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_who_works_another(&course);
    course.sets_auto(true);
    course.hears_all(&[WORKS_ANOTHER.sends("W6ABC JA1ABC RR73")]);
    course.sends(CALL);
    for goes_on in ["W6ABC JA1ABC -10", "W6ABC JA1ABC RR73"] {
        course.hears_all(&[WORKS_ANOTHER.sends(goes_on), NEXT.cq("")]);
        course.sends(CALL);
    }
    let begins = WORKS_ANOTHER.sends("K7XYZ JA1ABC -10");
    course.hears_all(&[begins.clone(), NEXT.cq("")]);
    sends_at_once(&mut course, "W9XYZ K1ABC FN42", &begins);
    works_called(&mut course, &NEXT, &NEXT.cq(""), &[]);
    course.sets_auto(false);
    course.ends();
}

/// Else a QSO is broken off after his report, only because he works two at a time.
// Proves: TC-039-062
#[test]
fn a_station_that_has_answered_is_not_left_when_it_then_works_another() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_who_works_another(&course);
    course.sets_auto(true);
    course.hears_all(&[WORKS_ANOTHER.cq("")]);
    let report = course.report_for(&WORKS_ANOTHER.cq("").text);
    course.sends("JA1ABC K1ABC FN42");
    course.hears_all(&[WORKS_ANOTHER.says("-10")]);
    let answer = format!("JA1ABC K1ABC R{report}");
    course.sends(&answer);
    course.hears_all(&[WORKS_ANOTHER.sends("W6ABC JA1ABC -10"), NEXT.cq("")]);
    course.sends(&answer);
    course.logs(WORKS_ANOTHER.callsign);
    course.hears_all(&[WORKS_ANOTHER.says("RR73")]);
    course.sends("JA1ABC K1ABC 73");
    course.sets_auto(false);
    course.ends();
}

/// Else a rare OtherStation, which works many callers and often two at a time, is left before our
/// turn comes, or called without end.
// Proves: TC-039-062
#[test]
fn under_a_dxcc_strategy_a_station_that_works_callers_in_parallel_is_left_when_he_begins_the_tenth()
{
    const CALLERS: [&str; 10] = [
        "W1XYZ", "W2XYZ", "W3XYZ", "W4XYZ", "W5XYZ", "W6XYZ", "W7XYZ", "W8XYZ", "W9XYZ", "W0XYZ",
    ];
    const CALL: &str = "JA1ABC K1ABC FN42";
    let to = |caller: &str, end: &str| WORKS_ANOTHER.sends(&format!("{caller} JA1ABC {end}"));

    let folder = TestFolder::new();
    let mut course = started(&folder);
    course
        .program
        .strategy_selected(A, "New DXCC on Band and Mode");
    course.sets_auto(true);
    course.hears_all(&[WORKS_ANOTHER.cq("")]);
    course.sends(CALL);

    // One after the other: three of them.
    for (caller, left) in CALLERS.iter().zip([9, 8, 7]) {
        for end in ["-10", "RR73"] {
            course.hears_all(&[to(caller, end)]);
            course.begins(CALL);
            calls_left(&course, left);
            course.transmission_ends();
        }
    }
    // In parallel: in each period the caller of the period before and a new one, up to the tenth.
    let in_parallel = |before: &str, new: &str| {
        let beside = Other {
            hz: WORKS_ANOTHER.hz + 200.0,
            ..WORKS_ANOTHER
        };
        [
            to(before, "RR73"),
            beside.sends(&format!("{new} JA1ABC -10")),
        ]
    };
    for (pair, left) in CALLERS[2..9].windows(2).zip((1..=6).rev()) {
        course.hears_all(&in_parallel(pair[0], pair[1]));
        course.begins(CALL);
        calls_left(&course, left);
        course.transmission_ends();
    }
    course.hears_all(&in_parallel(CALLERS[8], CALLERS[9]));
    course.sends_nothing(1);
    given_up(&course, &WORKS_ANOTHER);
    course.ends();
}
