//! TC-020-001: the operator's acts through the tools of the agent link, the values it reads, and
//! the checks of a tools/call ('CL-012-02').

use wsjt_rust_settings::StationLetter::{A, B, C};
use wsjt_rust_settings::{
    contest_table, SelectContest, SettingsRefusal, SettingsRefused, SettingsRequest, WhatRuns,
};
use wsjt_rust_shack::link_limits::CONTROL_BYTES;
use wsjt_rust_shack::tool_catalog::{READ_TOOL, SHACK_TOOL, STATION_TOOL};
use wsjt_rust_shack::UiAct;
use wsjt_rust_shacklog::{ADIFault, ADIFaultKind, ImportResult, LogImport};
use wsjt_rust_ui::{
    ActAnswer, AnswerItem, EmergencyHaltRequest, SetAuto, ShackAct, ShackValue, StationAct,
    StationValue,
};

use crate::common::base64;
use crate::common::json::Json;
use crate::common::mcp::{rpc_error, tool_result, Rpc, TestAgent, Version, INVALID_PARAMS};
use crate::common::uis::{ranked_list, ranked_message};
use crate::common::values::{own_strategy, tab_values};
use crate::common::{TestClock, T0};

const MODERN: Version = Version::Modern;

fn agent() -> TestAgent {
    TestAgent::new(&[A, B], &TestClock::at(T0))
}

fn number(n: i64) -> Json {
    Json::Number(n.to_string())
}

/// A ToolResult that is no error: its tool, status 200 and its result.
#[track_caller]
fn taken(agent: &TestAgent, rpc: &Rpc, tool: &str) -> Json {
    let (mut result, is_error) = tool_result(&agent.ask(rpc));
    assert!(!is_error, "{result:?}");
    assert_eq!(result.at(&["v"]).clone(), number(1));
    assert_eq!(result.at(&["tool"]).clone(), Json::text(tool));
    assert_eq!(result.at(&["status"]).clone(), number(200));
    assert_eq!(result.members().len(), 4, "{result:?}");
    result.at(&["result"]).clone()
}

/// A tool error of this status and code, and its field where it has one.
#[track_caller]
fn tool_error(agent: &TestAgent, rpc: &Rpc, status: i64, code: &str, field: Option<&str>) {
    let (mut result, is_error) = tool_result(&agent.ask(rpc));
    assert!(is_error, "{result:?}");
    assert_eq!(result.at(&["status"]).clone(), number(status), "{result:?}");
    let refusal = result.at(&["result"]);
    assert_eq!(
        refusal.at(&["code"]).clone(),
        Json::text(code),
        "{refusal:?}"
    );
    assert!(matches!(refusal.at(&["message"]), Json::Text(m) if !m.is_empty()));
    if let Some(field) = field {
        assert_eq!(refusal.at(&["field"]).clone(), Json::text(field));
    }
}

// ---------------------------------------------------------------------------------------------
// Reading.

