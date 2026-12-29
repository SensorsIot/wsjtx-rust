//! TC-000-023 'The audio drive brought in order from one transmission to the next, each at one
//! level': its courses, on the assembled program with TestFakes at the OutsideThings and the test's
//! clock. What holds in every course, `common::course` checks at each step: a message goes out to its
//! end as one sound without a gap.

use std::cell::Cell;

use wsjt_rust_radiocontroller::LevelWarning;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;

use crate::common::course::Course;
use crate::common::program::{Alc, RadioSetup, Start, TestProgram, STEP_MS};
use crate::common::TestFolder;

const CQ: &str = "CQ K1ABC FN42";
const BAND: &str = "20m";
/// The highest audio drive in dB that keeps the ALC limit at the simulated radio ('alc_of').
const GOOD_DB: i64 = -17;
/// The ALC limit in percent.
const ALC_LIMIT_PCT: f64 = 2.0;

/// The peaks in dB of the last sound, each once where it stays.
fn last_peaks_db(program: &TestProgram) -> Vec<i64> {
    let tones = program.audio.tones();
    program.audio.peaks_db(tones.last().expect("a sound"))
}

/// The CQ goes out in the next own period: the peaks of its sound, and the highest ALC the radio
/// showed in it, in percent.
#[track_caller]
fn sends_cq(course: &mut Course) -> (Vec<i64>, f64) {
    course.begins(CQ);
    let highest = Cell::new(0.0_f64);
    course.run_until("the end of the sound", 6000, |p| {
        if p.audio.plays() {
            highest.set(highest.get().max(p.cat.alc_shown() * 100.0));
        }
        !p.keyed()
    });
    course.transmission_ends();
    (last_peaks_db(&course.program), highest.get())
}

/// A band used first at 0 dB overdrives the radio. A jump of the level in a message disturbs others
/// beside the signal, so each message keeps its level; the next one starts as much lower as the ALC
/// asks, else the signal is broad for a quarter of an hour.
// Proves: TC-000-023
#[test]
fn a_band_first_used_at_0_db_is_within_the_alc_limit_in_the_third_message_each_at_one_level() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    assert_eq!(course.program.audio_drive(BAND), Some(0), "a first use");
    course.program.cat.set(|c| c.alc = Alc::FollowsTheSound);

    course.starts_cq();
    // An ALC of 78 percent is 76 over the limit, at 6 percent for each dB; one of 25 is 23 over.
    for (which, level_db) in [("first", 0), ("second", -13), ("third", GOOD_DB)] {
        let (played, alc_pct) = sends_cq(&mut course);
        assert_eq!(
            played,
            [level_db],
            "the {which} message plays at one level, the one the ALC of the message before asks for"
        );
        let within = alc_pct <= ALC_LIMIT_PCT;
        assert_eq!(
            within,
            level_db == GOOD_DB,
            "{which}: ALC {alc_pct} percent"
        );
    }
    let (played, _) = sends_cq(&mut course);
    assert_eq!(played, [GOOD_DB], "the drive found stays");
    course.halts_qso();
    course.ends();
}

/// Much less power goes out than requested. The shack first does what it can, and warns the operator
/// only when it can do no more: else he looks for a fault that is none, or calls without being
/// heard and does not know it.
// Proves: TC-000-023
#[test]
fn power_missing_raises_the_drive_by_3_db_for_the_next_message_and_warns_only_at_its_highest() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_audio_drive(BAND, -5);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    course.program.cat.set(|c| {
        c.alc = Alc::Shows(0.0);
        c.po = 0.2;
    });

    course.starts_cq();
    for level_db in [-5, -2] {
        course.begins(CQ);
        course.run_until("the end of the sound", 6000, |p| {
            assert_eq!(p.warnings(), [], "no warning while the drive can go up");
            !p.keyed()
        });
        course.transmission_ends();
        let played = last_peaks_db(&course.program);
        assert_eq!(played, [level_db], "one level to the last sample");
    }

    course.begins(CQ);
    course.run_until("the warning of the low power", 2000, |p| {
        p.warnings() == [LevelWarning::PoLow]
    });
    assert!(course.program.on_air(A), "the transmission goes on");
    course.program.cat.set(|c| c.po = 0.9);
    course.run_until("the end of the warning", 1500 + STEP_MS, |p| {
        p.warnings().is_empty()
    });
    assert!(
        course.program.on_air(A),
        "the warning goes with the first good reading, in the same transmission"
    );
    course.transmission_ends();
    let played = last_peaks_db(&course.program);
    assert_eq!(played, [0], "the highest drive, at one level");
    course.halts_qso();
    course.ends();
}

/// At a small output power the radio's meter reads far too low though the drive is right. Believed, it
/// drives the radio far into the ALC, and the signal is broad for a whole message, again and again.
// Proves: TC-000-023
#[test]
fn at_10_percent_a_power_meter_that_reads_1_never_drives_a_message_far_into_the_alc() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_audio_drive(BAND, GOOD_DB);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    course.sets_power(BAND, 10);
    course.power_at_the_radio(0.1, 5 * STEP_MS);
    course.program.cat.set(|c| {
        c.alc = Alc::FollowsTheSound;
        c.po = 0.01;
    });

    let mut messages = Vec::new();
    for _ in 0..2 {
        // The CQ ends by itself after some calls without an answer.
        course.starts_cq();
        for _ in 0..4 {
            messages.push(sends_cq(&mut course));
        }
        course.halts_qso();
    }
    for (at, (played, alc_pct)) in messages.iter().enumerate() {
        let message = at + 1;
        assert_eq!(
            played.len(),
            1,
            "message {message} at one level: {messages:?}"
        );
        let most = if message < 6 { 20.0 } else { ALC_LIMIT_PCT };
        assert!(
            *alc_pct <= most,
            "message {message} has an ALC of at most {most} percent; (levels in dB, highest ALC): \
             {messages:?}"
        );
    }
    course.ends();
}
