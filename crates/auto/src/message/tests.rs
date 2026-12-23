use wsjt_rust_qso::Activity;
use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DXpeditionFields, DecodedMessage, NonstandardFields,
    PayloadFields,
};

use super::{completes, goes_to, is_standard_callsign, sender};

fn field(kind: CallsignFieldKind, text: &str) -> CallsignField {
    CallsignField {
        callsign_kind: kind,
        text: Some(text.to_owned()),
        hash_bits: None,
        hash_value: None,
    }
}

fn message(content: &str, fields: PayloadFields) -> DecodedMessage {
    DecodedMessage {
        content: content.to_owned(),
        frequency_hz: 1000.0,
        period_start_ms: 0,
        snr_db: 0,
        dt_s: 0.0,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: Some(fields),
        message_number: 1,
        for_rx_frequency: false,
    }
}

fn nonstandard(content: &str, hashed: &str, hash_second: bool) -> DecodedMessage {
    message(
        content,
        PayloadFields::Nonstandard(NonstandardFields {
            full_callsign: field(CallsignFieldKind::IsCallsign, "PJ4/K1ABC"),
            hashed_callsign: field(CallsignFieldKind::IsHash, hashed),
            hash_second,
            cq: false,
            roger_word: String::new(),
        }),
    )
}

#[test]
fn the_standard_calls_of_the_protocol() {
    for callsign in [
        "K1ABC", "W9XYZ", "HB9BLA", "2E0ABC", "4X1AB", "9A1A", "A1B", "K1A", "HB9BLA/P", "K1ABC/R",
    ] {
        assert!(is_standard_callsign(callsign), "{callsign}");
    }
    for callsign in ["PJ4/K1ABC", "YW18FIFA", "AB1", "Q1ABC", "", "PJ4/K1ABC/P"] {
        assert!(!is_standard_callsign(callsign), "{callsign}");
    }
}

#[test]
fn a_hashed_callsign_counts_once_it_is_resolved() {
    let to_shack = nonstandard("<HB9BLA> PJ4/K1ABC 73", "<HB9BLA>", false);
    assert_eq!(sender(&to_shack).as_deref(), Some("PJ4/K1ABC"));
    assert!(goes_to(&to_shack, "HB9BLA"));
    assert!(completes(&to_shack, "HB9BLA", Activity::None));
    assert!(!completes(&to_shack, "HB9BLA", Activity::Hound));

    let unresolved = nonstandard("<...> PJ4/K1ABC 73", "<...>", false);
    assert!(!goes_to(&unresolved, "HB9BLA"));
    let sent_by_hash = nonstandard("PJ4/K1ABC <...>", "<...>", true);
    assert_eq!(sender(&sent_by_hash), None);
}

#[test]
fn only_the_first_callsign_of_a_dxpedition_message_gets_the_rr73() {
    let dxpedition = message(
        "K1ABC RR73; W9XYZ <KH1/KH7Z> -08",
        PayloadFields::Dxpedition(DXpeditionFields {
            first_callsign: field(CallsignFieldKind::IsCallsign, "K1ABC"),
            second_callsign: field(CallsignFieldKind::IsCallsign, "W9XYZ"),
            hashed_callsign: field(CallsignFieldKind::IsHash, "<KH1/KH7Z>"),
            report_db: -8,
        }),
    );
    assert_eq!(sender(&dxpedition).as_deref(), Some("KH1/KH7Z"));
    assert!(completes(&dxpedition, "K1ABC", Activity::Hound));
    assert!(goes_to(&dxpedition, "W9XYZ"));
    assert!(!completes(&dxpedition, "W9XYZ", Activity::Hound));
}