// Proves: TC-020-001-P
#[test]
fn a_value_of_the_shack_is_read() {
    let agent = agent();
    agent.uis.shack_value(ShackValue::Callsign("K1ABC".into()));
    let rpc = Rpc::call("wsjt_rust_read", r#"{"view":"callsign"}"#, MODERN);
    let value = taken(&agent, &rpc, "wsjt_rust_read");
    assert_eq!(value, Json::text("K1ABC"));
    agent.uis.assert_no_request();
}

/// Every value of every tab of Settings, while no BrowserPage has a tab open, or is open at all.
// Proves: TC-020-001-P
#[test]
fn the_values_of_a_tab_of_settings_are_read_while_no_tab_is_open() {
    let agent = agent();
    let values: Vec<_> = tab_values().into_iter().flat_map(|(_, v)| v).collect();
    assert!(!values.is_empty());
    let given = values.iter().map(|(_, value, _)| value.clone()).collect();
    agent.uis.shack_values(given);
    for (name, _, json) in values {
        let value = taken(&agent, &Rpc::read(name, None, MODERN), READ_TOOL);
        if json.is_empty() {
            assert!(matches!(value, Json::Array(list) if !list.is_empty()));
        } else {
            assert_eq!(value, Json::read(json), "{name}");
        }
    }
}

/// The names of the strategies and of the contests, which a page is given at its opening.
// Proves: TC-020-001-P
#[test]
fn the_names_of_the_strategies_and_the_contests_are_read() {
    let agent = agent();
    let strategies = vec![own_strategy("Default"), own_strategy("Mine")];
    let contests = contest_table().split_off(1);
    let first = (contests[0].id.clone(), contests[0].name.clone());
    let count = contests.len();
    agent.uis.shack_values(vec![
        ShackValue::OperatingStrategies(strategies),
        ShackValue::Contests(contests),
    ]);
    let read = |view| taken(&agent, &Rpc::read(view, None, MODERN), READ_TOOL);
    assert_eq!(read("strategy_names"), Json::read(r#"["Default","Mine"]"#));
    let Json::Array(mut names) = read("contest_names") else {
        panic!("a list");
    };
    assert_eq!(names.len(), count);
    let members = names[0].members();
    assert_eq!(members.len(), 2, "{members:?}");
    assert_eq!(members["id"], Json::text(&first.0));
    assert_eq!(members["name"], Json::text(&first.1));
}

// Proves: TC-020-001-P
// Factor: toolUse=readStationValue
#[test]
fn a_value_of_a_station_is_read_with_its_letter() {
    let agent = agent();
    agent.uis.value(A, StationValue::AutoOn(true));
    agent.uis.value(B, StationValue::AutoOn(false));
    let read = |letter| {
        taken(
            &agent,
            &Rpc::read("auto_on", Some(letter), MODERN),
            READ_TOOL,
        )
    };
    assert_eq!(read(A), Json::Bool(true));
    assert_eq!(read(B), Json::Bool(false));
}

/// The value of an event's name is the list a page is given at its opening; empty while there is
/// none, never notFound.
// Proves: TC-020-001-P
// Factor: toolUse=readEvents
#[test]
fn the_events_of_one_name_are_read_as_a_list() {
    let agent = agent();
    let read = || {
        taken(
            &agent,
            &Rpc::read("ranked_list", Some(A), MODERN),
            READ_TOOL,
        )
    };
    assert_eq!(read(), Json::Array(Vec::new()));
    agent.uis.new_source(A);
    let message = ranked_message(0, "CQ K1ABC FN42", T0);
    agent.uis.item(A, ranked_list(T0, 0, vec![message.clone()]));
    agent
        .uis
        .item(A, ranked_list(T0 + 15_000, 1, vec![message]));
    let Json::Array(mut lists) = read() else {
        panic!("a list");
    };
    assert_eq!(lists.len(), 2);
    assert_eq!(lists[0].at(&["source"]).clone(), number(1));
    assert_eq!(
        lists[1].at(&["period_decoded", "period_start_ms"]).clone(),
        number(T0 + 15_000)
    );
}

// Proves: TC-020-001-P
#[test]
fn the_radio_list_is_read() {
    let agent = agent();
    let Json::Array(radios) = taken(&agent, &Rpc::read("radio_list", None, MODERN), READ_TOOL)
    else {
        panic!("a list");
    };
    assert_eq!(radios.len(), 2);
}

// ---------------------------------------------------------------------------------------------
// Acts.

// Proves: TC-020-001-P
// Factor: toolUse=shackAct
#[test]
fn a_shack_act_goes_to_its_owner_as_the_operators() {
    let agent = agent();
    let rpc = Rpc::act(None, "emergency_halt_request", r#"{"v":1}"#, MODERN);
    let answer = taken(&agent, &rpc, "wsjt_rust_shack");
    assert_eq!(answer, Json::read(r#"{"v":1}"#));
    assert_eq!(
        agent.uis.request(),
        UiAct::Shack(ShackAct::EmergencyHaltRequest(EmergencyHaltRequest))
    );
}

// Proves: TC-020-001-P
// Factor: toolUse=stationAct
#[test]
fn a_station_act_goes_to_the_station_named() {
    let agent = agent();
    let rpc = Rpc::act(Some(B), "set_auto", r#"{"v":1,"on":true}"#, MODERN);
    let answer = taken(&agent, &rpc, "wsjt_rust_station");
    assert_eq!(answer, Json::read(r#"{"v":1}"#));
    assert_eq!(
        agent.uis.request(),
        UiAct::Station(B, StationAct::SetAuto(SetAuto { on: true }))
    );
}

/// A log file in parts by the shackTool, each a log_import, handed whole once.
// Proves: TC-020-001-P
// Factor: toolUse=logFileUploaded
#[test]
fn a_log_file_is_uploaded_in_parts_by_the_shack_tool() {
    let agent = agent();
    let file = b"<eoh><call:5>K1ABC<eor>".to_vec();
    let id = "3f2b8c1e-9a4d-4f6b-8c2d-1e5f7a9b0c3d";
    let total = file.len();
    let left_out = ADIFault {
        code: ADIFaultKind::InvalidValue,
        record_index: 1,
        field: "band".into(),
        call: Some("K1ABC".into()),
        qso_date: None,
        taken_value: None,
    };
    agent
        .uis
        .answer_next(ActAnswer::Item(Box::new(AnswerItem::ImportResult(
            ImportResult {
                log_import: LogImport { file: file.clone() },
                added: 1,
                present: 0,
                confirmed: 0,
                values_corrected: 0,
                values_left_out: 1,
                faults: vec![left_out],
                callsign_log_counts: Vec::new(),
            },
        ))));
    let reserve = format!(r#"{{"v":1,"id":"{id}","total_bytes":{total}}}"#);
    let (mut reserved, _) =
        tool_result(&agent.ask(&Rpc::act(None, "log_import", &reserve, MODERN)));
    assert_eq!(reserved.at(&["status"]).clone(), number(201));
    let half = total / 2;
    let part = |start: usize, end: usize| {
        let bytes = base64(&file[start..end]);
        let body = format!(
            r#"{{"v":1,"id":"{id}","total_bytes":{total},"start":{start},"bytes":"{bytes}"}}"#
        );
        Rpc::act(None, "log_import", &body, MODERN)
    };
    let (mut first, _) = tool_result(&agent.ask(&part(0, half)));
    assert_eq!(first.at(&["status"]).clone(), number(202));
    assert_eq!(first.at(&["result", "taken"]).clone(), number(half as i64));
    let (mut last, is_error) = tool_result(&agent.ask(&part(half, total)));
    assert!(!is_error);
    assert_eq!(last.at(&["status"]).clone(), number(201));
    assert_eq!(last.at(&["result", "added"]).clone(), number(1));
    assert_eq!(last.at(&["result", "values_left_out"]).clone(), number(1));
    let Json::Array(mut faults) = last.at(&["result", "faults"]).clone() else {
        panic!("a list: {last:?}");
    };
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].at(&["field"]).clone(), Json::text("band"));
    assert_eq!(faults[0].at(&["record_index"]).clone(), number(1));
    assert_eq!(
        agent.uis.request(),
        UiAct::Shack(ShackAct::LogImport(LogImport { file }))
    );
}

/// A refusal of the owner is a tool error as it came, its status by StatusRule.
// Proves: TC-020-001-P
// Factor: toolUse=refusedByOwner
#[test]
fn a_refusal_of_the_owner_is_a_tool_error_with_its_code() {
    let agent = agent();
    agent
        .uis
        .answer_next(ActAnswer::Item(Box::new(AnswerItem::SettingsRefused(
            SettingsRefused {
                request: SettingsRequest::SelectContest(SelectContest { contest_id: None }),
                reason: SettingsRefusal::InUse,
                field: None,
                what_runs: Some(WhatRuns::Auto),
            },
        ))));
    let rpc = Rpc::act(Some(A), "select_contest", r#"{"v":1}"#, MODERN);
    tool_error(&agent, &rpc, 409, "inUse", None);
    assert_eq!(agent.uis.requests().len(), 1, "the owner had it");
}

// ---------------------------------------------------------------------------------------------
// The list.

// Proves: TC-020-001-P
// Factor: toolUse=list
#[test]
fn the_list_gives_the_three_tools_with_their_schemas_and_marks() {
    let agent = agent();
    let mut result = crate::common::mcp::result(&agent.ask(&Rpc::new("tools/list", MODERN)));
    let Json::Array(tools) = result.at(&["tools"]).clone() else {
        panic!("tools");
    };
    let names: Vec<Json> = tools
        .iter()
        .map(|t| t.clone().at(&["name"]).clone())
        .collect();
    let expected = ["wsjt_rust_read", "wsjt_rust_shack", "wsjt_rust_station"];
    assert_eq!(names, expected.map(Json::text));
    for mut tool in tools {
        let name = tool.at(&["name"]).clone();
        assert!(matches!(tool.at(&["title"]), Json::Text(t) if !t.is_empty()));
        assert!(matches!(tool.at(&["description"]), Json::Text(t) if !t.is_empty()));
        let read_only = name == Json::text(READ_TOOL);
        let marks = tool.at(&["annotations"]).clone();
        let mark = |key: &str| marks.clone().members().get(key).cloned();
        if read_only {
            assert_eq!(mark("readOnlyHint"), Some(Json::Bool(true)), "{name:?}");
        } else {
            assert_eq!(mark("destructiveHint"), Some(Json::Bool(true)), "{name:?}");
            assert_eq!(mark("idempotentHint"), Some(Json::Bool(false)), "{name:?}");
        }
        let input = tool.at(&["inputSchema"]);
        assert_eq!(input.at(&["type"]).clone(), Json::text("object"));
        assert_eq!(
            input.at(&["additionalProperties"]).clone(),
            Json::Bool(false)
        );
        let mut properties: Vec<String> = input
            .at(&["properties"])
            .members()
            .keys()
            .cloned()
            .collect();
        properties.sort();
        let Json::Array(required) = input.at(&["required"]).clone() else {
            panic!("required");
        };
        let mut required: Vec<String> = required
            .into_iter()
            .map(|r| match r {
                Json::Text(t) => t,
                other => panic!("{other:?}"),
            })
            .collect();
        required.sort();
        match name {
            n if n == Json::text(READ_TOOL) => {
                assert_eq!(properties, ["station", "view"]);
                assert_eq!(required, ["view"]);
                let station = input.at(&["properties", "station"]).clone().write();
                for letter in ["A", "B", "C", "D", "E", "F"] {
                    assert!(station.contains(&format!("\"{letter}\"")), "{station}");
                }
                let view = input.at(&["properties", "view"]).clone().write();
                for value in [
                    "callsign",
                    "auto_on",
                    "ranked_list",
                    "radio_list",
<<<<<<< HEAD
                    "audio_drives",
=======
                    "strategy_names",
                    "contest_names",
>>>>>>> 926c7a42ac00d908b8203a4894ed799c2d161a44
                ] {
                    assert!(view.contains(&format!("\"{value}\"")), "{value}");
                }
            }
            n if n == Json::text(SHACK_TOOL) => {
                assert_eq!(properties, ["body", "request"]);
                assert_eq!(required, ["body", "request"]);
                let request = input.at(&["properties", "request"]).clone().write();
                assert!(request.contains("\"log_import\""), "{request}");
                assert!(request.contains("\"set_audio_drive\""), "{request}");
                assert!(!request.contains("\"set_auto\""), "{request}");
            }
            _ => {
                assert_eq!(properties, ["body", "request", "station"]);
                assert_eq!(required, ["body", "request", "station"]);
                let request = input.at(&["properties", "request"]).clone().write();
                assert!(request.contains("\"set_auto\""), "{request}");
                assert!(!request.contains("\"log_import\""), "{request}");
            }
        }
        let output = tool.at(&["outputSchema"]);
        assert_eq!(
            output.at(&["additionalProperties"]).clone(),
            Json::Bool(false)
        );
        let mut out: Vec<String> = output
            .at(&["properties"])
            .members()
            .keys()
            .cloned()
            .collect();
        out.sort();
        assert_eq!(out, ["result", "status", "tool", "v"]);
    }
}

// ---------------------------------------------------------------------------------------------
// The checks of a tools/call.

// Proves: TC-020-001-N
// Factor: fault=unknownTool
#[test]
fn a_tool_that_is_none_is_refused_as_an_unknown_tool() {
    let agent = agent();
    let modern = Rpc::call("wsjt_rust_other", r#"{"view":"callsign"}"#, MODERN);
    assert_eq!(rpc_error(&agent.ask(&modern), 400).0, INVALID_PARAMS);
    let handshake = Rpc::call(
        "wsjt_rust_other",
        r#"{"view":"callsign"}"#,
        Version::Handshake(0),
    );
    assert_eq!(rpc_error(&agent.ask(&handshake), 200).0, INVALID_PARAMS);
    agent.uis.assert_no_request();
}

// Proves: TC-020-001-N
// Factor: fault=argumentsNoObject
#[test]
fn arguments_that_are_no_object_are_invalid_params() {
    let agent = agent();
    for arguments in ["[]", "\"view\"", "null", "5"] {
        let rpc = Rpc::call(READ_TOOL, arguments, MODERN);
        assert_eq!(
            rpc_error(&agent.ask(&rpc), 400).0,
            INVALID_PARAMS,
            "{arguments}"
        );
    }
    // Absent arguments are an empty object, which the form tests.
    let mut absent = Rpc::call(READ_TOOL, "{}", MODERN);
    absent.params = format!(r#""name":"{READ_TOOL}""#);
    tool_error(&agent, &absent, 400, "invalidRequest", Some("view"));
}

/// Unknown first (by the order of the names' characters), then missing (in the schema's order),
/// then of the wrong type or value.
// Proves: TC-020-001-N
// Factor: fault=toolForm
#[test]
fn a_form_of_the_tool_not_kept_names_its_field_in_order() {
    let agent = agent();
    let rows = [
        (
            READ_TOOL,
            r#"{"view":"callsign","zeta":1,"alpha":2}"#,
            "alpha",
        ),
        (READ_TOOL, r#"{"station":"A"}"#, "view"),
        (READ_TOOL, r#"{"view":5}"#, "view"),
        (READ_TOOL, r#"{"view":"no_such_value"}"#, "view"),
        (READ_TOOL, r#"{"view":"auto_on","station":"G"}"#, "station"),
        (
            SHACK_TOOL,
            r#"{"request":"set_auto","body":{"v":1,"on":true}}"#,
            "request",
        ),
        (SHACK_TOOL, r#"{"request":"export_log"}"#, "body"),
        (
            SHACK_TOOL,
            r#"{"request":"export_log","body":"{}"}"#,
            "body",
        ),
        (
            STATION_TOOL,
            r#"{"request":"set_auto","body":{"v":1,"on":true}}"#,
            "station",
        ),
        (
            STATION_TOOL,
            r#"{"station":"A","request":"log_import","body":{"v":1}}"#,
            "request",
        ),
        (
            STATION_TOOL,
            r#"{"station":"A","request":5,"body":{"v":1}}"#,
            "request",
        ),
    ];
    for (tool, arguments, field) in rows {
        let rpc = Rpc::call(tool, arguments, MODERN);
        tool_error(&agent, &rpc, 400, "invalidRequest", Some(field));
    }
    agent.uis.assert_no_request();
}

// Proves: TC-020-001-N
// Factor: fault=tooLarge
#[test]
fn a_body_above_its_limit_is_too_large() {
    let agent = agent();
    let body = |size: usize| {
        let frame = r#"{"v":1,"pad":""}"#.len();
        format!(r#"{{"v":1,"pad":"{}"}}"#, "x".repeat(size - frame))
    };
    let above = Rpc::act(
        None,
        "emergency_halt_request",
        &body(CONTROL_BYTES + 1),
        MODERN,
    );
    tool_error(&agent, &above, 413, "requestTooLarge", None);
    // At the limit the size passes, and the form decides.
    let at = Rpc::act(None, "emergency_halt_request", &body(CONTROL_BYTES), MODERN);
    tool_error(&agent, &at, 400, "invalidRequest", Some("pad"));
    agent.uis.assert_no_request();
}

// Proves: TC-020-001-N
// Factor: fault=bodyForm
#[test]
fn a_body_not_of_its_form_is_refused_with_the_path_of_its_fault() {
    let agent = agent();
    let rows = [
        (
            None,
            "emergency_halt_request",
            r#"{"v":1,"x":1}"#,
            "invalidRequest",
            "x",
        ),
        (
            None,
            "emergency_halt_request",
            r#"{"v":2}"#,
            "unsupportedVersion",
            "v",
        ),
        (Some(A), "set_auto", r#"{"v":1}"#, "invalidRequest", "on"),
        (
            Some(A),
            "set_log_fields",
            r#"{"v":1,"tx_power":"-1"}"#,
            "invalidRequest",
            "tx_power",
        ),
    ];
    for (station, request, body, code, field) in rows {
        let rpc = Rpc::act(station, request, body, MODERN);
        tool_error(&agent, &rpc, 400, code, Some(field));
    }
    agent.uis.assert_no_request();
}

// Proves: TC-020-001-N
// Factor: fault=notGiven
#[test]
fn a_value_not_given_since_the_start_is_not_found() {
    let agent = agent();
    tool_error(
        &agent,
        &Rpc::read("callsign", None, MODERN),
        404,
        "notFound",
        None,
    );
    tool_error(
        &agent,
        &Rpc::read("band", Some(A), MODERN),
        404,
        "notFound",
        None,
    );
}

// Proves: TC-020-001-N
// Factor: fault=noSuchStation
// Factor: toolUse=readStationValue
#[test]
fn a_station_the_shack_has_not_is_not_found() {
    let agent = agent();
    tool_error(
        &agent,
        &Rpc::read("auto_on", Some(C), MODERN),
        404,
        "notFound",
        None,
    );
    let act = Rpc::act(Some(C), "set_auto", r#"{"v":1,"on":true}"#, MODERN);
    tool_error(&agent, &act, 404, "notFound", None);
    agent.uis.assert_no_request();
}

/// Of two neighbouring checks the first decides; 2 and 3 cannot both fail.
// Proves: TC-020-001-N
#[test]
fn of_two_neighbouring_checks_the_first_decides() {
    let agent = agent();
    // 1 and 2.
    let rpc = Rpc::call("wsjt_rust_other", "[]", MODERN);
    assert_eq!(rpc_error(&agent.ask(&rpc), 400).0, INVALID_PARAMS);
    // 3 and 4: an argument unknown, and a body too large.
    let large = format!(r#"{{"v":1,"pad":"{}"}}"#, "x".repeat(CONTROL_BYTES));
    let arguments = format!(r#"{{"request":"export_log","body":{large},"extra":1}}"#);
    let rpc = Rpc::call(SHACK_TOOL, &arguments, MODERN);
    tool_error(&agent, &rpc, 400, "invalidRequest", Some("extra"));
    // 4 and 5.
    let rpc = Rpc::act(None, "export_log", &large, MODERN);
    tool_error(&agent, &rpc, 413, "requestTooLarge", None);
    // 5 and 6: a reservation with a member too many and a size of 0.
    let body = r#"{"v":1,"id":"3f2b8c1e-9a4d-4f6b-8c2d-1e5f7a9b0c3d","total_bytes":0,"x":1}"#;
    let rpc = Rpc::act(None, "log_import", body, MODERN);
    tool_error(&agent, &rpc, 400, "invalidRequest", Some("x"));
    // 6 and 7: a station of no station of the shack, and an act its owner would refuse.
    let rpc = Rpc::act(Some(C), "select_contest", r#"{"v":1}"#, MODERN);
    tool_error(&agent, &rpc, 404, "notFound", None);
    agent.uis.assert_no_request();
}
