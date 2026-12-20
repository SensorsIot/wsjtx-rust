//! The radio controller with the real ShackSettings: what it asks them to keep they take, and it
//! counts with them in the next run ('CL-044-15', 'CL-044-12'). The other tests stand on the
//! settings' part that tests/common/mod.rs does for them.

mod common;
#[path = "../../settings/tests/common/mod.rs"]
mod settings;

use common::flex::flex_choice;
use common::{cat_choice, level, power, Event, Setup, World, A};
use settings::{assert_taken, Bench, ShackState};
use wstx_radiocontroller::RadioControllerSettings;
use wstx_settings::{SettingChange, SettingsConnection, SettingsRequest};

/// The settings before anything was kept, with the rigs the radio controller gives them.
fn first_settings() -> Bench {
    let rigs = Setup::cat().rigs;
    let shack = ShackState {
        hamlib_rigs: rigs.into_iter().map(|r| r.rig).collect(),
        ..ShackState::default()
    };
    Bench::with(settings::Setup {
        shack,
        ..settings::Setup::default()
    })
}

/// What the radio controller reads of the settings; the AudioEndpoints are the test's.
fn read(bench: &Bench, audio: &RadioControllerSettings) -> RadioControllerSettings {
    let v = bench.values();
    RadioControllerSettings {
        radio: v.radio,
        slice_count: v.slice_count,
        split: v.split,
        working_frequencies: v.working_frequencies,
        station_records: v.station_records,
        remember_tx_level: v.remember_tx_level,
        remember_tune_level: v.remember_tune_level,
        kept_tx_levels: v.kept_tx_levels,
        kept_tune_levels: v.kept_tune_levels,
        kept_tx_powers: v.kept_tx_powers,
        kept_common_tx_level: v.kept_common_tx_level,
        ..audio.clone()
    }
}

/// A shack over these settings, linked; every request of the radio controller is given to them.
#[track_caller]
fn linked_over(bench: &mut Bench, setup: Setup) -> World {
    let setup = setup.with(|s| *s = read(bench, s));
    let mut w = World::new(setup);
    w.settings_take = false;
    let mark = w.mark();
    w.in_service();
    let from = w.clock.passed_ms();
    let mut given = 0;
    while !w.not_ready().is_empty() {
        assert!(w.clock.passed_ms() - from < 30_000, "a radio ready");
        w.step();
        given = give(&mut w, bench, mark, given);
    }
    w.run_ms(600);
    give(&mut w, bench, mark, given);
    w
}

/// Gives the settings each request of the radio controller since the mark but those given, and
/// the radio controller their change; the count of those given now.
#[track_caller]
fn give(w: &mut World, bench: &mut Bench, mark: usize, given: usize) -> usize {
    let requests = w.since(mark, |_, e| match e {
        Event::Save(save) => Some(save.clone()),
        _ => None,
    });
    for request in &requests[given..] {
        let request = SettingsRequest::SaveShack(request.clone());
        let answer = bench.ask(SettingsConnection::RadioControllerSettings, request);
        assert_taken(&answer);
        w.change(|s| *s = read(bench, s));
    }
    requests.len()
}

// Factor: searchOutcome=noneNamedFound
// Proves: TC-009-003-P
#[test]
fn the_settings_take_the_radio_found() {
    let mut bench = first_settings();
    assert_eq!(bench.values().radio, None);
    let w = linked_over(&mut bench, Setup::flex(1));
    assert_eq!(bench.values().radio, Some(flex_choice()));
    assert!(!w.rc.no_radio() && !w.rc.radio_differs());
    assert_eq!(w.rc.attached_letters(), [A]);
}

// Factor: nextRun=true txLevelRemembered=true
// Proves: TC-044-013-P
#[test]
fn the_settings_keep_the_levels_and_powers_for_the_next_run() {
    let mut bench = first_settings();
    let radio = Some(cat_choice("IC-7300"));
    let changes = vec![
        SettingChange::Radio(radio),
        SettingChange::RememberTxLevel(true),
    ];
    assert_taken(&bench.save(changes));

    let mut w = linked_over(&mut bench, Setup::cat().direct());
    let mark = w.mark();
    w.becomes_manual();
    w.set_level("20m", -20);
    w.set_power("20m", 70);
    give(&mut w, &mut bench, mark, 0);
    drop(w);

    let mut bench = bench.restart();
    let w = linked_over(&mut bench, Setup::cat().direct());
    let twin = w.twin();
    assert_eq!(twin.common_tx_level, -20);
    assert_eq!(twin.tx_levels, [level("20m", -20)]);
    assert_eq!(twin.tx_powers, [power("20m", 70)]);
}
