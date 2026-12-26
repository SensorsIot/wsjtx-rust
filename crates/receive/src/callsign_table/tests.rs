use super::*;

#[test]
fn the_hashes_are_those_of_the_protocol() {
    assert_eq!(hash_22("PJ4/K1ABC"), 1_420_834);
    assert_eq!(hash_12("PJ4/K1ABC"), 1387);
    assert_eq!(hash_10("PJ4/K1ABC"), 346);
    assert_eq!(hash_12("W9XYZ"), 3889);
    assert_eq!(hash_10("KH1/KH7Z"), 201);
    assert_eq!(hash_22("G4ABC/P"), 3_288_979);
}

#[test]
fn the_own_callsign_is_entered_by_its_22_bit_hash_only() {
    let mut table = CallsignTable::default();
    table.learn("K1ABC", "K1ABC");

    assert_eq!(table.shown_22(hash_22("K1ABC")), "<K1ABC>");
    assert_eq!(table.shown_12(hash_12("K1ABC")), UNKNOWN_CALLSIGN);
    assert_eq!(table.shown_10(hash_10("K1ABC")), UNKNOWN_CALLSIGN);
}

#[test]
fn what_names_no_callsign_teaches_nothing() {
    let mut table = CallsignTable::default();
    for shown in ["", "<...>", "AB", "<AB>"] {
        table.learn(shown, "");
    }
    assert!(table.hashed_callsign_table().hashed_callsigns.is_empty());
}

#[test]
fn the_oldest_22_bit_entry_makes_room() {
    let mut table = CallsignTable::default();
    for number in 0..=ENTRIES_22 {
        table.learn(&format!("X{number:04}"), "");
    }
    assert_eq!(table.by_22.len(), ENTRIES_22);
    assert_eq!(table.shown_22(hash_22("X0000")), UNKNOWN_CALLSIGN);
    assert_eq!(table.shown_22(hash_22("X1000")), "<X1000>");
}

#[test]
fn a_callsign_learned_again_takes_no_second_22_bit_entry() {
    let mut table = CallsignTable::default();
    table.learn("<W9XYZ>", "");
    table.learn("W9XYZ", "");
    assert_eq!(table.hashed_callsign_table().hashed_callsigns.len(), 3);
}
