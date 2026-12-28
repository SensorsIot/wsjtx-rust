//! TC-044-028: a level found on the operator's request, over the linked Hamlib ('CL-044-23').
//!
//! It runs in the suite hamlib-simulator, with what tc_009_019_exchanges.rs needs. What the product
//! plays there is taken by the FakeOutput of the radio controller's tests. The simulator has:
//! - the ALC of the simulator is at levelMonitor::alcLimitPct or below at levelFinding::startDb
//!   and above it from some level below audioDrive::levelMaxDb on, set by the tester when the test
//!   says so;
//! - its output power stays below the power target (levelMonitor::targetPct of 100 percent, which a
//!   band without an entered output power has) and its SWR below levelFinding::swrFaultX10.
//!
//! Without the port or an answer of the simulator the test ends as inconclusive. An ALC not above its
//! limit fails it: the test cannot tell it from a finding that ended too early.
//!
//! On the real IC-7300 (common::real) the product plays to the radio's USB Audio CODEC; RF POWER is
//! `0003`, entered as 1 percent, at which the output power is not judged ('CL-044-12'), and the ALC
//! is the radio's own: it must be at the ALC limit or below at levelFinding::startDb and rise above
//! it below audioDrive::levelMaxDb with the radio's USB MOD level.
//!
//! What it proves of 'CL-044-23' over the radio's own interface: the finding starts at startDb,
//! reads the meters and goes one step up until the ALC passes the limit, and sets the level one
//! step below. On the simulator, whose output power stays at about half and so below the power
//! target, it ends with alcBeforeTarget and powerNotReached shows; on the real radio it ends with
//! levelSet, whatever output power is read, and powerNotReached does not show.

mod common;

use common::heard::codec;
use common::real::{on_the_real_radio, tester};
use common::shack::radio::X;
use common::shack::sound::scale;
use common::shack::{Setup, World, A};
use common::{civ, ends, on_the_radio, until_linked, until_slice_live};
use wsjt_rust_radiocontroller::{
    audio_drive, level_finding, level_monitor, HamlibAnswer, HamlibExchange, LevelResult,
    LevelWarning, Meter, WindowsAudio,
};
use wsjt_rust_settings::AudioDirection;

/// The radio linked; the real one hears what is played through its CODEC.
fn linked_with_an_output() -> (World, common::Log) {
    let real = on_the_real_radio();
    let mut setup = Setup::cat();
    if real {
        setup.settings.output_audio_endpoint = Some(codec(AudioDirection::Output));
    }
    let (mut w, log) = on_the_radio(setup, None, |seams| {
        if real {
            seams.audio_output = Box::new(WindowsAudio);
        }
    });
    w.in_service();
    until_linked(&mut w);
    until_slice_live(&mut w, A);
    (w, log)
}

/// The peaks of the sound played to the FakeOutput, one for each level it had, in their order. A
/// period of the tone of 1500 Hz has 32 samples, and one of them lies at its peak.
fn peaks_played(w: &World) -> Vec<f32> {
    let mut sound = w.output.last(|s| s.heard(0));
    let first = sound.iter().position(|s| *s != 0.0).unwrap_or(sound.len());
    let periods = sound.split_off(first);
    let peak = |period: &[f32]| period.iter().fold(0f32, |most, s| most.max(s.abs()));
    let (periods, _) = periods.as_chunks::<32>();
    let mut peaks: Vec<f32> = periods.iter().map(|p| peak(p)).collect();
    peaks.retain(|p| *p > 0.0);
    peaks.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
    peaks
}

/// The finding's readings of one meter since `mark`, as Hamlib's level times 100.
fn readings(log: &common::Log, mark: usize, meter: Meter) -> Vec<i64> {
    log.of(mark, X::ReadMeter)
        .iter()
        .filter(|e| e.exchange == HamlibExchange::ReadMeter(meter))
        .map(|e| match e.answer().expect("the meter of each step") {
            HamlibAnswer::Level(l) => (l * 100.0).round() as i64,
            other => panic!("{meter:?}: {other:?}"),
        })
        .collect()
}

