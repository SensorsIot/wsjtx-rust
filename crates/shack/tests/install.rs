//! One install of the next version beside a program that receives, on the IC-7300 simulator and the
//! FT-8 Band Simulator. This test judges the serial port or the address of the IC-7300 simulator,
//! makes the program's settings and hands both to the driver
//! `project-settings/tests/install_simulator.py`, which runs the install tool. It tests that tool and
//! not the product, so it proves no VerificationCase.

use std::path::Path;
use std::process::Command;

use wsjt_rust_settings::{RadioChoice, RadioKind};

#[path = "common/mod.rs"]
mod common;

use common::band_sound::ADDRESS_VARIABLE;
use common::program::{first_settings, free_port, put_settings, simulator_port_given};
use common::TestFolder;

#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator: suite install-simulator"]
fn an_install_replaces_a_program_that_receives() {
    let port = simulator_port_given();
    // The driver reads it, and gives it to the programs it has installed.
    assert!(
        std::env::var_os(ADDRESS_VARIABLE).is_some(),
        "inconclusive: run it under the reservation simulator inside ic7300_simulator.py and \
         band_simulator.py band, which give {ADDRESS_VARIABLE}"
    );
    let folder = TestFolder::new();
    let mut settings = first_settings(format!("127.0.0.1:{}", free_port()));
    settings.radio = Some(RadioChoice {
        model: "Icom IC-7300".into(),
        kind: RadioKind::Cat,
        slices_offered: 1,
    });
    assert!(!settings.reception_reports_sent && !settings.psk_spots_read);
    assert!(settings.udp_targets.is_empty() && settings.lotw_station_locations.is_empty());
    put_settings(&folder.join("Local").join("wsjt-rust"), settings);

    let driver = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../project-settings/tests/install_simulator.py");
    let ended = Command::new("python")
        .arg(driver)
        .arg(folder.path())
        .arg(port)
        .status()
        .expect("python on the PATH");
    assert!(ended.success(), "the install: {ended}");
}

/// No simulator is needed: the child stops at the port.
#[test]
fn the_install_judges_its_port_before_the_sound_and_the_driver() {
    common::program::judges_its_port_first("an_install_replaces_a_program_that_receives");
}
