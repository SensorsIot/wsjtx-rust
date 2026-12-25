//! TC-000-002 'The shack presented to the operator and to an agent' ('FR-019'), on the assembled
//! program with TestFakes at the OutsideThings and the test's clock.
//!
//! The operator and the agent are the tests' own HTTP, WebSocket and MCP clients at the program's
//! real listener. The stations' slices are those of the stand-in FlexRadio at FlexSessionSeam: it
//! proves what an act does at a station, not the FlexRadio's link, and nothing is transmitted.

use std::thread;

use wsjt_rust_settings::OperatingMode::{Ft4, Ft8};
use wsjt_rust_settings::StationLetter::{A, B};

use crate::common::json::Json;
use crate::common::link::settings;
use crate::common::mcp::{as_agent_answer, tool_result, Rpc, Version};
use crate::common::program::{
    is_key, page, taken, RadioSetup, Start, TestProgram, DIAL_20M_FT4, DIAL_20M_FT8, GRID,
    PERIOD_MS,
};
use crate::common::web::{self, Answer, Request, Socket};
use crate::common::TestFolder;

const TO_FT4: &str = r#"{"v":1,"operating_mode":"ft4"}"#;

fn active(folder: &TestFolder) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Flex(2)))
}

fn origin(program: &TestProgram) -> String {
    program.program().origin().expect("the origin")
}

/// The answer of the program's listener to the request, the clock going on meanwhile.
#[track_caller]
fn asked(program: &TestProgram, request: Request) -> Answer {
    let address = origin(program).trim_start_matches("http://").to_owned();
    let asking = thread::spawn(move || web::ask(&address, &request));
    program.run_until("an answer of the listener", |_| asking.is_finished());
    asking.join().expect("an answer")
}

/// The operator's act, as his BrowserPage gives it.
#[track_caller]
fn operator_acts(program: &TestProgram, target: &str, body: &str) -> Answer {
    asked(program, Request::post(&origin(program), target, body))
}

/// The agent's act at station B: its ToolResult, and whether that is an error.
#[track_caller]
fn agent_acts_at_b(program: &TestProgram, request: &str, body: &str) -> (Json, bool) {
    let rpc = Rpc::act(Some(B), request, body, Version::Modern);
    tool_result(&as_agent_answer(&asked(program, rpc.request(None))))
}

/// The value of this name among the changes that have come to the page since the last read: of the
/// station, or of the ShackUI where none is named.
fn change_at(page: &Socket, station: Option<&str>, name: &str) -> Option<Json> {
    let mut found = None;
    for mut message in page.messages_settled() {
        let members = message.members();
        let of = members.get("station").cloned();
        if members.get("type") != Some(&Json::text("values")) || of != station.map(Json::text) {
            continue;
        }
        if let Some(value) = message.at(&["values"]).members().get(name) {
            found = Some(value.clone());
        }
    }
    found
}

/// The page, which has not asked for the value again, is given the change.
#[track_caller]
fn page_is_given(
    program: &TestProgram,
    page: &Socket,
    station: Option<&str>,
    change: (&str, &str),
) {
    let (name, value) = change;
    program.run_until("the change at the page", |_| {
        change_at(page, station, name) == Some(Json::text(value))
    });
}

/// B works in FT4 and its slice stands on the dial of it; A is as it was.
#[track_caller]
fn b_alone_goes_to_ft4(program: &TestProgram) {
    program.run_until("B's slice on the dial of FT4", |p| {
        p.flex.dial_hz('B') == Some(DIAL_20M_FT4)
    });
    assert_eq!(program.operating_mode(B), Some(Ft4));
    assert_eq!(program.operating_mode(A), Some(Ft8), "A keeps its own");
    assert_eq!(program.flex.dial_hz('A'), Some(DIAL_20M_FT8));
}

