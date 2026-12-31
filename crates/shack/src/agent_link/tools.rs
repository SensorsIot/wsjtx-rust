//! The tools of the agent link: their catalog and their calls ('CL-012-02').

use std::sync::Arc;

use wsjt_rust_settings::{FaultyField, Json, StationLetter, ToJson};
use wsjt_rust_ui::{
    ShackActName, ShackValueName, StationActName, StationItemName, StationValueName,
};

use super::{member, shown, text_of, RpcError, INVALID_PARAMS};
use crate::limits::tool_catalog::{
    BODY_ARGUMENT, READ_TOOL, REQUEST_ARGUMENT, SHACK_TOOL, STATION_ARGUMENT, STATION_TOOL,
    VIEW_ARGUMENT,
};
use crate::limits::tool_result;
use crate::log_import::LogUpload;
use crate::operator_link::answers::{
    number, object, string, LinkAnswer, INVALID_REQUEST, NOT_FOUND, REQUEST_TOO_LARGE,
};
use crate::operator_link::requests::{give, letter, letter_text, ActName, LETTERS};
use crate::operator_link::{UiChange, UisSeam};
use crate::socket::{names_in, CONTEST_NAMES, STRATEGY_NAMES};

/// The view that is neither a value nor an item of a UI.
const RADIO_LIST: &str = "radio_list";
/// The views the links make of a value of the ShackUI ('CL-003-08').
const MADE_NAMES: [&str; 2] = [STRATEGY_NAMES, CONTEST_NAMES];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Read,
    Shack,
    Station,
}

/// Every tool, readTool first.
const TOOLS: [Tool; 3] = [Tool::Read, Tool::Shack, Tool::Station];

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Tool::Read => READ_TOOL,
            Tool::Shack => SHACK_TOOL,
            Tool::Station => STATION_TOOL,
        }
    }

    /// Its arguments in the order of its schema, each with whether every call has it.
    fn arguments(self) -> &'static [(&'static str, bool)] {
        match self {
            Tool::Read => &[(VIEW_ARGUMENT, true), (STATION_ARGUMENT, false)],
            Tool::Shack => &[(REQUEST_ARGUMENT, true), (BODY_ARGUMENT, true)],
            Tool::Station => &[
                (STATION_ARGUMENT, true),
                (REQUEST_ARGUMENT, true),
                (BODY_ARGUMENT, true),
            ],
        }
    }

    /// The names its view or its request takes.
    fn names(self) -> Vec<&'static str> {
        match self {
            Tool::Read => shack_views().chain(station_views()).collect(),
            Tool::Shack => ShackActName::ALL.iter().map(|name| name.as_str()).collect(),
            Tool::Station => StationActName::ALL
                .iter()
                .map(|name| name.as_str())
                .collect(),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Tool::Read => "Read a value of the shack",
            Tool::Shack => "Give a request of the shack",
            Tool::Station => "Give a request of a station",
        }
    }

    fn description(self) -> String {
        let list =
            |names: &mut dyn Iterator<Item = &'static str>| names.collect::<Vec<_>>().join(", ");
        match self {
            Tool::Read => format!(
                "Reads one value as the operator sees it now. The views of the shack, without \
                 {STATION_ARGUMENT}: {}. The views of a station, with {STATION_ARGUMENT}: {}. The \
                 last of these, {}, are lists of what the station received and sent, oldest first. \
                 A value that is not given yet, and a station that is not there, are notFound.",
                list(&mut shack_views()),
                list(&mut station_views()),
                list(&mut item_views().map(StationItemName::as_str)),
            ),
            Tool::Shack => format!(
                "Gives a request in the shack, as the operator would, and returns its answer. \
                 {BODY_ARGUMENT} has v, the constant 1, and the members of the request. A log file \
                 goes in parts, each a log_import, its bytes as base64 text. The requests: {}.",
                list(&mut self.names().into_iter()),
            ),
            Tool::Station => format!(
                "Gives a request in one station, as the operator would, and returns its answer; \
                 some make the station transmit. {BODY_ARGUMENT} has v, the constant 1, and the \
                 members of the request. The requests: {}.",
                list(&mut self.names().into_iter()),
            ),
        }
    }

    fn input_schema(self) -> Json {
        let texts = |names: &mut dyn Iterator<Item = &'static str>| {
            let names = names.map(string).collect();
            object([("type", string("string")), ("enum", Json::Array(names))])
        };
        let properties = self.arguments().iter().map(|&(name, _)| {
            let schema = match name {
                STATION_ARGUMENT => texts(&mut LETTERS.iter().map(|(name, _)| *name)),
                BODY_ARGUMENT => object([("type", string("object"))]),
                _ => texts(&mut self.names().into_iter()),
            };
            (name.to_owned(), schema)
        });
        let required = self.arguments().iter().filter(|(_, required)| *required);
        schema(
            properties.collect(),
            required.map(|(name, _)| string(name)).collect(),
        )
    }

    fn annotations(self) -> Json {
        if self == Tool::Read {
            return object([("readOnlyHint", Json::Bool(true))]);
        }
        object([
            ("readOnlyHint", Json::Bool(false)),
            ("destructiveHint", Json::Bool(true)),
            ("idempotentHint", Json::Bool(false)),
        ])
    }
}

