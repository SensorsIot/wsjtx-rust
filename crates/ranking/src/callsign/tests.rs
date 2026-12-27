use super::*;
use crate::band_picture::{DXpeditionFields, MessageFamily, NonstandardFields, StandardFields};
use crate::qso::QSOExchange;

fn call(text: &str) -> CallsignField {
    CallsignField {
        callsign_kind: CallsignFieldKind::IsCallsign,
        text: Some(text.to_string()),
        hash_bits: None,
        hash_value: None,
    }
}

fn token(text: &str) -> CallsignField {
    CallsignField {
        callsign_kind: CallsignFieldKind::IsToken,
        text: Some(text.to_string()),
        hash_bits: None,
        hash_value: None,
    }
}

fn hash(text: Option<&str>) -> CallsignField {
    CallsignField {
        callsign_kind: CallsignFieldKind::IsHash,
        text: text.map(str::to_string),
        hash_bits: Some(22),
        hash_value: Some(1),
    }
}

fn message(content: &str, fields: PayloadFields) -> DecodedMessage {
    DecodedMessage {
        content: content.to_string(),
        frequency_hz: 1500.0,
        period_start_ms: 0,
        snr_db: -5,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: Some(MessageFamily::Standard),
        fields: Some(fields),
        message_number: 1,
        for_rx_frequency: false,
    }
}

fn standard(
    to: CallsignField,
    from: CallsignField,
    kind: QSOExchangeKind,
    text: &str,
) -> PayloadFields {
    PayloadFields::Standard(StandardFields {
        to_callsign: to,
        from_callsign: from,
        ack: false,
        exchange: QSOExchange {
            exchange_kind: kind,
            text_value: Some(text.to_string()),
            numeric_value: None,
        },
    })
}

#[test]
fn a_cq_directive_from_the_token_or_from_the_text() {
    let m = message(
        "CQ DX K1ABC FN42",
        standard(token("CQ DX"), call("K1ABC"), QSOExchangeKind::Grid, "FN42"),
    );
    let v = &views(&m)[0];
    assert!(v.cq);
    assert_eq!(v.cq_directive.as_deref(), Some("DX"));
    assert_eq!(v.other.as_deref(), Some("K1ABC"));
    assert_eq!(v.grid.as_deref(), Some("FN42"));

    let m = message(
        "CQ POTA K1ABC FN42",
        standard(token("CQ"), call("K1ABC"), QSOExchangeKind::Grid, "FN42"),
    );
    assert_eq!(views(&m)[0].cq_directive.as_deref(), Some("POTA"));

    let m = message(
        "CQ K1ABC FN42",
        standard(token("CQ"), call("K1ABC"), QSOExchangeKind::Grid, "FN42"),
    );
    assert!(views(&m)[0].cq);
    assert_eq!(views(&m)[0].cq_directive, None);
}

#[test]
fn a_hash_names_a_station_only_when_filled_in() {
    assert_eq!(
        field_call(&hash(Some("<PJ4/K1ABC>"))).as_deref(),
        Some("PJ4/K1ABC")
    );
    assert_eq!(field_call(&hash(Some("<...>"))), None);
    assert_eq!(field_call(&hash(None)), None);
    assert_eq!(field_call(&token("QRZ")), None);
}

#[test]
fn the_kinds_and_the_signoffs() {
    let m = message(
        "HB9BLA K1ABC RR73",
        standard(
            call("HB9BLA"),
            call("K1ABC"),
            QSOExchangeKind::RogerOr73,
            "RR73",
        ),
    );
    let v = &views(&m)[0];
    assert!(v.to("HB9BLA"));
    assert_eq!(v.kind(Activity::None), MessageKind::Rogers);
    let m = message(
        "HB9BLA K1ABC -05",
        standard(
            call("HB9BLA"),
            call("K1ABC"),
            QSOExchangeKind::Report,
            "-05",
        ),
    );
    assert_eq!(views(&m)[0].kind(Activity::None), MessageKind::Report);
    let m = message(
        "W9XYZ K1ABC RRR",
        standard(
            call("W9XYZ"),
            call("K1ABC"),
            QSOExchangeKind::RogerOr73,
            "RRR",
        ),
    );
    assert!(!views(&m)[0].signoff_to_other("HB9BLA", false));
    assert!(views(&m)[0].signoff_to_other("HB9BLA", true));
}

#[test]
fn a_dxpedition_message_gives_two_views_of_the_fox() {
    let m = message(
        "K1ABC RR73; HB9BLA <KH1/KH7Z> -08",
        PayloadFields::Dxpedition(DXpeditionFields {
            first_callsign: call("K1ABC"),
            second_callsign: call("HB9BLA"),
            hashed_callsign: hash(Some("<KH1/KH7Z>")),
            report_db: -8,
        }),
    );
    let v = views(&m);
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].addressee, Some(DXpeditionAddressee::FirstCallsign));
    assert_eq!(v[0].signoff, Some(Signoff::Rr73));
    assert_eq!(v[1].addressee, Some(DXpeditionAddressee::SecondCallsign));
    assert_eq!(v[1].kind(Activity::Hound), MessageKind::Report);
    assert!(v.iter().all(|x| x.other.as_deref() == Some("KH1/KH7Z")));
}

