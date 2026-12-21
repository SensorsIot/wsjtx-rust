//! WstxShack::AgentLink: MCP at its endpoint (mcp_endpoint) on the operator link's listener
//! ('CL-012-01', 'CL-012-02').
//!
//! Its tools are the lists of wstx-ui: viewArgument enumerates ShackValueName, StationValueName,
//! StationItemName and `radio_list`, requestArgument ShackActName or StationActName. The value of an
//! item's name is the list of those of its items a BrowserPage is given at its socket's opening, in
//! their order and in the form the socket gives each; it is an empty list while there is none, and
//! never `notFound`.
//!
//! A body is read by the same wstx_ui::ShackAct::read, wstx_ui::StationAct::read and
//! LogImportRequest::read as a request of the operator link, and an answer written by the same
//! wstx_ui::AnswerItem.

use std::sync::mpsc::channel;
use std::sync::Arc;

use wstx_settings::Json;
use wstx_ui::ShackValue;

use crate::limits::{mcp_endpoint, protocol_versions};
use crate::log_import::LogUpload;
use crate::operator_link::answers::{
    number, object, string, LinkAnswer, FORBIDDEN_ORIGIN, INVALID_REQUEST, REQUEST_TOO_LARGE,
    UNSUPPORTED_MEDIA_TYPE,
};
use crate::operator_link::http::{is_json, values, TrimBlank};
use crate::operator_link::requests::is_integer;
use crate::operator_link::{UiChange, UisSeam};

mod tools;

/// The codes of JSON-RPC 2.0 section 5.1, and those the protocol adds.
const PARSE_ERROR: i64 = -32700;
const RPC_INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const HEADER_MISMATCH: i64 = -32020;
const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;

/// The headers of the protocol, in small letters.
const VERSION_HEADER: &str = "mcp-protocol-version";
const METHOD_HEADER: &str = "mcp-method";
const NAME_HEADER: &str = "mcp-name";
/// The keys of `_meta` the modern version names.
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CLIENT_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";

/// A request at the endpoint as it came: the operator link checks nothing of it ('CL-003-17').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AgentRequest {
    /// The shack's origin (OperatorLink::origin), against which the Origin of the request is checked.
    pub origin: String,
    /// The HTTP method.
    pub method: String,
    /// What follows the first `?` of the request's target; empty where nothing does, none without a
    /// `?`.
    pub query: Option<String>,
    /// The headers, each name in small letters, in their order.
    pub headers: Vec<(String, Vec<u8>)>,
    /// The body, at most one byte more than mcp_endpoint::BODY_BYTES_MAX.
    pub body: Vec<u8>,
}

/// The answer to a request at the endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AgentAnswer {
    /// The HTTP status.
    pub status: u16,
    /// The headers beside AnswerHeaders.
    pub headers: Vec<(&'static str, String)>,
    /// The body; empty where there is none.
    pub body: Vec<u8>,
}

impl AgentAnswer {
    fn json(status: u16, body: String) -> Self {
        AgentAnswer {
            status,
            headers: vec![("Content-Type", "application/json".to_owned())],
            body: body.into_bytes(),
        }
    }

    /// A refusal of checks 2 to 5, which are none of JSON-RPC: in the form of the operator link's.
    fn refusal(code: &'static str) -> Self {
        let refusal = LinkAnswer::refusal(code, None);
        Self::json(refusal.status, refusal.body())
    }

    fn rpc_error(status: u16, id: Json, error: RpcError) -> Self {
        let mut members = vec![
            ("code".to_owned(), number(error.code)),
            ("message".to_owned(), string(&error.message)),
        ];
        members.extend(error.data.map(|data| ("data".to_owned(), data)));
        let body = object([
            ("jsonrpc", string("2.0")),
            ("id", id),
            ("error", Json::Object(members)),
        ]);
        Self::json(status, body.text())
    }

    fn rpc_result(id: Json, result: Json) -> Self {
        let body = object([("jsonrpc", string("2.0")), ("id", id), ("result", result)]);
        Self::json(200, body.text())
    }
}

/// An error of JSON-RPC.
#[derive(Debug, Clone, PartialEq)]
struct RpcError {
    code: i64,
    message: String,
    data: Option<Json>,
}

