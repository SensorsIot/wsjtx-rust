//! TC-009-003 at the binding to Hamlib: the rigs the linked Hamlib registers ('CL-044-15').
//! Reading them opens nothing.

use std::collections::BTreeSet;

use wsjt_rust_hamlib::LinkedHamlib;
use wsjt_rust_radiocontroller::{HamlibSeam, RegisteredRig};

/// The rig of this manufacturer and model name.
#[track_caller]
fn rig<'a>(rigs: &'a [RegisteredRig], manufacturer: &str, model_name: &str) -> &'a RegisteredRig {
    let is = |r: &&RegisteredRig| {
        (r.rig.manufacturer.trim(), r.rig.model_name.trim()) == (manufacturer, model_name)
    };
    let found: Vec<&RegisteredRig> = rigs.iter().filter(is).collect();
    assert_eq!(found.len(), 1, "{manufacturer} {model_name}");
    found[0]
}

// Factor: radioKind=cat
// Proves: TC-009-003-P
#[test]
fn every_rig_of_hamlib_is_given_with_its_port_type() {
    let hamlib = LinkedHamlib::new();
    let rigs = hamlib.rigs();
    let ic_7300 = rig(&rigs, "Icom", "IC-7300");
    assert!(ic_7300.rig.on_serial_port);
    let rates = ic_7300.lowest_serial_rate..=ic_7300.highest_serial_rate;
    assert!(
        rates.contains(&115_200),
        "the rate of the simulator: {rates:?}"
    );
    assert!(ic_7300.timeout_ms > 0);
    // Rigs of other backends of Hamlib.
    for (manufacturer, model_name) in [
        ("Yaesu", "FT-991"),
        ("Kenwood", "TS-590S"),
        ("Elecraft", "K3"),
    ] {
        let rig = rig(&rigs, manufacturer, model_name);
        assert!(rig.rig.on_serial_port, "{rig:?}");
    }
    // Those Settings::radioList names as no rigs on a serial port.
    for (manufacturer, model_name) in [
        ("Hamlib", "Dummy"),
        ("Hamlib", "NET rigctl"),
        ("FLRig", "FLRig"),
    ] {
        let rig = rig(&rigs, manufacturer, model_name);
        assert!(!rig.rig.on_serial_port, "{rig:?}");
    }
    let models: BTreeSet<u32> = rigs.iter().map(|r| r.model.0).collect();
    assert_eq!(models.len(), rigs.len(), "each rig once");
    assert_eq!(hamlib.rigs(), rigs, "the same order each time");
}
