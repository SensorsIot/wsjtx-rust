//! An agent of the tests' own: MCP requests (JSON-RPC 2.0 in Streamable HTTP) for the agent link,
//! sent over the operator link's listener or handed to an AgentLink directly.
//!
//! The names of the modern version's headers and of its key in `_meta` stand here once, as the
//! ExternalSource (Model Context Protocol, at ProtocolVersions::modern) names them; the SysmlModel
//! names only MCP-Protocol-Version.

use std::sync::mpsc::channel;
use std::sync::Arc;

use wsjt_rust_settings::StationLetter;
use wsjt_rust_shack::{
    mcp_endpoint, protocol_versions, AgentAnswer, AgentLink, AgentRequest, LogUpload,
};

use super::json::{quoted, Json};
use super::uis::TestUis;
use super::web::{Answer, Request};
use super::{TestClock, HANGS};

/// MCP-Protocol-Version.
pub const VERSION_HEADER: &str = "MCP-Protocol-Version";
/// The header that names the method in the modern version.
pub const METHOD_HEADER: &str = "Mcp-Method";
/// The header that names the tool of a tools/call in the modern version.
pub const NAME_HEADER: &str = "Mcp-Name";
/// The key of the protocol version in `_meta` in the modern version.
pub const META_KEY: &str = "io.modelcontextprotocol/protocolVersion";
/// The key of the client's capabilities in `_meta` in the modern version.
pub const CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
/// The key of the server's name and version in the `_meta` of a result in the modern version.
pub const SERVER_INFO_KEY: &str = "io.modelcontextprotocol/serverInfo";

/// The JSON-RPC 2.0 error codes.
pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
/// The modern version's codes: headers that do not match, a version not offered.
pub const HEADERS_DIFFER: i64 = -32020;
pub const VERSION_NOT_OFFERED: i64 = -32022;

/// Which version a request speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    Modern,
    /// An older version the endpoint offers, by its place in their list after the modern one.
    Handshake(usize),
}

impl Version {
    pub fn name(self) -> &'static str {
        match self {
            Version::Modern => protocol_versions::MODERN,
            Version::Handshake(at) => protocol_versions::HANDSHAKE[at],
        }
    }
}

/// One JSON-RPC message with the headers its version gives it.
#[derive(Debug, Clone)]
pub struct Rpc {
    pub method: String,
    /// The tool, for a tools/call.
    pub name: Option<String>,
    /// The members of params beside `_meta`, as JSON text without the braces.
    pub params: String,
    /// The id as JSON text; none for a notification.
    pub id: Option<String>,
    pub version: Version,
    /// The headers beside Content-Type, Origin and those of the version.
    pub headers: Vec<(String, String)>,
    /// In place of the body made of the rest.
    pub raw_body: Option<Vec<u8>>,
    /// Without the headers of the version.
    pub bare: bool,
    /// A modern body without the client's capabilities in `_meta`.
    pub no_capabilities: bool,
}

impl Rpc {
    pub fn new(method: &str, version: Version) -> Self {
        Rpc {
            method: method.into(),
            name: None,
            params: String::new(),
            id: Some("1".into()),
            version,
            headers: Vec::new(),
            raw_body: None,
            bare: false,
            no_capabilities: false,
        }
    }

