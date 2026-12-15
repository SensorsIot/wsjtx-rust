//! TC-055-001 'The CountryFile in use, and the DXCCEntity of a callsign', verifying CL-055-03.
//!
//! Base run: no CountryFile kept, so the bundled one is in use; the DXCCEntity of a callsign
//! by DXCCEntityOf.
//!
//! The lookups of the steps of CL-055-03 run on a CountryFile built here, so that they do not
//! rest on the reading of a text; the reading runs on texts kept as the CountryFile.

mod common;

use common::*;
use wstx_settings::*;

fn ent(
    name: &str,
    prefix: &str,
    continent: Continent,
    cq: i64,
    itu: i64,
    lat: f64,
    lon: f64,
) -> DXCCEntity {
    DXCCEntity {
        name: name.into(),
        shown_name: name.into(),
        primary_prefix: prefix.into(),
        continent,
        cq_zone: cq,
        itu_zone: itu,
        latitude_deg: lat,
        longitude_deg: lon,
        dxcc_number: None,
    }
}

fn entry(key: &str, exact: bool, e: &DXCCEntity) -> CountryFileEntry {
    CountryFileEntry {
        key: key.into(),
        exact,
        dxcc_entity: e.clone(),
        cq_zone: None,
        itu_zone: None,
        continent: None,
        latitude_deg: None,
        longitude_deg: None,
    }
}

fn switzerland() -> DXCCEntity {
    ent("Switzerland", "HB", Continent::Eu, 14, 28, 46.87, 8.12)
}
fn france() -> DXCCEntity {
    ent("France", "F", Continent::Eu, 14, 27, 46.0, 2.0)
}
fn germany() -> DXCCEntity {
    ent("Germany", "DL", Continent::Eu, 14, 28, 51.0, 10.0)
}
fn usa() -> DXCCEntity {
    ent("United States", "K", Continent::Na, 5, 8, 37.6, -91.87)
}
fn alaska() -> DXCCEntity {
    ent("Alaska", "KL", Continent::Na, 1, 1, 61.0, -150.0)
}
fn guantanamo() -> DXCCEntity {
    ent("Guantanamo Bay", "KG4", Continent::Na, 8, 11, 20.0, -75.0)
}
fn baker() -> DXCCEntity {
    ent(
        "Baker & Howland Islands",
        "KH1",
        Continent::Oc,
        31,
        61,
        0.0,
        -176.0,
    )
}
fn liechtenstein() -> DXCCEntity {
    ent("Liechtenstein", "HB0", Continent::Eu, 14, 28, 47.13, 9.57)
}

/// Alaska stands before the United States, so that "the first entity whose primary prefix is
/// K" is not simply the first of the file.
fn lookup_file() -> CountryFile {
    let (hb, f, dl, us, kl, kg4, kh1, hb0) = (
        switzerland(),
        france(),
        germany(),
        usa(),
        alaska(),
        guantanamo(),
        baker(),
        liechtenstein(),
    );
    let mut hb9_override = entry("HB9Z", false, &hb);
    hb9_override.cq_zone = Some(15);
    hb9_override.itu_zone = Some(29);
    hb9_override.continent = Some(Continent::Af);
    hb9_override.latitude_deg = Some(47.5);
    hb9_override.longitude_deg = Some(9.5);
    // The KG4 entry states its values, so that what the deciding entry says is its own.
    let mut kg4_entry = entry("KG4", false, &kg4);
    kg4_entry.cq_zone = Some(8);
    kg4_entry.itu_zone = Some(11);
    kg4_entry.continent = Some(Continent::Na);
    kg4_entry.latitude_deg = Some(20.0);
    kg4_entry.longitude_deg = Some(-75.0);
    CountryFile {
        dxcc_entities: vec![
            hb.clone(),
            f.clone(),
            dl.clone(),
            kl.clone(),
            us.clone(),
            kg4.clone(),
            kh1.clone(),
            hb0.clone(),
        ],
        entries: vec![
            entry("HB", false, &hb),
            entry("HB0", false, &hb0),
            hb9_override,
            entry("HB9X", true, &f),
            entry("F/HB9XYZ", true, &dl),
            entry("F", false, &f),
            entry("DL", false, &dl),
            entry("K", false, &us),
            entry("W", false, &us),
            entry("KL", false, &kl),
            kg4_entry,
            entry("KH1", false, &kh1),
        ],
    }
}

fn of(call: &str) -> Option<String> {
    dxcc_entity_of(call, &lookup_file()).map(|e| e.name)
}

