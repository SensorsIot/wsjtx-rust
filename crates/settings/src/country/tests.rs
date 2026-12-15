use super::*;

fn file(text: &str) -> CountryFile {
    read_country_file(text).unwrap()
}

const SMALL: &str =
    "Switzerland:              14:  28:  EU:   46.87:    -8.12:    -1.0:  HB:\r\n    \
HB,HE,=HB9XYZ/LH(15)[29],HB0<47.1/-9.5>{AS};\r\n\
United States:            05:  08:  NA:   37.60:    91.87:     5.0:  K:\n    \
K,N,W,=VER20250115;\n\
Guantanamo Bay:           08:  11:  NA:   20.00:    75.00:     5.0:  KG4:\n    \
KG4,=KG4AB;\n\
Sicily:                   15:  28:  EU:   37.50:   -14.00:    -1.0:  *IT9:\n    \
IT9;\n";

#[test]
fn the_bundled_file_reads_with_its_version_and_every_number() {
    let bundled = bundled_country_file();
    assert_eq!(bundled.dxcc_entities.len(), 346);
    assert_eq!(
        version_of(bundled).as_deref(),
        Some(CountryFile::BUNDLED_VERSION)
    );
    let without: Vec<&str> = bundled
        .dxcc_entities
        .iter()
        .filter(|e| e.dxcc_number.is_none())
        .map(|e| e.name.as_str())
        .collect();
    assert!(without.is_empty(), "{without:?}");
    assert_eq!(dxcc_entity_numbers().len(), 349);
}

#[test]
fn an_entity_line_gives_its_fields_the_longitude_turned_east() {
    let f = file(SMALL);
    let hb = &f.dxcc_entities[0];
    assert_eq!(hb.name, "Switzerland");
    assert_eq!(
        (hb.cq_zone, hb.itu_zone, hb.continent),
        (14, 28, Continent::Eu)
    );
    assert_eq!((hb.latitude_deg, hb.longitude_deg), (46.87, 8.12));
    assert_eq!(hb.primary_prefix, "HB");
    let sicily = &f.dxcc_entities[3];
    assert_eq!(sicily.primary_prefix, "IT9");
    assert_eq!(sicily.shown_name, "Italy");
    assert_eq!(
        f.entries.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(),
        [
            "HB",
            "HE",
            "HB9XYZ/LH",
            "HB0",
            "K",
            "N",
            "W",
            "VER20250115",
            "KG4",
            "KG4AB",
            "IT9"
        ]
    );
}

#[test]
fn an_entry_says_its_own_zones_position_and_continent() {
    let f = file(SMALL);
    let lh = dxcc_entity_of("hb9xyz/lh", &f).unwrap();
    assert_eq!((lh.cq_zone, lh.itu_zone), (15, 29));
    let hb0 = dxcc_entity_of("HB0AA", &f).unwrap();
    assert_eq!(
        (hb0.latitude_deg, hb0.longitude_deg, hb0.continent),
        (47.1, 9.5, Continent::As)
    );
}

#[test]
fn the_effective_prefix_drops_the_suffixes_and_takes_the_shorter_side() {
    assert_eq!(effective_prefix("HB9BLA/P"), "HB9BLA");
    assert_eq!(effective_prefix("HB9BLA/QRP/3"), "HB9BLA");
    assert_eq!(effective_prefix("W1AW/HB9"), "HB9");
    assert_eq!(effective_prefix("HB/W1AW"), "HB");
    assert_eq!(effective_prefix("HB9/W1AW/X"), "HB9");
    assert_eq!(effective_prefix("HB9ABCDEF/AB/X"), "AB/X");
    assert_eq!(effective_prefix("/W1AW"), "");
}

#[test]
fn a_callsign_finds_its_entity_by_the_longest_entry() {
    let f = file(SMALL);
    assert_eq!(dxcc_entity_of(" hb9bla ", &f).unwrap().name, "Switzerland");
    assert_eq!(dxcc_entity_of("W1AW/HB9", &f).unwrap().name, "Switzerland");
    assert_eq!(dxcc_entity_of("HB9BLA/P", &f).unwrap().name, "Switzerland");
    assert_eq!(dxcc_entity_of("KG4XY", &f).unwrap().name, "Guantanamo Bay");
    assert_eq!(dxcc_entity_of("KG4AB", &f).unwrap().name, "Guantanamo Bay");
    for none in ["", "W1AW/MM", "W1AW/AM", "ZZ1A", "HB9\u{e9}", "/W1AW"] {
        assert_eq!(dxcc_entity_of(none, &f), None, "{none:?}");
    }
}