/// The views that name no station.
fn shack_views() -> impl Iterator<Item = &'static str> {
    ShackValueName::ALL
        .iter()
        .map(|name| name.as_str())
        .chain(MADE_NAMES)
        .chain([RADIO_LIST])
}

/// The views of a station: its values, then its items.
fn station_views() -> impl Iterator<Item = &'static str> {
    StationValueName::ALL
        .iter()
        .map(|name| name.as_str())
        .chain(item_views().map(StationItemName::as_str))
}

/// The items of a station that are views: all but rx_frequency_emptied, which only tells an open page
/// what it shows no longer ('CL-003-08').
fn item_views() -> impl Iterator<Item = StationItemName> {
    let names = StationItemName::ALL.iter().copied();
    names.filter(|name| *name != StationItemName::RxFrequencyEmptied)
}

fn schema(properties: Vec<(String, Json)>, required: Vec<Json>) -> Json {
    object([
        ("type", string("object")),
        ("properties", Json::Object(properties)),
        ("required", Json::Array(required)),
        ("additionalProperties", Json::Bool(false)),
    ])
}

/// The schema of WsjtRustShack::ToolResult.
fn output_schema() -> Json {
    let of_type = |name: &str| object([("type", string(name))]);
    let v = object([
        ("type", string("integer")),
        ("const", number(tool_result::V)),
    ]);
    let properties = [
        ("v", v),
        ("tool", of_type("string")),
        ("status", of_type("integer")),
        ("result", object([])),
    ];
    let required = properties.iter().map(|(name, _)| string(name)).collect();
    let properties = properties.map(|(name, schema)| (name.to_owned(), schema));
    schema(properties.into(), required)
}

/// The answer to tools/list.
pub(super) fn catalog() -> Json {
    let tools = TOOLS.iter().map(|tool| {
        object([
            ("name", string(tool.name())),
            ("title", string(tool.title())),
            ("description", string(&tool.description())),
            ("inputSchema", tool.input_schema()),
            ("outputSchema", output_schema()),
            ("annotations", tool.annotations()),
        ])
    });
    Json::Array(tools.collect())
}

/// The members of the result of a tools/call, else the error of JSON-RPC.
pub(super) type Called = Box<dyn FnOnce(Result<Vec<(String, Json)>, RpcError>) + Send>;

/// Puts a tools/call through its checks and gives it to its owner.
pub(super) fn call(
    uis: &Arc<dyn UisSeam>,
    log_upload: &LogUpload,
    params: Option<&Json>,
    answered: Called,
) {
    let name = params.and_then(|params| text_of(params, "name"));
    let Some(tool) = TOOLS.into_iter().find(|tool| Some(tool.name()) == name) else {
        let message = match name {
            Some(name) => format!("Unknown tool: {name}"),
            None => "The tools/call names no tool.".to_owned(),
        };
        return answered(Err(RpcError::new(INVALID_PARAMS, message)));
    };
    let arguments = match params.and_then(|params| member(params, "arguments")) {
        None => &[][..],
        Some(Json::Object(arguments)) => arguments,
        Some(_) => {
            let error = RpcError::new(INVALID_PARAMS, "The arguments are no object.");
            return answered(Err(error));
        }
    };
    let finish = move |status, result| answered(Ok(tool_answer(tool, status, result)));
    let refuse = |refusal: LinkAnswer| (refusal.status, Json::Object(refusal.features));
    match read_call(tool, arguments) {
        Err(field) => {
            let field = FaultyField::default().in_member(&field);
            let (status, result) = refuse(LinkAnswer::refusal(INVALID_REQUEST, Some(field)));
            finish(status, result);
        }
        Ok(Call::Read(view)) => {
            let (status, result) = match read(uis, view) {
                Some(value) => (200, value),
                None => refuse(LinkAnswer::refusal(NOT_FOUND, None)),
            };
            finish(status, result);
        }
        Ok(Call::Act(name, body)) => {
            if body.text().len() > name.body_bytes_max() {
                let (status, result) = refuse(LinkAnswer::refusal(REQUEST_TOO_LARGE, None));
                return finish(status, result);
            }
            // The owner's answer as it came: the body the operator link gives it.
            let answered = move |answer: LinkAnswer| finish(answer.status, answer.json());
            give(uis, log_upload, name, body, Box::new(answered));
        }
    }
}

/// The result of a tools/call with its ToolResult.
fn tool_answer(tool: Tool, status: u16, result: Json) -> Vec<(String, Json)> {
    let result = object([
        ("v", number(tool_result::V)),
        ("tool", string(tool.name())),
        ("status", number(status)),
        ("result", result),
    ]);
    let content = object([("type", string("text")), ("text", string(&result.text()))]);
    vec![
        ("content".to_owned(), Json::Array(vec![content])),
        ("structuredContent".to_owned(), result),
        ("isError".to_owned(), Json::Bool(status >= 400)),
    ]
}

