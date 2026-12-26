use super::*;

/// The messages of WSJT-X's ft8code, with what it made of each.
const VECTORS: &str = include_str!("../../../../fixtures/transmit/ft8code-vectors.json");

/// The values of a key, one for each vector.
fn values(key: &str) -> Vec<&'static str> {
    let vectors = VECTORS.split("\"vectors\":").nth(1).expect("the vectors");
    let start = format!("\"{key}\": \"");
    vectors
        .lines()
        .filter_map(|line| line.trim().strip_prefix(start.as_str()))
        .map(|rest| rest.trim_end_matches(',').trim_end_matches('"'))
        .collect()
}

/// The text a transmitted message shows: the table knows the callsigns of the message itself.
fn shown(payload: Payload, learned: &[String]) -> Option<String> {
    let mut table = CallsignTable::default();
    for callsign in learned {
        table.learn(callsign, "");
    }
    unpack(payload, &table, KnownCallsigns::default()).map(|unpacked| unpacked.text)
}

#[test]
fn the_bits_and_the_texts_are_those_of_ft8code() {
    let messages = values("message");
    let decoded = values("decoded");
    assert_eq!(messages.len(), decoded.len());
    assert!(messages.len() > 100);

    let bits = values("bits77");
    for ((message, decoded), bits) in messages.into_iter().zip(decoded).zip(bits) {
        let packed = pack(message, &CallsignTable::default());
        if decoded == "*** bad message ***" {
            assert_eq!(packed, None, "{message}");
            continue;
        }
        let packed = packed.unwrap_or_else(|| panic!("{message} cannot be encoded"));
        assert_eq!(format!("{:077b}", packed.payload.0), bits, "{message}");
        let text = shown(packed.payload, &packed.learned);
        assert_eq!(text.as_deref(), Some(decoded), "{message}");
    }
}

#[test]
fn a_callsign_hash_taken_by_another_callsign_is_not_packed_as_a_hash() {
    let mut table = CallsignTable::default();
    table.learn("PJ4/K1ABC", "");
    let free = pack("W9XYZ <PJ4/K1ABC> -11", &table);
    assert!(free.is_some());

    let other = CallsignTable::default();
    let packed = pack("W9XYZ <PJ4/K1ABC> -11", &other).expect("packed");
    assert_eq!(packed.learned, ["W9XYZ", "PJ4/K1ABC"]);
}

#[test]
fn a_packed_text_teaches_the_packers_and_then_the_unpackers_callsigns() {
    let mut table = CallsignTable::default();
    learn_packed("<W9XYZ> PJ4/K1ABC RRR", &mut table, "K1ABC");
    assert_eq!(table.shown_22(hash_22("W9XYZ")), "<W9XYZ>");
    assert_eq!(table.shown_12(hash_12("PJ4/K1ABC")), "<PJ4/K1ABC>");

    let mut table = CallsignTable::default();
    learn_packed("HELLO", &mut table, "K1ABC");
    assert!(table.hashed_callsign_table().hashed_callsigns.is_empty());
}
