use super::*;
use crate::settings::Continent;

fn entity(name: &str, prefix: &str, continent: Continent, lat: f64, lon: f64) -> DXCCEntity {
    DXCCEntity {
        name: name.to_string(),
        shown_name: name.to_string(),
        primary_prefix: prefix.to_string(),
        continent,
        cq_zone: 5,
        itu_zone: 8,
        latitude_deg: lat,
        longitude_deg: lon,
        dxcc_number: None,
    }
}

fn entry(key: &str, exact: bool, of: &DXCCEntity) -> CountryFileEntry {
    CountryFileEntry {
        key: key.to_string(),
        exact,
        dxcc_entity: of.clone(),
        cq_zone: None,
        itu_zone: None,
        continent: None,
        latitude_deg: None,
        longitude_deg: None,
    }
}

fn file() -> CountryFile {
    let usa = entity("United States", "K", Continent::Na, 37.0, -91.0);
    let germany = entity("Germany", "DL", Continent::Eu, 51.0, 10.0);
    let guantanamo = entity("Guantanamo Bay", "KG4", Continent::Na, 20.0, -75.0);
    let mut special = entry("K1ABC", true, &germany);
    special.cq_zone = Some(14);
    CountryFile {
        dxcc_entities: vec![usa.clone(), germany.clone(), guantanamo.clone()],
        entries: vec![
            entry("K", false, &usa),
            entry("DL", false, &germany),
            entry("KG4", false, &guantanamo),
            entry("W1AW", true, &germany),
            special,
        ],
    }
}

#[test]
fn the_longest_key_decides() {
    let f = file();
    let index = CountryIndex::new(&f);
    assert_eq!(index.entity_of("k1xyz").unwrap().name, "United States");
    assert_eq!(index.entity_of("DL1ABC").unwrap().name, "Germany");
    assert!(index.entity_of("JA1ABC").is_none());
}

#[test]
fn an_exact_entry_decides_only_for_its_whole_callsign() {
    let f = file();
    let index = CountryIndex::new(&f);
    let special = index.entity_of("K1ABC").unwrap();
    assert_eq!(special.name, "Germany");
    assert_eq!(special.cq_zone, 14);
    assert_eq!(index.entity_of("W1AWX"), None);
    assert_eq!(index.entity_of("K1ABC/P").unwrap().name, "United States");
}

#[test]
fn endings_are_taken_off_and_the_shorter_side_is_the_prefix() {
    assert_eq!(effective_prefix("K1ABC/P"), "K1ABC");
    assert_eq!(effective_prefix("DL/K1ABC/QRP"), "DL");
    assert_eq!(effective_prefix("K1ABC/DL"), "DL");
    let f = file();
    let index = CountryIndex::new(&f);
    assert_eq!(index.entity_of("DL/K1XYZ").unwrap().name, "Germany");
    assert!(index.entity_of("K1XYZ/MM").is_none());
    assert!(index.entity_of("").is_none());
}

#[test]
fn kg4_with_neither_three_nor_five_characters_is_the_entity_of_k() {
    let f = file();
    let index = CountryIndex::new(&f);
    assert_eq!(index.entity_of("KG4AB").unwrap().name, "Guantanamo Bay");
    assert_eq!(index.entity_of("KG4ABC").unwrap().name, "United States");
}

#[test]
fn the_nearest_entity_by_its_position() {
    let f = file();
    let index = CountryIndex::new(&f);
    let near_berlin = Point {
        lat_deg: 52.5,
        lon_deg: 13.4,
    };
    assert_eq!(index.nearest(near_berlin).unwrap().name, "Germany");
}
