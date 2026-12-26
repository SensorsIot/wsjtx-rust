//! TC-003-001: every flow of the UIs carried, and every refusal of a request ('CL-003-08',
//! 'CL-003-12').

use wsjt_rust_qso::{MoveToFreeSlot, NoFreeSlot, StartRefusal, StartRefused};
use wsjt_rust_radiocontroller::SetAudioDrive;
use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_settings::{
    self as settings, builtin_operating_strategies, contest_table, BandLevel, CatPlace, Contest,
    ContestKeys, CreateEntry, DeleteEntry, OperatingStrategy, OperatorAlertSound,
    ReplaceContestFile, SelectContest, SettingsCollection, SettingsRefusal, SettingsRefused,
    SettingsRequest, SettingsTaken, ToJson, UpdateEntry, WantedEntry, WhatRuns,
};
use wsjt_rust_shack::link_limits::{CONTROL_BYTES, SETTINGS_BYTES};
use wsjt_rust_shack::socket_protocol::EVENT_DELAY_MS;
use wsjt_rust_shack::UiAct;
use wsjt_rust_shacklog::{ADIFFile, ExportLog};
use wsjt_rust_ui::{
    ActAnswer, AnswerItem, EmergencyHaltRequest, SetAuto, SetLogFields, ShackAct, ShackValue,
    StationAct, StationItem, StationValue,
};

use crate::common::json::Json;
use crate::common::link::{assert_answer_headers, assert_refused, TestLink};
use crate::common::uis::{ranked_list, ranked_message};
use crate::common::values::{opening_values, own_strategy, tab_values};
use crate::common::web::{Answer, Request};
use crate::common::T0;

fn number(n: i64) -> Json {
    Json::Number(n.to_string())
}

/// The body `{"v":1}` and nothing else.
#[track_caller]
fn assert_v_alone(answer: &Answer) {
    assert_eq!(answer.status, 200, "{answer:?}");
    assert_answer_headers(answer);
    let mut json = answer.json();
    assert_eq!(json.members().len(), 1, "{json:?}");
    assert_eq!(json.at(&["v"]).clone(), number(1));
}

