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

use std::sync::Arc;

use crate::log_import::LogUpload;
use crate::operator_link::UisSeam;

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

/// WstxShack::AgentLink.
pub struct AgentLink {
    _uis: Arc<dyn UisSeam>,
    _log_upload: Arc<LogUpload>,
}

impl AgentLink {
    /// The agent link at its endpoint, with the upload it shares with the operator link.
    pub fn new(uis: Arc<dyn UisSeam>, log_upload: Arc<LogUpload>) -> Self {
        todo!()
    }

    /// Answers a request, at once or once the owner of its act has answered.
    pub fn request(&self, request: AgentRequest, answered: Box<dyn FnOnce(AgentAnswer) + Send>) {
        todo!()
    }
}
