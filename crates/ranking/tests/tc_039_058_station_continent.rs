//! TC-039-058 'The station's continent kept and given', verifying CL-039-33.
//!
//! Base run: at the shack's start the operator has set the continent OC, which differs from
//! that of the shack's callsign HB9BLA (EU).

mod common;

use common::*;
use wstx_ranking::settings::Continent;
use wstx_ranking::SettingsAttribute;

fn base() -> Setup {
    Setup {
        shack_continent: Some(Continent::Oc),
        ..Setup::default()
    }
}

// Proves: TC-039-058-P
#[test]
fn set_continent_is_the_stations_continent_at_the_start() {
    let bench = Bench::start(base());
    assert_eq!(bench.ranking.own_continent(), Some(Continent::Oc));
    assert_eq!(bench.ranking.derived_continent(), Some(Continent::Eu));
}

// Factor: continentSource=ofCallsign
// Proves: TC-039-058-P
#[test]
fn without_a_setting_the_continent_is_that_of_the_shacks_callsign() {
    let bench = Bench::start(Setup::default());
    assert_eq!(bench.ranking.own_continent(), Some(Continent::Eu));
    assert_eq!(bench.ranking.derived_continent(), Some(Continent::Eu));
}

// Factor: continentSource=ofGrid
// Proves: TC-039-058-P
#[test]
fn without_a_setting_and_a_dxcc_entity_the_nearest_dxcc_entity_to_the_grid_decides() {
    // PM95's centre (35.5 N, 139 E) is nearest Japan's position of the test CountryFile.
    let bench = Bench::start(Setup {
        callsign: "ZZ9ZZ".into(),
        grid_locator: "PM95".into(),
        ..Setup::default()
    });
    assert_eq!(bench.ranking.own_continent(), Some(Continent::As));
    assert_eq!(bench.ranking.derived_continent(), None);
}

// Factor: continentSource=continentUnknown
// Proves: TC-039-058-P
#[test]
fn without_setting_dxcc_entity_and_grid_the_continent_is_unknown() {
    let bench = Bench::start(Setup {
        callsign: "ZZ9ZZ".into(),
        grid_locator: String::new(),
        ..Setup::default()
    });
    assert_eq!(bench.ranking.own_continent(), None);
    assert_eq!(bench.ranking.derived_continent(), None);
}

// Factor: trigger=settingChangesContinent
// Proves: TC-039-058-P
#[test]
fn changed_setting_changes_the_stations_continent() {
    let mut bench = Bench::start(base());
    bench.settings(SettingsAttribute::ShackContinent, |s| {
        s.shack_continent = Some(Continent::Sa)
    });
    assert_eq!(bench.ranking.own_continent(), Some(Continent::Sa));
    assert_eq!(bench.ranking.derived_continent(), Some(Continent::Eu));
}

// Factor: trigger=countryFileChangesContinent
// Proves: TC-039-058-P
#[test]
fn changed_country_file_changes_the_derived_continent_not_the_set_one() {
    let mut bench = Bench::start(base());
    bench.settings(SettingsAttribute::CountryFileInUse, |s| {
        let mut file = country_file_without("Switzerland");
        let mut moved = entity("Switzerland");
        moved.continent = Continent::Af;
        file.entries.push(entry("HB", moved));
        *s.country_file_in_use = file;
    });
    assert_eq!(bench.ranking.own_continent(), Some(Continent::Oc));
    assert_eq!(bench.ranking.derived_continent(), Some(Continent::Af));
}

// Factor: trigger=changeKeepsContinent
// Proves: TC-039-058-P
#[test]
fn change_that_keeps_the_continent_keeps_both() {
    let mut bench = Bench::start(base());
    bench.settings(SettingsAttribute::Callsign, |s| {
        s.callsign = "DL1ABC".into()
    });
    assert_eq!(bench.ranking.own_continent(), Some(Continent::Oc));
    assert_eq!(bench.ranking.derived_continent(), Some(Continent::Eu));
}

// Factor: continentSource=ofCallsign, trigger=the shack's callsign changes the continent
// Proves: TC-039-058-E
#[test]
fn changed_callsign_changes_the_continent_taken_from_it() {
    let mut bench = Bench::start(Setup::default());
    bench.settings(SettingsAttribute::Callsign, |s| {
        s.callsign = "JA1XYZ".into()
    });
    assert_eq!(bench.ranking.own_continent(), Some(Continent::As));
    assert_eq!(bench.ranking.derived_continent(), Some(Continent::As));
}

// Factor: continentSource=ofGrid, trigger=the shack's grid locator changes the continent
// Proves: TC-039-058-E
#[test]
fn changed_grid_changes_the_continent_taken_from_it() {
    let mut bench = Bench::start(Setup {
        callsign: "ZZ9ZZ".into(),
        grid_locator: "PM95".into(),
        ..Setup::default()
    });
    // FN42's centre (42.5 N, 71 W) is nearest Canada's position (45 N, 75 W).
    bench.settings(SettingsAttribute::GridLocator, |s| {
        s.grid_locator = "FN42".into()
    });
    assert_eq!(bench.ranking.own_continent(), Some(Continent::Na));
}

// Factor: continentSource=continentSet, trigger=the setting taken away
// Proves: TC-039-058-E
#[test]
fn setting_taken_away_falls_back_to_the_callsign() {
    let mut bench = Bench::start(base());
    bench.settings(SettingsAttribute::ShackContinent, |s| {
        s.shack_continent = None
    });
    assert_eq!(bench.ranking.own_continent(), Some(Continent::Eu));
}
