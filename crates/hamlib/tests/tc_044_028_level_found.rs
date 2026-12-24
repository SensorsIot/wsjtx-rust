//! TC-044-028: a level found on the operator's request, with the radio and the output
//! AudioEndpoint real ('CL-044-23').
//!
//! It runs only in the suite hamlib-simulator, with what tc_009_019_exchanges.rs needs, and:
//! - the Hi-Fi Cable of VB-Audio, its "Hi-Fi Cable Input" not muted and at its full volume, is
//!   the sound input of the simulated radio;
//! - the ALC of the simulator is at levelMonitor::alcLimitPct or below at levelFinding::startDb
//!   and above it from some level below txLevel::levelMaxDb on, set by the tester when the test
//!   says so;
//! - its output power stays below the power target (levelMonitor::targetPct of 100: the band has
//!   no entry of txPowers) and its SWR below levelFinding::swrFaultX10.
//!
//! Without the cable, COM4 or an answer of the simulator the test ends as inconclusive. An ALC not
//! above its limit fails it: the test cannot tell it from a finding that ended too early.
//!
//! On the real IC-7300 (common::real) the product plays to the radio's USB Audio CODEC; RF POWER
//! `0003` keeps the output power below the power target, and the ALC is the radio's own: it must
//! be at the ALC limit or below at levelFinding::startDb and rise above it below
//! txLevel::levelMaxDb with the radio's USB MOD level.
//!
//! What it proves of 'CL-044-23' over the radio's own interface: the finding starts at startDb,
//! reads the meters and goes one step up while neither the ALC limit nor the power target is
//! reached, and ends where the ALC passes the limit first: one step below, alcBeforeTarget, the
//! level set and powerNotReached shown. Neither the simulator (its output power stays at about
//! half) nor the real radio at RF POWER `0003` reaches the power target, so the end levelSet is
//! proven on the fake radio by TC-044-026 alone.

mod common;

use common::cables::{id_of, HIFI_IN};
use common::real::{on_the_real_radio, play_endpoint, tester};
use common::shack::radio::X;
use common::shack::{Setup, World, A};
use common::{civ, ends, on_the_radio, until_linked, until_slice_live};
use wsjt_rust_radiocontroller::{
    level_finding, level_monitor, tx_level, HamlibAnswer, HamlibExchange, LevelResult,
    LevelWarning, Meter, WindowsAudio,
};
use wsjt_rust_settings::AudioDirection;

/// The radio linked, its sound input fed by the cable or, on the real radio, by its CODEC.
fn linked_with_the_cable() -> (World, common::Log) {
    let output = if on_the_real_radio() {
        play_endpoint()
    } else {
        id_of(HIFI_IN, AudioDirection::Output)
    };
    let setup = Setup::cat().with(|s| s.output_audio_endpoint = Some(output));
    let (mut w, log) = on_the_radio(setup, None, |seams| {
        seams.audio_output = Box::new(WindowsAudio);
    });
    w.in_service();
    until_linked(&mut w);
    until_slice_live(&mut w, A);
    (w, log)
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

// Proves: TC-044-028-P
#[test]
#[ignore = "needs the IC-7300 simulator and the Hi-Fi Cable, or the real IC-7300; see common::real"]
fn a_finding_whose_alc_passes_the_limit_before_the_power_target_sets_the_level_one_step_below() {
    let _radio = civ::keying();
    let (mut w, log) = linked_with_the_cable();
    assert!(
        w.twin().tx_powers.is_empty(),
        "the band has an output power, which the settings of the test do not hold"
    );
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
    assert!(
        po[..alc.len() - 1]
            .iter()
            .all(|p| *p < level_monitor::TARGET_PCT),
        "Po {po:?}"
    );

    let last_db = level_finding::START_DB + (steps - 1) * tx_level::STEP_DB;
    let found = (last_db - tx_level::STEP_DB).max(tx_level::LEVEL_MIN_DB);
    assert_eq!(w.twin().result, Some(LevelResult::AlcBeforeTarget));
    assert_eq!(w.twin().common_tx_level, found);
    assert!(
        w.twin().warnings.contains(&LevelWarning::PowerNotReached),
        "{:?}",
        w.twin().warnings
    );
    ends(w);
    assert!(!civ::transmitting());
}
