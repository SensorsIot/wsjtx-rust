//! TC-044-034 'An output power changed during a transmission counts from the next one', on the
//! assembled program with TestFakes at the OutsideThings and the test's clock.

use wsjt_rust_settings::OperatingMode;

use crate::common::course::Course;
use crate::common::program::{Alc, RadioSetup, Start, STEP_MS};
use crate::common::TestFolder;

const CQ: &str = "CQ K1ABC FN42";
const BAND: &str = "20m";
/// The highest audio drive in dB at which the radio shows no ALC ('alc_of'), and the one above it.
const GOOD_DB: i64 = -17;
const CEILING_DB: i64 = -16;

/// The operator raises the output power while he transmits, and the radio gets it only afterwards. A
/// transmission judged by a power the radio does not have yet is driven into the ALC, and a ceiling
/// found at the old power keeps the station weak at the new one.
// Proves: TC-044-034
#[test]
fn a_power_raised_on_the_air_is_judged_from_the_next_transmission_and_ends_the_ceiling() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_audio_drive(BAND, GOOD_DB);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    course.sets_power(BAND, 10);
    course.power_at_the_radio(0.1, 5 * STEP_MS);
    // A little less than the power target of 10 percent.
    course.program.cat.set(|c| {
        c.alc = Alc::FollowsTheSound;
        c.po = 0.07;
    });

    course.starts_cq();
    course.sends(CQ);
    let drive = course.program.audio_drive(BAND);
    assert_eq!(drive, Some(CEILING_DB), "one dB up for the next one");
    course.sends(CQ);
    let drive = course.program.audio_drive(BAND);
    assert_eq!(
        drive,
        Some(GOOD_DB),
        "the ALC set in one dB higher, which is the ceiling now"
    );

    course.begins(CQ);
    course.run(1000);
    course.sets_power(BAND, 100);
    course.run_until("the end of the sound", 5000, |p| {
        assert_eq!(p.audio_drive(BAND), Some(GOOD_DB), "judged by 10 percent");
        assert_eq!(p.warnings(), [], "judged by 10 percent");
        !p.keyed()
    });
    course.transmission_ends();
    assert_eq!(course.program.audio_drive(BAND), Some(GOOD_DB));
    course.power_at_the_radio(1.0, 5 * STEP_MS);

    // Much less than 100 percent, and enough for 10.
    course.program.cat.set(|c| c.po = 0.3);
    course.sends(CQ);
    let drive = course.program.audio_drive(BAND);
    assert!(
        drive > Some(CEILING_DB),
        "judged by 100 percent the drive goes up for the next one, above the ceiling of before: \
         {drive:?}"
    );
    course.halts_qso();
    course.ends();
}
