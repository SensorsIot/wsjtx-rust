//! WsjtRustShack::OperatorLink: the listener, the BrowserPage's files, the requests, the upload and
//! the sockets ('CL-003-07', 'CL-003-08', 'CL-003-02', 'CL-003-13', 'CL-003-16').
//!
//! It speaks HTTP/1.1 alone, over TLS too, and TLS 1.3 or 1.2. Its routes:
//! - `GET /` and `GET /<name>` of wsjt_rust_ui::INDEX and wsjt_rust_ui::PAGE_FILES;
//! - `GET /ws`, the socket;
//! - `GET /shack/radio_list`, answered by `v` and `radio_list`;
//! - `POST /shack/<name>` for each wsjt_rust_ui::ShackActName, `POST /stations/<letter>/<name>` for
//!   each wsjt_rust_ui::StationActName. The body of a `log_import` is a LogImportRequest: the file
//!   comes in several of them;
//! - mcp_endpoint::PATH, the agent link's.
//!
//! Of the checks of 'CL-003-08' the link makes all but one itself. The letter in a body against the
//! letter of its route and both values of a SetLogFields are wsjt_rust_ui::StationAct::read's
//! (`invalidRequest`, with the field); the letter of a station that is not there, in a route and in
//! a ClientMessage of the socket, is UisSeam::has_station's (`notFound`). Whether the
//! RankedMessage of a StationChosen is still there, the station says
//! (wsjt_rust_ui::ActAnswer::NotFound, `notFound`).
//!
//! The link runs on threads of its own. None of them ever waits for a part of the shack: a value
//! comes to the link, and an act goes to its owner with the way back for its answer.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use wsjt_rust_settings::{RadioChoice, StationLetter};
use wsjt_rust_shacktime::CurrentTimeMs;
use wsjt_rust_ui::{ActAnswer, ShackAct, ShackValue, SourcedItem, StationAct, StationValue};

use crate::agent_link::AgentLink;
use crate::log_import::LogUpload;
use crate::shack::PassedTimeSeam;

mod accept;
pub(crate) mod answers;
mod connection;
pub(crate) mod http;
mod listener;
mod page_feed;
mod page_files;
mod page_socket;
pub(crate) mod requests;
mod websocket;
mod wire;

use accept::Connections;
use connection::{Link, LinkSeams};
use listener::Opened;
use page_files::PageFiles;

/// What the operator link needs of the shack and of the PC, filled by the entry point.
pub struct OperatorLinkSeams {
    /// The UIs, OperatorLink::ui.
    pub uis: Arc<dyn UisSeam>,
    /// The agent link, at its endpoint on this listener.
    pub agent_link: AgentLink,
    /// The upload of a log file, the one the agent link has too.
    pub log_upload: Arc<LogUpload>,
    /// The shack time of the link byte log.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// The link byte log; in the product TrafficLogFolder.
    pub traffic_log: Box<dyn TrafficLogSeam>,
    /// The passed time of SocketProtocol and of UploadLimits.
    pub passed_time: Arc<dyn PassedTimeSeam>,
    /// OperatorLink::sourceCommit; in the product source_commit of the build's
    /// WSJT_RUST_SOURCE_COMMIT.
    pub source_commit: String,
}

/// WsjtRustShack::SourceCommit: `given` where it is 40 lower-case hexadecimal digits, else
/// `unknown`.
pub fn source_commit(given: Option<&str>) -> String {
    given
        .filter(|given| {
            given.len() == 40
                && given
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })
        .unwrap_or("unknown")
        .to_owned()
}

/// An act with its UI.
#[derive(Debug, Clone, PartialEq)]
pub enum UiAct {
    /// In the ShackUI.
    Shack(ShackAct),
    /// In the StationUI of the station.
    Station(StationLetter, StationAct),
}

/// The way back of an act's answer. It is called once, or dropped where the shack has ended.
pub type Answered = Box<dyn FnOnce(ActAnswer) + Send>;

