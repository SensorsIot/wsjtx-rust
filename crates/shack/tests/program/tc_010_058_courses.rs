//! TC-010-058 'Who answers a CQ made by hand is worked by itself, one after the other, the strongest
//! first': its courses, on the assembled program with TestFakes at the OutsideThings and the test's
//! clock. Auto is off in all of them. What holds in every course, `common::course` checks at each
//! step.

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{OperatingMode, UDPMessage};

use crate::common::course::{Course, Other};
use crate::common::external_log::{self, Given};
use crate::common::program::{period_ms, put_settings, taken, RadioSetup, Start};
use crate::common::TestFolder;
use crate::tc_039_062_courses::{ignores, is_heard_weaker, started, works_caller};

const CQ: &str = "CQ K1ABC FN42";

const HIM: Other = Other::new("W9XYZ", "EN37", 1200.0);
const ANOTHER: Other = Other::new("N5KO", "EM12", 1700.0);
const LATER: Other = Other::new("K6ABC", "CM87", 700.0);

/// The operator starts a CQ, and its first call goes out.
#[track_caller]
fn calls_cq(course: &mut Course) {
    assert!(!course.program.auto_on(A), "inconclusive: Auto is off");
    course.starts_cq();
    course.sends(CQ);
}

/// What the external log was given so far.
fn given(course: &Course) -> Vec<Given> {
    let datagrams = course.program.udp.sent_to(external_log::PORT);
    datagrams.iter().map(|d| external_log::read(d)).collect()
}

/// The station the external log was told last that the shack works; empty for nobody.
#[track_caller]
fn shown_in_the_external_log(course: &Course) -> String {
    let told = given(course)
        .into_iter()
        .rev()
        .find_map(|given| match given {
            Given::Status { dx_call, .. } => Some(dx_call),
            _ => None,
        });
    told.expect("a Status in the external log")
}

/// The whole course in one mode: from the CQ over two QSOs to the silence once nobody calls.
fn all_who_call_are_worked_until_nobody_does(mode: OperatingMode) {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let messages = vec![
        UDPMessage::Status,
        UDPMessage::QsoLogged,
        UDPMessage::LoggedAdif,
    ];
    put_settings(
        &start.data_directory,
        external_log::settings_with_one_given(messages),
    );
    let mut course = Course::start(&start, mode);

    calls_cq(&mut course);
    assert_eq!(shown_in_the_external_log(&course), "", "a CQ names nobody");
    let calls = HIM.calls();
    course.hears_all(std::slice::from_ref(&calls));
    let heard = course.program.heard(A, &calls.text).expect("heard");
    let report = course.report_for(&calls.text);
    course.begins(&format!("W9XYZ K1ABC {report}"));
    course.sent_in(heard.period_start_ms + period_ms(mode));
    assert_eq!(
        shown_in_the_external_log(&course),
        HIM.callsign,
        "the external log shows whom the shack works as soon as it calls him"
    );
    course.transmission_ends();
    course.hears_all(&[HIM.says("R-10")]);
    course.logs(HIM.callsign);
    course.sends("W9XYZ K1ABC RR73");

    course.hears_all(&[HIM.says("73"), ANOTHER.calls()]);
    works_caller(&mut course, &ANOTHER, &[]);

    // Nobody calls right after the last transmission: who comes later waits for the operator.
    course.hears_all(&[ANOTHER.says("73")]);
    course.sends_nothing(1);
    for _ in 0..2 {
        course.hears_all(&[LATER.calls()]);
        course.sends_nothing(1);
    }
    let logged = given(&course).into_iter().filter_map(|given| match given {
        Given::QsoLogged { dx_call, .. } => Some(dx_call),
        _ => None,
    });
    let logged: Vec<String> = logged.collect();
    assert_eq!(
        logged,
        [HIM.callsign, ANOTHER.callsign],
        "once each in the external log"
    );
    course.keyed_for_the_messages_only();
    course.ends();
}

/// Else a station that answers is lost while the operator is not at the screen, the external log does
/// not show him, or the transmitter goes on without being asked once nobody calls.
// Proves: TC-010-058
#[test]
fn in_ft8_who_answers_a_cq_and_who_calls_after_him_are_worked_without_a_click_until_nobody_calls() {
    all_who_call_are_worked_until_nobody_does(OperatingMode::Ft8);
}