// Proves: TC-055-001-P
#[test]
fn bundled_file_is_in_use_with_its_status_and_gives_the_entity_of_a_callsign() {
    let v = Bench::new().values();
    let file = &v.country_file_in_use;
    let status = &v.country_file_status;
    assert_eq!(status.source, CountryFileSource::Bundled);
    assert_eq!(
        status.version.as_deref(),
        Some(CountryFile::BUNDLED_VERSION)
    );
    let names: Vec<String> = file.dxcc_entities.iter().map(|e| e.name.clone()).collect();
    assert_eq!(status.dxcc_entity_names, names);
    assert_eq!(status.dxcc_entity_count, names.len() as i64);
    // The bundled cty.dat VER20250115: Switzerland, 14: 28: EU: 46.87: -8.12: ... HB.
    let hb = dxcc_entity_of("HB9BLA", file).expect("an entity");
    assert_eq!(hb.name, "Switzerland");
    assert_eq!(
        (hb.cq_zone, hb.itu_zone, hb.continent),
        (14, 28, Continent::Eu)
    );
    assert!((hb.latitude_deg - 46.87).abs() < 1e-9 && (hb.longitude_deg - 8.12).abs() < 1e-9);
    assert_eq!(hb.dxcc_number, dxcc_number("Switzerland"));
}

// Proves: TC-055-001-P
#[test]
fn every_bundled_entity_carries_its_number_by_dxcc_entity_numbers() {
    let v = Bench::new().values();
    let table = dxcc_numbers();
    for e in &v.country_file_in_use.dxcc_entities {
        let number = table.iter().find(|(n, _)| *n == e.name).map(|(_, x)| *x);
        assert!(number.is_some(), "{} is in DXCCEntityNumbers", e.name);
        assert_eq!(e.dxcc_number, number, "{}", e.name);
    }
}

// Factor: kept=true
// Proves: TC-055-001-P
#[test]
fn kept_file_is_in_use_with_its_status() {
    let storage = std::rc::Rc::new(std::cell::RefCell::new(StorageState::default()));
    storage
        .borrow_mut()
        .put(None, KeptPart::CountryFile(CTY_TEXT.into()));
    let v = Bench::start(Setup::default(), storage).values();
    let status = v.country_file_status;
    assert_eq!(status.source, CountryFileSource::Fetched);
    assert_eq!(status.version.as_deref(), Some(CTY_VERSION));
    assert_eq!(
        status.dxcc_entity_names,
        ["Switzerland", "Sicily", "United States", "Guantanamo Bay"]
    );
    assert_eq!(status.dxcc_entity_count, 4);
}

// Factor: kept=true, a file without a version entry
// Proves: TC-055-001-E
#[test]
fn kept_file_without_version_entry_has_no_version() {
    let text = cty(&[(
        entity_line("Switzerland", "14", "28", "EU", "46.87", "-8.12", "HB"),
        "HB",
    )]);
    let storage = std::rc::Rc::new(std::cell::RefCell::new(StorageState::default()));
    storage.borrow_mut().put(None, KeptPart::CountryFile(text));
    let v = Bench::start(Setup::default(), storage).values();
    assert_eq!(v.country_file_status.source, CountryFileSource::Fetched);
    assert_eq!(v.country_file_status.version, None);
}

// Factor: kept=true, the reading of the text
// Proves: TC-055-001-P
#[test]
fn kept_text_is_read_line_by_line_with_its_entries_and_their_own_values() {
    let file = file_of(CTY_TEXT);
    let hb = entity_named(&file, "Switzerland");
    assert_eq!(hb.primary_prefix, "HB");
    assert_eq!(
        (hb.cq_zone, hb.itu_zone, hb.continent),
        (14, 28, Continent::Eu)
    );
    assert!(
        (hb.longitude_deg - 8.12).abs() < 1e-9,
        "turned to positive east"
    );
    assert_eq!(hb.dxcc_number, dxcc_number("Switzerland"));
    let it9 = entity_named(&file, "Sicily");
    assert_eq!(it9.primary_prefix, "IT9", "the * is no part of the prefix");
    let us = entity_named(&file, "United States");
    assert!((us.longitude_deg + 91.87).abs() < 1e-9);

    let hb0 = dxcc_entity_of("HB0XYZ", &file).unwrap();
    assert_eq!(hb0.name, "Switzerland");
    assert_eq!(
        (hb0.cq_zone, hb0.itu_zone, hb0.continent),
        (15, 29, Continent::Af)
    );
    assert!((hb0.latitude_deg - 47.10).abs() < 1e-9 && (hb0.longitude_deg - 9.50).abs() < 1e-9);
    let exact = dxcc_entity_of("HB9BLA/P", &file).unwrap();
    assert_eq!(exact.continent, Continent::As, "the exact entry decides");
    let entries: Vec<(&str, bool)> = file
        .entries
        .iter()
        .map(|e| (e.key.as_str(), e.exact))
        .collect();
    for key in [
        ("HB", false),
        ("HB0", false),
        ("HB9BLA/P", true),
        (CTY_VERSION, true),
        ("KG4", false),
    ] {
        assert!(entries.contains(&key), "{key:?} in {entries:?}");
    }
}