/// What a UI shows, as its owner gave it.
#[derive(Debug, Clone, PartialEq)]
pub enum UiChange {
    /// A value of the ShackUI.
    ShackValue(ShackValue),
    /// A value of the StationUI of the station.
    StationValue(StationLetter, StationValue),
    /// An item of the StationUI of the station.
    StationItem(StationLetter, SourcedItem),
    /// Whether the station is one of the shack's, from now on.
    Station(StationLetter, bool),
}

/// The UIs of the shack, WsjtRustUI::UIPort of each, as both links use them, from any thread.
pub trait UisSeam: Send + Sync {
    /// Whether the station is one of the shack's.
    fn has_station(&self, station: StationLetter) -> bool;
    /// Gives the act to its UI and returns at once.
    fn act(&self, act: UiAct, answered: Answered);
    /// SettingsPort::radioList, as the settings last published it.
    fn radio_list(&self) -> Vec<RadioChoice>;
    /// What a BrowserPage is given at its socket's opening (wsjt_rust_ui::ShackUI::shown and
    /// wsjt_rust_ui::StationUI::shown of each station), and from then on each change into
    /// `changes`, with none missing and none twice between the two. A closed receiver ends it.
    fn follow(&self, changes: Sender<Arc<UiChange>>) -> Vec<Arc<UiChange>>;
    /// Calls `take` once, while no UI is in the middle of giving changes that belong together: the
    /// followers then have all of them or none. UIs that give each change alone need no more than
    /// the call.
    fn between_changes(&self, take: &mut dyn FnMut()) {
        take();
    }
}

/// ShackTime::currentTimeMs, read from the link's threads for the station.tick (SocketProtocol) and
/// the link byte log (LinkTrafficLog). The SysmlModel has no port of the operator link for it.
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

impl TrafficLine {
    /// The line as it stands in the file, without its line feed: `at`, `browser_page` and `bytes`
    /// as decimal numbers with one space between them.
    pub fn text(&self) -> String {
        format!("{} {} {}", self.at.0, self.browser_page, self.bytes)
    }
}

/// WsjtRustShack::LinkTrafficLog.
pub trait TrafficLogSeam: Send {
    /// Takes a line and returns at once; a line that cannot be written is lost.
    fn line(&mut self, line: TrafficLine);
}

/// The app windows on the desktop of the Windows user who runs the program ('CL-103-01',
/// 'CL-103-02'). The SysmlModel has no port or part for them. No call waits for a window.
pub trait AppWindowSeam {
    /// What stands there now of the shack's origin.
    fn look(&mut self, origin: &str) -> AppWindowsThere;
    /// Says to every start of the program on this desktop that a main window of the origin is asked
    /// for, until `ask_over` or the end of the process; false: another one has said so already.
    fn ask(&mut self, origin: &str) -> bool;
    /// Ends the asking: the main window asked for stands, or the wait for it is over.
    fn ask_over(&mut self);
    /// Opens the origin as an app window, else in the default browser.
    fn open(&mut self, origin: &str) -> PageOpening;
    /// Shows the window before all others, at the size and place it has; Windows may refuse it.
    fn bring_to_front(&mut self, window: AppWindowId);
    /// Asks the window to close, as the operator does.
    fn close(&mut self, window: AppWindowId);
    /// Where the window stands; where it is minimised, where it stood before; none once it is gone.
    fn place(&self, window: AppWindowId) -> Option<WindowPlace>;
    /// Moves the window there, or onto a screen where the place is on none. The window may stand
    /// there only a moment later.
    fn set_place(&mut self, window: AppWindowId, place: WindowPlace);
}

/// An app window, as long as it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppWindowId(pub isize);

/// The app windows of one desktop, each kind with the foremost first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppWindowsThere {
    pub main: Vec<MainWindow>,
    /// The windows of detached StationUIs.
    pub detached: Vec<AppWindowId>,
    /// App windows whose page has not loaded, so that only their host is known, not the origin.
    pub unloaded: Vec<AppWindowId>,
    /// Whether this program or another one asks for a main window ('AppWindowSeam::ask').
    pub asked_for: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MainWindow {
    pub id: AppWindowId,
    /// Whether its BrowserPage is connected ('CL-003-04').
    pub connected: bool,
}

