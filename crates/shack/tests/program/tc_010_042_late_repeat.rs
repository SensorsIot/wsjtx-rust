//! TC-010-042 'A repeat long after the QSO was logged', on the assembled program with TestFakes at
//! the OutsideThings and the test's clock. What holds at every step, the one record in the shack log
//! among it, `common::course` checks.

use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;

use crate::common::course::Course;
use crate::common::program::{RadioSetup, Start, OTHER};
use crate::common::TestFolder;

const MORE_THAN_30_MINUTES_MS: i64 = 31 * 60 * 1000;

// A very late repeat may need another answer but must never add a second QSO to the log.
// Proves: TC-010-042
#[test]
fn a_repeat_more_than_30_minutes_after_the_logged_qso_is_answered_at_the_double_click_and_not_logged_again(
) {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft8);
    let rr73 = "W9XYZ K1ABC RR73";
    course.hears("K1ABC W9XYZ EN37");
    course.double_clicks("K1ABC W9XYZ EN37");
    let report = course.report_for("K1ABC W9XYZ EN37");
    course.sends(&format!("W9XYZ K1ABC {report}"));
    course.hears("K1ABC W9XYZ R-10");
    course.logs(OTHER);
    course.sends(rr73);
    course.hears("K1ABC W9XYZ 73");
    course.sends_nothing(1);
    assert_eq!(course.records().len(), 1, "logged");

    course.run(MORE_THAN_30_MINUTES_MS);
    course.hears("K1ABC W9XYZ R-10");
    course.double_clicks("K1ABC W9XYZ R-10");
    course.sends(rr73);
    let told = course.program.in_log_already(A);
    assert!(told.is_empty(), "no second QSO was made: {told:?}");
    course.ends();
}
