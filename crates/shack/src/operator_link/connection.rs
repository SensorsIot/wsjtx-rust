//! One connection: each of its requests through the checks of 'CL-003-08' to its answer.

use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use rustls::ServerConfig;
use wsjt_rust_settings::{Json, ToJson};
use wsjt_rust_shacktime::CurrentTimeMs;
use wsjt_rust_ui::{ShackActName, StationActName};

use super::answers::{
    LinkAnswer, FORBIDDEN_ORIGIN, INVALID_REQUEST, NOT_FOUND, REQUEST_TOO_LARGE,
    UNSUPPORTED_MEDIA_TYPE,
};
use super::http::{is_json, Body, BodyLength, Head, HttpWire, NoBody, NoHead, Response};
use super::page_files::PageFiles;
use super::requests::{give, ActName};
use super::websocket;
use super::wire::Wire;
use super::{page_socket, ShackTimeSeam, TrafficLine, TrafficLogSeam, UisSeam};
use crate::agent_link::{AgentAnswer, AgentLink, AgentRequest};
use crate::limits::{mcp_endpoint, socket_protocol};
use crate::log_import::LogUpload;
use crate::shack::PassedTimeSeam;

/// How often the end looks whether every page has been told that the shack closes.
const TOLD_LOOK_INTERVAL: Duration = Duration::from_millis(5);
/// How often a connection that waits for an answer looks whether the shack has ended.
const END_LOOK_INTERVAL: Duration = Duration::from_millis(100);

/// The seams as the connections share them.
pub(crate) struct LinkSeams {
    pub(crate) uis: Arc<dyn UisSeam>,
    pub(crate) agent_link: AgentLink,
    pub(crate) log_upload: Arc<LogUpload>,
    /// The shack time and the link byte log, both for one connection at a time.
    pub(crate) log: Mutex<(Box<dyn ShackTimeSeam>, Box<dyn TrafficLogSeam>)>,
    pub(crate) passed_time: Arc<dyn PassedTimeSeam>,
    pub(crate) source_commit: String,
}

/// What every connection of the link uses.
pub(crate) struct Link {
    pub(crate) seams: LinkSeams,
    pub(crate) files: PageFiles,
    pub(crate) origin: String,
    pub(crate) tls: Option<Arc<ServerConfig>>,
    /// The shack has ended: no request is taken any more, and no socket opens.
    pub(crate) shack_ended: AtomicBool,
    /// The link has ended, and with it every connection.
    pub(crate) ended: AtomicBool,
    pub(crate) sockets: AtomicUsize,
    /// The open sockets that hold a ToTell.
    pub(crate) to_tell: AtomicUsize,
    pub(crate) last_socket: AtomicU64,
}

impl Link {
    pub(crate) fn has_ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    pub(crate) fn shack_has_ended(&self) -> bool {
        self.shack_ended.load(Ordering::SeqCst)
    }

    /// The shack has ended: waits until each open socket has told its page that the shack closes,
    /// where it does, for at most outputMs.
    pub(crate) fn tell_closing(&self) {
        let since = self.now();
        self.shack_ended.store(true, Ordering::SeqCst);
        while self.to_tell.load(Ordering::SeqCst) > 0
            && self.now() - since < socket_protocol::OUTPUT_MS
        {
            thread::sleep(TOLD_LOOK_INTERVAL);
        }
    }

    /// The passed time in ms.
    pub(crate) fn now(&self) -> i64 {
        self.seams.passed_time.read().0
    }

    pub(crate) fn shack_time(&self) -> CurrentTimeMs {
        let log = self.seams.log.lock();
        log.unwrap_or_else(PoisonError::into_inner).0.current_time()
    }

    /// Writes a line of the link byte log, at the shack time now.
    pub(crate) fn log(&self, line: impl FnOnce(CurrentTimeMs) -> TrafficLine) {
        let log = self.seams.log.lock();
        let (time, log) = &mut *log.unwrap_or_else(PoisonError::into_inner);
        log.line(line(time.current_time()));
    }
}

/// The place of an open socket among socketsMax.
struct SocketPlace<'a>(&'a AtomicUsize);

impl<'a> SocketPlace<'a> {
    fn take(sockets: &'a AtomicUsize) -> Option<Self> {
        let open = sockets.fetch_add(1, Ordering::SeqCst);
        // A place beyond the last is given back as it is dropped here.
        let place = SocketPlace(sockets);
        (open < socket_protocol::SOCKETS_MAX).then_some(place)
    }
}

impl Drop for SocketPlace<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The mark of an open socket whose page the end of the shack still waits for.
pub(crate) struct ToTell<'a>(&'a AtomicUsize);

impl<'a> ToTell<'a> {
    /// None once the shack has ended.
    fn take(link: &'a Link) -> Option<Self> {
        // Counted before the look: either the end counts this socket, or it does not open.
        link.to_tell.fetch_add(1, Ordering::SeqCst);
        let mark = ToTell(&link.to_tell);
        (!link.shack_has_ended()).then_some(mark)
    }
}

