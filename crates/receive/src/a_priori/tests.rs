use super::*;
use crate::neighbours::DecodeDepth;

fn knowledge(own: &str, other: &str, step: u8) -> Knowledge {
    Knowledge {
        own_callsign: own.to_string(),
        other_callsign: other.to_string(),
        other_grid: String::new(),
        step,
        rx_offset_hz: 1500.0,
        tx_offset_hz: 800.0,
        enable_ap: true,
        depth: DecodeDepth::Deep,
        activity: Activity::None,
        cq_only: false,
    }
}

/// The fixed bits from 1 to 77, a dot for an open one.
fn bits(fixed: &FixedBits) -> String {
    let applied = fixed.applied_to(&[0.0; CODE_BITS], 1.0, None);
    applied[..77]
        .iter()
        .map(|&likelihood| match likelihood {
            l if l > 0.0 => '1',
            l if l < 0.0 => '0',
            _ => '.',
        })
        .collect()
}

fn fixed(knowledge: &Knowledge, a_priori: u8, frequency_hz: f64) -> Option<String> {
    let callsigns = SharedCallsigns::default();
    let expected = Expected::ft8(knowledge, &callsigns);
    let fixed = expected.fixed(OperatingMode::Ft8, a_priori, knowledge, frequency_hz)?;
    Some(bits(&fixed))
}

#[test]
fn the_whole_messages_are_those_of_ft8code() {
    let knowledge = knowledge("K1ABC", "W9XYZ", 3);
    let tail = |a_priori| fixed(&knowledge, a_priori, 1500.0).map(|bits| bits[58..].to_string());
    assert_eq!(tail(4).as_deref(), Some("0111111010010010001"));
    assert_eq!(tail(5).as_deref(), Some("0111111010010100001"));
    assert_eq!(tail(6).as_deref(), Some("0111111010010011001"));
}

#[test]
fn a_cq_fixes_its_word_and_type() {
    let knowledge = knowledge("", "", 0);
    let word = "00000000000000000000000000100";
    let expected = format!("{word}{}001", ".".repeat(45));
    assert_eq!(fixed(&knowledge, 1, 200.0), Some(expected));
}

#[test]
fn types_need_their_callsigns() {
    let nobody = knowledge("", "W9XYZ", 1);
    let alone = knowledge("K1ABC", "", 1);
    assert_eq!(fixed(&nobody, 2, 1500.0), None);
    assert!(fixed(&alone, 2, 1500.0).is_some());
    assert_eq!(fixed(&alone, 3, 1500.0), None);
}

#[test]
fn the_other_station_is_expected_at_the_offsets() {
    let knowledge = knowledge("K1ABC", "W9XYZ", 1);
    for (frequency_hz, tried) in [
        (1550.0, true),
        (1550.5, false),
        (750.0, true),
        (749.5, false),
    ] {
        assert_eq!(fixed(&knowledge, 3, frequency_hz).is_some(), tried);
    }
}

#[test]
fn a_hound_expects_the_fox_below_his_calls() {
    let mut hound = knowledge("K1ABC", "W9XYZ", 3);
    hound.activity = Activity::Hound;
    let reply = fixed(&hound, 4, 500.0).expect("a type of the hound");
    assert_eq!(&reply[28..56], ".".repeat(28));
    assert_eq!(&reply[71..], "001000");
    assert_eq!(fixed(&hound, 5, 500.0), None);
    assert_eq!(fixed(&hound, 6, 950.5), None);
}

#[test]
fn cq_only_leaves_the_cq() {
    let mut knowledge = knowledge("K1ABC", "W9XYZ", 3);
    let types = |knowledge: &Knowledge| types_of_step(OperatingMode::Ft8, knowledge).to_vec();
    assert_eq!(types(&knowledge), [3, 4, 5, 6]);
    knowledge.cq_only = true;
    assert_eq!(types(&knowledge), [1]);
}

#[test]
fn the_scrambled_bits_are_those_sent() {
    let scrambling = Payload(1 << 76);
    let knowledge = knowledge("", "", 0);
    let expected = Expected::ft4(&knowledge, &SharedCallsigns::default());
    let fixed = expected
        .fixed(OperatingMode::Ft4, 1, &knowledge, 200.0)
        .expect("a CQ");
    let applied = fixed.applied_to(&[0.5; CODE_BITS], 2.0, Some(scrambling));
    assert_eq!(applied[..2], [2.0, -2.0]);
    assert_eq!(applied[29], 0.5);
}
