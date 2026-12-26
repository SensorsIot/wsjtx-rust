//! TC-044-013: the audio drive of each band, set by the operator, found, and corrected from the
//! readings of the transmissions ('CL-044-12').

mod common;

use common::radio::{Does, X};
use common::{cat_settings, level, power, Setup, World, A, TRANSMISSION_MS};
use wsjt_rust_radiocontroller::{
    audio_drive, level_monitor, BandLevel, ExchangeFailure, LevelMode, RadioControllerSettings,
};
use wsjt_rust_settings::{OperatingMode, SettingChange};
use wsjt_rust_transmit::TransmitterUse::{ForLevelFinding, ForMessage, ForTune};

/// The common level the settings keep at first.
const KEPT_DB: i64 = -10;
const STEP_DB: i64 = audio_drive::STEP_DB;
const MIN_DB: i64 = audio_drive::LEVEL_MIN_DB;
const MAX_DB: i64 = audio_drive::LEVEL_MAX_DB;

fn linked_with(change: impl FnOnce(&mut RadioControllerSettings)) -> World {
    World::linked(Setup::cat().with(change).direct())
}

fn linked() -> World {
    linked_with(|_| ())
}

#[track_caller]
fn manual_with(change: impl FnOnce(&mut RadioControllerSettings)) -> World {
    let mut w = linked_with(change);
    w.becomes_manual();
    w
}

fn common_level(w: &World) -> i64 {
    w.twin().common_audio_drive
}

/// The audio drive in dB of what the output has played from that frame on, for an audio with this
/// peak.
fn drive_heard(w: &World, from_frame: usize, peak: f64) -> f64 {
    let heard = w.output.last(|s| s.heard(0));
    let loudest = heard[from_frame..].iter().fold(0.0_f32, |a, b| a.max(*b));
    let scale = f64::from(loudest) / peak / audio_drive::PLAYBACK_SCALE;
    20.0 * scale.log10()
}

fn frames_played(w: &World) -> usize {
    w.output.last(|s| s.played as usize)
}

/// The peak of common::waveform_of.
const WAVEFORM_PEAK: f64 = 0.5;

/// A transmission is played at this level.
#[track_caller]
fn transmission_plays_at(w: &mut World, drive_db: i64) {
    let from = frames_played(w);
    w.transmission(A);
    let heard = drive_heard(w, from, WAVEFORM_PEAK);
    assert!((heard - drive_db as f64).abs() < 0.01, "{heard} dB");
}

/// Transmissions whose meters read so, one after the other, and the common level after each.
#[track_caller]
fn levels_after(w: &mut World, readings: &[(f64, f64)]) -> Vec<i64> {
    let after = |(alc, po): &(f64, f64)| {
        let (alc, po) = (*alc, *po);
        w.radio.set(|r| {
            r.alc = Some(alc);
            r.po = Some(po);
        });
        w.transmission(A);
        common_level(w)
    };
    readings.iter().map(after).collect()
}

/// The ALC limit and the power target of a band without a power, on Hamlib's scale.
const ALC_LIMIT: f64 = level_monitor::ALC_LIMIT_PCT as f64 / 100.0;
const TARGET: f64 = level_monitor::TARGET_PCT as f64 / 100.0;
/// Below the ALC limit and at the power target of a band at 100 % or without a power: no move.
const WITHIN: (f64, f64) = (ALC_LIMIT - 0.01, TARGET);
const ALC_ABOVE: (f64, f64) = (0.2, TARGET);
/// An ALC above 0 and below the limit, and an output power below the target.
const PO_BELOW_TARGET: (f64, f64) = (ALC_LIMIT - 0.01, 0.5);

/// The last KeptAudioDrives the transmitter twin asked the settings to keep since the mark.
#[track_caller]
fn last_kept_levels(w: &World, mark: usize) -> Vec<BandLevel> {
    let mut kept = w.saved(mark).into_iter().filter_map(|c| match c {
        SettingChange::KeptAudioDrives(levels) => Some(levels),
        _ => None,
    });
    kept.next_back().expect("KeptAudioDrives asked for")
}

