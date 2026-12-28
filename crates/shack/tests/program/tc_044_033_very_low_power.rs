//! TC-044-033 'A low reading at a very low output power: no audio drive raised at the ALC limit, no
//! poLow', on the assembled program with TestFakes at the OutsideThings and the test's clock.

use wsjt_rust_radiocontroller::{level_monitor, LevelWarning};
use wsjt_rust_settings::OperatingMode;

use crate::common::course::Course;
use crate::common::program::{Alc, RadioSetup, Start, STEP_MS};
use crate::common::TestFolder;

const CQ: &str = "CQ K1ABC FN42";
const BAND: &str = "20m";
const DRIVE_DB: i64 = -10;

/// At 5 percent the radio's meter reads the output power far too low, also when all is well. The
/// shack must not believe it: else it drives the radio into the ALC, or warns in every transmission.
/// At 6 percent the reading counts.
// Proves: TC-044-033
#[test]
fn at_5_percent_a_low_power_reading_moves_no_drive_and_warns_of_nothing_and_at_6_it_warns() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_audio_drive(BAND, DRIVE_DB);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    course.program.cat.set(|c| {
        c.alc = Alc::Shows(level_monitor::ALC_LIMIT_PCT as f64 / 100.0);
        c.po = 0.01;
    });

    course.sets_power(BAND, 5);
    course.power_at_the_radio(0.05, 5 * STEP_MS);
    course.starts_cq();
    course.begins(CQ);
    // Up to the last steps of the transmission.
    course.run_until("4 s of the transmission", 5000, |p| {
        assert_eq!(p.warnings(), [], "no warning by a power not judged");
        assert_eq!(p.audio_drive(BAND), Some(DRIVE_DB), "at the ALC limit");
        let tones = p.audio.tones();
        tones.last().is_some_and(|t| t.to_ms - t.from_ms > 4000.0)
    });
    course.transmission_ends();
    assert_eq!(course.program.audio_drive(BAND), Some(DRIVE_DB));
    assert_eq!(course.program.warnings(), []);

    course.sets_power(BAND, 6);
    course.power_at_the_radio(0.06, 5 * STEP_MS);
    course.sends(CQ);
    assert_eq!(
        course.program.warnings(),
        [LevelWarning::PoLow],
        "at 6 percent the same reading is much too low, and the drive cannot go up"
    );
    assert_eq!(course.program.audio_drive(BAND), Some(DRIVE_DB));
    course.halts_qso();
    course.ends();
}