impl Drop for ToTell<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// What a path names.
enum Route {
    Index,
    File(usize),
    RadioList,
    Socket,
    Act(ActName),
}

impl Route {
    fn find(path: &str, files: &PageFiles) -> Option<Self> {
        match path {
            "/" => return Some(Route::Index),
            "/shack/radio_list" => return Some(Route::RadioList),
            socket_protocol::PATH => return Some(Route::Socket),
            _ => {}
        }
        if let Some(at) = files.find(path) {
            return Some(Route::File(at));
        }
        if let Some(name) = path.strip_prefix("/shack/") {
            let name = ShackActName::from_link(name)?;
            return Some(Route::Act(ActName::Shack(name)));
        }
        let (station, name) = path.strip_prefix("/stations/")?.split_once('/')?;
        let name = StationActName::from_link(name).filter(|_| !station.is_empty())?;
        Some(Route::Act(ActName::Station(station.to_owned(), name)))
    }

    /// Its methods, as Allow names them.
    fn methods(&self) -> &'static str {
        match self {
            Route::Act(_) => "POST",
            Route::Socket => "GET",
            Route::Index | Route::File(_) | Route::RadioList => "GET, HEAD",
        }
    }
}

/// What becomes of a request.
enum Outcome {
    /// Its answer, and whether nothing of its body is left unread.
    Answer(Response, bool),
    /// Its socket opens, with this answer to its key.
    Opens(String),
    /// The connection ends without an answer.
    Ends,
}

/// Serves the connection until it ends.
pub(crate) fn serve(tcp: TcpStream, link: &Link) {
    let Ok(wire) = Wire::new(tcp, link.tls.clone()) else {
        return;
    };
    let mut http = HttpWire::new(wire);
    while !link.shack_has_ended() {
        let head = match http.head() {
            Ok(head) => head,
            Err(NoHead::Ended) => return,
            Err(NoHead::Malformed(status)) => {
                let answer = Response::empty(status).bytes(false, true);
                if http.wire.write(&answer).is_ok() {
                    http.wire.close();
                }
                return;
            }
        };
        if link.shack_has_ended() {
            return;
        }
        let (response, body_read) = match outcome(&head, &mut http, link) {
            Outcome::Ends => return,
            Outcome::Opens(key) => match SocketPlace::take(&link.sockets) {
                Some(_place) => {
                    let Some(to_tell) = ToTell::take(link) else {
                        return;
                    };
                    let browser_page = link.last_socket.fetch_add(1, Ordering::SeqCst) + 1;
                    if http.wire.write(opened(key).as_bytes()).is_ok() {
                        page_socket::run(http, link, browser_page, to_tell);
                    }
                    return;
                }
                None => (Response::empty(503), true),
            },
            Outcome::Answer(response, body_read) => (response, body_read),
        };
        // Where a body is left unread the next request cannot be found.
        let last = !body_read || head.lists("connection", "close");
        let answer = response.bytes(head.method == "HEAD", last);
        if link.has_ended() || http.wire.write(&answer).is_err() {
            return;
        }
        if last {
            http.wire.close();
            return;
        }
    }
}

fn opened(key: String) -> String {
    let response = Response {
        status: 101,
        headers: vec![
            ("Upgrade", "websocket".to_owned()),
            ("Connection", "Upgrade".to_owned()),
            ("Sec-WebSocket-Accept", key),
            (
                "Sec-WebSocket-Protocol",
                socket_protocol::SUBPROTOCOL.to_owned(),
            ),
        ],
        body: Vec::new(),
    };
    response.head() + "\r\n"
}

fn refused(code: &'static str) -> Response {
    json(LinkAnswer::refusal(code, None))
}

fn json(answer: LinkAnswer) -> Response {
    Response::json(answer.status, answer.body())
}

