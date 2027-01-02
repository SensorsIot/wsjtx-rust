//! TC-009-029 'Each break in the sound of a transmission stands in the journal', on the assembled
//! program with TestFakes at the OutsideThings and the test's clock. That the output's thread finds
//! its AudioEndpoint dry is a test of its own in the radio controller.

use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;

use crate::common::course::Course;
use crate::common::program::{InputBreak, RadioSetup, Start, STEP_MS};
use crate::common::TestFolder;
use crate::tc_000_022_courses::{utc, Lines};

const CQ: &str = "CQ K1ABC FN42";

/// The operator who hears of a disturbed signal reads in the journal whether his PC or the way to
/// his radio broke it. A line too many, or one with the wrong cause, sends him to look in the wrong
/// place; without a line he does not look at all.
// Proves: TC-009-029
#[test]
fn a_break_in_the_program_and_one_windows_reports_each_stand_in_the_journal_once_and_no_end_does() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);

    // A break in the received sound while nothing is sent, and a message without a break.
    course.program.audio.input_breaks(InputBreak::OnTheWay);
    course.run(5 * STEP_MS);
    course.starts_cq();
    course.sends(CQ);

    course.begins(CQ);
    course.run(1000);
    let in_program = course.program.clock.now();
    course.program.audio.output_breaks();
    course.run(1000);
    let by_windows = course.program.clock.now();
    course.program.audio.input_breaks(InputBreak::OnTheWay);
    course.run(1000);
    course.program.audio.input_breaks(InputBreak::ReadLate);
    course.transmission_ends();

    // The input goes and comes back within the message: Windows marks the first data of the opening.
    course.begins(CQ);
    course.program.audio.input_there(false);
    course.run_until("the input gone", 5 * STEP_MS, |p| !p.receive_ready(A));
    course.input_comes_back();
    course.run_until("the input open again", 4000, |p| p.receive_ready(A));
    assert!(course.program.keyed(), "inconclusive: the message is over");
    course.transmission_ends();

    course.starts_cq();
    course.begins(CQ);
    course.run(1000);
    course.emergency_halt();
    course.starts_cq();
    course.begins(CQ);
    course.run(1000);
    course.audio_goes();
    course.audio_comes_back();
    course.run(10_000);
    course.closes();

    let lines = Lines::read(&course.program.data_directory);
    let breaks = lines.with("signal broken");
    let [first, second] = breaks[..] else {
        panic!("one line for each of the two breaks and no other: {breaks:?}");
    };
    for (line, words, from) in [
        (first, "in the program", in_program),
        (second, "reported by Windows", by_windows),
    ] {
        let (at, told) = line.split_at(utc(from).len());
        let latest = utc(from + 3 * STEP_MS);
        assert!(
            *utc(from) <= *at && *at <= *latest,
            "the UTC time of the break, from {} to {latest}: {line}",
            utc(from)
        );
        assert!(
            told.starts_with(" A ") && told.contains(words),
            "a break of OwnStation A, {words}: {line}"
        );
    }
}