// Proves: TC-044-013-P
#[test]
fn a_level_set_becomes_the_bands_and_the_common_one_and_a_new_band_starts_from_it() {
    let mut w = manual_with(|_| ());
    let mark = w.mark();
    w.set_level("20m", -15);
    assert_eq!(common_level(&w), -15);
    assert_eq!(w.twin().audio_drives, [level("20m", -15)]);
    let saved = w.saved(mark);
    assert!(
        saved.contains(&SettingChange::KeptCommonAudioDrive(-15)),
        "{saved:?}"
    );
    assert_eq!(last_kept_levels(&w, mark), [level("20m", -15)]);
    transmission_plays_at(&mut w, -15);
    w.choose_band(A, "40m");
    assert!(w.twin().audio_drives.contains(&level("40m", -15)));
    w.run_ms(1000);
    transmission_plays_at(&mut w, -15);
    assert_eq!(w.twin().tone_level, None);
    w.set_level("40m", -30);
    assert_eq!(common_level(&w), -30);
    let levels = w.twin().audio_drives;
    assert_eq!(levels.len(), 2, "{levels:?}");
    assert!(levels.contains(&level("20m", -15)), "{levels:?}");
    assert!(levels.contains(&level("40m", -30)), "{levels:?}");
    let kept = last_kept_levels(&w, mark);
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert!(kept.contains(&level("20m", -15)) && kept.contains(&level("40m", -30)));
    w.choose_band(A, "20m");
    w.run_ms(1000);
    transmission_plays_at(&mut w, -15);
}

// Factor: bandEntry=withEntry
// Proves: TC-044-013-P
#[test]
fn the_entry_of_the_band_counts() {
    let mut w = linked_with(|s| {
        s.kept_audio_drives = vec![level("40m", -25), level("20m", -20)];
        s.kept_tx_powers = vec![power("20m", 60)];
    });
    transmission_plays_at(&mut w, -20);
    assert_eq!(w.twin().tx_powers, [power("20m", 60)]);
    assert_eq!(w.radio.state.borrow().output_power, 0.6);
}

// Factor: bandEntry=bandNotKnown
// Proves: TC-044-013-P
#[test]
fn without_a_band_the_common_level_counts_and_no_reading_corrects_it() {
    let mut w = linked_with(|s| {
        s.working_frequencies = Vec::new();
    });
    assert_eq!(w.slice(A).band, None);
    assert_eq!(levels_after(&mut w, &[ALC_ABOVE, ALC_ABOVE]), [KEPT_DB; 2]);
    transmission_plays_at(&mut w, KEPT_DB);
}

// Factor: levelChangeAt=duringTransmission
// Proves: TC-044-013-P
#[test]
fn a_transmission_keeps_the_level_of_its_start() {
    let mut w = manual_with(|_| ());
    w.keyed_for(A, ForMessage);
    w.waveform(A, TRANSMISSION_MS, 0);
    w.run_ms(1000);
    w.set_level("20m", -20);
    assert_eq!(common_level(&w), -20);
    let from = frames_played(&w);
    w.run_ms(1500);
    let heard = drive_heard(&w, from, WAVEFORM_PEAK);
    assert!((heard - KEPT_DB as f64).abs() < 0.01, "{heard} dB");
    w.run_ms(1000);
    w.release(A, false);
    w.until_released();
    transmission_plays_at(&mut w, -20);
}

// Factor: levelChangeAt=duringTuneTone
// Proves: TC-044-013-P
#[test]
fn a_tune_tone_follows_the_level_at_once_and_after_it_the_bands_level_counts() {
    let mut w = manual_with(|_| ());
    assert_eq!(w.twin().tone_level, None);
    let levels = w.twin().audio_drives;
    w.tone_for(A, ForTune);
    assert_eq!(w.twin().tone_level, Some(KEPT_DB));
    w.set_level("20m", -20);
    assert_eq!(w.twin().tone_level, Some(-20));
    w.run_ms(200);
    let from = frames_played(&w);
    w.run_ms(500);
    let heard = drive_heard(&w, from, 1.0);
    assert!((heard + 20.0).abs() < 0.01, "{heard} dB");
    assert_eq!(w.twin().audio_drives, levels, "the tone leaves audioDrives");
    w.tone_off(A);
    assert_eq!(w.twin().tone_level, None);
    assert_eq!(w.twin().audio_drives, levels);
    assert_eq!(common_level(&w), KEPT_DB, "no level set outside a tone");
    transmission_plays_at(&mut w, KEPT_DB);
}