/// The same in FT4, where the operator has even less time to click.
// Proves: TC-010-058
#[test]
fn in_ft4_who_answers_a_cq_and_who_calls_after_him_are_worked_without_a_click_until_nobody_calls() {
    all_who_call_are_worked_until_nobody_does(OperatingMode::Ft4);
}

/// The stronger one is the likelier QSO, and the weaker one must not be forgotten though he calls no
/// more. But the operator may want the weaker one first, and his double-click counts; the other's
/// turn comes after him.
// Proves: TC-010-058
#[test]
fn of_two_who_answer_the_stronger_is_worked_first_or_the_one_clicked_and_then_the_other() {
    /// Farther than the stronger one, so that the operating strategy prefers him.
    const WEAK: Other = Other {
        snr_db: -11.0,
        ..Other::new("VK3ABC", "QF22", 700.0)
    };
    const WEAK_AND_CLICKED: Other = Other {
        snr_db: -11.0,
        ..Other::new("W6ABC", "CM87", 700.0)
    };

    let folder = TestFolder::new();
    let mut course = started(&folder);
    calls_cq(&mut course);
    course.hears_all(&[WEAK.calls(), HIM.calls()]);
    is_heard_weaker(&course, &WEAK, &HIM);
    works_caller(&mut course, &HIM, &[]);
    course.hears_all(&[HIM.says("73")]);
    works_caller(&mut course, &WEAK, &[]);
    course.hears_all(&[WEAK.says("73")]);
    course.sends_nothing(1);

    calls_cq(&mut course);
    let answers = [WEAK_AND_CLICKED.calls(), ANOTHER.calls()];
    course.hears_all_and_before_the_list(&answers, |course| {
        is_heard_weaker(course, &WEAK_AND_CLICKED, &ANOTHER);
        course.double_clicks(&WEAK_AND_CLICKED.calls().text);
    });
    works_caller(&mut course, &WEAK_AND_CLICKED, &[]);
    course.hears_all(&[WEAK_AND_CLICKED.says("73")]);
    works_caller(&mut course, &ANOTHER, &[]);
    course.keyed_for_the_messages_only();
    course.ends();
}

/// The operator has put him on the ignore list to have no QSO with him; the CQ is still for all
/// others. His calls must not keep the calling alive either, by which the shack would answer whoever
/// comes much later.
// Proves: TC-010-058
#[test]
fn an_ignored_station_is_passed_over_and_when_he_alone_calls_after_a_qso_the_calling_is_over() {
    const IGNORED: Other = Other::new("K6XYZ", "CM95", 700.0);
    const WEAKER: Other = Other {
        snr_db: -11.0,
        ..HIM
    };

    let folder = TestFolder::new();
    let mut course = started(&folder);
    ignores(&course, &IGNORED);

    calls_cq(&mut course);
    course.hears_all(&[IGNORED.calls()]);
    course.sends(CQ);
    course.hears_all(&[IGNORED.calls(), WEAKER.calls()]);
    works_caller(&mut course, &WEAKER, &[IGNORED.calls()]);
    course.hears_all(&[IGNORED.calls()]);
    course.sends_nothing(1);

    let calls = [IGNORED.calls(), ANOTHER.calls()];
    course.hears_all(&calls);
    course.sends_nothing(1);
    course.hears_all(&calls);
    course.double_clicks(&ANOTHER.calls().text);
    works_caller(&mut course, &ANOTHER, &[]);
    course.ends();
}

/// The operator's CQ goes out twice, and with that it is over.
#[track_caller]
fn calls_cq_to_the_last_call(course: &mut Course) {
    calls_cq(course);
    course.sends(CQ);
}

#[track_caller]
fn started_with_two_cq_calls(folder: &TestFolder) -> Course {
    let course = started(folder);
    course
        .program
        .strategy_changed(A, |strategy| strategy.auto_keys.cq_calls = 2);
    course
}

