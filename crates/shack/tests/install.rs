//! One install of the next version beside a program that receives, on the IC-7300 simulator and the
//! FT-8 Band Simulator. This test makes the program's settings and hands them to the driver
//! `project-settings/tests/install_simulator.py`, which runs the install tool.

use std::path::Path;
use std::process::Command;

use wsjt_rust_settings::{RadioChoice, RadioKind};

#[path = "common/mod.rs"]
mod common;

use common::program::{first_settings, free_port, put_settings};
use common::TestFolder;

fn prepared(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        panic!(
            "inconclusive: run it under the reservation simulator inside ic7300_simulator.py and \
             band_simulator.py band, which give {name}"
        )
    })
}

#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator: suite install-simulator"]
fn an_install_replaces_a_program_that_receives() {
    let folder = TestFolder::new();
    let mut settings = first_settings(format!("127.0.0.1:{}", free_port()));
    settings.input_audio_endpoint = Some(prepared("WSJT_RUST_TEST_BAND_RECORD"));
    settings.output_audio_endpoint = Some(prepared("WSJT_RUST_TEST_BAND_PLAY"));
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
        .status()
        .expect("python on the PATH");
    assert!(ended.success(), "the install: {ended}");
}
