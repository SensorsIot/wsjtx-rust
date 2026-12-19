//! WstxShack::OperatorLink: the listener, the BrowserPage's files, the requests, the upload and the
//! sockets ('CL-003-07', 'CL-003-08', 'CL-003-02', 'CL-003-13', 'CL-003-16').
//!
//! Its routes:
//! - `GET /` and `GET /<name>` of wstx_ui::INDEX and wstx_ui::PAGE_FILES;
//! - `GET /ws`, the socket;
//! - `POST /shack/<name>` for each wstx_ui::ShackActName, `POST /stations/<letter>/<name>` for each
//!   wstx_ui::StationActName;
//! - `POST /shack/log_import` reserves an upload, `PUT /shack/log_import/<id>` takes a part, with
//!   its place as Content-Range;
//! - the path of the agent link's MCPEndpoint.
//!
//! The link runs on threads of its own. None of them ever waits for a part of the shack: a value
//! comes to the link, and an act goes to its owner with the way back for its answer.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Arc;

use wstx_settings::StationLetter;
use wstx_shacklog::LogImport;
use wstx_shacktime::CurrentTimeMs;
use wstx_ui::{ActAnswer, ShackAct, ShackItem, ShackValue, StationAct, StationItem, StationValue};

use crate::agent_link::AgentLink;
use crate::shack::PassedTimeSeam;

/// What the operator link needs of the shack and of the PC, filled by the entry point.
pub struct OperatorLinkSeams {
    /// The UIs, OperatorLink::ui.
    pub uis: Arc<dyn UisSeam>,
    /// The agent link, at its endpoint on this listener.
    pub agent_link: AgentLink,
    /// The shack time of the link byte log.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// The link byte log; in the product ProgramDirectoryLog.
    pub traffic_log: Box<dyn TrafficLogSeam>,
    /// The passed time of SocketProtocol and UploadLimits.
    pub passed_time: Arc<dyn PassedTimeSeam>,
}

/// An act with its UI.
#[derive(Debug, Clone, PartialEq)]
pub enum UiAct {
    /// In the ShackUI.
    Shack(ShackAct),
    /// In the StationUI of the station.
    Station(StationLetter, StationAct),
    /// LogImport in the ShackUI, the file whole.
    LogImport(LogImport),
}

/// The way back of an act's answer. It is called once, or dropped where the shack has ended.
pub type Answered = Box<dyn FnOnce(ActAnswer) + Send>;

/// What a UI shows, as its owner gave it.
#[derive(Debug, Clone, PartialEq)]
pub enum UiChange {
    /// A value of the ShackUI.
    ShackValue(ShackValue),
    /// An item of the ShackUI.
    ShackItem(ShackItem),
    /// A value of the StationUI of the station.
    StationValue(StationLetter, StationValue),
    /// An item of the StationUI of the station, with the source its message numbers count in.
    StationItem(StationLetter, u64, StationItem),
    /// The station is there, or no longer there.
    Station(StationLetter, bool),
}

/// The UIs of the shack, WstxUI::UIPort of each, as both links use them, from any thread.
pub trait UisSeam: Send + Sync {
    /// Whether the station is one of the shack's.
    fn has_station(&self, station: StationLetter) -> bool;
    /// Gives the act to its UI and returns at once.
    fn act(&self, act: UiAct, answered: Answered);
    /// Everything the UIs show now, and from then on each change into `changes`, with none missing
    /// and none twice between the two. A closed receiver ends it.
    fn follow(&self, changes: Sender<Arc<UiChange>>) -> Vec<Arc<UiChange>>;
}

/// The shack time, read from the link's threads.
pub trait ShackTimeSeam: Send {
    /// currentTimeMs, read now.
    fn current_time(&self) -> CurrentTimeMs;
}

/// One line of the link byte log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TrafficLine {
    /// The shack time at which the message went out.
    pub at: CurrentTimeMs,
    /// The BrowserPage: the number of its socket in this run.
    pub browser_page: u64,
    /// The bytes of the message.
    pub bytes: usize,
}

/// WstxShack::LinkTrafficLog.
pub trait TrafficLogSeam: Send {
    /// Takes a line and returns at once; a line that cannot be written is lost.
    fn line(&mut self, line: TrafficLine);
}

/// The BrowserPage opened on the PC at the start ('CL-103-01').
pub trait AppWindowSeam {
    /// Opens it as an app window, else in the default browser.
    fn open(&mut self, origin: &str);
}

/// What the listener listens with ('CL-003-07').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Listening {
    /// SettingsPort::webBind.
    pub web_bind: String,
    /// SettingsPort::webOrigin.
    pub web_origin: Option<String>,
    /// WSTX_TLS_CERT, as the environment gives it.
    pub tls_cert: Option<OsString>,
    /// WSTX_TLS_KEY, as the environment gives it.
    pub tls_key: Option<OsString>,
    /// The program's directory, from which a relative path of a TLS file counts.
    pub program_directory: PathBuf,
}

/// The code of a check that refuses the listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListenRefusalCode {
    /// invalidRuntimeConfiguration.
    InvalidRuntimeConfiguration,
    /// resourceUnavailable.
    ResourceUnavailable,
    /// endpointInUse.
    EndpointInUse,
}

/// The listener is refused ('CL-003-07').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ListenRefusal {
    /// The code of the check, which the entry point writes to the standard error.
    pub code: ListenRefusalCode,
    /// What failed, without a secret.
    pub detail: String,
}

/// WstxShack::OperatorLink, listening.
pub struct OperatorLink {
    _seams: OperatorLinkSeams,
}

impl OperatorLink {
    /// Makes the checks of 'CL-003-07' and listens.
    pub fn listen(listening: Listening, seams: OperatorLinkSeams) -> Result<Self, ListenRefusal> {
        todo!()
    }

    /// The listener's scheme, `://`, its address and its port: the line 'WSTX address '.
    pub fn address(&self) -> &str {
        todo!()
    }

    /// The shack's origin: the line 'WSTX listening '.
    pub fn origin(&self) -> &str {
        todo!()
    }

    /// The shack has ended: ends every request, socket and connection without an answer and
    /// without a close message.
    pub fn end(self) {
        todo!()
    }
}
