//! TC-044-029: the readings of a Tune tone, and the tone that clears an SWR fault ('CL-044-21').

mod common;

use common::radio::{Does, X};
use common::{Event, Setup, World, A};
use wsjt_rust_radiocontroller::{
    audio_drive, level_finding, ALCKnown, HaltCause, LevelMode, LevelWarning,
    RadioControllerSettings,
};
use wsjt_rust_transmit::TransmitterRefusal::SwrFaultLasts;
use wsjt_rust_transmit::TransmitterUse::{ForLevelFinding, ForMessage, ForTune};

const KEPT_DB: i64 = -10;
const START_DB: i64 = level_finding::START_DB;
const STEP_DB: i64 = audio_drive::STEP_DB;
const FAULT_SWR: f64 = level_finding::SWR_FAULT_X10 as f64 / 10.0;
const CLEAN_SWR: f64 = FAULT_SWR - 0.1;

fn linked() -> World {
    World::linked(Setup::cat().direct())
}

/// An SWR fault lasts, the station made its own halt, and the SWR is clean from now on.
#[track_caller]
fn under_fault(change: impl FnOnce(&mut RadioControllerSettings)) -> World {
    let mut w = World::linked(Setup::cat().with(change).direct());
    w.radio.set(|r| r.swr = Some(FAULT_SWR));
    let mark = w.mark();
    w.keyed_for(A, ForMessage);
    w.waveform(A, 3000, 0);
    w.until("the fault", 5000, |w| {
        w.halt_causes(mark) == [HaltCause::SwrFault]
    });
    w.until_released();
    w.release(A, true);
    w.radio.set(|r| r.swr = Some(CLEAN_SWR));
    assert!(fault_shown(&w));
    w
}

fn fault_shown(w: &World) -> bool {
    w.twin().warnings.contains(&LevelWarning::SwrFault)
}

/// The levels the tone plays at from now on, until `so`.
#[track_caller]
fn levels_until(w: &mut World, so: impl Fn(&World) -> bool) -> Vec<i64> {
    let mut levels: Vec<i64> = Vec::new();
    let end = w.clock.passed_ms() + 60_000;
    loop {
        let level = w.twin().tone_level;
        if level.is_some() && level != levels.last().copied() {
            levels.extend(level);
        }
        if so(w) {
            return levels;
        }
        assert!(w.clock.passed_ms() < end, "after {levels:?}");
        w.step();
    }
}

#[track_caller]
fn tone_ended_at_fault(w: &mut World, mark: usize) {
    w.until("the end of the tone", 3000, |w| {
        w.refusals(mark, A) == [SwrFaultLasts]
    });
    w.until_released();
    assert!(fault_shown(w));
    assert_eq!(w.twin().tone_level, None);
}

// Proves: TC-044-029-P
#[test]
fn a_tone_is_read_at_its_start_and_every_second_after() {
    for (alc, known, mode) in [
        (Some(0.05), ALCKnown::Available, LevelMode::Automatic),
        (None, ALCKnown::Unavailable, LevelMode::Manual),
    ] {
        let mut w = linked();
        assert_eq!(w.twin().alc_known, ALCKnown::Unknown);
        w.radio.set(|r| r.alc = alc);
        let mark = w.mark();
        w.tone_for(A, ForTune);
        let started = w.when(mark, &Event::AudioStarted(A))[0];
        w.run_ms(3 * audio_drive::TUNE_READ_MS + 200);
        let reads = w.times_of(mark, X::ReadMeter);
        assert_eq!(reads.len(), 4 * 3, "four readings of three meters");
        for (n, read) in reads.iter().step_by(3).enumerate() {
            let late = read - started - n as i64 * audio_drive::TUNE_READ_MS;
            assert!((-10..=50).contains(&late), "{late} ms late");
        }
        let twin = w.twin();
        assert_eq!((twin.alc_known, twin.level_mode), (known, mode));
        assert_eq!(twin.meters.and_then(|m| m.po_pct), Some(90));
        assert_eq!(twin.tone_level, Some(KEPT_DB));
        assert_eq!(w.halt_causes(mark), []);
    }
}

// Factor: faultPresent=true
// Proves: TC-044-029-P
#[test]
fn a_tone_steps_up_to_its_level_and_clears_the_fault_there() {
    let mut w = under_fault(|_| ());
    let mark = w.mark();
    w.tone_for(A, ForTune);
    let levels = levels_until(&mut w, |w| !fault_shown(w));
    let steps = (KEPT_DB - START_DB) / STEP_DB;
    let expected: Vec<i64> = (0..=steps).map(|n| START_DB + n * STEP_DB).collect();
    assert_eq!(levels, expected);
    let reads = w.times_of(mark, X::ReadMeter);
    assert_eq!(reads.len(), expected.len() * 3, "one reading at each level");
    let settle = level_finding::SETTLE_MS;
    for pair in reads.windows(4).step_by(3) {
        let gap = pair[3] - pair[2];
        assert!((settle..settle + 50).contains(&gap), "{gap}");
    }
    w.run_ms(2000);
    assert!(w.approved(A), "the tone goes on");
    assert_eq!(w.twin().tone_level, Some(KEPT_DB));
    w.tone_off(A);
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), []);
}