// Factor: levelChangeAt=afterFinding
// Proves: TC-044-013-P
#[test]
fn the_next_transmission_takes_the_level_found() {
    let mut w = linked();
    let found = find(&mut w);
    assert_ne!(found, KEPT_DB);
    transmission_plays_at(&mut w, found);
}

/// A finding whose output power reaches the target some steps above its start, and the level it
/// found.
#[track_caller]
fn find(w: &mut World) -> i64 {
    w.radio
        .set(|r| (r.alc, r.po) = (Some(0.0), Some(PO_BELOW_TARGET.1)));
    w.tone_for(A, ForLevelFinding);
    let start = w.twin().tone_level.expect("a tone");
    w.until("some steps", 5000, |w| {
        w.twin().tone_level == Some(start + 3 * STEP_DB)
    });
    w.radio
        .set(|r| (r.alc, r.po) = (Some(WITHIN.0), Some(WITHIN.1)));
    w.until("the end of the finding", 2000, |w| !w.twin().finding);
    w.until_released();
    common_level(w)
}

// Factor: levelAsked=levelOutOfRange
// Proves: TC-044-013-N
#[test]
fn a_level_or_a_power_outside_its_range_changes_nothing() {
    let mut w = manual_with(|_| ());
    let mark = w.mark();
    for drive_db in [MIN_DB - 1, MAX_DB + 1] {
        w.set_level("20m", drive_db);
        assert_eq!(common_level(&w), KEPT_DB, "{drive_db}");
    }
    for power_pct in [-1, 0, 101] {
        w.set_power("20m", power_pct);
        assert_eq!(w.twin().tx_powers, [], "{power_pct}");
    }
    assert_eq!(w.saved(mark), []);
}

// Factor: levelAsked=levelOutOfRange
// Proves: TC-044-013-E
#[test]
fn the_ends_of_both_ranges_are_taken() {
    let mut w = manual_with(|_| ());
    for drive_db in [MIN_DB, MAX_DB] {
        w.set_level("20m", drive_db);
        assert_eq!(common_level(&w), drive_db);
    }
    for power_pct in [1, 100] {
        w.set_power("20m", power_pct);
        assert_eq!(w.twin().tx_powers, [power("20m", power_pct)]);
    }
}

// Factor: levelAsked=whileAutomatic
// Proves: TC-044-013-P
#[test]
fn in_automatic_a_level_is_not_taken_and_a_power_is() {
    let mut w = linked();
    assert_eq!(w.twin().level_mode, LevelMode::Automatic);
    let mark = w.mark();
    w.set_level("20m", -20);
    assert_eq!(common_level(&w), KEPT_DB);
    assert_eq!(w.saved(mark), []);
    w.set_power("20m", 50);
    assert_eq!(w.twin().tx_powers, [power("20m", 50)]);
    let kept = SettingChange::KeptTxPowers(vec![power("20m", 50)]);
    assert_eq!(w.saved(mark), [kept]);
    w.run_ms(1000);
    assert_eq!(w.radio.state.borrow().output_power, 0.5);
}

// Factor: driveReading=alcAboveLimit
// Proves: TC-044-013-P
#[test]
fn an_alc_above_its_limit_lowers_the_level_one_step() {
    let mut w = linked();
    let lower = KEPT_DB - STEP_DB;
    let mark = w.mark();
    assert_eq!(levels_after(&mut w, &[ALC_ABOVE, WITHIN]), [lower; 2]);
    assert_eq!(w.twin().audio_drives, [level("20m", lower)]);
    let saved = w.saved(mark);
    assert_eq!(saved.len(), 2, "{saved:?}");
    assert!(
        saved.contains(&SettingChange::KeptCommonAudioDrive(lower)),
        "{saved:?}"
    );
    let kept = SettingChange::KeptAudioDrives(vec![level("20m", lower)]);
    assert!(saved.contains(&kept), "{saved:?}");
    transmission_plays_at(&mut w, lower);
}

