//! TC-006-005: the level of the slice audio and its mark (CL-006-09).
//!
//! The slice audio starts at T0, with the first sample of a new start, whose block is taken one
//! block and the latency later: the measuring starts with that block. Each block holds 100 ms.
//! The audio is a square wave, whose power is the square of its amplitude in every block.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::*;
use wsjt_rust_receive::level_marks::{HIGH_ABOVE_DB, LOW_BELOW_DB};
use wsjt_rust_receive::receive_level_scale::{FULL_SCALE, LEVEL_SECONDS, MAX_DB};
use wsjt_rust_receive::{LevelMark, OperatingMode};

/// Blocks of 100 ms, after the first, until a value is due.
const BLOCKS: usize = LEVEL_SECONDS as usize * 10;
const MID: f64 = 50.0;

/// One block at this level.
fn at(db: f64) -> Vec<f32> {
    let amplitude = (10f64.powf(db / 20.0) / f64::from(FULL_SCALE)) as f32;
    square(amplitude)
}

fn square(amplitude: f32) -> Vec<f32> {
    let wave = [amplitude, -amplitude].into_iter().cycle();
    wave.take(BLOCK).collect()
}

fn feed(b: &mut Bench, block: &[f32], blocks: usize) {
    for _ in 0..blocks {
        b.feed(block);
    }
}

fn level(b: &Bench) -> (Option<i32>, Option<LevelMark>) {
    (b.receive.receive_level_db(), b.receive.level_mark())
}

/// The first value of a slice audio of these blocks.
fn first_value(block: &[f32]) -> (Option<i32>, Option<LevelMark>) {
    let mut b = Bench::at_t0(|_| ());
    feed(&mut b, block, 1 + BLOCKS);
    level(&b)
}

// Proves: TC-006-005-P
#[test]
fn second_of_audio_gives_its_level_and_each_second_a_new_one() {
    let mut b = Bench::at_t0(|_| ());
    feed(&mut b, &at(MID), BLOCKS);
    assert_eq!(level(&b), (None, None), "before the second has passed");
    feed(&mut b, &at(MID), 1);
    assert_eq!(level(&b), (Some(50), None));

    // The mean power of half a second at 60 dB and half a second of silence.
    feed(&mut b, &at(60.0), BLOCKS / 2);
    feed(&mut b, &square(0.0), BLOCKS / 2 - 1);
    assert_eq!(
        level(&b),
        (Some(50), None),
        "the value stays until the next"
    );
    feed(&mut b, &square(0.0), 1);
    assert_eq!(level(&b), (Some(57), None));
}

// Factor: audioLevel=lowLevel
// Factor: audioLevel=highLevel
// Factor: audioLevel=silence
// Factor: audioLevel=atFullScale
// Proves: TC-006-005-P
#[test]
fn level_beyond_the_marks_is_marked_low_or_high() {
    let rows = [
        ("low", at(10.0), 10, LevelMark::Low),
        ("high", at(88.0), 88, LevelMark::High),
        ("silence", square(0.0), 0, LevelMark::Low),
        ("full scale", square(1.0), MAX_DB, LevelMark::High),
    ];
    for (name, block, db, mark) in rows {
        assert_eq!(first_value(&block), (Some(db), Some(mark)), "{name}");
    }
}

// Factor: base run, at the marks' bounds and below one step; from the requirement
// Proves: TC-006-005-E
#[test]
fn level_at_a_mark_bound_is_rounded_first_and_not_marked() {
    let (low, high) = (f64::from(LOW_BELOW_DB), f64::from(HIGH_ABOVE_DB));
    let rows = [
        (low, LOW_BELOW_DB, None),
        (low - 0.45, LOW_BELOW_DB, None),
        (low - 0.55, LOW_BELOW_DB - 1, Some(LevelMark::Low)),
        (high, HIGH_ABOVE_DB, None),
        (high + 0.45, HIGH_ABOVE_DB, None),
        (high + 0.55, HIGH_ABOVE_DB + 1, Some(LevelMark::High)),
        (-6.0, 0, Some(LevelMark::Low)),
    ];
    for (db, expected, mark) in rows {
        assert_eq!(first_value(&at(db)), (Some(expected), mark), "{db} dB");
    }
}

/// The audio before a restart, at another level than the audio after it.
const BEFORE: f64 = 30.0;