impl RpcError {
    fn new(code: i64, message: impl Into<String>) -> Self {
        RpcError {
            code,
            message: message.into(),
            data: None,
        }
    }

    fn version_not_offered(requested: &str) -> Self {
        let supported = versions().map(string).collect();
        RpcError {
            data: Some(object([
                ("supported", Json::Array(supported)),
                ("requested", string(requested)),
            ])),
            ..Self::new(
                UNSUPPORTED_PROTOCOL_VERSION,
                "This version of the protocol is not offered.",
            )
        }
    }
}

/// ProtocolVersions in their order.
fn versions() -> impl Iterator<Item = &'static str> {
    std::iter::once(protocol_versions::MODERN).chain(protocol_versions::HANDSHAKE)
}

/// The generation of the protocol a request is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Era {
    Modern,
    Handshake,
}

impl Era {
    /// The status of an error that is found once the version is known.
    fn error_status(self, modern: u16) -> u16 {
        match self {
            Era::Modern => modern,
            Era::Handshake => 200,
        }
    }

    /// A result in the form of the version: a modern one says that it is complete and names the
    /// server under `_meta`.
    fn result(self, mut members: Vec<(String, Json)>) -> Json {
        if self == Era::Modern {
            members.insert(0, ("resultType".to_owned(), string("complete")));
            members.push((
                "_meta".to_owned(),
                object([(META_SERVER_INFO, server_info())]),
            ));
        }
        Json::Object(members)
    }

    /// A result that a client may keep. No time is promised: the instructions name the callsign,
    /// which can change at any moment.
    fn listing(self, mut members: Vec<(String, Json)>) -> Json {
        if self == Era::Modern {
            members.push(("ttlMs".to_owned(), number(mcp_endpoint::TTL_MS)));
            members.push(("cacheScope".to_owned(), string(mcp_endpoint::CACHE_SCOPE)));
        }
        self.result(members)
    }
}

/// A JSON-RPC request; a notification has none of these.
#[derive(Debug, Clone, PartialEq)]
struct RpcRequest {
    id: Json,
    method: String,
    params: Option<Json>,
}

/// What a body is.
#[derive(Debug, Clone, PartialEq)]
enum Body {
    Request(RpcRequest),
    /// One whose method begins with notifications/.
    Notification,
}

/// WstxShack::AgentLink.
pub struct AgentLink {
    uis: Arc<dyn UisSeam>,
    log_upload: Arc<LogUpload>,
}

impl AgentLink {
    /// The agent link at its endpoint, with the upload it shares with the operator link.
    pub fn new(uis: Arc<dyn UisSeam>, log_upload: Arc<LogUpload>) -> Self {
        AgentLink { uis, log_upload }
    }

    /// Answers a request, at once or once the owner of its act has answered.
    pub fn request(&self, request: AgentRequest, answered: Box<dyn FnOnce(AgentAnswer) + Send>) {
        if let Some(refusal) = refused(&request) {
            return answered(refusal);
        }
        let rpc = match read_body(&request.body) {
            Ok(Body::Request(rpc)) => rpc,
            Ok(Body::Notification) => {
                return answered(AgentAnswer {
                    status: 202,
                    headers: Vec::new(),
                    body: Vec::new(),
                });
            }
            Err((id, error)) => return answered(AgentAnswer::rpc_error(400, id, error)),
        };
        let era = match version(&rpc, &request.headers) {
            Ok(era) => era,
            Err(error) => return answered(AgentAnswer::rpc_error(400, rpc.id, error)),
        };
        let RpcRequest { id, method, params } = rpc;
        let result = match (era, method.as_str()) {
            (Era::Modern, "server/discover") => self.discover(),
            (Era::Handshake, "initialize") => self.initialize(params.as_ref()),
            (_, "ping") => era.result(Vec::new()),
            (_, "tools/list") => era.listing(vec![("tools".to_owned(), tools::catalog())]),
            (_, "tools/call") => {
                return tools::call(
                    &self.uis,
                    &self.log_upload,
                    params.as_ref(),
                    Box::new(move |called| {
                        answered(match called {
                            Ok(result) => AgentAnswer::rpc_result(id, era.result(result)),
                            Err(error) => AgentAnswer::rpc_error(era.error_status(400), id, error),
                        });
                    }),
                );
            }
            _ => {
                let error = RpcError::new(METHOD_NOT_FOUND, format!("There is no {method}."));
                return answered(AgentAnswer::rpc_error(era.error_status(404), id, error));
            }
        };
        answered(AgentAnswer::rpc_result(id, result));
    }

