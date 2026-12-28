//! TC-044-035 'A level finding at a very low output power ends without powerNotReached', on the
//! assembled program with TestFakes at the OutsideThings and the test's clock.

use wsjt_rust_radiocontroller::{LevelResult, LevelWarning};
use wsjt_rust_settings::OperatingMode;

use crate::common::course::Course;
use crate::common::program::{Alc, RadioSetup, Start, STEP_MS};
use crate::common::TestFolder;

const BAND: &str = "20m";
/// The audio drive before, which no finding here gives.
const DRIVE_DB: i64 = -10;
/// One dB below -16 dB, the first audio drive with an ALC above the limit ('Alc::FollowsTheSound').
const FOUND_DB: i64 = -17;

/// At 5 percent the radio's meter reads the output power far too low, also when all is well: the
/// operator who sets the level there must get it, and no warning that the power is not reached. At
/// 6 percent the reading counts, and a real lack of power must not stay unseen.
// Proves: TC-044-035
#[test]
fn a_level_found_at_5_percent_is_set_whatever_power_is_read_and_at_6_the_power_is_not_reached() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_audio_drive(BAND, DRIVE_DB);
    let mut course = Course::start(&start, OperatingMode::Ft8);
    course.program.cat.set(|c| {
        c.alc = Alc::FollowsTheSound;
        c.po = 0.01;
    });

    course.sets_power(BAND, 5);
    course.power_at_the_radio(0.05, 5 * STEP_MS);
    let result = course.finds_level();
    assert_eq!(
        result,
        Some(LevelResult::LevelSet),
        "at 5 percent the power read is not judged"
    );
    assert_eq!(
        course.program.warnings(),
        [],
        "no warning by a power not judged"
    );
    assert_eq!(
        course.program.audio_drive(BAND),
        Some(FOUND_DB),
        "one dB below the first audio drive with an ALC above the limit"
    );

    course.sets_power(BAND, 6);
    course.power_at_the_radio(0.06, 5 * STEP_MS);
    let result = course.finds_level();
    assert_eq!(
        result,
        Some(LevelResult::AlcBeforeTarget),
        "at 6 percent the same reading is much too low"
    );
    assert_eq!(
        course.program.warnings(),
        [LevelWarning::PowerNotReached],
        "the operator is told that the power is not reached"
    );
    course.ends();
}