fn outcome(head: &Head, http: &mut HttpWire, link: &Link) -> Outcome {
    if head.path == mcp_endpoint::PATH {
        return agent(head, http, link);
    }
    let unread = |response| Outcome::Answer(response, head.body == BodyLength::None);
    let Some(route) = Route::find(&head.path, &link.files) else {
        return unread(refused(NOT_FOUND));
    };
    let is_allowed = route.methods().split(", ").any(|name| name == head.method);
    if !is_allowed {
        return unread(Response {
            headers: vec![("Allow", route.methods().to_owned())],
            ..Response::empty(405)
        });
    }
    let mut origins = head.values("origin");
    let first_origin = origins.next();
    let one_origin = first_origin == Some(link.origin.as_bytes()) && origins.next().is_none();
    let response = match route {
        Route::Socket => {
            if !one_origin {
                return unread(Response::empty(403));
            }
            let is_plain = head.query.is_none() && head.body == BodyLength::None;
            return match websocket::accept(head).filter(|_| is_plain) {
                Some(key) => Outcome::Opens(key),
                None => unread(Response::empty(400)),
            };
        }
        Route::Act(name) => {
            if !one_origin {
                return unread(refused(FORBIDDEN_ORIGIN));
            }
            return act(head, http, name, link);
        }
        _ if first_origin.is_some() && !one_origin => refused(FORBIDDEN_ORIGIN),
        _ if head.query.is_some() || head.body != BodyLength::None => refused(INVALID_REQUEST),
        Route::Index => link.files.index(&link.seams.source_commit),
        Route::File(at) => link.files.file(at, head),
        Route::RadioList => {
            let radios = link.seams.uis.radio_list();
            let radios = Json::Array(radios.iter().map(ToJson::to_json).collect());
            json(LinkAnswer {
                status: 200,
                features: vec![("radio_list".to_owned(), radios)],
            })
        }
    };
    unread(response)
}

/// Step 3 on of an act.
fn act(head: &Head, http: &mut HttpWire, name: ActName, link: &Link) -> Outcome {
    let unread = |code| Outcome::Answer(refused(code), head.body == BodyLength::None);
    if !is_json(head.values("content-type")) || head.values("content-encoding").next().is_some() {
        return unread(UNSUPPORTED_MEDIA_TYPE);
    }
    let bytes_max = name.body_bytes_max();
    if matches!(head.body, BodyLength::Bytes(length) if length > bytes_max as u64) {
        return unread(REQUEST_TOO_LARGE);
    }
    let Body { bytes, whole } = match http.body(head, bytes_max) {
        Ok(body) => body,
        Err(NoBody::Ended) => return Outcome::Ends,
        Err(NoBody::Malformed) => return Outcome::Answer(refused(INVALID_REQUEST), false),
    };
    if bytes.len() > bytes_max {
        return Outcome::Answer(refused(REQUEST_TOO_LARGE), whole);
    }
    let invalid = || Outcome::Answer(refused(INVALID_REQUEST), whole);
    if head.query.is_some() {
        return invalid();
    }
    let name = match name {
        ActName::Station(key, name) => match decoded(&key) {
            Some(station) => ActName::Station(station, name),
            None => return invalid(),
        },
        name => name,
    };
    let Some(body) = std::str::from_utf8(&bytes).ok().and_then(Json::parse) else {
        return invalid();
    };
    drop(bytes);
    let LinkSeams {
        uis, log_upload, ..
    } = &link.seams;
    let answer = answered(link, |answered| {
        give(uis, log_upload, name, body, answered);
    });
    match answer {
        Some(answer) => Outcome::Answer(json(answer), whole),
        None => Outcome::Ends,
    }
}

/// A request at the endpoint of the agent link ('CL-003-17').
fn agent(head: &Head, http: &mut HttpWire, link: &Link) -> Outcome {
    let body = match http.body(head, mcp_endpoint::BODY_BYTES_MAX) {
        Ok(body) => body,
        Err(NoBody::Ended) => return Outcome::Ends,
        Err(NoBody::Malformed) => return Outcome::Answer(Response::empty(400), false),
    };
    let request = AgentRequest {
        origin: link.origin.clone(),
        method: head.method.clone(),
        query: head.query.clone(),
        headers: head.headers.clone(),
        body: body.bytes,
    };
    let answer = answered(link, |answered| {
        link.seams.agent_link.request(request, answered);
    });
    match answer {
        Some(AgentAnswer {
            status,
            headers,
            body: bytes,
        }) => {
            let response = Response {
                status,
                headers,
                body: bytes,
            };
            Outcome::Answer(response, body.whole)
        }
        None => Outcome::Ends,
    }
}

/// Gives a request on and waits for its answer; `None` where the shack ended first.
fn answered<T: Send + 'static>(
    link: &Link,
    give: impl FnOnce(Box<dyn FnOnce(T) + Send>),
) -> Option<T> {
    let (sender, receiver) = channel();
    give(Box::new(move |answer| {
        // Once the shack has ended, nothing waits for the answer.
        let _ = sender.send(answer);
    }));
    loop {
        match receiver.recv_timeout(END_LOOK_INTERVAL) {
            Ok(answer) => return Some(answer),
            Err(RecvTimeoutError::Timeout) if !link.has_ended() => {}
            Err(_) => return None,
        }
    }
}

/// A segment of a path without its percent-encoding (RFC 3986 section 2.1); `None` where it is not
/// percent-encoded UTF-8.
fn decoded(segment: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(segment.len());
    let mut rest = segment.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let digits = rest.get(..2)?;
        if !digits.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let digits = std::str::from_utf8(digits).ok()?;
        bytes.push(u8::from_str_radix(digits, 16).ok()?);
        rest = &rest[2..];
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests;