/// What became of the opening of a page on the PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageOpening {
    /// Edge has been started; its app window stands later.
    AppWindow,
    /// It opened in the default browser, where the program finds it no more.
    DefaultBrowser,
    /// Neither can be started.
    NotOpened,
}

/// The place of a window that is neither maximised nor minimised, in the pixels Windows counts for
/// it, and whether the window is maximised over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowPlace {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub maximised: bool,
}

/// The programs of the PC, as OperatingSystemAppWindow starts them. The SysmlModel has no port or
/// part for them.
pub trait StartProgramSeam {
    /// Starts the program of that name and returns without waiting for its end; an error where the
    /// PC has no such program or cannot start it.
    fn start(&mut self, program: &str, arguments: &[String]) -> io::Result<()>;
    /// Opens the origin in the default browser; an error where the PC reports that it cannot.
    fn open_in_default_browser(&mut self, origin: &str) -> io::Result<()>;
}

/// What the listener listens with ('CL-003-07').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Listening {
    pub web_bind: String,
    pub web_origin: Option<String>,
    /// WSJT_RUST_TLS_CERT, as the environment gives it.
    pub tls_cert: Option<OsString>,
    /// WSJT_RUST_TLS_KEY, as the environment gives it.
    pub tls_key: Option<OsString>,
    /// The dataDirectory, from which a relative path of a TLS file counts.
    pub data_directory: PathBuf,
}

/// The code of a check that refuses the listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListenRefusalCode {
    InvalidRuntimeConfiguration,
    ResourceUnavailable,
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

/// WsjtRustShack::OperatorLink, listening.
pub struct OperatorLink {
    address: String,
    origin: String,
    link: Arc<Link>,
    connections: Connections,
}

impl OperatorLink {
    /// How soon, in ms, the link's threads see that the passed time has gone on: what a limit of
    /// SocketProtocol or of UploadLimits asks for happens at most this long after it is reached.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// Makes the checks of 'CL-003-07' and listens.
    pub fn listen(listening: Listening, seams: OperatorLinkSeams) -> Result<Self, ListenRefusal> {
        let Opened {
            listener,
            tls,
            address,
            origin,
        } = listener::open(&listening)?;
        let unopened = |error: io::Error| ListenRefusal {
            code: ListenRefusalCode::ResourceUnavailable,
            detail: format!("{} cannot be listened on: {error}", listening.web_bind),
        };
        let link = Link {
            seams: LinkSeams {
                uis: seams.uis,
                agent_link: seams.agent_link,
                log_upload: seams.log_upload,
                log: Mutex::new((seams.shack_time, seams.traffic_log)),
                passed_time: seams.passed_time,
                source_commit: seams.source_commit,
            },
            files: PageFiles::new().map_err(unopened)?,
            origin: origin.clone(),
            tls,
            shack_ended: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            sockets: AtomicUsize::new(0),
            to_tell: AtomicUsize::new(0),
            last_socket: AtomicU64::new(0),
        };
        let link = Arc::new(link);
        Ok(OperatorLink {
            address,
            origin,
            connections: Connections::take(listener, Arc::clone(&link)).map_err(unopened)?,
            link,
        })
    }

    /// The listener's scheme, `://`, its address and its port: the line 'wsjt-rust address '.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The shack's origin: the line 'wsjt-rust listening '.
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// The shack has ended, and its UIs have given their last change: where they gave that the shack
    /// closes, tells it on every open socket, for at most outputMs. Then ends every request, socket
    /// and connection without an answer and without a close message.
    pub fn end(self) {
        self.link.tell_closing();
        // Without the link nothing is served: its connections end as they are dropped.
        drop(self.connections);
    }
}

#[cfg(test)]
mod tests;
