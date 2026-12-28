//! TC-000-021 'The audio drive brought in order during a transmission': its courses, on the
//! assembled program with TestFakes at the OutsideThings and the test's clock. What holds in every
//! course, `common::course` checks at each step: a message goes out to its end as one sound without
//! a gap.

use std::cell::Cell;

use wsjt_rust_radiocontroller::{audio_drive, level_monitor, LevelWarning};
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;

use crate::common::course::Course;
use crate::common::program::{Alc, RadioSetup, Start, TestProgram, STEP_MS};
use crate::common::TestFolder;

const CQ: &str = "CQ K1ABC FN42";
const BAND: &str = "20m";
/// The highest audio drive in dB that keeps the ALC limit at the simulated radio ('alc_of').
const GOOD_DB: i64 = -17;

/// The latest a reading comes after the one before it, with the steps of the clock it takes.
const NEXT_READING_MS: i64 =
    audio_drive::TUNE_READ_MS + audio_drive::METER_READ_MAX_MS + 3 * STEP_MS;

/// The peaks in dB of the last sound.
fn last_peaks_db(program: &TestProgram) -> Vec<i64> {
    let tones = program.audio.tones();
    program.audio.peaks_db(tones.last().expect("a sound"))
}

/// A band used first at 0 dB overdrives the radio, and the radio's ALC falls slowly. The shack has it
/// in order before the first transmission ends and keeps what it found: else the signal is broad for
/// a quarter of an hour. Nor does it take a falling ALC for a drive still too high: else the station
/// is far weaker than it need be.
// Proves: TC-000-021
#[test]
fn a_band_first_used_at_0_db_is_within_the_alc_limit_before_the_first_ft4_transmission_ends() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    assert_eq!(course.program.audio_drive(BAND), Some(0), "a first use");
    course.program.cat.set(|c| c.alc = Alc::FollowsTheSound);

    course.starts_cq();
    course.begins(CQ);
    // After the sound the ALC falls whatever the drive: the last one while it plays counts.
    let alc_at_the_end = Cell::new(None);
    course.run_until("the end of the sound", 6000, |p| {
        if p.audio.plays() {
            alc_at_the_end.set(Some(p.cat.alc_shown() * 100.0));
        }
        !p.keyed()
    });
    course.transmission_ends();
    let first = last_peaks_db(&course.program);
    assert_eq!(first.first(), Some(&0), "it starts at 0 dB: {first:?}");
    let alc_pct = alc_at_the_end.get().expect("an ALC while the sound plays");
    assert!(
        alc_pct <= level_monitor::ALC_LIMIT_PCT as f64,
        "the ALC is within its limit before the first transmission ends: {alc_pct} percent, played \
         at {first:?} dB"
    );
    let found = *first.last().expect("a level");
    assert!(
        (GOOD_DB - 2..=GOOD_DB).contains(&found),
        "the drive found is at most 2 dB below {GOOD_DB} dB, the highest one that keeps the ALC \
         limit: played at {first:?} dB"
    );
    assert_eq!(course.program.audio_drive(BAND), Some(found));

    course.sends(CQ);
    assert_eq!(
        last_peaks_db(&course.program),
        [found],
        "the next transmission plays at the drive found"
    );
    course.halts_qso();
    course.ends();
}

/// Much less power goes out than requested. The shack first does what it can, and warns the operator
/// only when it can do no more: else he looks for a fault that is none, or calls without being
/// heard and does not know it.
// Proves: TC-000-021
#[test]
fn power_missing_raises_the_drive_in_the_transmission_and_warns_only_at_its_highest() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_audio_drive(BAND, -8);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    course.program.cat.set(|c| {
        c.alc = Alc::Shows(0.0);
        c.po = 0.2;
    });

    course.starts_cq();
    course.begins(CQ);
    let highest = Some(audio_drive::LEVEL_MAX_DB);
    course.run_until("the audio drive at its highest", 3000, |p| {
        assert_eq!(p.warnings(), [], "no warning while the drive can go up");
        p.audio_drive(BAND) == highest
    });
    course.run_until("the warning of the low power", NEXT_READING_MS, |p| {
        p.warnings() == [LevelWarning::PoLow]
    });
    assert!(course.program.on_air(A), "the transmission goes on");

    course.program.cat.set(|c| c.po = 0.9);
    course.run_until("the end of the warning", NEXT_READING_MS, |p| {
        p.warnings().is_empty()
    });
    assert!(
        course.program.on_air(A),
        "the warning goes with the first good reading, in the same transmission"
    );
    course.transmission_ends();
    let played = last_peaks_db(&course.program);
    assert_eq!(
        (played.first(), played.last()),
        (Some(&-8), Some(&0)),
        "the raise is in the sound that goes out: {played:?}"
    );
    course.halts_qso();
    course.ends();
}