// Proves: TC-055-001-E
#[test]
fn entry_text_rules_of_the_reading() {
    let text = cty(&[
        (
            entity_line("Testland", "14", "28", "EU", "46.00", "-8.00", "TL"),
            "  tl ,TL(20),=tl1abc~2~,(30),TL2[40,TL3<1.5/2.5,TL4{AS",
        ),
        (
            entity_line("Otherland", "15", "29", "EU", "45.00", "-9.00", "OL"),
            "OL,TL5",
        ),
    ]);
    let file = file_of(&text);
    let keys: Vec<&str> = file.entries.iter().map(|e| e.key.as_str()).collect();
    let tl: Vec<&CountryFileEntry> = file.entries.iter().filter(|e| e.key == "TL").collect();
    assert_eq!(tl.len(), 1, "one entry for each key: {keys:?}");
    assert_eq!(
        tl[0].cq_zone, None,
        "the first entry of a key stands, in capitals"
    );
    assert!(keys.contains(&"TL1ABC"), "keys compare in capitals");
    assert!(!keys.contains(&""), "an entry with an empty key is skipped");
    let tl2 = file.entries.iter().find(|e| e.key == "TL2").unwrap();
    assert_eq!(tl2.itu_zone, Some(40), "up to the end of the entry");
    let tl3 = file.entries.iter().find(|e| e.key == "TL3").unwrap();
    assert_eq!(
        (tl3.latitude_deg, tl3.longitude_deg),
        (Some(1.5), Some(-2.5))
    );
    let tl4 = file.entries.iter().find(|e| e.key == "TL4").unwrap();
    assert_eq!(tl4.continent, Some(Continent::As));
    assert!(
        file.entries
            .iter()
            .find(|e| e.key == "TL1ABC")
            .unwrap()
            .exact
    );
}

// Proves: TC-055-001-E
#[test]
fn entries_run_over_several_lines_to_the_first_ending_in_a_semicolon() {
    let text = "Skipped line\nTestland: 14: 28: EU: 46.00: -8.00: -1.0: TL: more\n  TL,TL0,  \n\
                TL1:a:b:c:d:e:f:g,\n  TL2 ;  \nOtherland: 15: 29: EU: 45.00: -9.00: -1.0: OL:\n OL;\n";
    let file = file_of(text);
    let tl = entity_named(&file, "Testland");
    assert_eq!(tl.primary_prefix, "TL");
    let keys: Vec<&str> = file
        .entries
        .iter()
        .filter(|e| e.dxcc_entity.name == "Testland")
        .map(|e| e.key.as_str())
        .collect();
    for k in ["TL", "TL0", "TL2"] {
        assert!(keys.contains(&k), "{k} in {keys:?}");
    }
    assert_eq!(
        file.dxcc_entities.len(),
        2,
        "a line with seven colons in the entries is no entity"
    );
}

// Proves: TC-055-001-P
#[test]
fn shown_names_take_the_replacements_in_their_order() {
    let rows = [
        ("North Cook Islands", "N. Cook Is."),
        ("Heard Island", "Heard Is."),
        ("Northern Ireland", "N. Ireland"),
        ("South Sudan", "S. Sudan"),
        ("East Malaysia", "E. Malaysia"),
        ("Eastern Kiribati", "E. Kiribati"),
        ("West Malaysia", "W. Malaysia"),
        ("Western Sahara", "W. Sahara"),
        ("Central African Republic", "C. AF Rep."),
        ("Trinidad and Tobago", "Trinidad & Tobago"),
        ("United States of America", "U.S.A."),
        ("United States", "U.S.A."),
        ("Fed. Rep. of Germany", "Germany"),
        ("French Guiana", "Fr.Guiana"),
        ("Asiatic Russia", "AS Russia"),
        ("European Russia", "EU Russia"),
        ("Republic of Korea", "Rep. of Korea"),
        ("Sicily", "Sicily"),
    ];
    let prefixes: Vec<String> = (0..rows.len())
        .map(|i| format!("Q{}", (b'A' + i as u8) as char))
        .collect();
    let lines: Vec<(String, &str)> = rows
        .iter()
        .zip(prefixes.iter())
        .map(|((name, _), p)| {
            (
                entity_line(name, "14", "28", "EU", "46.00", "-8.00", p),
                p.as_str(),
            )
        })
        .collect();
    let file = file_of(&cty(&lines));
    for (name, shown) in rows {
        let e = entity_named(&file, name);
        assert_eq!(e.shown_name, shown, "{name}");
        assert_eq!(e.name, name, "the name itself stays the file's");
    }
}

