use super::*;
use crate::settings::{CQDirectiveList, DXCCEntityList, USStateFilter};

fn keys(included: &[&str], excluded: &[&str]) -> RankingKeys {
    RankingKeys {
        bands: None,
        worked_before_thing: Vec::new(),
        worked_before_scope: None,
        worked_before_basis: None,
        region: None,
        region_continents: Vec::new(),
        minimum_snr_db: None,
        worked_since: None,
        treat73_as_cq: None,
        dxcc_entities: DXCCEntityList {
            included: Vec::new(),
            excluded: Vec::new(),
        },
        states: USStateFilter {
            included: Vec::new(),
            excluded: Vec::new(),
        },
        cq_directives: CQDirectiveList {
            included: included.iter().map(|s| s.to_string()).collect(),
            excluded: excluded.iter().map(|s| s.to_string()).collect(),
        },
        order: Vec::new(),
        calling_stations_first: true,
    }
}

fn view(cq: bool, directive: Option<&str>) -> View {
    View {
        addressee: None,
        other: Some("K1ABC".to_string()),
        first: None,
        named: Vec::new(),
        cq,
        cq_directive: directive.map(str::to_string),
        signoff: None,
        grid: None,
        state: None,
    }
}

#[test]
fn the_cq_directive_list() {
    assert!(!cq_directive_fails(
        &keys(&[], &[]),
        &view(true, Some("DX"))
    ));
    assert!(cq_directive_fails(
        &keys(&[], &["DX"]),
        &view(true, Some("dx"))
    ));
    assert!(!cq_directive_fails(
        &keys(&["POTA"], &[]),
        &view(true, Some("POTA"))
    ));
    assert!(cq_directive_fails(&keys(&["POTA"], &[]), &view(true, None)));
    assert!(cq_directive_fails(
        &keys(&["POTA"], &[]),
        &view(false, None)
    ));
}

#[test]
fn a_candidates_why_names_its_things_and_the_scope() {
    let things = [WorkedBeforeThing::Dxcc, WorkedBeforeThing::GridKey];
    assert_eq!(
        candidate_why(
            &things,
            WorkedBeforeScope::ThisBand,
            Some("20m"),
            OperatingMode::Ft8
        ),
        "new DXCC, grid on 20m"
    );
    assert_eq!(
        candidate_why(
            &things[..1],
            WorkedBeforeScope::BandOperatingMode,
            Some("20m"),
            OperatingMode::Ft4
        ),
        "new DXCC on 20m FT4"
    );
    assert_eq!(
        candidate_why(
            &things[..1],
            WorkedBeforeScope::Ever,
            Some("20m"),
            OperatingMode::Ft8
        ),
        "new DXCC"
    );
    assert_eq!(
        candidate_why(
            &[],
            WorkedBeforeScope::ThisBand,
            Some("20m"),
            OperatingMode::Ft8
        ),
        ""
    );
}

#[test]
fn a_candidates_why_names_its_things_in_the_order_of_the_names() {
    let things = [
        WorkedBeforeThing::Prefix,
        WorkedBeforeThing::CqZone,
        WorkedBeforeThing::CallsignKey,
    ];
    assert_eq!(
        candidate_why(&things, WorkedBeforeScope::Ever, None, OperatingMode::Ft8),
        "new call, CQ zone, prefix"
    );
}

#[test]
fn the_first_of_two_goes_to_the_shack() {
    let mut first = view(false, None);
    first.addressee = Some(DXpeditionAddressee::FirstCallsign);
    first.first = Some("K1ABC".to_string());
    let mut second = view(false, None);
    second.addressee = Some(DXpeditionAddressee::SecondCallsign);
    second.first = Some("HB9BLA".to_string());
    let both = [first, second];
    assert_eq!(
        first_of_two(&both, "HB9BLA"),
        Some(DXpeditionAddressee::SecondCallsign)
    );
    assert_eq!(
        first_of_two(&both, "W9XYZ"),
        Some(DXpeditionAddressee::FirstCallsign)
    );
    assert_eq!(first_of_two(&[view(true, None)], "HB9BLA"), None);
}

#[test]
fn continents_as_the_country_file_writes_them() {
    assert_eq!(continent_code(Continent::Eu), "EU");
    assert_eq!(continent_code(Continent::Sa), "SA");
}