// Proves: TC-000-002-P
#[test]
fn an_act_of_the_operator_in_a_station_ui_reaches_its_owner_and_his_page_shows_the_change() {
    let folder = TestFolder::new();
    let program = active(&folder);
    let page = page(&program);
    page.messages_settled();
    let answer = operator_acts(&program, "/stations/B/set_operating_mode", TO_FT4);
    assert_eq!(answer.status, 200, "{}", answer.text());
    page_is_given(&program, &page, Some("B"), ("operating_mode", "ft4"));
    b_alone_goes_to_ft4(&program);
}

// Proves: TC-000-002-P
// Factor: workedBy=byAgent
#[test]
fn an_act_of_the_agent_at_a_station_does_what_the_operators_does_and_his_page_shows_it() {
    let folder = TestFolder::new();
    let program = active(&folder);
    let page = page(&program);
    page.messages_settled();
    let (result, is_error) = agent_acts_at_b(&program, "set_operating_mode", TO_FT4);
    assert!(!is_error, "{result:?}");
    page_is_given(&program, &page, Some("B"), ("operating_mode", "ft4"));
    b_alone_goes_to_ft4(&program);
}

// Proves: TC-000-002-P
// Factor: workedIn=shackUI
#[test]
fn an_act_in_the_shack_ui_reaches_its_owner_and_the_page_shows_the_change() {
    const NEW_GRID: &str = "JN47";
    assert_ne!(NEW_GRID, GRID);
    let folder = TestFolder::new();
    let program = active(&folder);
    let page = page(&program);
    // The page is given the values of a tab of Settings only while it has that tab open.
    page.send(&settings("shack", 1));
    let mut tab = page.message_of("settings.subscription");
    let before = tab.at(&["values", "grid_locator"]).clone();
    assert_eq!(before, Json::text(GRID));
    page.messages_settled();
    let revision = program.revision().expect("the revision");
    let save = format!(
        r#"{{"v":1,"expected_revision":{revision},"changes":[{{"grid_locator":"{NEW_GRID}"}}]}}"#
    );
    let answer = operator_acts(&program, "/shack/save_shack", &save);
    assert_eq!(answer.status, 200, "{}", answer.text());
    page_is_given(&program, &page, None, ("grid_locator", NEW_GRID));
    program.run_until("the settings have kept it", |p| {
        p.settings_kept().grid_locator == NEW_GRID
    });
}

/// The run is taken from the requirement 'FR-019', not from a factor: the same refusals to the
/// agent as to the operator. B's Auto refuses another OperatingMode.
// Proves: TC-000-002-N
#[test]
fn a_refused_act_is_refused_alike_to_the_operator_and_the_agent_and_changes_nothing() {
    let folder = TestFolder::new();
    let program = active(&folder);
    assert!(taken(&program.set_auto(B, true)));
    program.run_until("B's Auto on", |p| p.auto_on(B));
    let page = page(&program);
    page.messages_settled();

    let answer = operator_acts(&program, "/stations/B/set_operating_mode", TO_FT4);
    let mut to_operator = answer.json();
    assert_eq!(answer.status, 409, "{to_operator:?}");
    assert_eq!(
        *to_operator.at(&["code"]),
        Json::text("operatingModeRefused")
    );
    assert_eq!(*to_operator.at(&["what_runs"]), Json::text("auto"));

    let (mut to_agent, is_error) = agent_acts_at_b(&program, "set_operating_mode", TO_FT4);
    assert!(is_error, "{to_agent:?}");
    assert_eq!(*to_agent.at(&["status"]), Json::Number("409".into()));
    assert_eq!(*to_agent.at(&["result"]), to_operator, "the same refusal");

    program.run(PERIOD_MS);
    assert_eq!(change_at(&page, Some("B"), "operating_mode"), None);
    assert_eq!(program.operating_mode(B), Some(Ft8));
    assert_eq!(program.flex.dial_hz('B'), Some(DIAL_20M_FT8));
    assert!(program.auto_on(B), "Auto goes on");
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
}