#[test]
fn an_exact_entry_of_a_shorter_text_is_passed_over() {
    let f = file(SMALL);
    assert_eq!(dxcc_entity_of("VER20250115X", &f), None);
    assert_eq!(
        dxcc_entity_of("VER20250115", &f).unwrap().name,
        "United States"
    );
    assert_eq!(dxcc_entity_of("HB9XYZ", &f).unwrap().cq_zone, 14);
}

#[test]
fn kg4_of_neither_three_nor_five_characters_is_the_first_entity_of_prefix_k() {
    let f = file(SMALL);
    assert_eq!(dxcc_entity_of("KG4", &f).unwrap().name, "Guantanamo Bay");
    let six = dxcc_entity_of("KG4XYZ", &f).unwrap();
    assert_eq!(six.name, "United States");
    assert_eq!(six.cq_zone, 5);
    assert_eq!(dxcc_entity_of("KG4ABC", &f).unwrap().name, "United States");
    let f = file(
        "United States:5:8:NA:37.6:91.87:5:K:\nK;\nGuantanamo Bay:8:11:NA:20:75:5:KG4:\nKG4(9);\n",
    );
    assert_eq!(dxcc_entity_of("KG4ABC", &f).unwrap().cq_zone, 9);
}

#[test]
fn the_nearest_entity_is_the_first_of_two_equally_near() {
    let f = file(SMALL);
    assert_eq!(nearest_dxcc_entity(47.0, 8.0, &f).name, "Switzerland");
    assert_eq!(nearest_dxcc_entity(38.0, -90.0, &f).name, "United States");
    let twice = file("A:1:1:EU:10:-10:0:A:\nA;\nB:1:1:EU:10:-10:0:B:\nB;\n");
    assert_eq!(nearest_dxcc_entity(0.0, 0.0, &twice).name, "A");
}

#[test]
fn shown_names_are_shortened_in_order() {
    assert_eq!(shown_name("Fed. Rep. of Germany", false), "Germany");
    assert_eq!(shown_name("United States of America", false), "U.S.A.");
    assert_eq!(shown_name("North Cook Islands", false), "N. Cook Is.");
    assert_eq!(shown_name("Central African Republic", false), "C. AF Rep.");
    assert_eq!(
        shown_name("Trinidad and Tobago", false),
        "Trinidad & Tobago"
    );
    assert_eq!(shown_name("African Italy", true), "Italy");
    assert_eq!(shown_name("Bear Island", true), "Svalbard");
    assert_eq!(shown_name("European Turkey", true), "Turkey");
}

#[test]
fn a_faulty_entity_names_its_line() {
    let cases = [
        ("", 1),
        ("no entity here\n", 1),
        ("A:41:1:EU:1:1:0:A:\nA;\n", 1),
        ("x\nA:1:91:EU:1:1:0:A:\nA;\n", 2),
        ("A:1:1:XX:1:1:0:A:\nA;\n", 1),
        ("A:1:1:EU:north:1:0:A:\nA;\n", 1),
        ("A:1:1:EU:1:1:x:A:\nA;\n", 1),
        ("A:1:1:EU:1:1:0: * :\nA;\n", 1),
        ("A:1:1:EU:1:1:0:A:\nA,\n", 1),
        ("A:1:1:EU:1:1:0:A:\nA;\nB:1:1:EU:1:1:0:B:\nB(41);\n", 3),
        ("A:1:1:EU:1:1:0:A:\nA[x];\n", 1),
        ("A:1:1:EU:1:1:0:A:\nA<1>;\n", 1),
        ("A:1:1:EU:1:1:0:A:\nA{ZZ};\n", 1),
        ("A:1:1:EU:1:1:0:A:\nA~x~;\n", 1),
        (&format!("{}:1:1:EU:1:1:0:A:\nA;\n", "N".repeat(41)), 1),
    ];
    for (text, line) in cases {
        assert_eq!(read_country_file(text), Err(line), "{text:?}");
    }
}

#[test]
fn entries_span_lines_and_an_empty_key_is_skipped() {
    let f =
        file("A:1:1:EU:1:1:0:A:\n  A1,  \n  =a2(3) ,(5), \n A3 ;  \nB:2:2:AF:2:2:0:B:\nB,A1;\n");
    let keys: Vec<(&str, bool)> = f
        .entries
        .iter()
        .map(|e| (e.key.as_str(), e.exact))
        .collect();
    assert_eq!(
        keys,
        [("A1", false), ("A2", true), ("A3", false), ("B", false)]
    );
    assert_eq!(f.entries[1].cq_zone, Some(3));
}