    fn discover(&self) -> Json {
        let supported = versions().map(string).collect();
        Era::Modern.listing(vec![
            ("supportedVersions".to_owned(), Json::Array(supported)),
            ("capabilities".to_owned(), capabilities()),
            ("instructions".to_owned(), string(&self.instructions())),
        ])
    }

    fn initialize(&self, params: Option<&Json>) -> Json {
        let version = params
            .and_then(|params| text_of(params, "protocolVersion"))
            .and_then(|asked| {
                protocol_versions::HANDSHAKE
                    .into_iter()
                    .find(|v| *v == asked)
            })
            .unwrap_or(protocol_versions::HANDSHAKE[0]);
        object([
            ("protocolVersion", string(version)),
            ("capabilities", capabilities()),
            ("serverInfo", server_info()),
            ("instructions", string(&self.instructions())),
        ])
    }

    fn instructions(&self) -> String {
        let callsign = shown(&self.uis).iter().find_map(|change| match &**change {
            UiChange::ShackValue(ShackValue::Callsign(callsign)) if !callsign.is_empty() => {
                Some(callsign.clone())
            }
            _ => None,
        });
        let shack = callsign.map_or("This amateur radio shack".to_owned(), |callsign| {
            format!("This is the amateur radio shack of {callsign}. It")
        });
        format!(
            "{shack} is worked by these tools as its operator works it; your requests are the \
             operator's and can transmit. Read the values before you give a request. Give with a \
             save_shack the revision you read as expected_revision, but for a change of the view \
             alone. After a refusal read the values anew before you give another request."
        )
    }
}

/// What the UIs show now.
fn shown(uis: &Arc<dyn UisSeam>) -> Vec<Arc<UiChange>> {
    // The closed receiver ends the changes that would follow.
    let (changes, _) = channel();
    uis.follow(changes)
}

fn capabilities() -> Json {
    object([("tools", object([("listChanged", Json::Bool(false))]))])
}

fn server_info() -> Json {
    object([
        ("name", string(mcp_endpoint::SERVER_NAME)),
        ("version", string(env!("CARGO_PKG_VERSION"))),
    ])
}

/// Checks 1 to 5 of 'CL-012-01'.
fn refused(request: &AgentRequest) -> Option<AgentAnswer> {
    if request.method != "POST" {
        return Some(AgentAnswer {
            status: 405,
            headers: vec![("Allow", "POST".to_owned())],
            body: Vec::new(),
        });
    }
    let mut origins = values(&request.headers, "origin");
    let origin = origins.next();
    let code = if origin.is_some_and(|origin| origin != request.origin.as_bytes())
        || origins.next().is_some()
    {
        FORBIDDEN_ORIGIN
    } else if request.query.is_some() {
        INVALID_REQUEST
    } else if !is_json(values(&request.headers, "content-type")) {
        UNSUPPORTED_MEDIA_TYPE
    } else if request.body.len() > mcp_endpoint::BODY_BYTES_MAX {
        REQUEST_TOO_LARGE
    } else {
        return None;
    };
    Some(AgentAnswer::refusal(code))
}

/// Check 6; an error with the id it is answered with.
fn read_body(body: &[u8]) -> Result<Body, (Json, RpcError)> {
    let Some(json) = std::str::from_utf8(body).ok().and_then(Json::parse) else {
        let error = RpcError::new(PARSE_ERROR, "The body is not JSON.");
        return Err((Json::Null, error));
    };
    let mut id = None;
    let mut parts = (None, None, None);
    let mut is_one = true;
    if let Json::Object(members) = json {
        for (name, value) in members {
            let place = match name.as_str() {
                "id" => &mut id,
                "jsonrpc" => &mut parts.0,
                "method" => &mut parts.1,
                "params" => &mut parts.2,
                _ => continue,
            };
            is_one &= place.replace(value).is_none();
        }
    }
    let has_id = id.is_some();
    let id = id.filter(|id| match id {
        Json::String(_) => true,
        Json::Number(number) => is_integer(number),
        _ => false,
    });
    let request = match parts {
        (Some(Json::String(version)), Some(Json::String(method)), params)
            if is_one
                && version == "2.0"
                && matches!(params, None | Some(Json::Object(_) | Json::Array(_))) =>
        {
            Some((method, params))
        }
        _ => None,
    };
    match (request, id) {
        (Some((method, params)), Some(id)) => Ok(Body::Request(RpcRequest { id, method, params })),
        (Some((method, _)), None) if !has_id && method.starts_with("notifications/") => {
            Ok(Body::Notification)
        }
        (_, id) => Err((
            id.unwrap_or(Json::Null),
            RpcError::new(
                RPC_INVALID_REQUEST,
                "The body is not one JSON-RPC 2.0 request or notification.",
            ),
        )),
    }
}