    /// A tools/call of this tool with these arguments, as JSON text.
    pub fn call(tool: &str, arguments: &str, version: Version) -> Self {
        let mut rpc = Self::new("tools/call", version);
        rpc.name = Some(tool.into());
        rpc.params = format!(r#""name":{},"arguments":{arguments}"#, quoted(tool));
        rpc
    }

    /// The readTool of one value.
    pub fn read(view: &str, station: Option<StationLetter>, version: Version) -> Self {
        let station = match station {
            Some(letter) => format!(r#","station":"{letter:?}""#),
            None => String::new(),
        };
        let arguments = format!(r#"{{"view":{}{station}}}"#, quoted(view));
        Self::call(
            wsjt_rust_shack::tool_catalog::READ_TOOL,
            &arguments,
            version,
        )
    }

    /// The shackTool or stationTool with the request's name and body.
    pub fn act(
        station: Option<StationLetter>,
        request: &str,
        body: &str,
        version: Version,
    ) -> Self {
        use wsjt_rust_shack::tool_catalog::{SHACK_TOOL, STATION_TOOL};
        let arguments = match station {
            None => format!(r#"{{"request":{},"body":{body}}}"#, quoted(request)),
            Some(letter) => format!(
                r#"{{"station":"{letter:?}","request":{},"body":{body}}}"#,
                quoted(request)
            ),
        };
        let tool = if station.is_some() {
            STATION_TOOL
        } else {
            SHACK_TOOL
        };
        Self::call(tool, &arguments, version)
    }

    pub fn notification(method: &str, version: Version) -> Self {
        let mut rpc = Self::new(method, version);
        rpc.id = None;
        rpc
    }

    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn body_text(&self) -> String {
        let capabilities = if self.no_capabilities {
            String::new()
        } else {
            format!(r#",{}:{{}}"#, quoted(CAPABILITIES_KEY))
        };
        let meta = match self.version {
            Version::Modern => format!(
                r#""_meta":{{{}:"{}"{capabilities}}}"#,
                quoted(META_KEY),
                self.version.name()
            ),
            Version::Handshake(_) => String::new(),
        };
        let comma = if !meta.is_empty() && !self.params.is_empty() {
            ","
        } else {
            ""
        };
        let params = format!("{{{}{comma}{meta}}}", self.params);
        let id = match &self.id {
            Some(id) => format!(r#""id":{id},"#),
            None => String::new(),
        };
        format!(
            r#"{{"jsonrpc":"2.0",{id}"method":{},"params":{params}}}"#,
            quoted(&self.method)
        )
    }

    pub fn body(&self) -> Vec<u8> {
        self.raw_body
            .clone()
            .unwrap_or_else(|| self.body_text().into_bytes())
    }

    /// Every header but Origin, in order.
    pub fn header_list(&self) -> Vec<(String, String)> {
        let mut headers = vec![("Content-Type".to_string(), "application/json".to_string())];
        if !self.bare {
            headers.push((VERSION_HEADER.into(), self.version.name().into()));
            if self.version == Version::Modern {
                headers.push((METHOD_HEADER.into(), self.method.clone()));
                if let Some(name) = &self.name {
                    headers.push((NAME_HEADER.into(), name.clone()));
                }
            }
        }
        headers.extend(self.headers.iter().cloned());
        headers
    }

    /// The HTTP request to the endpoint, with this Origin where one is given.
    pub fn request(&self, origin: Option<&str>) -> Request {
        let mut request = Request::new("POST", mcp_endpoint::PATH).body(self.body());
        if let Some(origin) = origin {
            request = request.with("Origin", origin);
        }
        for (name, value) in self.header_list() {
            request = request.with(&name, &value);
        }
        request
    }

    /// The request as the operator link hands it to the agent link.
    pub fn agent_request(&self, shack_origin: &str, origin: Option<&str>) -> AgentRequest {
        agent_request(&self.request(origin), shack_origin)
    }
}

/// An HTTP request as the operator link hands it on: headers in small letters, the query apart.
pub fn agent_request(request: &Request, shack_origin: &str) -> AgentRequest {
    let query = request.target.split_once('?').map(|(_, q)| q.to_string());
    let mut headers: Vec<(String, Vec<u8>)> = request
        .headers
        .iter()
        .map(|(n, v)| (n.to_ascii_lowercase(), v.clone().into_bytes()))
        .collect();
    if !request.body.is_empty() || request.method == "POST" {
        let length = request.body.len().to_string().into_bytes();
        headers.push(("content-length".into(), length));
    }
    AgentRequest {
        origin: shack_origin.into(),
        method: request.method.clone(),
        query,
        headers,
        body: request.body.clone(),
    }
}

/// An agent link over the real UIs, and the upload it shares.
pub struct TestAgent {
    pub agent: AgentLink,
    pub uis: Arc<TestUis>,
}

/// The shack's origin of a TestAgent.
pub const SHACK_ORIGIN: &str = "http://127.0.0.1:8080";

impl TestAgent {
    pub fn new(letters: &[StationLetter], clock: &TestClock) -> Self {
        let uis = TestUis::new(letters);
        let upload = Arc::new(LogUpload::new(uis.clone(), Arc::new(clock.clone())));
        TestAgent {
            agent: AgentLink::new(uis.clone(), upload),
            uis,
        }
    }

    /// The answer to the request, from the shack's own origin.
    #[track_caller]
    pub fn ask(&self, rpc: &Rpc) -> AgentAnswer {
        self.ask_request(rpc.agent_request(SHACK_ORIGIN, None))
    }

    #[track_caller]
    pub fn ask_request(&self, request: AgentRequest) -> AgentAnswer {
        let (give, take) = channel();
        self.agent.request(
            request,
            Box::new(move |answer| give.send(answer).expect("the test waits")),
        );
        take.recv_timeout(HANGS).expect("the agent link answers")
    }
}

/// The body of an answer as JSON.
#[track_caller]
pub fn body_json(body: &[u8]) -> Json {
    Json::read(std::str::from_utf8(body).expect("a text body"))
}

/// The JSON-RPC result of an answer.
#[track_caller]
pub fn result(answer: &AgentAnswer) -> Json {
    assert_eq!(
        answer.status,
        200,
        "{}",
        String::from_utf8_lossy(&answer.body)
    );
    let mut json = body_json(&answer.body);
    assert_eq!(json.at(&["jsonrpc"]).clone(), Json::text("2.0"));
    assert!(!json.members().contains_key("error"), "{json:?}");
    json.at(&["result"]).clone()
}

/// The ToolResult of a tools/call, with whether it is an error, its text the same JSON.
#[track_caller]
pub fn tool_result(answer: &AgentAnswer) -> (Json, bool) {
    let mut result = result(answer);
    let structured = result.at(&["structuredContent"]).clone();
    let Json::Bool(is_error) = result.at(&["isError"]).clone() else {
        panic!("isError: {result:?}");
    };
    let Json::Array(content) = result.at(&["content"]).clone() else {
        panic!("content: {result:?}");
    };
    assert_eq!(content.len(), 1, "one text content");
    let mut text = content[0].clone();
    assert_eq!(text.at(&["type"]).clone(), Json::text("text"));
    let Json::Text(text) = text.at(&["text"]).clone() else {
        panic!("a text");
    };
    assert_eq!(Json::read(&text), structured, "the same JSON");
    (structured, is_error)
}

/// The JSON-RPC error code of an answer of this status, with its id.
#[track_caller]
pub fn rpc_error(answer: &AgentAnswer, status: u16) -> (i64, Json) {
    assert_eq!(
        answer.status,
        status,
        "{}",
        String::from_utf8_lossy(&answer.body)
    );
    let mut json = body_json(&answer.body);
    let Json::Number(code) = json.at(&["error", "code"]).clone() else {
        panic!("an error code: {json:?}");
    };
    (code.parse().expect("an integer"), json.at(&["id"]).clone())
}

/// The same for an HTTP answer.
pub fn as_agent_answer(answer: &Answer) -> AgentAnswer {
    AgentAnswer {
        status: answer.status,
        headers: Vec::new(),
        body: answer.body.clone(),
    }
}
