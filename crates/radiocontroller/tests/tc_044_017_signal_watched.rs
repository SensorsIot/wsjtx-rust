//! TC-044-017: the meters read once in each transmission, the warnings and the SWR fault
//! ('CL-044-14').

mod common;

use common::radio::{Does, Radio, X};
use common::{Setup, World, A, STEP_MS, TRANSMISSION_MS};
use wsjt_rust_radiocontroller::{
    level_finding, level_monitor, output_limits, HaltCause, LevelWarning, MeterReadings,
};
use wsjt_rust_transmit::TransmitterRefusal::SwrFaultLasts;
use wsjt_rust_transmit::TransmitterUse::{ForMessage, ForTune};

const ROW: usize = level_monitor::CONSECUTIVE_READINGS as usize;
const FAULT_SWR: f64 = level_finding::SWR_FAULT_X10 as f64 / 10.0;
const HIGH_SWR: f64 = level_monitor::SWR_HIGH_X10 as f64 / 10.0;
const HIGH_ALC: f64 = level_monitor::ALC_HIGH_PCT as f64 / 100.0;
const MIN_LEFT_MS: i64 = level_monitor::METER_MIN_REMAINING_MS;

fn linked() -> World {
    World::linked(Setup::cat().direct())
}

/// A transmission whose meters read so.
#[track_caller]
fn transmission(w: &mut World, meters: impl FnOnce(&mut Radio)) {
    w.radio.set(meters);
    w.transmission(A);
}

/// A row of readings with the condition of one warning shows it at its last one, and the first
/// reading without the condition ends it.
#[track_caller]
fn shown_from_the_row_to_the_first_without(
    w: &mut World,
    warning: LevelWarning,
    at: fn(&mut Radio),
    without: fn(&mut Radio),
) {
    for _ in 1..ROW {
        transmission(w, at);
        assert_eq!(w.twin().warnings, []);
    }
    for _ in 0..2 {
        transmission(w, at);
        assert_eq!(w.twin().warnings, [warning]);
    }
    transmission(w, without);
    assert_eq!(w.twin().warnings, []);
}

/// The station is keyed, its waveform plays, and the reading of it is in work for `answer_ms`.
#[track_caller]
fn reading_in_work(w: &mut World, answer_ms: i64) {
    w.keyed_for(A, ForMessage);
    w.radio.once(X::ReadMeter, Does::AnswersAfter(answer_ms));
    w.waveform(A, TRANSMISSION_MS, 0);
    w.until("the reading", 3000, |w| w.radio.in_work(X::ReadMeter));
}

#[track_caller]
fn fault_halts(w: &mut World, mark: usize) {
    w.until("the fault", 1000, |w| {
        w.halt_causes(mark) == [HaltCause::SwrFault]
    });
    assert_eq!(w.refusals(mark, A), [SwrFaultLasts]);
    assert_eq!(w.twin().warnings, [LevelWarning::SwrFault]);
    w.until_released();
    assert!(!w.radio.transmitting());
}

// Proves: TC-044-017-P
#[test]
fn one_reading_is_made_when_half_of_what_was_left_has_played() {
    for skip_ms in [0, 2000] {
        let mut w = linked();
        w.keyed_for(A, ForMessage);
        let mark = w.mark();
        let started = w.clock.passed_ms();
        w.waveform(A, 8000, skip_ms as usize * 48);
        w.run_ms(8500);
        let reads = w.times_of(mark, X::ReadMeter);
        assert_eq!(reads.len(), 3, "the three meters of one reading");
        let half = (8000 - skip_ms) / 2;
        let late = reads[0] - started - half;
        let prefill = output_limits::SILENCE_PREFILL_MS;
        let limit = -STEP_MS..=prefill + 3 * STEP_MS;
        assert!(limit.contains(&late), "{late} ms late");
        let meters = MeterReadings {
            alc: Some(1),
            po_pct: Some(90),
            swr_times_ten: Some(11),
        };
        assert_eq!(w.twin().meters, Some(meters));
        assert_eq!(w.twin().warnings, []);
        assert_eq!(w.halt_causes(mark), []);
    }
}