// Factor: driveReading=alcAboveLimit
// Proves: TC-044-013-E
#[test]
fn the_level_falls_from_the_first_percent_above_a_limit() {
    let mut w = linked();
    let lower = KEPT_DB - STEP_DB;
    let alc = [(ALC_LIMIT, TARGET), (ALC_LIMIT + 0.01, TARGET)];
    assert_eq!(levels_after(&mut w, &alc), [KEPT_DB, lower]);
    w.set_power("20m", 50);
    let power = [(WITHIN.0, 0.5), (WITHIN.0, 0.51)];
    assert_eq!(levels_after(&mut w, &power), [lower, lower - STEP_DB]);
}

// Factor: driveReading=poBelowTarget
// Proves: TC-044-013-P
#[test]
fn a_power_below_the_target_at_a_low_alc_raises_the_level_one_step() {
    let mut w = linked();
    w.set_power("20m", 100);
    let higher = KEPT_DB + STEP_DB;
    let readings = [PO_BELOW_TARGET, WITHIN];
    assert_eq!(levels_after(&mut w, &readings), [higher; 2]);
}

// Factor: driveReading=poBelowTarget
// Proves: TC-044-013-E
#[test]
fn the_level_rises_only_below_the_target_of_the_bands_power_and_below_the_alc_limit() {
    let mut w = linked();
    let band_pct = 50;
    w.set_power("20m", band_pct);
    let target = (band_pct * level_monitor::TARGET_PCT) as f64 / 10_000.0;
    let readings = [
        (0.0, target),
        (ALC_LIMIT, target - 0.01),
        (ALC_LIMIT - 0.01, target - 0.01),
    ];
    let levels = [KEPT_DB, KEPT_DB, KEPT_DB + STEP_DB];
    assert_eq!(levels_after(&mut w, &readings), levels);
}

// Proves: TC-044-013-E
#[test]
fn a_correction_stops_at_the_ends_of_the_range() {
    for (kept, reading) in [(MIN_DB, ALC_ABOVE), (MAX_DB, PO_BELOW_TARGET)] {
        let mut w = linked_with(|s| s.kept_common_audio_drive = kept);
        w.set_power("20m", 100);
        assert_eq!(levels_after(&mut w, &[reading]), [kept]);
    }
}

/// The level was raised and lowered again by the next reading: what it rose to is the ceiling.
#[track_caller]
fn with_a_ceiling() -> World {
    let mut w = linked();
    w.set_power("20m", 100);
    let raised = KEPT_DB + STEP_DB;
    let readings = [PO_BELOW_TARGET, ALC_ABOVE];
    assert_eq!(levels_after(&mut w, &readings), [raised, KEPT_DB]);
    w
}

// Factor: driveReading=raiseThenAboveLimit
// Proves: TC-044-013-P
#[test]
fn a_level_does_not_go_up_again_to_one_the_next_reading_lowered() {
    let mut w = with_a_ceiling();
    let readings = [PO_BELOW_TARGET, WITHIN, PO_BELOW_TARGET];
    assert_eq!(levels_after(&mut w, &readings), [KEPT_DB; 3]);
}

// Factor: driveReading=raiseThenAboveLimit ceilingEnd=outputPower
// Proves: TC-044-013-P
#[test]
fn another_power_of_the_band_ends_its_ceiling() {
    let mut w = with_a_ceiling();
    w.set_power("20m", 99);
    assert_eq!(common_level(&w), KEPT_DB, "the band keeps its level");
    let raised = KEPT_DB + STEP_DB;
    assert_eq!(levels_after(&mut w, &[PO_BELOW_TARGET]), [raised]);
}