/// A value the agent reads.
#[derive(Debug, Clone, Copy, PartialEq)]
enum View {
    RadioList,
    MadeNames(&'static str),
    Shack(ShackValueName),
    Station(StationLetter, StationValueName),
    Items(StationLetter, StationItemName),
}

/// A call whose form is right.
#[derive(Debug, Clone, PartialEq)]
enum Call {
    Read(View),
    Act(ActName, Json),
}

/// Read the arguments or name the first field the caller should correct.
fn read_call(tool: Tool, arguments: &[(String, Json)]) -> Result<Call, String> {
    let given = |name: &str| arguments.iter().filter(|(n, _)| n == name).count();
    let of = |name: &str| arguments.iter().find(|(n, _)| n == name).map(|(_, v)| v);
    let is_known = |name: &str| tool.arguments().iter().any(|(known, _)| *known == name);
    let unknown = arguments.iter().filter(|(name, _)| !is_known(name));
    if let Some((unknown, _)) = unknown.min_by(|(a, _), (b, _)| a.cmp(b)) {
        return Err(unknown.clone());
    }
    let view = match of(VIEW_ARGUMENT) {
        Some(Json::String(view)) => Some(view.as_str()),
        _ => None,
    };
    let of_a_station = view.is_some_and(|view| station_views().any(|name| name == view));
    for &(name, required) in tool.arguments() {
        if given(name) == 0 && (required || of_a_station) {
            return Err(name.to_owned());
        }
    }

    let wrong = |name: &str| name.to_owned();
    let text = |name: &str| match of(name) {
        Some(Json::String(text)) if given(name) == 1 => Ok(text.as_str()),
        _ => Err(wrong(name)),
    };
    let station = || letter(text(STATION_ARGUMENT)?).ok_or_else(|| wrong(STATION_ARGUMENT));
    let request = || text(REQUEST_ARGUMENT);
    let body = || match of(BODY_ARGUMENT) {
        Some(body @ Json::Object(_)) if given(BODY_ARGUMENT) == 1 => Ok(body.clone()),
        _ => Err(wrong(BODY_ARGUMENT)),
    };
    match tool {
        Tool::Read => {
            let view = text(VIEW_ARGUMENT)?;
            let value = StationValueName::from_link(view);
            let item = item_views().find(|name| name.as_str() == view);
            let view = match (ShackValueName::from_link(view), value, item) {
                (Some(name), _, _) => View::Shack(name),
                (_, Some(name), _) => return Ok(Call::Read(View::Station(station()?, name))),
                (_, _, Some(name)) => return Ok(Call::Read(View::Items(station()?, name))),
                _ if view == RADIO_LIST => View::RadioList,
                _ => match MADE_NAMES.into_iter().find(|name| *name == view) {
                    Some(name) => View::MadeNames(name),
                    None => return Err(wrong(VIEW_ARGUMENT)),
                },
            };
            // No station has a value of the shack.
            if given(STATION_ARGUMENT) > 0 {
                return Err(wrong(STATION_ARGUMENT));
            }
            Ok(Call::Read(view))
        }
        Tool::Shack => {
            let name =
                ShackActName::from_link(request()?).ok_or_else(|| wrong(REQUEST_ARGUMENT))?;
            Ok(Call::Act(ActName::Shack(name), body()?))
        }
        Tool::Station => {
            let station = letter_text(station()?).to_owned();
            let name =
                StationActName::from_link(request()?).ok_or_else(|| wrong(REQUEST_ARGUMENT))?;
            Ok(Call::Act(ActName::Station(station, name), body()?))
        }
    }
}

/// The value of a view; `None` where it was not given yet or its station is not there.
fn read(uis: &Arc<dyn UisSeam>, view: View) -> Option<Json> {
    match view {
        View::RadioList => {
            let radios = uis.radio_list();
            Some(Json::Array(radios.iter().map(ToJson::to_json).collect()))
        }
        View::MadeNames(name) => shown(uis).iter().find_map(|change| match &**change {
            UiChange::ShackValue(value) => names_in(value)
                .filter(|(made, _)| *made == name)
                .map(|(_, names)| names),
            _ => None,
        }),
        View::Shack(name) => shown(uis).iter().find_map(|change| match &**change {
            UiChange::ShackValue(value) if value.name() == name => Some(value.json()),
            _ => None,
        }),
        View::Station(station, name) => {
            if !uis.has_station(station) {
                return None;
            }
            shown(uis).iter().find_map(|change| match &**change {
                UiChange::StationValue(of, value) if *of == station && value.name() == name => {
                    Some(value.json())
                }
                _ => None,
            })
        }
        View::Items(station, name) => {
            if !uis.has_station(station) {
                return None;
            }
            let shown = shown(uis);
            let items = shown.iter().filter_map(|change| match &**change {
                UiChange::StationItem(of, item) if *of == station && item.item.name() == name => {
                    Some(Json::Object(item.json()))
                }
                _ => None,
            });
            Some(Json::Array(items.collect()))
        }
    }
}
