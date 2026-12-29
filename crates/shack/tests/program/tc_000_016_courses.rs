//! TC-000-016 'The page's connection lost and back': its course, on the assembled program with
//! TestFakes at the OutsideThings and the test's clock. What holds in every course,
//! `common::course` checks at each step. The page is a WebSocket client of the test.

use wsjt_rust_settings::OperatingMode;

use crate::common::course::{Course, Other, OTHER_HZ};
use crate::common::json::Json;
use crate::common::program::{page, page_opened, RadioSetup, Start};
use crate::common::TestFolder;

const CQ: &str = "CQ K1ABC FN42";

/// Whether one message of the page's opening has this member with this value, both as JSON writes
/// them.
fn shows(opening: &[Json], name: &str, value: &str) -> bool {
    let member = format!("\"{name}\":{value}");
    opening
        .iter()
        .any(|message| message.write().contains(&member))
}

// Reopening the page must restore the current display without starting a transmission.
// Proves: TC-000-016
#[test]
fn a_page_that_comes_back_shows_the_present_state_and_nothing_is_sent_because_of_it() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    let first = page(&course.program);
    course.hears_ranked(&Other::new("W9XYZ", "EN37", OTHER_HZ));
    drop(first);
    course.hears_ranked(&Other::new("N5KO", "EM12", OTHER_HZ));
    let (second, opening) = page_opened(&course.program);
    assert!(shows(&opening, "content", "\"CQ N5KO EM12\""));
    assert!(!shows(&opening, "content", "\"CQ W9XYZ EN37\""));
    assert!(shows(&opening, "message_to_send", "null"));
    course.sends_nothing(2);

    course.starts_cq();
    course.begins(CQ);
    course.run(1000);
    drop(second);
    course.run(1000);
    let (third, opening) = page_opened(&course.program);
    assert!(shows(&opening, "on_air", "true"));
    assert!(shows(&opening, "message_to_send", &format!("\"{CQ}\"")));
    course.transmission_ends();
    course.sends(CQ);

    drop(third);
    course.halts_qso();
    let (_fourth, opening) = page_opened(&course.program);
    assert!(shows(&opening, "on_air", "false"));
    assert!(shows(&opening, "message_to_send", "null"));
    course.ends();
}