// Factor: faultPresent=true tuneCourse=faultAgain
// Proves: TC-044-029-P
#[test]
fn a_fault_level_swr_in_the_tone_ends_it_and_the_fault_lasts() {
    let mut w = under_fault(|_| ());
    w.tone_for(A, ForTune);
    w.run_ms(2000);
    w.radio.set(|r| r.swr = Some(FAULT_SWR));
    let mark = w.mark();
    tone_ended_at_fault(&mut w, mark);
}

// Factor: tuneCourse=tuneReadingFails
// Proves: TC-044-029-P
#[test]
fn a_reading_that_fails_leaves_the_tone_without_a_fault() {
    let mut w = linked();
    let mark = w.mark();
    w.tone_for(A, ForTune);
    w.run_ms(500);
    let meters = w.twin().meters;
    w.radio.once(X::ReadMeter, Does::NoAnswer);
    w.until("the failed reading", 2000, |w| w.twin().meter_read_failed);
    assert_eq!(w.twin().meters, meters);
    w.run_ms(2000);
    assert!(w.approved(A));
    assert!(!w.twin().meter_read_failed, "the next reading succeeds");
    assert_eq!(w.refusals(mark, A), []);
    assert_eq!(w.twin().warnings, []);
}

// Factor: faultPresent=true tuneCourse=readingFailsUnderFault
// Proves: TC-044-029-P
#[test]
fn a_reading_that_fails_under_a_fault_ends_the_tone() {
    let mut w = under_fault(|_| ());
    w.tone_for(A, ForTune);
    w.run_ms(1000);
    w.radio.once(X::ReadMeter, Does::NoAnswer);
    let mark = w.mark();
    tone_ended_at_fault(&mut w, mark);
}

// Factor: faultPresent=true bandLevelAtTune=belowStart
// Proves: TC-044-029-P
#[test]
fn a_level_below_the_start_is_where_the_tone_starts_and_clears_the_fault() {
    let low = START_DB - 5;
    let mut w = under_fault(|s| s.kept_common_audio_drive = low);
    w.tone_for(A, ForTune);
    let levels = levels_until(&mut w, |w| !fault_shown(w));
    assert_eq!(levels, [low]);
}

// Factor: dueWhileOpen=due
// Proves: TC-044-029-P
#[test]
fn a_reading_due_while_one_is_open_is_made_when_that_one_is_over() {
    let mut w = linked();
    w.tone_for(A, ForTune);
    w.run_ms(500);
    w.radio.once(X::ReadMeter, Does::CallHangs);
    let mark = w.mark();
    let held = 2 * audio_drive::TUNE_READ_MS + 300;
    w.until("the reading", 1000, |w| w.radio.in_work(X::ReadMeter));
    w.run_ms(held);
    assert_eq!(w.count(mark, X::ReadMeter), 1);
    w.radio.call_returns();
    w.run_ms(50);
    assert!(w.count(mark, X::ReadMeter) >= 2, "made at once");
    w.run_ms(100);
    assert_eq!(w.count(mark, X::ReadMeter), 4, "one reading, not two");
}

// Factor: tuneCourse=clean
// Proves: TC-044-029-E
#[test]
fn a_tone_without_a_fault_before_ends_at_a_fault_level_swr_only() {
    let mut w = linked();
    w.radio.set(|r| r.swr = Some(CLEAN_SWR));
    let mark = w.mark();
    w.tone_for(A, ForTune);
    w.run_ms(2500);
    assert_eq!(w.twin().warnings, []);
    w.radio.set(|r| r.swr = Some(FAULT_SWR));
    tone_ended_at_fault(&mut w, mark);
    assert_eq!(w.halt_causes(mark), [HaltCause::SwrFault]);
}

// Factor: faultPresent=true
// Proves: TC-044-029-N
#[test]
fn a_level_finding_ends_no_swr_fault() {
    let mut w = under_fault(|_| ());
    w.radio.set(|r| r.alc = Some(0.05));
    w.tone_for(A, ForLevelFinding);
    w.until("the end of the finding", 5000, |w| !w.twin().finding);
    assert!(fault_shown(&w));
    let mark = w.mark();
    w.until_released();
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), [SwrFaultLasts]);
}