// Proves: TC-055-001-P
#[test]
fn wae_entities_are_shown_as_their_dxcc_entity() {
    let rows = [
        ("Bear Island", "*JW/b", "Svalbard"),
        ("Shetland Islands", "*GM/s", "Scotland"),
        ("African Italy", "*IG9", "Italy"),
        ("Sicily", "*IT9", "Italy"),
        ("Vienna Intl Ctr", "*4U1V", "Austria"),
        ("European Turkey", "*TA1", "Turkey"),
    ];
    let lines: Vec<(String, &str)> = rows
        .iter()
        .map(|(name, prefix, _)| {
            (
                entity_line(name, "14", "28", "EU", "46.00", "-8.00", prefix),
                prefix.trim_start_matches('*'),
            )
        })
        .collect();
    let file = file_of(&cty(&lines));
    for (name, prefix, shown) in rows {
        let e = entity_named(&file, name);
        assert_eq!(e.shown_name, shown, "{name}");
        assert_eq!(e.primary_prefix, prefix.trim_start_matches('*'));
        assert_eq!(e.dxcc_number, dxcc_number(name), "{name}");
    }
}

// Proves: TC-055-001-N
#[test]
fn name_the_table_does_not_hold_has_no_number() {
    let text = cty(&[(
        entity_line("Testland", "14", "28", "EU", "46.00", "-8.00", "TL"),
        "TL",
    )]);
    assert_eq!(entity_named(&file_of(&text), "Testland").dxcc_number, None);
}

// Proves: TC-055-001-P
#[test]
fn callsign_by_its_prefix_shortened_from_its_end() {
    assert_eq!(of("HB9BLA").as_deref(), Some("Switzerland"));
    assert_eq!(of("HB0ABC").as_deref(), Some("Liechtenstein"));
    assert_eq!(of("W1AW").as_deref(), Some("United States"));
    assert_eq!(of("KL7XX").as_deref(), Some("Alaska"));
    assert_eq!(of("KH1/KH7Z").as_deref(), Some("Baker & Howland Islands"));
}

// Proves: TC-055-001-E
#[test]
fn callsign_is_taken_trimmed_and_in_capitals() {
    assert_eq!(of(" hb9bla\t").as_deref(), Some("Switzerland"));
}

// Proves: TC-055-001-N
#[test]
fn callsign_without_an_entity() {
    for call in [
        "",
        "   ",
        "HB9BLÄ",
        "HB9BLA/MM",
        "HB9BLA/AM",
        "ZZ1ZZ",
        "/HB9BLA",
    ] {
        assert_eq!(of(call), None, "{call:?}");
    }
}

// Proves: TC-055-001-E
#[test]
fn effective_prefix_after_the_suffixes_and_the_slash() {
    let rows = [
        ("HB9BLA/P", "Switzerland"),
        ("HB9BLA/QRP", "Switzerland"),
        ("HB9BLA/7", "Switzerland"),
        ("HB9BLA/P/QRP", "Switzerland"),
        ("HB9BLA/LGT", "Switzerland"),
        ("F/HB9BLA", "France"),
        ("HB9BLA/F", "France"),
        ("DL/HB9BLA/P", "Germany"),
        // Sides of one length: the left side.
        ("DL/FX", "Germany"),
        // The right side holds a "/": DL/F is shortened to DL.
        ("HB9BLA/DL/F", "Germany"),
    ];
    for (call, name) in rows {
        assert_eq!(of(call).as_deref(), Some(name), "{call}");
    }
}

