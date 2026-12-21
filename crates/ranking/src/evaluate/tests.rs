use super::*;
use crate::settings::{CQDirectiveList, DXCCEntityList, USStateFilter};

fn keys(included: &[&str], excluded: &[&str]) -> RankingKeys {
    RankingKeys {
        bands: None,
        skip_worked: None,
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

fn item(other: Option<&str>, criteria: &[i64], snr: i32, frequency_hz: f64, number: u32) -> Item {
    let decoded = DecodedMessage {
        content: String::new(),
        frequency_hz,
        period_start_ms: 0,
        snr_db: snr,
        dt_s: 0.0,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: None,
        message_number: number,
        for_rx_frequency: false,
    };
    Item {
        entry: Entry {
            message: RankedMessage {
                decoded_message: decoded,
                dxpedition_addressee: None,
                rank: None,
                result_kind: None,
                grey: false,
                why: None,
                contest_result: None,
                dxcc_entity: None,
                grid_distance: None,
                flags: Vec::new(),
                callsign_standing: None,
                highlight: None,
            },
            other: other.map(str::to_string),
            calls_station: false,
            dxcc_name: None,
        },
        group: None,
        names_station: other.is_some(),
        criteria: if other.is_some() {
            criteria.to_vec()
        } else {
            Vec::new()
        },
        number,
        second_of_two: false,
        most_wanted: None,
    }
}

fn numbers(mut items: Vec<Item>) -> Vec<u32> {
    items.sort_by(compare);
    items.iter().map(|i| i.number).collect()
}

#[test]
fn a_message_naming_no_station_comes_after_every_unranked_one_naming_one() {
    // The nameless ones are stronger, lower and earlier; the named ones lose every criterion.
    let items = vec![
        item(None, &[], 20, 500.0, 1),
        item(Some("K1ABC"), &[i64::MAX, i64::MAX], -24, 2900.0, 9),
        item(None, &[], 10, 500.0, 2),
        item(Some("W9XYZ"), &[i64::MAX, 0], -24, 2900.0, 8),
    ];
    assert_eq!(numbers(items), vec![8, 9, 1, 2]);
}

#[test]
fn messages_naming_no_station_by_the_order_of_decoding_alone() {
    // The later decoded are stronger and lower; neither decides.
    let items = vec![
        item(None, &[], 0, 1000.0, 4),
        item(None, &[], 0, 1000.0, 3),
        item(None, &[], 0, 900.0, 5),
        item(None, &[], 5, 2000.0, 6),
    ];
    assert_eq!(numbers(items), vec![3, 4, 5, 6]);
}

#[test]
fn equal_criteria_by_the_order_of_decoding_alone() {
    // The later decoded is stronger, lower and first by callsign; only its number decides.
    let items = vec![
        item(Some("W9XYZ"), &[0], -20, 2000.0, 1),
        item(Some("A1ABC"), &[0], 10, 300.0, 2),
    ];
    assert_eq!(numbers(items), vec![1, 2]);
}

#[test]
fn a_ranked_message_before_the_unranked() {
    let mut ranked = item(Some("K1ABC"), &[i64::MAX], -24, 2900.0, 7);
    ranked.group = Some(Group::Candidate);
    let items = vec![item(None, &[], 20, 500.0, 1), ranked];
    assert_eq!(numbers(items), vec![7, 1]);
}

#[test]
fn continents_as_the_country_file_writes_them() {
    assert_eq!(continent_code(Continent::Eu), "EU");
    assert_eq!(continent_code(Continent::Sa), "SA");
}
