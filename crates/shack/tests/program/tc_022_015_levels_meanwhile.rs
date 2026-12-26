//! TC-022-015 'A start without settings, asked and answered' ('CL-005-24'): what the transmitter
//! twin takes for its own values while the settings ask. That such a value holds in the run shows
//! only at the twin, so the settings stand here with their real neighbours, in the assembled
//! program.

use wsjt_rust_radiocontroller::SetTxPower;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{BandLevel, BandPower, SettingsQuestion};
use wsjt_rust_shack::ShackLife;
use wsjt_rust_ui::{ShackAct, ShackValue, ShackValueName};

use crate::common::program::{kept_settings, taken, RadioSetup, Start, TestProgram, PERIOD_MS};
use crate::common::TestFolder;

fn audio_drives(program: &TestProgram) -> Vec<BandLevel> {
    match program.shack_value(ShackValueName::AudioDrives) {
        Some(ShackValue::AudioDrives(levels)) => levels,
        _ => Vec::new(),
    }
}

fn tx_powers(program: &TestProgram) -> Vec<BandPower> {
    match program.shack_value(ShackValueName::TxPowers) {
        Some(ShackValue::TxPowers(powers)) => powers,
        _ => Vec::new(),
    }
}

fn power(band: &str, power_pct: i64) -> BandPower {
    BandPower {
        band: band.into(),
        power_pct,
    }
}

/// The operator's SetTxPower, taken and shown.
#[track_caller]
fn set_power(program: &TestProgram, set: &BandPower) {
    let request = SetTxPower {
        band: set.band.clone(),
        power_pct: set.power_pct,
    };
    let answer = program.shack_act(ShackAct::SetTxPower(request));
    assert!(taken(&answer), "{answer:?}");
    program.run_until("the output power shown", |p| tx_powers(p).contains(set));
}

// Factor: otherRequest=partsOwn, a level and an output power of the transmitter twin
// Proves: TC-022-015-E
#[test]
fn levels_taken_while_the_settings_ask_hold_and_are_kept_with_the_next_change_of_one() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut program = TestProgram::start(&start);
    program.wait_asking();
    // The station's band takes its level ('CL-044-12'), and the operator sets an output power.
    program.run_until("the level of A's band", |p| {
        let band = p.band_of(A);
        audio_drives(p)
            .iter()
            .any(|l| Some(&l.band) == band.as_ref())
    });
    let levels = audio_drives(&program);
    let first = power("20m", 50);
    set_power(&program, &first);
    program.run(PERIOD_MS);
    assert_eq!(program.life(), ShackLife::AwaitingSettings);
    assert_eq!(program.settings_question(), Some(SettingsQuestion::Open));
    assert!(kept_settings(&start.data_directory).is_none());

    // The new settings do not hold them, and they hold in the run all the same.
    assert!(taken(&program.create_settings()));
    program.wait_in_service();
    program.run(PERIOD_MS);
    let kept = program.settings_kept();
    assert_eq!(kept.kept_audio_drives, [], "their keeping failed");
    assert_eq!(kept.kept_tx_powers, [], "their keeping failed");
    assert_eq!(audio_drives(&program), levels);
    assert_eq!(tx_powers(&program), std::slice::from_ref(&first));

    // The twin's next request for each names what it took before too.
    let second = power("40m", 30);
    set_power(&program, &second);
    program.name_radio();
    program.wait_stations_active_after_asking();
    let answer = program.choose_band(A, "40m");
    assert!(taken(&answer), "{answer:?}");
    program.run_until("the level of 40m", |p| {
        audio_drives(p).iter().any(|l| l.band == "40m")
    });
    program.wait_audio_drives_kept();
    let shown = audio_drives(&program);
    assert!(levels.iter().all(|l| shown.contains(l)), "{shown:?}");
    let kept = program.settings_kept();
    assert_eq!(kept.kept_audio_drives, shown);
    assert_eq!(kept.kept_tx_powers, [first, second]);

    let next = program.restart(&start);
    assert_eq!(audio_drives(&next), kept.kept_audio_drives, "taken up");
    assert_eq!(tx_powers(&next), kept.kept_tx_powers, "taken up");
}
