use wsjt_rust_bandpicture::{DXpeditionFields, EuVHFFields, NonstandardFields, RTTYRoundupFields};

use super::*;

fn field(callsign_kind: CallsignFieldKind, text: Option<&str>) -> CallsignField {
    CallsignField {
        callsign_kind,
        text: text.map(str::to_string),
        hash_bits: None,
        hash_value: None,
    }
}

fn plain(callsign: &str) -> CallsignField {
    field(CallsignFieldKind::IsCallsign, Some(callsign))
}

fn hashed(callsign: &str) -> CallsignField {
    field(CallsignFieldKind::IsHash, Some(callsign))
}

fn message(fields: PayloadFields) -> DecodedMessage {
    DecodedMessage {
        content: String::new(),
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

fn reading(fields: PayloadFields) -> Reading {
    Reading::of(&message(fields)).expect("a station sends it")
}

#[test]
fn a_hash_is_the_station_it_is_filled_with() {
    let known = Party::of(&hashed("<PJ4/K1ABC>"));
    assert!(known.is("PJ4/K1ABC"));
    assert_eq!(known.shown().as_deref(), Some("<PJ4/K1ABC>"));
    for unknown in [Some("<...>"), None] {
        let unknown = Party::of(&field(CallsignFieldKind::IsHash, unknown));
        assert_eq!(unknown, Party::Unresolved);
        assert_eq!(unknown.shown().as_deref(), Some("<...>"));
    }
    let long = Party::of(&hashed("<PJ4/K1ABCDE/P>"));
    assert_eq!(long.shown().map(|shown| shown.len()), Some(13));
}

#[test]
fn a_nonstandard_message_names_its_sender_on_either_side() {
    let of = |hash_second, cq, roger_word: &str| {
        reading(PayloadFields::Nonstandard(NonstandardFields {
            full_callsign: plain("PJ4/K1ABC"),
            hashed_callsign: hashed("<HB9BLA>"),
            hash_second,
            cq,
            roger_word: roger_word.to_string(),
        }))
    };
    let to_hashed = of(false, false, "RR73");
    assert!(to_hashed.from.is("PJ4/K1ABC"));
    assert_eq!(
        to_hashed.said_to("HB9BLA"),
        Some(&Said::Rogers { rr73: true })
    );
    let from_hashed = of(true, false, "73");
    assert!(from_hashed.from.is("HB9BLA"));
    assert_eq!(from_hashed.said_to("PJ4/K1ABC"), Some(&Said::SeventyThree));
    let cq = of(false, true, "");
    assert_eq!(cq.to, [(Party::Everybody, Said::Nothing)]);
    assert!(cq.from.is("PJ4/K1ABC"));
}

#[test]
fn a_multi_message_says_another_thing_to_each_of_its_two() {
    let fox = reading(PayloadFields::Dxpedition(DXpeditionFields {
        first_callsign: plain("K1ABC"),
        second_callsign: plain("HB9BLA"),
        hashed_callsign: hashed("<KH7Z>"),
        report_db: -7,
    }));
    assert!(fox.multi_message);
    assert_eq!(fox.said_to("K1ABC"), Some(&Said::Rogers { rr73: true }));
    assert_eq!(
        fox.said_to("HB9BLA"),
        Some(&Said::Report {
            roger: false,
            report_db: -7
        })
    );
    assert_eq!(fox.said_to("W1AW"), None);
}

#[test]
fn a_contest_exchange_is_a_report_under_its_own_activity_only() {
    let rtty = reading(PayloadFields::RttyRoundup(RTTYRoundupFields {
        tu: false,
        to_callsign: plain("HB9BLA"),
        from_callsign: plain("K1ABC"),
        ack: true,
        rst: 579,
        exchange: QSOExchange {
            exchange_kind: QSOExchangeKind::Serial,
            text_value: None,
            numeric_value: Some(13),
        },
    }));
    let said = rtty.said_to("HB9BLA").unwrap();
    assert_eq!(said.class(Activity::Rtty), Some(Class::RogerReport));
    for other in [Activity::None, Activity::FieldDay, Activity::EuVhf] {
        assert_eq!(said.class(other), None);
    }
    let exchange = said.exchange(Activity::Rtty).unwrap();
    assert_eq!(exchange.text_value.as_deref(), Some("579 0013"));

    let eu_vhf = reading(PayloadFields::EuVhf(EuVHFFields {
        to_callsign: hashed("<HB9BLA>"),
        from_callsign: hashed("<K1ABC>"),
        ack: false,
        rs: 57,
        contest_serial: 7,
        locator: "JO22DB".to_string(),
    }));
    let said = eu_vhf.said_to("HB9BLA").unwrap();
    assert_eq!(said.grid(), Some("JO22DB"));
    let exchange = said.exchange(Activity::EuVhf).unwrap();
    assert_eq!(exchange.text_value.as_deref(), Some("570007 JO22DB"));
}

#[test]
fn a_grid_is_a_report_where_grids_are_exchanged() {
    let grid = |roger| Said::Grid {
        roger,
        grid: "FN42".to_string(),
    };
    assert_eq!(grid(false).class(Activity::None), Some(Class::Grid));
    assert_eq!(grid(false).exchange(Activity::None), None);
    assert_eq!(grid(false).class(Activity::WwDigi), Some(Class::Report));
    assert_eq!(grid(true).class(Activity::NaVhf), Some(Class::RogerReport));
    assert!(grid(true).exchange(Activity::ArrlDigi).is_some());
}

#[test]
fn a_received_report_is_brought_into_its_range() {
    for (decoded_db, kept_db) in [(231, 49), (-51, -50), (-12, -12)] {
        let said = Said::Report {
            roger: false,
            report_db: decoded_db,
        };
        let exchange = said.exchange(Activity::None).unwrap();
        assert_eq!(exchange.numeric_value, Some(kept_db));
    }
}
