//! WstxShack::AgentLink: MCP at its endpoint on the operator link's listener ('CL-012-01',
//! 'CL-012-02').
//!
//! Its tools are the lists of wstx-ui: viewArgument enumerates ShackValueName, StationValueName and
//! the items a BrowserPage gets at its opening, requestArgument ShackActName or StationActName. A
//! body is read by the same wstx_ui::ShackAct::read and wstx_ui::StationAct::read as a request of
//! the operator link, and an answer written by the same wstx_ui::AnswerItem.

use std::sync::Arc;

use crate::operator_link::UisSeam;

/// WstxShack::MCPEndpoint.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MCPEndpoint {
    /// path.
    pub path: String,
    /// bodyBytesMax.
    pub body_bytes_max: usize,
    /// serverName.
    pub server_name: String,
}

/// A request at the endpoint, after the checks of the operator link that hold for it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AgentRequest {
    /// The HTTP method.
    pub method: String,
    /// The headers, each name in small letters, in their order.
    pub headers: Vec<(String, Vec<u8>)>,
    /// The body, at most one byte more than MCPEndpoint::body_bytes_max.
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

/// WstxShack::AgentLink.
pub struct AgentLink {
    _uis: Arc<dyn UisSeam>,
}

impl AgentLink {
    /// The agent link at its endpoint.
    pub fn new(mcp_endpoint: MCPEndpoint, uis: Arc<dyn UisSeam>) -> Self {
        todo!()
    }

    /// mcpEndpoint.
    pub fn mcp_endpoint(&self) -> &MCPEndpoint {
        todo!()
    }

    /// Answers a request, at once or once the owner of its act has answered.
    pub fn request(&self, request: AgentRequest, answered: Box<dyn FnOnce(AgentAnswer) + Send>) {
        todo!()
    }
}