// Factor: watchReading=alcAtHigh
// Proves: TC-044-017-P
#[test]
fn a_row_of_high_alc_is_shown() {
    let mut w = linked();
    let at = |r: &mut Radio| r.alc = Some(HIGH_ALC);
    let without = |r: &mut Radio| r.alc = Some(HIGH_ALC - 0.01);
    shown_from_the_row_to_the_first_without(&mut w, LevelWarning::AlcHigh, at, without);
}

// Factor: watchReading=poAtLow
// Proves: TC-044-017-P
#[test]
fn a_row_of_low_power_is_shown() {
    let mut w = linked();
    w.set_power("20m", 80);
    const LOW_AT: f64 = 80.0 * level_monitor::PO_LOW_PCT as f64 / 10_000.0;
    let at = |r: &mut Radio| r.po = Some(LOW_AT - 0.01);
    let without = |r: &mut Radio| r.po = Some(LOW_AT);
    shown_from_the_row_to_the_first_without(&mut w, LevelWarning::PoLow, at, without);
}

// Factor: watchReading=swrAtHigh
// Proves: TC-044-017-P
#[test]
fn a_row_of_high_swr_is_shown() {
    let mut w = linked();
    let at = |r: &mut Radio| r.swr = Some(HIGH_SWR);
    let without = |r: &mut Radio| r.swr = Some(HIGH_SWR - 0.1);
    shown_from_the_row_to_the_first_without(&mut w, LevelWarning::SwrHigh, at, without);
}

// Factor: watchReading=swrAtFaultLevel
// Proves: TC-044-017-P
#[test]
fn a_fault_level_swr_halts_at_once_and_lasts_on_every_band() {
    let mut w = linked();
    w.radio.set(|r| r.swr = Some(FAULT_SWR));
    reading_in_work(&mut w, 20);
    let mark = w.mark();
    fault_halts(&mut w, mark);
    assert_eq!(w.count(mark, X::Release), 1);
    w.radio.set(|r| r.swr = Some(1.0));
    w.release(A, true);
    for band in ["20m", "40m"] {
        w.choose_band(A, band);
        w.run_ms(1000);
        let mark = w.mark();
        w.request(A, ForMessage);
        assert_eq!(w.refusals(mark, A), [SwrFaultLasts], "{band}");
    }
    assert_eq!(w.twin().warnings, [LevelWarning::SwrFault]);
}

// Factor: watchReading=swrAtFaultLevel
// Proves: TC-044-017-E
#[test]
fn an_swr_just_below_the_fault_halts_nothing() {
    let mut w = linked();
    let mark = w.mark();
    transmission(&mut w, |r| r.swr = Some(FAULT_SWR - 0.1));
    assert_eq!(w.halt_causes(mark), []);
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), []);
}