/// Check 7: the version the request is of.
fn version(rpc: &RpcRequest, headers: &[(String, Vec<u8>)]) -> Result<Era, RpcError> {
    let header = |name: &str| {
        let given: Vec<_> = values(headers, name)
            .map(|value| String::from_utf8_lossy(value.trim_ascii_blank()).into_owned())
            .collect();
        // A field given more than once is the list of its values (RFC 9110 section 5.3).
        (!given.is_empty()).then(|| given.join(", "))
    };
    let differ = |name: &str| RpcError::new(HEADER_MISMATCH, format!("The header {name} differs."));
    let params = rpc.params.as_ref();
    let version_header = header(VERSION_HEADER);
    let meta = params.and_then(|params| member(params, "_meta"));
    if let Some(given) = meta.and_then(|meta| member(meta, META_VERSION)) {
        let Json::String(given) = given else {
            return Err(RpcError::new(
                INVALID_PARAMS,
                format!("{META_VERSION} is no text."),
            ));
        };
        if meta
            .and_then(|meta| member(meta, META_CLIENT_CAPABILITIES))
            .is_none()
        {
            return Err(RpcError::new(
                INVALID_PARAMS,
                format!("{META_CLIENT_CAPABILITIES} is missing."),
            ));
        }
        if given != protocol_versions::MODERN {
            return Err(RpcError::version_not_offered(given));
        }
        if version_header.as_ref() != Some(given) {
            return Err(differ("MCP-Protocol-Version"));
        }
        if header(METHOD_HEADER).as_ref() != Some(&rpc.method) {
            return Err(differ("Mcp-Method"));
        }
        let name = params.and_then(|params| text_of(params, "name"));
        if rpc.method == "tools/call" && header(NAME_HEADER).as_deref() != name {
            return Err(differ("Mcp-Name"));
        }
        return Ok(Era::Modern);
    }
    if rpc.method == "initialize" {
        return Ok(Era::Handshake);
    }
    match version_header {
        None => Err(differ("MCP-Protocol-Version")),
        Some(given) if given == protocol_versions::MODERN => Err(differ("MCP-Protocol-Version")),
        Some(given) if protocol_versions::HANDSHAKE.contains(&given.as_str()) => Ok(Era::Handshake),
        Some(given) => Err(RpcError::version_not_offered(&given)),
    }
}

/// The member of an object.
fn member<'a>(json: &'a Json, name: &str) -> Option<&'a Json> {
    match json {
        Json::Object(members) => members
            .iter()
            .find(|(given, _)| given == name)
            .map(|(_, value)| value),
        _ => None,
    }
}

/// DebugAid: the name of a request at the endpoint - its method, and with tools/call the tool's.
pub(crate) fn request_name(body: &[u8]) -> String {
    match read_body(body) {
        Ok(Body::Request(rpc)) => {
            let tool = rpc
                .params
                .as_ref()
                .and_then(|params| text_of(params, "name"));
            match (rpc.method.as_str(), tool) {
                ("tools/call", Some(tool)) => format!("tools/call {tool}"),
                (method, _) => method.to_owned(),
            }
        }
        Ok(Body::Notification) => "a notification".to_owned(),
        Err(_) => "an unreadable body".to_owned(),
    }
}

fn text_of<'a>(json: &'a Json, name: &str) -> Option<&'a str> {
    match member(json, name) {
        Some(Json::String(text)) => Some(text),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
