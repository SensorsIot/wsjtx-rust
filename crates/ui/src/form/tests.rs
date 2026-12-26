//! DetailTests of the JSON form: what each side of the link reads and writes.

use super::written::snake_case;
use super::*;
use crate::port::RankedMessageRef;
use wsjt_rust_qso::RepetitionCount;
use wsjt_rust_radiocontroller::{BandOffer, ChooseBand};
use wsjt_rust_ranking::band_picture as ranked;
use wsjt_rust_ranking::{
    receive::PeriodDecoded, ClearIgnoreList, RankedList, RankedMessage, RankingRefusalReason,
    RankingRefused, RankingRequest,
};
use wsjt_rust_settings::{
    DisplaySettingChange, ListAudioEndpoints, SettingChange, SettingsRefusal, SettingsRefused,
    SettingsRequest, WhatRuns,
};

/// The JSON of a text, by the reader the settings have for their files.
fn json(text: &str) -> Json {
    Json::parse(text).expect("the test's own JSON is valid")
}

fn body(text: &str) -> Features {
    match json(text) {
        Json::Object(members) => members,
        other => panic!("a body is an object, not {other:?}"),
    }
}

fn station(name: StationActName, text: &str) -> Result<StationAct, String> {
    StationAct::read(name, StationLetter::B, body(text)).map_err(|fault| fault.path)
}

fn shack(name: ShackActName, text: &str) -> Result<ShackAct, String> {
    ShackAct::read(name, body(text)).map_err(|fault| fault.path)
}

#[test]
fn a_name_in_snake_case_keeps_the_steps_of_a_path() {
    for (name, expected) in [
        ("callsign", "callsign"),
        ("displaySettings.zeroDb", "display_settings.zero_db"),
        ("stationUIShown", "station_ui_shown"),
        ("notLoggedQSOs", "not_logged_qs_os"),
        (
            "NotWorkedBeforeCQZoneBand",
            "not_worked_before_cq_zone_band",
        ),
        ("udpTargets[2].port", "udp_targets[2].port"),
        ("Ft8", "ft8"),
    ] {
        assert_eq!(snake_case(name), expected);
    }
}

#[test]
fn the_first_fault_is_the_unknown_member_then_the_missing_then_the_wrong_kind() {
    let chosen = StationActName::StationChosen;
    let named = r#""ranked_message":{"source":1,"message_number":7}"#;
    for (text, fault) in [
        (
            r#"{"extra":1,"cq_directive_confirmed":"no"}"#.to_owned(),
            "extra",
        ),
        (
            r#"{"cq_directive_confirmed":"no"}"#.to_owned(),
            "ranked_message",
        ),
        (
            format!(r#"{{{named},"cq_directive_confirmed":"no"}}"#),
            "cq_directive_confirmed",
        ),
        (
            r#"{"ranked_message":{"source":-1,"message_number":7},"cq_directive_confirmed":true}"#
                .to_owned(),
            "ranked_message.source",
        ),
        (
            r#"{"ranked_message":{"source":1},"cq_directive_confirmed":true}"#.to_owned(),
            "ranked_message.message_number",
        ),
    ] {
        assert_eq!(station(chosen, &text), Err(fault.to_owned()), "{text}");
    }
}

#[test]
fn a_member_that_comes_twice_is_one_too_many() {
    let twice = vec![
        ("on".to_owned(), Json::Bool(true)),
        ("on".to_owned(), Json::Bool(false)),
    ];
    let read = StationAct::read(StationActName::SetAuto, StationLetter::A, twice);
    assert_eq!(read.map_err(|fault| fault.path), Err("on".to_owned()));
}

#[test]
fn a_station_chosen_names_its_ranked_message() {
    let read = station(
        StationActName::StationChosen,
        r#"{"ranked_message":{"source":3,"message_number":7,
            "dxpedition_addressee":"second_callsign"},"cq_directive_confirmed":false}"#,
    );
    let Ok(StationAct::StationChosen(chosen)) = read else {
        panic!("{read:?}");
    };
    assert_eq!(
        chosen.ranked_message,
        RankedMessageRef {
            source: 3,
            message_number: 7,
            dxpedition_addressee: Some(wsjt_rust_ranking::DXpeditionAddressee::SecondCallsign),
        }
    );
}