/// The operator asks for the right audio drive. It must end below the level at which the radio's ALC
/// sets in: else every message after it is distorted. It must say that the power was not reached,
/// but not at an output power so low that the radio reads it too low: there the warning is wrong.
// Proves: TC-044-028
#[test]
#[ignore = "needs the IC-7300 simulator or the real IC-7300; see common::real"]
fn a_finding_whose_alc_passes_the_limit_before_the_power_target_sets_the_level_one_step_below() {
    let _radio = civ::keying();
    let (mut w, log) = linked_with_an_output();
    // Nothing is entered on the simulator; on the real radio the test may use only this much.
    let power_pct = if on_the_real_radio() {
        civ::permitted_pct()
    } else {
        100
    };
    let powers = w.twin().tx_powers;
    let of_band = powers.iter().find(|p| p.band == "20m");
    assert_eq!(of_band.map(|p| p.power_pct), Some(power_pct), "{powers:?}");
    let mark = log.mark();
    w.find_level(A);
    w.until("the finding", 10_000, |w| w.twin().finding);
    // The ALC at levelFinding::startDb is read before the tester raises it: the first step's
    // reading is that of startDb.
    w.until("the first ALC reading", 10_000, |_| {
        !readings(&log, mark, Meter::Alc).is_empty()
    });
    if !on_the_real_radio() {
        tester(&format!(
            "raise the ALC of the simulator above {} percent now",
            level_monitor::ALC_LIMIT_PCT
        ));
    }
    w.until("the end of the finding", 60_000, |w| !w.twin().finding);
    w.until_released();

    let alc = readings(&log, mark, Meter::Alc);
    let po = readings(&log, mark, Meter::Po);
    let steps = alc.len() as i64;
    assert!(steps >= 2, "ALC {alc:?}");
    let (last, before) = alc.split_last().expect("readings");
    assert!(
        before.iter().all(|a| *a <= level_monitor::ALC_LIMIT_PCT),
        "ALC {alc:?}"
    );
    assert!(*last > level_monitor::ALC_LIMIT_PCT, "ALC {alc:?}");
    assert!(po.len() as i64 >= steps - 1, "Po {po:?}");
    if !on_the_real_radio() {
        assert!(
            po[..alc.len() - 1]
                .iter()
                .all(|p| *p * 100 < level_monitor::TARGET_PCT * power_pct),
            "Po {po:?}"
        );
    }

    let last_db = level_finding::START_DB + (steps - 1) * audio_drive::STEP_DB;
    if !on_the_real_radio() {
        // The tone was played at each of those levels: a step changes it within a period, whose
        // peak then lies between the two.
        let played = peaks_played(&w);
        for step in 0..steps {
            let expected = scale(level_finding::START_DB + step * audio_drive::STEP_DB);
            let there = played.iter().any(|p| (p - expected).abs() < 1e-4);
            assert!(there, "no tone at {expected}: {played:?}");
        }
        let highest = played.iter().copied().fold(0.0, f32::max);
        assert!((highest - scale(last_db)).abs() < 1e-4, "{played:?}");
    }
    let found = (last_db - audio_drive::STEP_DB).max(audio_drive::LEVEL_MIN_DB);
    let (result, is_warned) = if on_the_real_radio() {
        (LevelResult::LevelSet, false)
    } else {
        (LevelResult::AlcBeforeTarget, true)
    };
    assert_eq!(w.twin().result, Some(result), "at {power_pct} percent");
    assert_eq!(w.twin().common_audio_drive, found);
    let warnings = w.twin().warnings;
    assert_eq!(
        warnings.contains(&LevelWarning::PowerNotReached),
        is_warned,
        "powerNotReached at {power_pct} percent: {warnings:?}"
    );
    ends(w);
    assert!(!civ::transmitting());
    if !on_the_real_radio() {
        // Left raised, it would lower the audio drive of the next test's sound.
        civ::until_no_alc();
    }
}