// Proves: TC-055-001-E
#[test]
fn exact_entry_decides_only_for_the_whole_callsign() {
    // The prefix of F/HB9XYZ is F, not the whole callsign: its exact entry decides.
    assert_eq!(of("F/HB9XYZ").as_deref(), Some("Germany"));
    // HB9X is exact: the whole callsign, and passed over as a shorter text.
    assert_eq!(of("HB9X").as_deref(), Some("France"));
    assert_eq!(of("HB9XA").as_deref(), Some("Switzerland"));
}

// Proves: TC-055-001-E
#[test]
fn deciding_entry_gives_its_own_zones_continent_and_position() {
    let e = dxcc_entity_of("HB9ZZ", &lookup_file()).unwrap();
    assert_eq!(e.name, "Switzerland");
    assert_eq!(
        (e.cq_zone, e.itu_zone, e.continent),
        (15, 29, Continent::Af)
    );
    assert_eq!((e.latitude_deg, e.longitude_deg), (47.5, 9.5));
    let plain = dxcc_entity_of("HB9AA", &lookup_file()).unwrap();
    let hb = switzerland();
    assert_eq!(
        (
            plain.cq_zone,
            plain.itu_zone,
            plain.continent,
            plain.latitude_deg,
            plain.longitude_deg
        ),
        (
            hb.cq_zone,
            hb.itu_zone,
            hb.continent,
            hb.latitude_deg,
            hb.longitude_deg
        ),
        "an entry that says nothing of its own gives the entity's"
    );
}

// Proves: TC-055-001-E
#[test]
fn kg4_of_neither_three_nor_five_characters_is_the_first_entity_of_prefix_k() {
    assert_eq!(of("KG4").as_deref(), Some("Guantanamo Bay"));
    assert_eq!(of("KG4AB").as_deref(), Some("Guantanamo Bay"));
    let four = dxcc_entity_of("KG4A", &lookup_file()).unwrap();
    assert_eq!(four.name, "United States");
    assert_eq!(
        (four.cq_zone, four.itu_zone),
        (8, 11),
        "the deciding entry's zones"
    );
    assert_eq!(of("KG4ABC").as_deref(), Some("United States"));
    let mut without_k = lookup_file();
    without_k.dxcc_entities.retain(|e| e.primary_prefix != "K");
    let e = dxcc_entity_of("KG4ABC", &without_k).map(|e| e.name);
    assert_eq!(
        e.as_deref(),
        Some("Guantanamo Bay"),
        "no entity of prefix K"
    );
}

// Proves: TC-055-001-E
#[test]
fn kg4_whose_deciding_entry_says_nothing_of_its_own_takes_the_k_entitys_values() {
    let mut file = lookup_file();
    for e in file.entries.iter_mut().filter(|e| e.key == "KG4") {
        *e = entry("KG4", false, &guantanamo());
    }
    let got = dxcc_entity_of("KG4ABC", &file).unwrap();
    let us = usa();
    assert_eq!(got.name, us.name);
    assert_eq!(
        (
            got.cq_zone,
            got.itu_zone,
            got.continent,
            got.latitude_deg,
            got.longitude_deg
        ),
        (
            us.cq_zone,
            us.itu_zone,
            us.continent,
            us.latitude_deg,
            us.longitude_deg
        )
    );
}

// Factor: lookup=nearest
// Proves: TC-055-001-P
#[test]
fn nearest_entity_is_the_one_of_the_smallest_great_circle_distance() {
    let file = lookup_file();
    assert_eq!(nearest_dxcc_entity(46.5, 7.9, &file).name, "Switzerland");
    assert_eq!(nearest_dxcc_entity(47.1, 9.5, &file).name, "Liechtenstein");
    assert_eq!(
        nearest_dxcc_entity(1.0, 179.0, &file).name,
        "Baker & Howland Islands",
        "across 180"
    );
}

// Factor: lookup=nearest, two equally near
// Proves: TC-055-001-E
#[test]
fn of_two_equally_near_entities_the_first_in_the_file() {
    let mut file = lookup_file();
    let twin = ent("Twinland", "TW", Continent::Eu, 14, 28, 46.87, 8.12);
    file.dxcc_entities.push(twin.clone());
    assert_eq!(nearest_dxcc_entity(46.0, 8.0, &file).name, "Switzerland");
    file.dxcc_entities.retain(|e| e.name != "Switzerland");
    file.dxcc_entities.insert(0, switzerland());
    file.dxcc_entities.insert(0, twin);
    assert_eq!(nearest_dxcc_entity(46.0, 8.0, &file).name, "Twinland");
}