#[test]
fn a_grid_is_an_exchange_where_the_activity_exchanges_grids() {
    let mut fields = standard(call("HB9BLA"), call("K1ABC"), QSOExchangeKind::Grid, "FN42");
    let kind = |fields: &PayloadFields, activity| {
        views(&message("HB9BLA K1ABC FN42", fields.clone()))[0].kind(activity)
    };
    assert_eq!(kind(&fields, Activity::None), MessageKind::Grid);
    assert_eq!(kind(&fields, Activity::WwDigi), MessageKind::Report);
    if let PayloadFields::Standard(standard) = &mut fields {
        standard.ack = true;
    }
    assert_eq!(kind(&fields, Activity::None), MessageKind::Grid);
    assert_eq!(kind(&fields, Activity::WwDigi), MessageKind::RogerReport);
}

#[test]
fn a_nonstandard_message_names_its_sender() {
    let fields = |cq, hash_second| {
        PayloadFields::Nonstandard(NonstandardFields {
            full_callsign: call("PJ4/K1ABC"),
            hashed_callsign: hash(Some("<W9XYZ>")),
            hash_second,
            cq,
            roger_word: String::new(),
        })
    };
    assert_eq!(
        views(&message("CQ PJ4/K1ABC", fields(true, false)))[0]
            .other
            .as_deref(),
        Some("PJ4/K1ABC")
    );
    let v = &views(&message("PJ4/K1ABC <W9XYZ>", fields(false, true)))[0];
    assert_eq!(v.other.as_deref(), Some("W9XYZ"));
    assert_eq!(v.first.as_deref(), Some("PJ4/K1ABC"));
    let v = &views(&message("<W9XYZ> PJ4/K1ABC", fields(false, false)))[0];
    assert_eq!(v.other.as_deref(), Some("PJ4/K1ABC"));
}

#[test]
fn free_text_names_no_station() {
    let m = message(
        "TNX BOB 73 GL",
        PayloadFields::FreeText(crate::band_picture::FreeTextFields {
            value: "TNX BOB 73 GL".to_string(),
        }),
    );
    assert_eq!(views(&m)[0].other, None);
}

#[test]
fn an_entry_matches_the_whole_callsign() {
    assert!(entry_matches("K1ABC", "k1abc"));
    assert!(!entry_matches("K1AB", "K1ABC"));
    assert!(entry_matches("K1*", "K1ABC"));
    assert!(entry_matches("*", "K1ABC"));
    assert!(entry_matches("K*C", "K1ABC"));
    assert!(entry_matches("K*1*C", "K1ABC"));
    assert!(entry_matches("K?ABC", "K1ABC"));
    assert!(!entry_matches("K?ABC", "K12ABC"));
    assert!(entry_matches("K1ABC*", "K1ABC"));
}

#[test]
fn the_form_of_an_entry() {
    assert!(has_entry_form("K1ABC"));
    assert!(has_entry_form("*/P"));
    assert!(!has_entry_form("k1abc"));
    assert!(!has_entry_form(""));
    assert!(!has_entry_form("12345"));
    assert!(!has_entry_form("ABCDEFGHIJKLMN"));
}

#[test]
fn the_callsign_itself_is_named_before_a_pattern() {
    let entries = ["K*", "K1*", "K1ABC"];
    assert_eq!(named_entry(entries.iter().copied(), "K1ABC"), Some("K1ABC"));
    let entries = ["K1*", "K*"];
    assert_eq!(named_entry(entries.iter().copied(), "K1ABC"), Some("K*"));
    assert_eq!(named_entry(entries.iter().copied(), "DL1ABC"), None);
}

#[test]
fn the_callsign_guard() {
    assert!(passes_guard("K1A"));
    assert!(!passes_guard("K1"));
    assert!(!passes_guard("ABCD"));
    assert!(!passes_guard("1234"));
    assert!(!passes_guard("K1ABC/R"));
}

#[test]
fn the_prefix_key() {
    assert_eq!(prefix_key("k1abc").as_deref(), Some("K1"));
    assert_eq!(prefix_key("YW18FIFA").as_deref(), Some("YW18"));
    assert_eq!(prefix_key("K1ABC/P").as_deref(), Some("K1"));
    assert_eq!(prefix_key("K1ABC/4").as_deref(), Some("K4"));
    assert_eq!(prefix_key("PJ4/K1ABC").as_deref(), Some("PJ4"));
    assert_eq!(prefix_key("DL/K1ABC").as_deref(), Some("DL0"));
    assert_eq!(prefix_key("RAEM").as_deref(), Some("RA0"));
}