// Factor: watchReading=swrValueAbsent
// Proves: TC-044-017-P
#[test]
fn a_reading_without_an_swr_is_no_fault_and_ends_the_row() {
    let mut w = linked();
    let mark = w.mark();
    for _ in 1..ROW {
        transmission(&mut w, |r| r.swr = Some(HIGH_SWR));
    }
    transmission(&mut w, |r| r.swr = None);
    transmission(&mut w, |r| r.swr = Some(HIGH_SWR));
    assert_eq!(w.twin().warnings, []);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: watchReading=readingFailed
// Proves: TC-044-017-P
#[test]
fn a_reading_that_fails_changes_nothing() {
    let mut w = linked();
    for _ in 1..ROW {
        transmission(&mut w, |r| r.swr = Some(HIGH_SWR));
    }
    let before = w.twin();
    w.radio.once(X::ReadMeter, Does::NoAnswer);
    transmission(&mut w, |r| r.swr = Some(FAULT_SWR));
    let after = w.twin();
    assert!(after.meter_read_failed);
    assert_eq!(after.common_audio_drive, before.common_audio_drive);
    assert_eq!(after.warnings, []);
    transmission(&mut w, |r| r.swr = Some(HIGH_SWR));
    assert_eq!(w.twin().warnings, [LevelWarning::SwrHigh], "the row stands");
}

// Factor: startTime=tooLate
// Proves: TC-044-017-P
#[test]
fn a_transmission_with_too_little_left_is_not_read() {
    reads(MIN_LEFT_MS - 10, 0);
}

// Factor: startTime=tooLate
// Proves: TC-044-017-E
#[test]
fn a_transmission_with_just_enough_left_is_read() {
    reads(MIN_LEFT_MS, 3);
}

/// How many meters are read in a transmission that starts with so much of its audio left.
#[track_caller]
fn reads(left_ms: i64, meters: usize) {
    let mut w = linked();
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    let skip_ms = 12_640 - left_ms;
    w.waveform(A, 12_640, skip_ms as usize * 48);
    w.run_ms(left_ms + 500);
    assert_eq!(w.count(mark, X::ReadMeter), meters);
}

// Factor: watchReading=poAtLow powerEntry=noEntry
// Proves: TC-044-017-P
#[test]
fn without_a_power_of_the_band_no_power_is_low() {
    let mut w = linked();
    for _ in 0..=ROW {
        transmission(&mut w, |r| r.po = Some(0.01));
    }
    assert_eq!(w.twin().warnings, []);
}

// Factor: readingAt=afterItsAudio
// Proves: TC-044-017-P
#[test]
fn a_reading_counts_also_after_the_audio_of_its_transmission() {
    let mut w = linked();
    w.radio.set(|r| r.alc = Some(0.5));
    let before = w.twin().common_audio_drive;
    reading_in_work(&mut w, 200);
    w.halt_audio(A);
    assert_eq!(w.twin().meters, None);
    w.run_ms(500);
    assert_eq!(w.twin().meters.and_then(|m| m.alc), Some(50));
    assert!(w.twin().common_audio_drive < before);
}

// Factor: watchReading=swrAtFaultLevel readingAt=laterTransmission
// Proves: TC-044-017-P
#[test]
fn a_late_reading_at_fault_halts_a_later_transmission() {
    let mut w = linked();
    w.radio.set(|r| r.swr = Some(FAULT_SWR));
    reading_in_work(&mut w, 200);
    w.halt_audio(A);
    let mark = w.mark();
    w.waveform(A, TRANSMISSION_MS, 0);
    fault_halts(&mut w, mark);
}

// Factor: watchReading=swrAtFaultLevel readingAt=whileTonePlays
// Proves: TC-044-017-P
#[test]
fn a_late_reading_at_fault_ends_a_tone() {
    let mut w = linked();
    w.radio.set(|r| r.swr = Some(FAULT_SWR));
    reading_in_work(&mut w, 200);
    w.halt_audio(A);
    let mark = w.mark();
    w.tone(A, 1500.0);
    fault_halts(&mut w, mark);
    assert_eq!(w.twin().tone_level, None);
}

// Factor: watchReading=swrAtHigh betweenReadings=toneBetween
// Proves: TC-044-017-P
#[test]
fn a_tone_between_neither_adds_to_a_row_nor_ends_it() {
    let mut w = linked();
    for tone_swr in [1.0, HIGH_SWR] {
        for _ in 1..ROW {
            transmission(&mut w, |r| r.swr = Some(HIGH_SWR));
        }
        w.radio.set(|r| r.swr = Some(tone_swr));
        w.tone_for(A, ForTune);
        w.run_ms(1500);
        w.tone_off(A);
        assert_eq!(w.twin().warnings, [], "{tone_swr}");
        transmission(&mut w, |r| r.swr = Some(HIGH_SWR));
        assert_eq!(w.twin().warnings, [LevelWarning::SwrHigh], "{tone_swr}");
        transmission(&mut w, |r| r.swr = Some(1.0));
    }
}

// Factor: watchReading=swrAtHigh betweenReadings=bandChangeBetween
// Proves: TC-044-017-P
#[test]
fn a_row_runs_over_the_readings_of_every_band() {
    let mut w = linked();
    for _ in 1..ROW {
        transmission(&mut w, |r| r.swr = Some(HIGH_SWR));
    }
    w.choose_band(A, "40m");
    w.run_ms(1000);
    transmission(&mut w, |r| r.swr = Some(HIGH_SWR));
    assert_eq!(w.twin().warnings, [LevelWarning::SwrHigh]);
}