// Factor: driveReading=raiseThenAboveLimit ceilingEnd=levelFound
// Proves: TC-044-013-P
#[test]
fn a_level_found_ends_the_ceiling() {
    let mut w = with_a_ceiling();
    let found = find(&mut w);
    let steps = KEPT_DB + STEP_DB - found;
    let raising = vec![PO_BELOW_TARGET; steps as usize];
    let levels = levels_after(&mut w, &raising);
    assert_eq!(levels.last(), Some(&(KEPT_DB + STEP_DB)));
}

// Factor: driveReading=raiseThenAboveLimit ceilingEnd=otherBand
// Proves: TC-044-013-P
#[test]
fn a_ceiling_caps_no_other_band() {
    let mut w = with_a_ceiling();
    w.set_power("40m", 100);
    w.choose_band(A, "40m");
    w.run_ms(1000);
    let raised = KEPT_DB + STEP_DB;
    assert_eq!(levels_after(&mut w, &[PO_BELOW_TARGET]), [raised]);
}

// Factor: driveReading=alcAbsent
// Proves: TC-044-013-P
#[test]
fn without_an_alc_the_level_is_the_operators_and_no_reading_moves_it() {
    let mut w = manual_with(|_| ());
    w.set_power("20m", 50);
    w.transmission(A);
    let read = w.twin().meters.expect("a reading");
    assert!(read.po_pct > Some(50), "above the band's power");
    assert_eq!(common_level(&w), KEPT_DB);
}

// Factor: driveReading=whileFinding
// Proves: TC-044-013-P
#[test]
fn a_reading_of_a_transmission_corrects_nothing_while_a_level_is_found() {
    let mut w = linked();
    w.radio.set(|r| r.alc = Some(ALC_ABOVE.0));
    w.keyed_for(A, ForMessage);
    w.waveform(A, TRANSMISSION_MS, 0);
    w.until("the reading", 3000, |w| w.radio.in_work(X::ReadMeter));
    w.release(A, false);
    let mark = w.mark();
    w.request(A, ForLevelFinding);
    w.until("the finding", 10_000, |w| {
        assert_eq!(w.refusals(mark, A), []);
        w.twin().finding
    });
    w.run_ms(200);
    assert_eq!(common_level(&w), KEPT_DB);
}

// Factor: driveReading=poBelowTarget powerEntry=noEntry
// Proves: TC-044-013-P
#[test]
fn without_a_power_of_the_band_the_level_rises_below_the_target_of_the_radios_maximum() {
    let mut w = linked();
    assert_eq!(w.twin().tx_powers, []);
    let readings = [(WITHIN.0, TARGET), (WITHIN.0, TARGET - 0.01)];
    assert_eq!(
        levels_after(&mut w, &readings),
        [KEPT_DB, KEPT_DB + STEP_DB]
    );
}

// Factor: nextRun=true
// Proves: TC-044-013-P
#[test]
fn the_next_run_starts_with_the_levels_kept() {
    let mut w = manual_with(|s| s.remember_tune_level = true);
    w.set_level("20m", -20);
    w.set_power("20m", 70);
    w.tone_for(A, ForTune);
    w.set_level("20m", -33);
    w.tone_off(A);
    let (before, kept) = (w.twin(), w.settings.clone());
    let next = World::new(Setup::cat().with(|s| *s = kept)).twin();
    assert_eq!(next.common_audio_drive, before.common_audio_drive);
    assert_eq!(next.audio_drives, before.audio_drives);
    assert_eq!(next.tune_levels, before.tune_levels);
    assert_eq!(next.tx_powers, before.tx_powers);
    assert_eq!(next.tune_levels, [level("20m", -33)]);
}

// Factor: nextRun=true
// Proves: TC-044-013-P
#[test]
fn in_the_next_run_a_band_without_a_level_starts_from_the_last_level_set() {
    let mut w = manual_with(|_| ());
    w.set_level("20m", -22);
    assert!(!w.twin().audio_drives.iter().any(|l| l.band == "40m"));
    let kept = w.settings.clone();
    assert_eq!(kept.kept_common_audio_drive, -22);
    let mut next = World::linked(Setup::cat().with(|s| *s = kept).direct());
    next.becomes_manual();
    assert_eq!(common_level(&next), -22);
    next.choose_band(A, "40m");
    assert!(next.twin().audio_drives.contains(&level("40m", -22)));
    next.run_ms(1000);
    transmission_plays_at(&mut next, -22);
}