/// Else the last call is made in vain. Who comes a period later answers no CQ: the operator
/// may have left.
// Proves: TC-010-058
#[test]
fn who_answers_right_after_the_last_cq_call_is_worked_and_who_comes_later_is_not() {
    let folder = TestFolder::new();
    let mut course = started_with_two_cq_calls(&folder);
    calls_cq_to_the_last_call(&mut course);
    course.hears_all(&[HIM.calls()]);
    works_caller(&mut course, &HIM, &[]);

    calls_cq_to_the_last_call(&mut course);
    course.sends_nothing(1);
    course.hears_all(&[ANOTHER.calls()]);
    course.sends_nothing(1);
    course.ends();
}

/// Where no CQ of the operator runs, a caller waits for his double-click as long as he likes. The
/// receiver's sound went away in between, and with it the numbers of the messages began anew: his row
/// and one of now have the same number. Else the caller is forgotten, or the wrong one is called.
// Proves: TC-010-058
#[test]
fn who_called_without_a_cq_stays_on_top_and_his_double_click_calls_him_beside_a_row_of_his_number()
{
    const CQS: Other = LATER;

    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.hears_all(&[HIM.calls()]);
    let report = course.report_for(&HIM.calls().text);
    course.sends_nothing(2);

    let within = 10 * period_ms(OperatingMode::Ft4);
    course.program.audio.input_there(false);
    course.run_until("receive not ready", within, |p| !p.receive_ready(A));
    course.program.audio.input_there(true);
    course.run_until("receive ready again", within, |p| p.receive_ready(A));
    course.hears_ranked(&CQS);
    let cq = course.program.heard(A, &CQS.cq("").text).expect("heard");
    let tops = course.program.top_rows(A, cq.period_start_ms);
    let (top, his_row) = tops.last().expect("the list of the period");
    assert_eq!(top.decoded_message.content, HIM.calls().text, "on top");
    let row_of_now = course.program.ranked(A, &CQS.cq("").text).expect("ranked");
    assert!(
        his_row.message_number == row_of_now.message_number && his_row.source != row_of_now.source,
        "inconclusive: {his_row:?} and {row_of_now:?} have one number and two sources"
    );
    let answer = course.program.double_click(A, *his_row);
    assert!(taken(&answer), "the double-click: {answer:?}");
    course.sends(&format!("W9XYZ K1ABC {report}"));
    course.hears_all(&[HIM.says("R-10")]);
    course.logs(HIM.callsign);
    course.sends("W9XYZ K1ABC RR73");
    course.ends();
}

/// The operator halts, in turn, during a CQ call, after the last call and in a QSO while somebody
/// waits: who calls gets nothing, until the operator calls CQ again.
#[track_caller]
fn nobody_is_called_after(halt: impl Fn(&mut Course)) {
    let folder = TestFolder::new();
    let mut course = started_with_two_cq_calls(&folder);
    course.starts_cq();
    course.begins(CQ);
    course.run(1000);
    halt(&mut course);
    course.transmission_ends();
    course.hears_all(&[HIM.calls()]);
    course.sends_nothing(1);
    // He still waits, and from the operator's next CQ on he is called.
    course.starts_cq();
    works_caller(&mut course, &HIM, &[]);

    calls_cq_to_the_last_call(&mut course);
    halt(&mut course);
    let weaker = Other {
        snr_db: -11.0,
        ..LATER
    };
    course.hears_all(&[ANOTHER.calls(), weaker.calls()]);
    is_heard_weaker(&course, &weaker, &ANOTHER);
    course.sends_nothing(1);

    course.starts_cq();
    let report = course.report_for(&ANOTHER.calls().text);
    course.sends(&format!("N5KO K1ABC {report}"));
    halt(&mut course);
    course.hears_all(&[weaker.calls()]);
    course.sends_nothing(2);
    course.ends();
}

/// Else the transmitter goes on after the operator has stopped it.
// Proves: TC-010-058
#[test]
fn after_halt_qso_who_answers_the_cq_gets_nothing_until_the_operator_calls_again() {
    nobody_is_called_after(|course| course.halts_qso());
}

/// Else the transmitter is keyed again after an emergency, with somebody at the antenna perhaps.
// Proves: TC-010-058
#[test]
fn after_an_emergency_halt_who_answers_the_cq_gets_nothing_until_the_operator_calls_again() {
    nobody_is_called_after(Course::emergency_halt);
}