/// A body of exactly `size` bytes, valid JSON: `{"v":1,"pad":"xxx…"}`.
fn padded(size: usize) -> String {
    let frame = r#"{"v":1,"pad":""}"#.len();
    format!(r#"{{"v":1,"pad":"{}"}}"#, "x".repeat(size - frame))
}

// Proves: TC-003-001-P
#[test]
fn a_stations_act_goes_to_its_owner_and_its_answer_back() {
    let link = TestLink::start();
    let answer = link.post("/stations/A/set_auto", r#"{"v":1,"on":true}"#);
    assert_v_alone(&answer);
    assert_eq!(
        link.uis.request(),
        UiAct::Station(A, StationAct::SetAuto(SetAuto { on: true }))
    );
}

// Proves: TC-003-001-P
// Factor: uiKind=shackUI
#[test]
fn an_act_of_the_shack_ui_goes_to_its_owner() {
    let link = TestLink::start();
    assert_v_alone(&link.post("/shack/emergency_halt_request", r#"{"v":1}"#));
    assert_eq!(
        link.uis.request(),
        UiAct::Shack(ShackAct::EmergencyHaltRequest(EmergencyHaltRequest))
    );
}

// Proves: TC-003-001-P
// Factor: uiKind=shackUI
#[test]
fn an_audio_drive_set_goes_to_its_owner_by_its_name() {
    let link = TestLink::start();
    let body = r#"{"v":1,"band":"20m","drive_db":-12}"#;
    assert_v_alone(&link.post("/shack/set_audio_drive", body));
    let set = SetAudioDrive {
        band: "20m".into(),
        drive_db: -12,
    };
    assert_eq!(
        link.uis.request(),
        UiAct::Shack(ShackAct::SetAudioDrive(set))
    );
}

/// The station B's act reaches B and none other.
// Proves: TC-003-001-P
#[test]
fn an_act_goes_to_the_station_of_its_route() {
    let link = TestLink::start();
    assert_v_alone(&link.post("/stations/B/set_auto", r#"{"v":1,"on":false}"#));
    assert_eq!(
        link.uis.request(),
        UiAct::Station(B, StationAct::SetAuto(SetAuto { on: false }))
    );
}

// Proves: TC-003-001-P
// Factor: feature=export
// Factor: uiKind=shackUI
#[test]
fn an_answer_with_an_item_carries_its_features_without_its_request() {
    let link = TestLink::start();
    let text = "<eoh>\n<call:5>K1ABC<eor>\n";
    link.uis
        .answer_next(ActAnswer::Item(Box::new(AnswerItem::AdifFile(ADIFFile {
            export_log: ExportLog,
            text: text.into(),
        }))));
    let answer = link.post("/shack/export_log", r#"{"v":1}"#);
    assert_eq!(answer.status, 200);
    assert_answer_headers(&answer);
    let mut json = answer.json();
    assert_eq!(json.at(&["v"]).clone(), number(1));
    assert_eq!(json.at(&["text"]).clone(), Json::text(text));
    assert!(!json.members().contains_key("export_log"), "{json:?}");
    assert_eq!(
        link.uis.request(),
        UiAct::Shack(ShackAct::ExportLog(ExportLog))
    );
}

// Proves: TC-003-001-P
// Factor: feature=setting
#[test]
fn a_request_to_the_settings_is_taken_and_answered() {
    let link = TestLink::start();
    let select = SelectContest {
        contest_id: Some("ARRL-FD".into()),
    };
    link.uis
        .answer_next(ActAnswer::Item(Box::new(AnswerItem::SettingsTaken(
            wsjt_rust_settings::SettingsTaken {
                request: SettingsRequest::SelectContest(select.clone()),
            },
        ))));
    let answer = link.post(
        "/stations/A/select_contest",
        r#"{"v":1,"contest_id":"ARRL-FD"}"#,
    );
    assert_v_alone(&answer);
    assert_eq!(
        link.uis.request(),
        UiAct::Station(A, StationAct::SelectContest(select))
    );
}

/// A refusal of an owner carries its code, the status of StatusRule, and its features.
// Proves: TC-003-001-P
// Factor: feature=setting
// Factor: refused=true
#[test]
fn a_refusal_of_the_owner_carries_its_code_and_its_features() {
    let link = TestLink::start();
    let select = SelectContest {
        contest_id: Some("ARRL-FD".into()),
    };
    link.uis
        .answer_next(ActAnswer::Item(Box::new(AnswerItem::SettingsRefused(
            SettingsRefused {
                request: SettingsRequest::SelectContest(select),
                reason: SettingsRefusal::InUse,
                field: None,
                what_runs: Some(WhatRuns::Qso),
            },
        ))));
    let answer = link.post(
        "/stations/A/select_contest",
        r#"{"v":1,"contest_id":"ARRL-FD"}"#,
    );
    assert_refused(&answer, 409, "inUse", None);
    assert_eq!(answer.json().at(&["what_runs"]).clone(), Json::text("qso"));
}

/// The CreateEntry and the DeleteEntry of the wanted list as a StationUI gives them: the act's
/// name, its body and the request.
fn wanted_entry_acts() -> [(&'static str, &'static str, StationAct, SettingsRequest); 2] {
    let create = CreateEntry {
        collection: SettingsCollection::WantedList,
        expected_revision: Some(7),
        operating_strategy: None,
        wanted: Some(WantedEntry {
            pattern: "K1ABC".into(),
            added_utc_ms: 0,
        }),
        frequency: None,
    };
    let delete = DeleteEntry {
        collection: SettingsCollection::WantedList,
        expected_revision: Some(7),
        key: "K1ABC".into(),
    };
    [
        (
            "create_entry",
            r#"{"v":1,"collection":"wanted_list","expected_revision":7,"wanted":{"pattern":"K1ABC","added_utc_ms":0}}"#,
            StationAct::CreateEntry(Box::new(create.clone())),
            SettingsRequest::CreateEntry(Box::new(create)),
        ),
        (
            "delete_entry",
            r#"{"v":1,"collection":"wanted_list","expected_revision":7,"key":"K1ABC"}"#,
            StationAct::DeleteEntry(delete.clone()),
            SettingsRequest::DeleteEntry(delete),
        ),
    ]
}

// Proves: TC-003-001-P
// Factor: feature=setting
#[test]
fn an_entry_of_the_wanted_list_goes_from_a_station_ui_and_its_answer_back() {
    for (name, body, act, request) in wanted_entry_acts() {
        let link = TestLink::start();
        let taken = AnswerItem::SettingsTaken(SettingsTaken { request });
        link.uis.answer_next(ActAnswer::Item(Box::new(taken)));
        assert_v_alone(&link.post(&format!("/stations/B/{name}"), body));
        assert_eq!(link.uis.request(), UiAct::Station(B, act));
    }
}

// Proves: TC-003-001-N
// Factor: feature=setting
// Factor: refused=true
#[test]
fn a_refused_entry_of_the_wanted_list_carries_its_code_to_the_station_ui() {
    let link = TestLink::start();
    let refusals = [
        (SettingsRefusal::EntryExists, "entryExists"),
        (SettingsRefusal::EntryUnknown, "entryUnknown"),
    ];
    for ((name, body, _, request), (reason, code)) in wanted_entry_acts().into_iter().zip(refusals)
    {
        let refused = AnswerItem::SettingsRefused(SettingsRefused {
            request,
            reason,
            field: None,
            what_runs: None,
        });
        link.uis.answer_next(ActAnswer::Item(Box::new(refused)));
        let answer = link.post(&format!("/stations/A/{name}"), body);
        assert_refused(&answer, 409, code, None);
    }
}

/// The value as the link writes it, without its member `highlights`.
#[track_caller]
fn without_highlights(value: &impl ToJson) -> String {
    let settings::Json::Object(mut members) = value.to_json() else {
        panic!("an object");
    };
    let before = members.len();
    members.retain(|(name, _)| name != "highlights");
    assert_eq!(members.len(), before - 1, "it had its highlights");
    settings::Json::Object(members).text()
}

/// A page of before the highlights and a ContestFile written then give none: each request reaches
/// the settings with those its kind ships with, and with all its other values, which here are not
/// the shipped ones.
// Proves: TC-003-001-P
// Factor: feature=setting
// Factor: uiKind=shackUI
// Factor: highlightsInRequest=lacking
#[test]
fn a_request_without_highlights_goes_to_the_settings_with_the_shipped_ones() {
    let mut strategy = settings::builtin_operating_strategies().remove(0);
    strategy.name = "My DX".into();
    strategy.ranking_keys.minimum_snr_db = Some(-7);
    strategy.auto_keys.cq_calls += 1;
    let mut contests = settings::contest_table();
    contests.truncate(2);
    for contest in &mut contests {
        contest.notes = vec!["the operator's own".into()];
        contest.auto_keys.cq_calls += 1;
    }
    let keys = ContestKeys {
        ranking_keys: contests[0].ranking_keys.clone(),
        auto_keys: contests[0].auto_keys,
        operator_alert_sound: Some(OperatorAlertSound::Bell),
        highlights: contests[0].highlights.clone(),
    };
    let update = |collection, key: &str| UpdateEntry {
        collection,
        expected_revision: Some(7),
        key: key.into(),
        operating_strategy: None,
        frequency: None,
        station_record: None,
        contest_keys: None,
    };
    let given_contests: Vec<String> = contests.iter().map(without_highlights).collect();
    let requests = [
        (
            "replace_contest_file",
            format!(r#"{{"v":1,"contests":[{}]}}"#, given_contests.join(",")),
            ShackAct::ReplaceContestFile(ReplaceContestFile {
                contests: contests.clone(),
            }),
        ),
        (
            "create_entry",
            format!(
                r#"{{"v":1,"collection":"operating_strategies","expected_revision":7,"operating_strategy":{}}}"#,
                without_highlights(&strategy)
            ),
            ShackAct::CreateEntry(Box::new(CreateEntry {
                collection: SettingsCollection::OperatingStrategies,
                expected_revision: Some(7),
                operating_strategy: Some(strategy.clone()),
                wanted: None,
                frequency: None,
            })),
        ),
        (
            "update_entry",
            format!(
                r#"{{"v":1,"collection":"operating_strategies","expected_revision":7,"key":"My DX","operating_strategy":{}}}"#,
                without_highlights(&strategy)
            ),
            ShackAct::UpdateEntry(Box::new(UpdateEntry {
                operating_strategy: Some(strategy),
                ..update(SettingsCollection::OperatingStrategies, "My DX")
            })),
        ),
        (
            "update_entry",
            format!(
                r#"{{"v":1,"collection":"contest_keys","expected_revision":7,"key":"ARRL-FD","contest_keys":{}}}"#,
                without_highlights(&keys)
            ),
            ShackAct::UpdateEntry(Box::new(UpdateEntry {
                contest_keys: Some(keys),
                ..update(SettingsCollection::ContestKeys, "ARRL-FD")
            })),
        ),
    ];
    for (name, body, act) in requests {
        let link = TestLink::start();
        assert_v_alone(&link.post(&format!("/shack/{name}"), &body));
        assert_eq!(link.uis.request(), UiAct::Shack(act), "{name}");
    }
}

/// Its code is its reason, each with a message of its own.
// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_start_refused_carries_its_reason_as_code_and_a_message_of_its_own() {
    let link = TestLink::start();
    let rows = [
        (StartRefusal::SliceNotLive, "sliceNotLive"),
        (
            StartRefusal::CallsignOrGridUnusable,
            "callsignOrGridUnusable",
        ),
        (StartRefusal::HoundCallsNoCq, "houndCallsNoCQ"),
        (StartRefusal::StationNotCallable, "stationNotCallable"),
        (StartRefusal::NoQsoExchange, "noQSOExchange"),
        (StartRefusal::ContestSerialTooHigh, "contestSerialTooHigh"),
        (StartRefusal::CallsignsNotSendable, "callsignsNotSendable"),
    ];
    let mut messages = Vec::new();
    for (reason, code) in rows {
        let refused = AnswerItem::StartRefused(StartRefused { reason });
        link.uis.answer_next(ActAnswer::Item(Box::new(refused)));
        let answer = link.post("/stations/A/start_cq", r#"{"v":1}"#);
        assert_refused(&answer, 409, code, None);
        messages.push(message_of(&answer));
    }
    messages.sort();
    messages.dedup();
    assert_eq!(messages.len(), rows.len(), "{messages:?}");
}

/// The message of a refusal.
fn message_of(answer: &Answer) -> String {
    match answer.json().at(&["message"]).clone() {
        Json::Text(message) => message,
        other => panic!("a message: {other:?}"),
    }
}

/// The program the page is linked to is the server: no refusal of the link itself calls it the
/// shack or the program, and the one of its address, which cannot do without it, names the server.
// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_refusal_of_the_link_itself_calls_the_program_the_server() {
    let link = TestLink::start();
    let act = |body: &str| link.post_of("/stations/A/set_auto", body);
    let taken = r#"{"v":1,"on":true}"#;
    let rows = [
        (
            act(taken).instead("Origin", "http://other.example"),
            "forbiddenOrigin",
        ),
        (
            act(taken).instead("Content-Type", "text/plain"),
            "unsupportedMediaType",
        ),
        (act(&padded(CONTROL_BYTES + 1)), "requestTooLarge"),
        (act("not json"), "invalidRequest"),
        (act(r#"{"v":2,"on":true}"#), "unsupportedVersion"),
        (link.post_of("/stations/C/set_auto", taken), "notFound"),
    ];
    for (request, code) in rows {
        let answer = link.ask(&request);
        assert_eq!(answer.json().at(&["code"]).clone(), Json::text(code));
        let message = message_of(&answer);
        let lower = message.to_lowercase();
        assert!(!lower.contains("shack"), "{code}: {message}");
        assert!(!lower.contains("program"), "{code}: {message}");
        assert!(
            code != "forbiddenOrigin" || lower.contains("server"),
            "{code}: {message}"
        );
    }
}

/// An item without a code or a reason has its name as its code, with a small first letter.
// Proves: TC-003-001-P
// Factor: refused=true
#[test]
fn a_refusal_without_a_code_has_its_items_name_as_code() {
    let link = TestLink::start();
    link.uis
        .answer_next(ActAnswer::Item(Box::new(AnswerItem::OperatingModeRefused(
            wsjt_rust_ui::OperatingModeRefused {
                what_runs: WhatRuns::Transmission,
            },
        ))));
    let answer = link.post(
        "/stations/A/set_operating_mode",
        r#"{"v":1,"operating_mode":"ft4"}"#,
    );
    assert_refused(&answer, 409, "operatingModeRefused", None);
    let what_runs = answer.json().at(&["what_runs"]).clone();
    assert_eq!(what_runs, Json::text("transmission"));
}

/// The press of Free: a body of v alone, taken without an item, or refused by a NoFreeSlot.
// Proves: TC-003-001-P
// Factor: refused=true
#[test]
fn a_move_to_free_slot_goes_to_its_owner_and_its_refusal_back() {
    let link = TestLink::start();
    let act = || StationAct::MoveToFreeSlot(MoveToFreeSlot);
    assert_v_alone(&link.post("/stations/A/move_to_free_slot", r#"{"v":1}"#));
    assert_eq!(link.uis.request(), UiAct::Station(A, act()));

    let link = TestLink::start();
    link.uis
        .answer_next(ActAnswer::Item(Box::new(AnswerItem::NoFreeSlot(
            NoFreeSlot {
                move_to_free_slot: MoveToFreeSlot,
            },
        ))));
    let answer = link.post("/stations/B/move_to_free_slot", r#"{"v":1}"#);
    assert_refused(&answer, 409, "noFreeSlot", None);
    let mut json = answer.json();
    assert!(!json.members().contains_key("move_to_free_slot"));
    assert_eq!(link.uis.request(), UiAct::Station(B, act()));
}

// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_move_to_free_slot_with_a_feature_is_refused_and_reaches_no_owner() {
    let link = TestLink::start();
    let body = r#"{"v":1,"frequency":1500}"#;
    let answer = link.post("/stations/A/move_to_free_slot", body);
    assert_refused(&answer, 400, "invalidRequest", Some("frequency"));
    link.uis.assert_no_request();
}

// Proves: TC-003-001-P
// Factor: feature=radioList
// Factor: uiKind=shackUI
#[test]
fn the_radio_list_is_given_on_request() {
    let link = TestLink::start();
    let answer = link.get("/shack/radio_list");
    assert_eq!(answer.status, 200);
    assert_answer_headers(&answer);
    let mut json = answer.json();
    assert_eq!(json.at(&["v"]).clone(), number(1));
    let Json::Array(radios) = json.at(&["radio_list"]).clone() else {
        panic!("a list: {json:?}");
    };
    let models: Vec<(Json, Json)> = radios
        .into_iter()
        .map(|mut radio| {
            let model = radio.at(&["model"]).clone();
            (model, radio.at(&["slices_offered"]).clone())
        })
        .collect();
    assert_eq!(
        models,
        [
            (Json::text("IC-7300"), number(1)),
            (Json::text("FLEX-6600"), number(4))
        ]
    );
    link.uis.assert_no_request();
}

// Proves: TC-003-001-P
// Factor: feature=head
#[test]
fn a_head_has_the_fields_of_its_get_and_no_body() {
    let link = TestLink::start();
    let get = link.get("/");
    let head = link.ask(&Request::new("HEAD", "/"));
    assert_eq!(head.status, 200);
    assert!(head.body.is_empty());
    assert_answer_headers(&head);
    assert_eq!(head.one("Content-Type"), get.one("Content-Type"));
}

/// Every value of the ShackUI given anew: those of the opening and those of each tab.
fn give_every_shack_value(link: &TestLink) {
    let of_tabs = tab_values().into_iter().flat_map(|(_, values)| values);
    let of_tabs = of_tabs.map(|(_, value, _)| value);
    let at_opening = opening_values().into_iter().map(|(_, value)| value);
    let values: Vec<ShackValue> = at_opening.chain(of_tabs).collect();
    link.uis.shack_values(values);
}

/// The names in the messages with values of the ShackUI, in the order of the letters.
fn shack_names(messages: &mut [Json]) -> Vec<String> {
    let mut names = Vec::new();
    for message in messages {
        let of_the_shack = *message.at(&["type"]) == Json::text("values")
            && !message.members().contains_key("station");
        if of_the_shack {
            names.extend(message.at(&["values"]).members().keys().cloned());
        }
    }
    names.sort();
    names
}

/// Every value of the ShackUI but those of a tab, each once, and the names of the strategies and
/// of the contests; the values of each station; and the events of the opening in their order.
// Proves: TC-003-001-P
// Factor: uiKind=shackUI, pushed=atOpening
#[test]
fn at_its_opening_a_socket_is_given_every_value_but_a_tabs_and_the_events_in_order() {
    let link = TestLink::start();
    give_every_shack_value(&link);
    link.uis.value(A, StationValue::AutoOn(true));
    link.uis.value(B, StationValue::Band(Some("40m".into())));
    link.uis.new_source(A);
    let first = ranked_message(0, "CQ K1ABC FN42", T0);
    let second = ranked_message(1, "CQ W9XYZ EN52", T0);
    link.uis
        .item(A, ranked_list(T0, 0, vec![first.clone(), second]));
    link.uis.item(A, ranked_list(T0 + 15_000, 2, vec![first]));

    let (_socket, mut messages) = link.opened();
    let kinds: Vec<Json> = messages
        .iter_mut()
        .map(|m| m.at(&["type"]).clone())
        .collect();
    assert_eq!(kinds[0], Json::text("station.status"));
    assert_eq!(kinds.last(), Some(&Json::text("values.whole")));
    let mut expected: Vec<String> = opening_values()
        .iter()
        .map(|(name, _)| name.to_string())
        .chain(["strategy_names", "contest_names"].map(String::from))
        .collect();
    expected.sort();
    assert_eq!(shack_names(&mut messages), expected);
    let mut found = |station: Option<&str>, name: &str| -> Json {
        for message in messages.iter_mut() {
            if *message.at(&["type"]) != Json::text("values") {
                continue;
            }
            let of = message.members().get("station").cloned();
            if of != station.map(Json::text) {
                continue;
            }
            if let Some(value) = message.at(&["values"]).members().get(name) {
                return value.clone();
            }
        }
        panic!("no value {name} of {station:?}");
    };
    assert_eq!(found(None, "revision"), number(7));
    let strategies = builtin_operating_strategies();
    assert_eq!(found(None, "strategy_names"), strategy_names(&strategies));
    assert_eq!(
        found(None, "contest_names"),
        contest_names(&contest_table())
    );
    assert_eq!(found(Some("A"), "auto_on"), Json::Bool(true));
    assert_eq!(found(Some("B"), "band"), Json::text("40m"));
    // The two periods of A, in the order they came, each of the first source.
    let mut lists: Vec<Json> = Vec::new();
    for message in messages.iter_mut() {
        let item = *message.at(&["type"]) == Json::text("item");
        if item && *message.at(&["name"]) == Json::text("ranked_list") {
            lists.push(message.at(&["item"]).clone());
        }
    }
    assert_eq!(lists.len(), 2, "{lists:?}");
    for list in &mut lists {
        assert_eq!(list.at(&["source"]).clone(), number(1));
    }
    let starts: Vec<Json> = lists
        .iter_mut()
        .map(|l| l.at(&["period_decoded", "period_start_ms"]).clone())
        .collect();
    assert_eq!(starts, [number(T0), number(T0 + 15_000)]);
}

/// A period with two rows, then twice its RankedList without a RankedMessage, off the band and not
/// complete, before each a NewSource where `after_a_new_source`: a socket that opens is given the
/// two RankedMessages and one RankedList, which has both and their source and all else of the
/// latest.
#[track_caller]
fn assert_given_with_its_rows(after_a_new_source: bool) {
    let link = TestLink::start();
    link.uis.new_source(A);
    let rows = [
        ranked_message(3, "CQ K1ABC FN42", T0),
        ranked_message(4, "CQ W9XYZ EN52", T0),
    ];
    for row in &rows {
        let by_itself = StationItem::RankedMessage(Box::new(row.clone()));
        link.uis.item(A, by_itself);
    }
    link.uis.item(A, ranked_list(T0, 3, rows.to_vec()));
    for _ in 0..2 {
        if after_a_new_source {
            link.uis.new_source(A);
        }
        let StationItem::RankedList(mut empty) = ranked_list(T0, 3, Vec::new()) else {
            unreachable!("ranked_list gives a RankedList");
        };
        empty.off_band = true;
        empty.period_decoded.complete = false;
        link.uis.item(A, StationItem::RankedList(empty));
    }

    let (_socket, mut messages) = link.opened();
    let mut given = Vec::new();
    for message in messages.iter_mut() {
        if *message.at(&["type"]) == Json::text("item") {
            given.push((message.at(&["name"]).clone(), message.at(&["item"]).clone()));
        }
    }
    let names: Vec<Json> = given.iter().map(|(name, _)| name.clone()).collect();
    let expected = ["ranked_message", "ranked_message", "ranked_list"];
    assert_eq!(names, expected.map(Json::text));
    for (_, item) in &mut given {
        assert_eq!(item.at(&["source"]).clone(), number(1), "{item:?}");
    }
    for ((_, item), expected) in given.iter_mut().zip([3, 4]) {
        let of = item.at(&["decoded_message", "message_number"]).clone();
        assert_eq!(of, number(expected));
    }
    let list = &mut given[2].1;
    let Json::Array(in_list) = list.at(&["ranked_messages"]).clone() else {
        panic!("a list: {list:?}");
    };
    let numbers = in_list
        .into_iter()
        .map(|mut ranked| ranked.at(&["message_number"]).clone());
    assert_eq!(numbers.collect::<Vec<_>>(), [number(3), number(4)]);
    assert_eq!(list.at(&["off_band"]).clone(), Json::Bool(true));
    let mut period = list.at(&["period_decoded"]).clone();
    assert_eq!(period.at(&["period_start_ms"]).clone(), number(T0));
    assert_eq!(period.at(&["complete"]).clone(), Json::Bool(false));
    assert_eq!(period.at(&["next_number"]).clone(), number(3), "the latest");
}

// Proves: TC-003-001-P
// Factor: pushed=atOpeningAfterEmptyList
#[test]
fn a_period_whose_list_came_again_empty_is_given_at_an_opening_with_its_rows() {
    assert_given_with_its_rows(false);
}

// Proves: TC-003-001-P
// Factor: pushed=atOpeningAfterEmptyList
#[test]
fn a_period_whose_list_came_empty_after_a_new_source_is_given_at_an_opening_with_its_rows() {
    assert_given_with_its_rows(true);
}

/// strategy_names of these strategies: the name of each, in their order.
fn strategy_names(strategies: &[OperatingStrategy]) -> Json {
    Json::Array(strategies.iter().map(|s| Json::text(&s.name)).collect())
}

/// contest_names of these contests: the id and the name of each, in their order.
fn contest_names(contests: &[Contest]) -> Json {
    let named = contests.iter().map(|c| {
        let members = [("id", &c.id), ("name", &c.name)];
        Json::Object(members.map(|(n, text)| (n.into(), Json::text(text))).into())
    });
    Json::Array(named.collect())
}

/// Each tab of Settings opened in turn: its values come whole in one answer, and no other tab's.
// Proves: TC-003-001-P
// Factor: uiKind=shackUI, settingsTab=opened
#[test]
fn each_tab_opened_is_given_its_own_values_whole() {
    let link = TestLink::start();
    give_every_shack_value(&link);
    let (socket, _) = link.opened();
    for (id, (section, values)) in tab_values().into_iter().enumerate() {
        let mut answer = link.open_tab(&socket, section, id as u64);
        let given = answer.at(&["values"]).members();
        let mut expected: Vec<&str> = values.iter().map(|(name, ..)| *name).collect();
        expected.sort();
        assert_eq!(given.keys().collect::<Vec<_>>(), expected, "{section}");
        for (name, _, json) in values.iter().filter(|(.., json)| !json.is_empty()) {
            assert_eq!(given[*name], Json::read(json), "{section}: {name}");
        }
    }
    // The three lists too long to write down, by what tells one of their members.
    let mut radio = link.open_tab(&socket, "radio", 20);
    let Json::Array(frequencies) = radio.at(&["values", "working_frequencies"]) else {
        panic!("a list: {radio:?}");
    };
    assert_eq!(frequencies.len(), 1);
    assert_eq!(frequencies[0].at(&["band"]).clone(), Json::text("20m"));
    let mut strategies = link.open_tab(&socket, "strategies", 21);
    let mut names_of = |name: &str| -> Vec<Json> {
        let Json::Array(list) = strategies.at(&["values", name]) else {
            panic!("a list");
        };
        list.iter_mut().map(|m| m.at(&["name"]).clone()).collect()
    };
    let own: Vec<Json> = builtin_operating_strategies()
        .iter()
        .map(|s| Json::text(&s.name))
        .collect();
    assert_eq!(names_of("operating_strategies"), own);
    let own: Vec<Json> = contest_table()
        .iter()
        .map(|c| Json::text(&c.name))
        .collect();
    assert_eq!(names_of("contests"), own);
    link.uis.assert_no_request();
}

/// A strategy or a contest with another name: the changed names reach a page with no tab open, and
/// the list of the strategies itself does not.
// Proves: TC-003-001-P
// Factor: uiKind=shackUI
#[test]
fn changed_names_of_strategies_and_contests_reach_a_page_with_settings_closed() {
    let link = TestLink::start();
    give_every_shack_value(&link);
    let (socket, _) = link.opened();
    let mut strategies = builtin_operating_strategies();
    strategies.push(own_strategy("Mine"));
    link.uis.shack_values(vec![
        ShackValue::OperatingStrategies(strategies.clone()),
        ShackValue::StrategiesRevision(13),
    ]);
    link.pass(EVENT_DELAY_MS);
    let mut change = socket.message_of("values");
    assert!(!change.members().contains_key("station"), "{change:?}");
    let values = change.at(&["values"]).members();
    assert_eq!(values.len(), 1, "the names alone");
    assert_eq!(values["strategy_names"], strategy_names(&strategies));

    let contests = contest_table().split_off(1);
    link.uis.shack_value(ShackValue::Contests(contests.clone()));
    link.pass(EVENT_DELAY_MS);
    let mut change = socket.message_of("values");
    let values = change.at(&["values"]).members();
    assert_eq!(values.len(), 1, "the names alone");
    assert_eq!(values["contest_names"], contest_names(&contests));
}

// Proves: TC-003-001-P
// Factor: pushed=valueChange
#[test]
fn a_change_of_a_value_goes_to_the_socket_once() {
    let link = TestLink::start();
    let (socket, _) = link.opened();
    link.uis.value(A, StationValue::Band(Some("20m".into())));
    link.pass(EVENT_DELAY_MS);
    let mut message = socket.message_of("values");
    assert_eq!(message.at(&["station"]).clone(), Json::text("A"));
    assert_eq!(
        message.at(&["values"]).clone(),
        Json::read(r#"{"band":"20m"}"#)
    );
    for mut more in socket.messages_settled() {
        if *more.at(&["type"]) == Json::text("values") {
            panic!("the change once: {more:?}");
        }
    }
}

// Proves: TC-003-001-P
// Factor: pushed=valueChange
// Factor: uiKind=shackUI
#[test]
fn a_change_of_a_value_of_the_shack_ui_goes_without_a_station() {
    let link = TestLink::start();
    let (socket, _) = link.opened();
    link.uis.shack_value(ShackValue::ShackClosing(true));
    link.pass(EVENT_DELAY_MS);
    let mut message = socket.message_of("values");
    assert!(!message.members().contains_key("station"), "{message:?}");
    assert_eq!(
        message.at(&["values"]).clone(),
        Json::read(r#"{"shack_closing":true}"#)
    );
}

/// The place of the radio over CAT is among the settings a page is given at its opening, and each
/// change of it follows: another place, one without a container, and none.
// Proves: TC-003-001-P
// Factor: pushed=atOpening, uiKind=shackUI
#[test]
fn the_cat_place_is_given_to_a_page_with_the_settings() {
    let link = TestLink::start();
    let place = |container: Option<&str>, usb_parent: Option<&str>, port: &str| CatPlace {
        container: container.map(str::to_owned),
        usb_parent: usb_parent.map(str::to_owned),
        serial_port: port.into(),
        serial_rate: 115_200,
    };
    let kept = place(Some("{test-container}"), Some("{test-parent}"), "COM4");
    link.uis.shack_value(ShackValue::Callsign("K1ABC".into()));
    link.uis.shack_value(ShackValue::CatPlace(Some(kept)));

    let (socket, mut messages) = link.opened();
    let mut given = Vec::new();
    for message in messages.iter_mut() {
        let values = *message.at(&["type"]) == Json::text("values");
        if values && !message.members().contains_key("station") {
            let mut values = message.at(&["values"]).clone();
            given.extend(values.members().get("cat_place").cloned());
        }
    }
    let expected = r#"{"container":"{test-container}","usb_parent":"{test-parent}","serial_port":"COM4","serial_rate":115200}"#;
    assert_eq!(given, [Json::read(expected)], "once, at the opening");

    let changes = [
        (
            Some(place(None, None, "COM5")),
            r#"{"cat_place":{"serial_port":"COM5","serial_rate":115200}}"#,
        ),
        (None, r#"{"cat_place":null}"#),
    ];
    for (place, expected) in changes {
        link.uis.shack_value(ShackValue::CatPlace(place));
        link.pass(EVENT_DELAY_MS);
        let mut message = socket.message_of("values");
        assert!(!message.members().contains_key("station"), "{message:?}");
        assert_eq!(message.at(&["values"]).clone(), Json::read(expected));
    }
}

/// The audio drives are given with the tab radio: their change goes to the page that has it open.
// Proves: TC-003-001-P
// Factor: pushed=valueChange
// Factor: uiKind=shackUI, settingsTab=opened
#[test]
fn a_change_of_the_audio_drives_goes_under_their_name_to_the_open_tab_radio() {
    let link = TestLink::start();
    let (socket, _) = link.opened();
    link.open_tab(&socket, "radio", 1);
    let level = BandLevel {
        band: "20m".into(),
        drive_db: -12,
    };
    link.uis.shack_value(ShackValue::AudioDrives(vec![level]));
    link.pass(EVENT_DELAY_MS);
    let mut message = socket.message_of("values");
    assert_eq!(
        message.at(&["values"]).clone(),
        Json::read(r#"{"audio_drives":[{"band":"20m","drive_db":-12}]}"#)
    );
}

/// An event goes by itself, with the count of its station's sources: 1 the first, 2 after a
/// NewSource.
// Proves: TC-003-001-P
// Factor: pushed=eventGiven
#[test]
fn an_event_goes_by_itself_with_its_source() {
    let link = TestLink::start();
    let (socket, _) = link.opened();
    link.uis.new_source(A);
    let message = ranked_message(0, "CQ K1ABC FN42", T0);
    link.uis.item(A, ranked_list(T0, 0, vec![message.clone()]));
    link.pass(EVENT_DELAY_MS);
    let mut first = socket.message_of("item");
    assert_eq!(first.at(&["station"]).clone(), Json::text("A"));
    assert_eq!(first.at(&["name"]).clone(), Json::text("ranked_list"));
    assert_eq!(first.at(&["item", "source"]).clone(), number(1));

    link.uis.new_source(A);
    link.uis.item(A, ranked_list(T0 + 15_000, 0, vec![message]));
    link.pass(EVENT_DELAY_MS);
    let mut second = socket.message_of("item");
    assert_eq!(second.at(&["item", "source"]).clone(), number(2));
}

// ---------------------------------------------------------------------------------------------
// The refusals, in the order of their checks.

// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_route_not_matched_exactly_is_not_found() {
    let link = TestLink::start();
    for target in [
        "/nothing",
        "/shack/no_such_act",
        "/stations/A/no_such_act",
        "/stations/A/set_auto/",
        "/Stations/A/set_auto",
        "/stations/a/set_auto",
    ] {
        let answer = link.post(target, r#"{"v":1,"on":true}"#);
        assert_refused(&answer, 404, "notFound", None);
    }
    link.uis.assert_no_request();
}

/// The former name of set_audio_drive, with a body its owner would take.
// Proves: TC-003-001-N
// Factor: uiKind=shackUI
// Factor: refused=true
#[test]
fn the_former_name_of_an_act_is_not_found() {
    let link = TestLink::start();
    let body = r#"{"v":1,"band":"20m","drive_db":-12}"#;
    let answer = link.post("/shack/set_tx_level", body);
    assert_refused(&answer, 404, "notFound", None);
    link.uis.assert_no_request();
}

/// The requests to the settings that are no acts of the UI: each is an act of the other UI or of
/// none.
// Proves: TC-003-001-N
// Factor: feature=setting
// Factor: refused=true
#[test]
fn a_request_to_the_settings_that_is_no_act_of_the_ui_is_not_found() {
    let link = TestLink::start();
    let of_the_shack_ui_alone = [
        "update_entry",
        "reset_frequencies",
        "replace_contest_file",
        "use_shipped_contests",
        "update_most_wanted",
        "update_country_file",
        "list_audio_endpoints",
        "wanted_worked",
    ];
    let mut targets: Vec<String> = of_the_shack_ui_alone
        .iter()
        .map(|name| format!("/stations/A/{name}"))
        .collect();
    targets.extend(["select_contest", "wanted_worked"].map(|name| format!("/shack/{name}")));
    for target in targets {
        let answer = link.post(&target, r#"{"v":1}"#);
        assert_refused(&answer, 404, "notFound", None);
    }
    link.uis.assert_no_request();
}

// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_method_the_route_has_not_is_405_with_allow_and_no_body() {
    let link = TestLink::start();
    let get = link.get("/stations/A/set_auto");
    assert_eq!(get.status, 405);
    assert!(
        get.all("Allow").iter().any(|v| v.contains("POST")),
        "{get:?}"
    );
    assert!(get.body.is_empty());
    assert_answer_headers(&get);
    let put = Request::post(&link.origin(), "/", "{}");
    let put = Request {
        method: "PUT".into(),
        ..put
    };
    let answer = link.ask(&put);
    assert_eq!(answer.status, 405);
    assert!(answer.all("Allow").iter().any(|v| v.contains("GET")));
    link.uis.assert_no_request();
}

// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_post_without_exactly_the_shacks_origin_is_forbidden() {
    let link = TestLink::start();
    let request = link.post_of("/stations/A/set_auto", r#"{"v":1,"on":true}"#);
    let origin = link.origin();
    for wrong in [
        request.clone().without("Origin"),
        request.clone().instead("Origin", "http://other.example"),
        request.clone().instead("Origin", &format!("{origin}/")),
        request.clone().instead("Origin", "null"),
        request.clone().with("Origin", &origin),
    ] {
        assert_refused(&link.ask(&wrong), 403, "forbiddenOrigin", None);
    }
    link.uis.assert_no_request();
}

// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_get_with_another_origin_is_forbidden_and_one_without_passes() {
    let link = TestLink::start();
    assert_eq!(link.get("/").status, 200);
    let own = Request::get("/").with("Origin", &link.origin());
    assert_eq!(link.ask(&own).status, 200);
    let other = Request::get("/").with("Origin", "http://other.example");
    assert_refused(&link.ask(&other), 403, "forbiddenOrigin", None);
}

// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_body_not_of_one_json_content_type_or_with_a_coding_is_refused() {
    let link = TestLink::start();
    let request = link.post_of("/stations/A/set_auto", r#"{"v":1,"on":true}"#);
    for wrong in [
        request.clone().without("Content-Type"),
        request.clone().instead("Content-Type", "text/plain"),
        request
            .clone()
            .instead("Content-Type", "application/json;charset=latin1"),
        request.clone().with("Content-Type", "application/json"),
        request.clone().with("Content-Encoding", "gzip"),
    ] {
        let answer = link.ask(&wrong);
        assert_refused(&answer, 415, "unsupportedMediaType", None);
    }
    link.uis.assert_no_request();
    let charset = request.instead("Content-Type", "application/json;charset=utf-8");
    assert_v_alone(&link.ask(&charset));
}

/// controlBytes for an act, settingsBytes for a request to the settings: at the limit taken,
/// one byte above refused.
// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_body_above_its_limit_is_too_large() {
    let link = TestLink::start();
    let at_limit = link.post("/stations/A/halt_qso", &padded(CONTROL_BYTES));
    assert_ne!(at_limit.status, 413, "{at_limit:?}");
    let above = link.post("/stations/A/halt_qso", &padded(CONTROL_BYTES + 1));
    assert_refused(&above, 413, "requestTooLarge", None);

    for settings in ["select_contest", "create_entry", "delete_entry"] {
        let settings = format!("/stations/A/{settings}");
        let at_limit = link.post(&settings, &padded(SETTINGS_BYTES));
        assert_ne!(at_limit.status, 413, "{settings}: {at_limit:?}");
        let above = link.post(&settings, &padded(SETTINGS_BYTES + 1));
        assert_refused(&above, 413, "requestTooLarge", None);
    }
    let shack = link.post("/shack/save_shack", &padded(SETTINGS_BYTES + 1));
    assert_refused(&shack, 413, "requestTooLarge", None);
    assert!(!link
        .uis
        .requests()
        .iter()
        .any(|act| matches!(act, UiAct::Station(_, StationAct::SelectContest(_)))));
}

// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_body_not_of_its_form_is_an_invalid_request() {
    let link = TestLink::start();
    for body in [
        "not json",
        "[]",
        r#"{"on":true}"#,
        r#"{"v":"1","on":true}"#,
        r#"{"v":1}"#,
        r#"{"v":1,"on":"yes"}"#,
        r#"{"v":1,"on":true,"more":1}"#,
        r#"{"v":1,"on":true,"on":false}"#,
    ] {
        let answer = link.post("/stations/A/set_auto", body);
        let json = answer.json();
        assert_eq!(answer.status, 400, "{body}: {json:?}");
        assert_refused(&answer, 400, "invalidRequest", field_of(&answer).as_deref());
    }
    link.uis.assert_no_request();
}

fn field_of(answer: &Answer) -> Option<String> {
    match answer.json().members().get("field") {
        Some(Json::Text(field)) => Some(field.clone()),
        _ => None,
    }
}

// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_v_other_than_1_is_an_unsupported_version() {
    let link = TestLink::start();
    for body in [r#"{"v":2,"on":true}"#, r#"{"v":0,"on":true}"#] {
        let answer = link.post("/stations/A/set_auto", body);
        assert_refused(&answer, 400, "unsupportedVersion", Some("v"));
    }
    link.uis.assert_no_request();
}

// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_get_with_a_body_or_a_query_not_of_its_form_is_invalid() {
    let link = TestLink::start();
    let with_body = Request::get("/shack/radio_list").body("{}");
    assert_refused(&link.ask(&with_body), 400, "invalidRequest", None);
    let with_query = Request::get("/shack/radio_list?all=1");
    assert_refused(&link.ask(&with_query), 400, "invalidRequest", None);
}

/// Each value of a SetLogFields outside its rule, with its field.
// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn log_fields_outside_their_rules_are_refused_with_their_field() {
    let link = TestLink::start();
    let cases = [
        (r#"{"v":1,"tx_power":"-5"}"#, "tx_power"),
        (r#"{"v":1,"tx_power":"12345678901234567"}"#, "tx_power"),
        (r#"{"v":1,"propagation_mode":"MOON"}"#, "propagation_mode"),
        (r#"{"v":1,"propagation_mode":"eme"}"#, "propagation_mode"),
    ];
    for (body, field) in cases {
        let answer = link.post("/stations/A/set_log_fields", body);
        assert_refused(&answer, 400, "invalidRequest", Some(field));
    }
    link.uis.assert_no_request();
    let taken = link.post(
        "/stations/A/set_log_fields",
        r#"{"v":1,"tx_power":"100","propagation_mode":"EME"}"#,
    );
    assert_v_alone(&taken);
    let fields = SetLogFields {
        tx_power: Some("100".into()),
        propagation_mode: Some("EME".into()),
    };
    assert_eq!(
        link.uis.request(),
        UiAct::Station(A, StationAct::SetLogFields(fields))
    );
}

// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_station_the_shack_has_not_is_not_found() {
    let link = TestLink::start();
    for letter in ["C", "F"] {
        let target = format!("/stations/{letter}/set_auto");
        let answer = link.post(&target, r#"{"v":1,"on":true}"#);
        assert_refused(&answer, 404, "notFound", None);
    }
    link.uis.assert_no_request();
}

/// The station finds no RankedMessage of the StationChosen.
// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn a_station_chosen_the_station_does_not_find_is_not_found() {
    let link = TestLink::start();
    link.uis.answer_next(ActAnswer::NotFound);
    let body = r#"{"v":1,"ranked_message":{"source":1,"message_number":0},"cq_directive_confirmed":false}"#;
    let answer = link.post("/stations/A/station_chosen", body);
    assert_refused(&answer, 404, "notFound", None);
}

/// Each two neighbouring checks that both apply: the first decides, and nothing reaches an owner.
// Proves: TC-003-001-N
// Factor: refused=true
#[test]
fn of_two_neighbouring_checks_the_first_decides() {
    let link = TestLink::start();
    let act = |target: &str, body: &str| link.post_of(target, body);
    let rows = [
        // 1 and 2: a route that is none, from another origin.
        (
            act("/shack/no_such_act", r#"{"v":1}"#).instead("Origin", "http://x"),
            404,
            "notFound",
        ),
        // 2 and 3.
        (
            act("/stations/A/halt_qso", r#"{"v":1}"#)
                .instead("Origin", "http://x")
                .instead("Content-Type", "text/plain"),
            403,
            "forbiddenOrigin",
        ),
        // 3 and 4.
        (
            act("/stations/A/halt_qso", &padded(CONTROL_BYTES + 1))
                .instead("Content-Type", "text/plain"),
            415,
            "unsupportedMediaType",
        ),
        // 4 and 5.
        (
            act("/stations/A/halt_qso", &"x".repeat(CONTROL_BYTES + 1)),
            413,
            "requestTooLarge",
        ),
        // 5 and 7: a body not of its form at a station the shack has not.
        (
            act("/stations/C/set_auto", r#"{"v":1}"#),
            400,
            "invalidRequest",
        ),
    ];
    for (request, status, code) in rows {
        let answer = link.ask(&request);
        assert_eq!(answer.status, status, "{code}: {answer:?}");
        let mut json = answer.json();
        assert_eq!(json.at(&["code"]).clone(), Json::text(code));
    }
    link.uis.assert_no_request();
}