/// After a restart of the measuring the value is absent for a second, and the next one holds only
/// what came since.
#[track_caller]
fn assert_measured_anew(b: &mut Bench) {
    assert_eq!(level(b), (None, None), "absent at once");
    feed(b, &at(MID), BLOCKS - 1);
    assert_eq!(level(b), (None, None), "absent before a second has passed");
    feed(b, &at(MID), 2);
    assert_eq!(level(b), (Some(50), None));
}

fn with_value_before() -> Bench {
    let mut b = Bench::at_t0(|_| ());
    feed(&mut b, &at(BEFORE), 1 + BLOCKS);
    assert_eq!(level(&b), (Some(30), None));
    feed(&mut b, &at(BEFORE), BLOCKS / 2);
    b
}

// Factor: levelRestart=newAudioStart
// Proves: TC-006-005-P
#[test]
fn new_start_of_the_audio_measures_anew() {
    let mut b = with_value_before();
    b.begin_new_start();
    feed(&mut b, &at(MID), 1);
    assert_measured_anew(&mut b);
}

// Factor: levelRestart=audioLost
// Proves: TC-006-005-P
#[test]
fn lost_audio_has_no_level_and_its_return_measures_anew() {
    let mut b = with_value_before();
    b.lose_audio();
    assert_eq!(level(&b), (None, None));
    b.wait(3000);
    assert_eq!(level(&b), (None, None));
    b.start_audio();
    feed(&mut b, &at(MID), 1);
    assert_measured_anew(&mut b);
}

// Factor: levelRestart=transmitPeriodEnded
// Proves: TC-006-005-P
#[test]
fn transmit_period_has_no_level_and_its_end_measures_anew() {
    let mut b = with_value_before();
    b.transmit();
    assert_eq!(level(&b), (None, None), "on the air");
    feed(&mut b, &at(BEFORE), 30);
    b.on_air(false);
    let left = 150 - (1 + BLOCKS + BLOCKS / 2 + 30);
    feed(&mut b, &at(BEFORE), left - 1);
    assert_eq!(level(&b), (None, None), "the rest of the transmit period");
    // The last block of the period is taken after it has ended, and may start the measuring.
    feed(&mut b, &at(BEFORE), 1);
    assert_measured_anew(&mut b);
}

// Factor: levelRestart=operatingModeChanged
// Proves: TC-006-005-P
#[test]
fn change_of_the_operating_mode_measures_anew() {
    let mut b = with_value_before();
    b.mode(OperatingMode::Ft4);
    assert_measured_anew(&mut b);
}

// Factor: base run, the clocks jump as after a sleep or a move of the PC clock; from the
// requirement
// Proves: TC-006-005-E
#[test]
fn second_is_the_time_passed_and_no_clock_moves_it() {
    let mut b = Bench::at_t0(|_| ());
    feed(&mut b, &at(MID), 1 + BLOCKS);
    // The PC clock goes ahead by less than a period: no second has passed.
    b.move_pc_clock(2000);
    feed(&mut b, &at(70.0), 2);
    assert_eq!(level(&b), (Some(50), None));
    b.move_pc_clock(-2000);
    feed(&mut b, &at(70.0), 1);
    assert_eq!(level(&b), (Some(50), None));
    // The PC sleeps: the time of the sleep has passed.
    b.sleep(5000);
    b.give(&at(70.0));
    assert_eq!(level(&b), (Some(70), None));
}

// Factor: base run, the PC clock is set back so far that the shack time is set back; from the
// requirement
// Proves: TC-006-005-E
#[test]
fn shack_time_set_back_leaves_the_level_and_its_second() {
    let mut b = Bench::at_t0(|_| ());
    feed(&mut b, &at(MID), 1 + BLOCKS);
    feed(&mut b, &at(60.0), BLOCKS / 2);
    b.move_pc_clock(-30_000);
    feed(&mut b, &square(0.0), 1);
    assert_eq!(b.sources(), 2, "the shack time is set back");
    assert_eq!(level(&b), (Some(50), None), "the value stays");
    feed(&mut b, &square(0.0), BLOCKS / 2 - 2);
    assert_eq!(level(&b), (Some(50), None), "until the second has passed");
    // The mean power of both halves of the second, the one before the set back too.
    feed(&mut b, &square(0.0), 1);
    assert_eq!(level(&b), (Some(57), None));
}