#[test]
fn a_station_letter_is_that_of_the_route() {
    let name = StationActName::LogAgain;
    assert!(station(name, r#"{"station_letter":"B"}"#).is_ok());
    let other = station(name, r#"{"station_letter":"A"}"#);
    assert_eq!(other, Err("station_letter".to_owned()));
}

#[test]
fn the_log_fields_are_judged_last_and_the_power_first() {
    let fields = |text: &str| station(StationActName::SetLogFields, text);
    for good in [
        "{}",
        r#"{"tx_power":"100"}"#,
        r#"{"tx_power":"0.5"}"#,
        r#"{"tx_power":"1234567890123456"}"#,
        r#"{"propagation_mode":"F2"}"#,
    ] {
        assert!(fields(good).is_ok(), "{good}");
    }
    for power in [
        "",
        "0",
        "0.0",
        "-5",
        "1e3",
        ".",
        "1.2.3",
        "12345678901234567",
        "5 W",
    ] {
        let text = format!(r#"{{"tx_power":"{power}","propagation_mode":"none"}}"#);
        assert_eq!(fields(&text), Err("tx_power".to_owned()), "{power}");
    }
    for mode in ["es", "", "ES "] {
        let text = format!(r#"{{"propagation_mode":"{mode}"}}"#);
        assert_eq!(fields(&text), Err("propagation_mode".to_owned()), "{mode}");
    }
}

#[test]
fn a_frequency_is_a_whole_number_of_hz() {
    let offset = |text| station(StationActName::SetTxOffset, text);
    let Ok(StationAct::SetTxOffset(set)) = offset(r#"{"frequency":1500}"#) else {
        panic!("1500 is a frequency");
    };
    assert_eq!(set.frequency_hz, 1500.0);
    for bad in [r#"{"frequency":1500.5}"#, r#"{"frequency":"1500"}"#] {
        assert_eq!(offset(bad), Err("frequency".to_owned()), "{bad}");
    }
}

#[test]
fn a_band_is_chosen_with_or_without_a_frequency() {
    let choose = |text| station(StationActName::ChooseBand, text);
    let chosen = |dial_frequency_hz| {
        Ok(StationAct::ChooseBand(ChooseBand {
            band: "20m".to_owned(),
            dial_frequency_hz,
        }))
    };
    assert_eq!(choose(r#"{"band":"20m"}"#), chosen(None));
    assert_eq!(
        choose(r#"{"band":"20m","dial_frequency":14090000}"#),
        chosen(Some(14_090_000))
    );
    for bad in [
        r#"{"band":"20m","dial_frequency":14090000.5}"#,
        r#"{"band":"20m","dial_frequency":"14090000"}"#,
        r#"{"band":"20m","dial_frequency":null}"#,
    ] {
        assert_eq!(choose(bad), Err("dial_frequency".to_owned()), "{bad}");
    }
    assert_eq!(
        choose(r#"{"dial_frequency":14090000}"#),
        Err("band".to_owned())
    );
}

#[test]
fn a_band_offer_is_written_with_its_frequency_under_the_name_of_its_feature() {
    let offers = StationValue::BandOffers(vec![BandOffer {
        band: "20m".to_owned(),
        dial_frequency_hz: 14_090_000,
        outside_radio: false,
        desired: true,
    }]);
    assert_eq!(
        offers.json(),
        json(r#"[{"band":"20m","dial_frequency":14090000,"outside_radio":false,"desired":true}]"#)
    );
}

#[test]
fn a_repetition_count_is_an_object_and_an_absent_one_null() {
    let count = |count| StationValue::RepetitionCount(count).json();
    let given = RepetitionCount {
        transmissions: 3,
        limit: 6,
    };
    assert_eq!(count(Some(given)), json(r#"{"transmissions":3,"limit":6}"#));
    assert_eq!(count(None), Json::Null);
}

#[test]
fn each_change_of_a_save_shack_has_one_name() {
    let read = shack(
        ShackActName::SaveShack,
        r#"{"expected_revision":4,"changes":[{"callsign":"HB9BLA"},
            {"display_settings.zero_db":3},{"qso_comment":null},{"shack_id":"x"}]}"#,
    );
    let Ok(ShackAct::SaveShack(save)) = read else {
        panic!("{read:?}");
    };
    assert_eq!(save.expected_revision, Some(4));
    assert_eq!(
        save.changes,
        [
            SettingChange::Callsign("HB9BLA".to_owned()),
            SettingChange::DisplaySetting(DisplaySettingChange::ZeroDb(3)),
            SettingChange::QsoComment(None),
            SettingChange::OtherName("shack_id".to_owned()),
        ]
    );
}

#[test]
fn a_fault_in_a_change_names_its_place() {
    let saved = |text| shack(ShackActName::SaveShack, text);
    for (text, path) in [
        (r#"{"changes":{}}"#, "changes"),
        (
            r#"{"changes":[{"callsign":"HB9BLA"},{"hold_tx":1}]}"#,
            "changes[2].hold_tx",
        ),
        (r#"{"changes":[{"callsign":null}]}"#, "changes[1].callsign"),
        (
            r#"{"changes":[{"callsign":"HB9BLA","hold_tx":true}]}"#,
            "changes[1]",
        ),
        (
            r#"{"changes":[{"kept_audio_drives":[{"band":"20m","drive_db":-3,"colour":1}]}]}"#,
            "changes[1].kept_audio_drives[1].colour",
        ),
    ] {
        assert_eq!(saved(text), Err(path.to_owned()), "{text}");
    }
}

#[test]
fn every_act_without_features_is_read_from_an_empty_body_and_refuses_a_member() {
    for name in StationActName::ALL {
        if let Ok(act) = station(*name, "{}") {
            assert_eq!(act.name(), *name);
            assert_eq!(station(*name, r#"{"more":1}"#), Err("more".to_owned()));
        }
    }
    for name in ShackActName::ALL {
        if let Ok(act) = shack(*name, "{}") {
            assert_eq!(act.name(), *name);
            assert_eq!(shack(*name, r#"{"more":1}"#), Err("more".to_owned()));
        }
    }
}

#[test]
fn an_absent_value_is_null_and_a_frequency_has_no_fraction() {
    assert_eq!(StationValue::Band(None).json(), Json::Null);
    assert_eq!(ShackValue::QsoComment(None).json(), Json::Null);
    let written = |value: StationValue| value.json();
    assert_eq!(written(StationValue::TxOffset(1500.4)), json("1500"));
    assert_eq!(written(StationValue::TxOffset(-0.2)), json("0"));
    assert_eq!(
        written(StationValue::ActualDialFrequency(Some(14_074_000.0))),
        json("14074000")
    );
    assert_eq!(written(StationValue::TxOffset(f64::NAN)), Json::Null);
}

fn field(text: &str) -> ranked::CallsignField {
    ranked::CallsignField {
        callsign_kind: ranked::CallsignFieldKind::IsCallsign,
        text: Some(text.to_owned()),
        hash_bits: None,
        hash_value: None,
    }
}

fn unresolved() -> ranked::CallsignField {
    ranked::CallsignField {
        callsign_kind: ranked::CallsignFieldKind::IsHash,
        text: Some("<...>".to_owned()),
        hash_bits: Some(22),
        hash_value: Some(7),
    }
}

fn ranked_message(number: u32, from: Option<ranked::CallsignField>) -> RankedMessage {
    let fields = from.map(|from_callsign| {
        ranked::PayloadFields::Standard(ranked::StandardFields {
            to_callsign: field("HB9BLA"),
            from_callsign,
            ack: false,
            exchange: wsjt_rust_ranking::qso::QSOExchange {
                exchange_kind: wsjt_rust_ranking::qso::QSOExchangeKind::Blank,
                text_value: None,
                numeric_value: None,
            },
        })
    });
    RankedMessage {
        decoded_message: ranked::DecodedMessage {
            content: "HB9BLA K1JT".to_owned(),
            frequency_hz: 1234.4,
            period_start_ms: 15_000,
            snr_db: -7,
            dt_s: 0.2,
            a_priori: None,
            low_confidence: false,
            family: Some(ranked::MessageFamily::Standard),
            fields,
            message_number: number,
            for_rx_frequency: false,
        },
        dxpedition_addressee: None,
        rank: Some(1),
        result_kind: None,
        grey: false,
        why: None,
        contest_result: None,
        dxcc_entity: None,
        grid_distance: None,
        flags: Vec::new(),
        callsign_standing: None,
        highlight: None,
    }
}

fn member<'a>(features: &'a Features, name: &str) -> Option<&'a Json> {
    let found = features.iter().find(|(given, _)| given == name);
    found.map(|(_, value)| value)
}

/// The JSON of the RankedList with these three RankedMessages, of source 2, of a period not hidden.
fn ranked_list(ranked_messages: [RankedMessage; 3]) -> Features {
    ranked_list_of(ranked_messages.into(), false)
}

fn ranked_list_of(ranked_messages: Vec<RankedMessage>, hidden: bool) -> Features {
    let list = RankedList {
        period_decoded: PeriodDecoded {
            period_start_ms: 15_000,
            first_number: 0,
            next_number: 3,
            complete: true,
            transmit_period: false,
            decoded_late: false,
        },
        ranked_messages,
        off_band: false,
        tally: None,
    };
    SourcedItem {
        source: Some(2),
        hidden,
        item: StationItem::RankedList(Box::new(list)),
    }
    .json()
}

/// This member of each RankedMessage of the list, none where it is left out.
fn in_ranked_messages<'a>(features: &'a Features, name: &str) -> Vec<Option<&'a Json>> {
    let Some(Json::Array(messages)) = member(features, "ranked_messages") else {
        panic!("{features:?}");
    };
    messages
        .iter()
        .map(|message| match message {
            Json::Object(members) => member(members, name),
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_ranked_list_has_the_decoded_message_only_where_no_other_station_is_named() {
    let features = ranked_list([
        ranked_message(0, Some(field("K1JT"))),
        ranked_message(1, None),
        ranked_message(2, Some(unresolved())),
    ]);
    assert_eq!(member(&features, "source"), Some(&json("2")));
    let whole: Vec<bool> = in_ranked_messages(&features, "decoded_message")
        .iter()
        .map(Option::is_some)
        .collect();
    assert_eq!(whole, [false, true, true]);
}

#[test]
fn a_ranked_list_has_the_highlight_only_where_no_other_station_is_named_and_one_is_there() {
    let highlighted = |number, from| RankedMessage {
        highlight: Some("#12345a".to_owned()),
        ..ranked_message(number, Some(from))
    };
    let features = ranked_list([
        highlighted(0, field("K1JT")),
        ranked_message(1, None),
        highlighted(2, unresolved()),
    ]);
    assert_eq!(
        in_ranked_messages(&features, "highlight"),
        [None, None, Some(&json(r##""#12345a""##))]
    );
}

#[test]
fn only_the_ranked_list_of_a_hidden_period_has_the_mark() {
    let of = |hidden| ranked_list_of(Vec::new(), hidden);
    assert_eq!(member(&of(true), "hidden"), Some(&json("true")));
    assert_eq!(member(&of(false), "hidden"), None);
}

#[test]
fn a_ranked_message_carries_its_decoded_message_whole() {
    let item = StationItem::RankedMessage(Box::new(ranked_message(4, Some(field("K1JT")))));
    let features = SourcedItem {
        source: Some(1),
        hidden: false,
        item,
    }
    .json();
    let Some(Json::Object(decoded)) = member(&features, "decoded_message") else {
        panic!("{features:?}");
    };
    assert_eq!(member(decoded, "frequency"), Some(&json("1234")));
    assert_eq!(member(decoded, "dt"), Some(&json("0.2")));
    assert_eq!(member(decoded, "a_priori"), None);
    assert_eq!(member(&features, "flags"), Some(&json("[]")));
}

#[test]
fn a_refusal_has_a_code_and_a_text_and_names_its_field_as_the_link_does() {
    let refused = AnswerItem::SettingsRefused(SettingsRefused {
        reason: SettingsRefusal::InUse,
        field: Some("displaySettings.zeroDb".to_owned()),
        what_runs: Some(WhatRuns::Qso),
        request: SettingsRequest::ListAudioEndpoints(ListAudioEndpoints),
    });
    assert_eq!(refused.code().as_deref(), Some("inUse"));
    assert!(refused.message().is_some_and(|text| text.contains("QSO")));
    assert_eq!(
        member(&refused.json(), "field"),
        Some(&Json::String("display_settings.zero_db".to_owned()))
    );
}

#[test]
fn each_reason_of_ranking_has_its_own_text() {
    let texts: std::collections::HashSet<_> = [
        RankingRefusalReason::AutoIsOn,
        RankingRefusalReason::InvalidEntry,
        RankingRefusalReason::IgnoreListFull,
    ]
    .map(|refusal_reason| {
        AnswerItem::RankingRefused(RankingRefused {
            request: RankingRequest::ClearIgnoreList(ClearIgnoreList),
            refusal_reason,
        })
        .message()
    })
    .into();
    assert_eq!(texts.len(), 3);
    assert!(!texts.contains(&None));
}
