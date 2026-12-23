use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DXpeditionFields, DecodedMessage, FreeTextFields,
    NonstandardFields, PayloadFields,
};

use super::called_callsign;

fn field(kind: CallsignFieldKind, text: &str) -> CallsignField {
    CallsignField {
        callsign_kind: kind,
        text: Some(text.to_owned()),
        hash_bits: None,
        hash_value: None,
    }
}

fn message(fields: Option<PayloadFields>) -> DecodedMessage {
    DecodedMessage {
        content: String::new(),
        frequency_hz: 1000.0,
        period_start_ms: 0,
        snr_db: 0,
        dt_s: 0.0,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields,
        message_number: 1,
        for_rx_frequency: false,
    }
}

fn nonstandard(cq: bool, hash_second: bool, hashed: &str) -> DecodedMessage {
    message(Some(PayloadFields::Nonstandard(NonstandardFields {
        full_callsign: field(CallsignFieldKind::IsCallsign, "PJ4/K1ABC"),
        hashed_callsign: field(CallsignFieldKind::IsHash, hashed),
        hash_second,
        cq,
        roger_word: String::new(),
    })))
}

#[test]
fn a_nonstandard_message_is_sent_by_the_callsign_its_flags_name() {
    let called = |cq, hash_second, hashed| called_callsign(&nonstandard(cq, hash_second, hashed));
    assert_eq!(called(true, false, "<...>").as_deref(), Some("PJ4/K1ABC"));
    assert_eq!(
        called(false, false, "<HB9BLA>").as_deref(),
        Some("PJ4/K1ABC")
    );
    assert_eq!(called(false, true, "<W9XYZ>").as_deref(), Some("W9XYZ"));
    assert_eq!(called(false, true, "<...>"), None);
}

#[test]
fn a_message_the_qso_takes_no_station_from_calls_none() {
    let free_text = PayloadFields::FreeText(FreeTextFields {
        value: "TNX BOB".to_owned(),
    });
    let dxpedition = PayloadFields::Dxpedition(DXpeditionFields {
        first_callsign: field(CallsignFieldKind::IsCallsign, "K1ABC"),
        second_callsign: field(CallsignFieldKind::IsCallsign, "W9XYZ"),
        hashed_callsign: field(CallsignFieldKind::IsHash, "<KH1/KH7Z>"),
        report_db: -8,
    });
    for fields in [None, Some(free_text), Some(dxpedition)] {
        assert_eq!(called_callsign(&message(fields)), None);
    }
}