// Factor: levelChangeAt=duringTuneTone tuneLevelMemory=remembered
// Proves: TC-044-013-P
#[test]
fn a_remembered_tune_level_is_the_tones_own() {
    let mut w = manual_with(|s| s.remember_tune_level = true);
    assert_eq!(w.twin().tune_levels, [level("20m", KEPT_DB)]);
    w.tone_for(A, ForTune);
    let mark = w.mark();
    w.set_level("20m", -25);
    assert_eq!(w.twin().tone_level, Some(-25));
    assert_eq!(w.twin().tune_levels, [level("20m", -25)]);
    let kept = SettingChange::KeptTuneLevels(vec![level("20m", -25)]);
    assert_eq!(w.saved(mark), [kept]);
    w.tone_off(A);
    assert_eq!(common_level(&w), KEPT_DB);
    transmission_plays_at(&mut w, KEPT_DB);
    w.tone_for(A, ForTune);
    assert_eq!(w.twin().tone_level, Some(-25));
}

// Proves: TC-044-013-N
#[test]
fn while_the_tune_memory_is_off_kept_tune_levels_count_for_nothing_and_stay() {
    let kept = RadioControllerSettings {
        kept_audio_drives: vec![level("20m", -20)],
        kept_tune_levels: vec![level("20m", -21)],
        kept_tx_powers: vec![power("20m", 50)],
        ..cat_settings()
    };
    let mut w = World::new(Setup::cat().with(|s| *s = kept).direct());
    let mark = w.mark();
    w.link();
    let twin = w.twin();
    assert_eq!(twin.tune_levels, []);
    assert_eq!(
        twin.audio_drives,
        [level("20m", -20)],
        "kept levels count always"
    );
    assert_eq!(
        twin.tx_powers,
        [power("20m", 50)],
        "kept powers count always"
    );
    assert_eq!(w.radio.state.borrow().output_power, 0.5);
    w.tone_for(A, ForTune);
    assert_eq!(w.twin().tone_level, Some(-20));
    w.tone_off(A);
    transmission_plays_at(&mut w, -20);
    w.set_power("20m", 60);
    let saved = w.saved(mark);
    let tune = saved
        .iter()
        .any(|c| matches!(c, SettingChange::KeptTuneLevels(_)));
    assert!(!tune, "{saved:?}");
    assert_eq!(w.settings.kept_tune_levels, [level("20m", -21)]);
}

// Proves: TC-044-013-N
#[test]
fn a_level_set_ends_the_result_and_a_correction_does_not() {
    let mut w = linked();
    find(&mut w);
    let result = w.twin().result;
    assert!(result.is_some());
    levels_after(&mut w, &[ALC_ABOVE]);
    assert_eq!(w.twin().result, result);
    w.becomes_manual();
    assert_eq!(w.twin().result, result);
    w.set_level("20m", -20);
    assert_eq!(w.twin().result, None);
}

// Factor: driveReading=alcAboveLimit
// Proves: TC-044-013-N
#[test]
fn a_reading_that_fails_moves_no_level() {
    let mut w = linked();
    let refused = Does::Fails(ExchangeFailure::Timeout);
    w.radio.once(X::ReadMeter, refused);
    assert_eq!(levels_after(&mut w, &[ALC_ABOVE]), [KEPT_DB]);
    assert!(w.twin().meter_read_failed);
}

// Factor: bandEntry=withEntry
// Proves: TC-044-013-P
#[test]
fn another_operating_mode_on_the_band_keeps_its_level() {
    let mut w = linked_with(|s| {
        s.kept_audio_drives = vec![level("20m", -20)];
    });
    w.station_changes(A, |s| s.operating_mode = OperatingMode::Ft4);
    w.run_ms(1000);
    transmission_plays_at(&mut w, -20);
}
