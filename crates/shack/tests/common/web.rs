//! The far end of the operator link: an HTTP/1.1 client and a WebSocket client (RFC 9112, RFC
//! 6455), written for the tests, so that the product's HTTP is judged by another.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::thread;
use std::time::Duration;

use super::json::Json;
use super::{HangGuard, HANGS};

/// What an HTTP connection reads from and writes to.
pub trait Wire: Read + Write + Send {}
impl<T: Read + Write + Send> Wire for T {}

/// A request, sent as it stands here: nothing is added but Host and the length of the body.
#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub target: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn new(method: &str, target: &str) -> Self {
        Request {
            method: method.into(),
            target: target.into(),
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    pub fn get(target: &str) -> Self {
        Self::new("GET", target)
    }

    /// The POST of an act as the BrowserPage gives it.
    pub fn post(origin: &str, target: &str, body: impl Into<Vec<u8>>) -> Self {
        Self::new("POST", target)
            .with("Origin", origin)
            .with("Content-Type", "application/json")
            .body(body)
    }

    /// With one more header; a name may come more than once.
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// With every header of this name left out.
    pub fn without(mut self, name: &str) -> Self {
        self.headers.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        self
    }

    /// With this one header of the name in place of the others.
    pub fn instead(self, name: &str, value: &str) -> Self {
        self.without(name).with(name, value)
    }

    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    fn bytes(&self, host: &str) -> Vec<u8> {
        let mut head = format!(
            "{} {} HTTP/1.1\r\nHost: {host}\r\n",
            self.method, self.target
        );
        for (name, value) in &self.headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        if !self.body.is_empty() || self.method == "POST" {
            head.push_str(&format!("Content-Length: {}\r\n", self.body.len()));
        }
        head.push_str("\r\n");
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(&self.body);
        bytes
    }
}

/// An HTTP answer. Its body is without the chunks of its transfer, and as it is coded.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    /// Every value of the header of this name.
    pub fn all(&self, name: &str) -> Vec<&str> {
        let same = self
            .headers
            .iter()
            .filter(|(n, _)| n.eq_ignore_ascii_case(name));
        same.map(|(_, value)| value.as_str()).collect()
    }

    /// The value of the header of this name, where there is exactly one.
    #[track_caller]
    pub fn one(&self, name: &str) -> &str {
        let all = self.all(name);
        assert_eq!(all.len(), 1, "one {name}: {self:?}");
        all[0]
    }

    #[track_caller]
    pub fn text(&self) -> &str {
        std::str::from_utf8(&self.body).expect("a text body")
    }

    #[track_caller]
    pub fn json(&self) -> Json {
        Json::read(self.text())
    }
}

/// An HTTP connection, for several requests one after the other.
pub struct Connection {
    wire: Box<dyn Wire>,
    host: String,
    waiting: Vec<u8>,
    /// How many bytes have come over it.
    came: u64,
}

impl Connection {
    /// A connection to `host:port`.
    #[track_caller]
    pub fn open(address: &str) -> Self {
        Self::over(Box::new(connect(address)), address)
    }

    /// A connection over this wire, such as TLS.
    pub fn over(wire: Box<dyn Wire>, host: &str) -> Self {
        Connection {
            wire,
            host: host.into(),
            waiting: Vec::new(),
            came: 0,
        }
    }

    pub fn send(&mut self, request: &Request) -> io::Result<()> {
        self.wire.write_all(&request.bytes(&self.host))?;
        self.wire.flush()
    }

    /// The answer to the request sent last; None where the connection ends before its first byte.
    pub fn answer(&mut self, method: &str) -> io::Result<Option<Answer>> {
        let end = loop {
            if let Some(at) = find(&self.waiting, b"\r\n\r\n") {
                break at;
            }
            if self.more()? == 0 {
                if self.waiting.is_empty() {
                    return Ok(None);
                }
                return Err(cut("the head"));
            }
        };
        let head = String::from_utf8(self.take(end + 4)).expect("a head of text");
        let mut lines = head.trim_end().split("\r\n");
        let line = lines.next().expect("a status line");
        let status = line
            .strip_prefix("HTTP/1.1 ")
            .and_then(|rest| rest.get(..3)?.parse().ok())
            .unwrap_or_else(|| panic!("no HTTP/1.1 status line: {line}"));
        let headers = lines
            .map(|line| {
                let (name, value) = line.split_once(':').expect("a header");
                (name.to_string(), value.trim().to_string())
            })
            .collect();
        let mut answer = Answer {
            status,
            headers,
            body: Vec::new(),
        };
        let without_body = method == "HEAD" || matches!(status, 101 | 204 | 304);
        if !without_body {
            answer.body = self.body_of(&answer)?;
        }
        Ok(Some(answer))
    }

    fn body_of(&mut self, answer: &Answer) -> io::Result<Vec<u8>> {
        if answer
            .all("Transfer-Encoding")
            .iter()
            .any(|v| v.eq_ignore_ascii_case("chunked"))
        {
            let mut body = Vec::new();
            loop {
                let line = self.line()?;
                let size = line.split(';').next().expect("a size").trim();
                let size = usize::from_str_radix(size, 16).expect("the size of a chunk");
                self.fill(size)?;
                body.extend(self.take(size));
                if size == 0 {
                    while !self.line()?.is_empty() {}
                    return Ok(body);
                }
                assert_eq!(self.line()?, "", "the end of a chunk");
            }
        }
        if let [length] = answer.all("Content-Length")[..] {
            let length = length.parse().expect("a length");
            self.fill(length)?;
            return Ok(self.take(length));
        }
        while self.more()? > 0 {}
        Ok(std::mem::take(&mut self.waiting))
    }

    fn line(&mut self) -> io::Result<String> {
        loop {
            if let Some(at) = find(&self.waiting, b"\r\n") {
                let line = self.take(at + 2);
                return Ok(String::from_utf8_lossy(&line[..at]).into_owned());
            }
            if self.more()? == 0 {
                return Err(cut("a line"));
            }
        }
    }

    fn fill(&mut self, length: usize) -> io::Result<()> {
        while self.waiting.len() < length {
            if self.more()? == 0 {
                return Err(cut("the body"));
            }
        }
        Ok(())
    }

    fn take(&mut self, length: usize) -> Vec<u8> {
        let rest = self.waiting.split_off(length);
        std::mem::replace(&mut self.waiting, rest)
    }

    /// Reads what there is; 0 at the end of the connection.
    fn more(&mut self) -> io::Result<usize> {
        let mut bytes = [0; 16_384];
        let count = self.wire.read(&mut bytes)?;
        self.waiting.extend_from_slice(&bytes[..count]);
        self.came += count as u64;
        Ok(count)
    }

    /// One request and its answer.
    #[track_caller]
    pub fn ask(&mut self, request: &Request) -> Answer {
        self.send(request).expect("the request goes out");
        self.answer(&request.method)
            .expect("an answer")
            .expect("an answer before the connection ends")
    }
}

fn cut(what: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::UnexpectedEof,
        format!("the connection ends within {what}"),
    )
}

fn find(bytes: &[u8], part: &[u8]) -> Option<usize> {
    bytes.windows(part.len()).position(|w| w == part)
}

/// A TCP connection to `host:port` that gives up after HANGS without a byte.
#[track_caller]
pub fn connect(address: &str) -> TcpStream {
    let stream = TcpStream::connect(address).unwrap_or_else(|e| panic!("{address}: {e}"));
    stream.set_read_timeout(Some(HANGS)).expect("a time limit");
    stream.set_nodelay(true).expect("no delay");
    stream
}

/// One request over a connection of its own.
#[track_caller]
pub fn ask(address: &str, request: &Request) -> Answer {
    Connection::open(address).ask(request)
}

// ---------------------------------------------------------------------------------------------
// WebSocket.

/// The opcodes of RFC 6455.
const TEXT: u8 = 1;
const BINARY: u8 = 2;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

/// What comes over a socket.
#[derive(Debug, Clone, PartialEq)]
pub enum Arrived {
    Text(String),
    Binary,
    Ping,
    /// A close message, with its code.
    Close(Option<u16>),
    /// The connection has ended.
    Ended,
}

/// The GET that opens a socket, as the BrowserPage's browser sends it.
pub fn opening(origin: &str, path: &str, subprotocol: &str) -> Request {
    Request::get(path)
        .with("Origin", origin)
        .with("Connection", "Upgrade")
        .with("Upgrade", "websocket")
        .with("Sec-WebSocket-Version", "13")
        .with("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ==")
        .with("Sec-WebSocket-Protocol", subprotocol)
}

/// Sec-WebSocket-Accept of the key of `opening` (RFC 6455 section 1.3).
pub const ACCEPT: &str = "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=";

/// The socket of a BrowserPage.
pub struct Socket(Arc<PageEnd>);

/// The page's end of a socket: its connection and what has arrived over it.
struct PageEnd {
    stream: Mutex<TcpStream>,
    answers_pings: AtomicBool,
    pings: AtomicU64,
    worked_off: AtomicU64,
    inbox: Mutex<Inbox>,
    came: Condvar,
}

#[derive(Default)]
struct Inbox {
    waiting: VecDeque<Arrived>,
    /// How many have arrived so far; a pong is none of them.
    count: u64,
    /// The last of the test's own pings that was answered, and `count` at its pong.
    answered: Option<(u64, u64)>,
    ended: bool,
}

impl PageEnd {
    /// Takes in what one frame gives; false at the end of the connection.
    fn take(&self, frame: Option<(u8, Vec<u8>)>) -> bool {
        let arrived = match frame {
            Some((PONG, payload)) => {
                // A pong to no ping of ours says nothing.
                if let Ok(ping) = payload.try_into().map(u64::from_be_bytes) {
                    let mut inbox = self.inbox.lock().expect("the inbox");
                    inbox.answered = Some((ping, inbox.count));
                    self.came.notify_all();
                }
                return true;
            }
            Some((PING, payload)) => {
                // Answered before it is given on, so that a ping of the test's own goes out after.
                if self.answers_pings.load(Ordering::SeqCst) {
                    // A connection that has ended takes none; the next read tells it.
                    let _ = self.write(PONG, &payload);
                }
                Arrived::Ping
            }
            Some((TEXT, payload)) => Arrived::Text(String::from_utf8(payload).expect("UTF-8")),
            Some((CLOSE, payload)) => Arrived::Close(
                payload
                    .get(..2)
                    .map(|code| u16::from_be_bytes([code[0], code[1]])),
            ),
            Some(_) => Arrived::Binary,
            None => Arrived::Ended,
        };
        let goes_on = arrived != Arrived::Ended;
        let mut inbox = self.inbox.lock().expect("the inbox");
        inbox.ended = !goes_on;
        inbox.count += 1;
        inbox.waiting.push_back(arrived);
        self.came.notify_all();
        goes_on
    }

    fn write(&self, opcode: u8, payload: &[u8]) -> io::Result<()> {
        write_frame(
            &mut self.stream.lock().expect("the socket"),
            opcode,
            payload,
        )
    }

    /// The inbox as soon as `waits` is false for it, or once a HangGuard of HANGS is over.
    fn wait_while(&self, waits: impl Fn(&Inbox) -> bool) -> MutexGuard<'_, Inbox> {
        let mut guard = HangGuard::new(HANGS);
        let mut inbox = self.inbox.lock().expect("the inbox");
        while waits(&inbox) && !guard.is_over() {
            let waited = self.came.wait_timeout(inbox, Duration::from_millis(20));
            inbox = waited.expect("the inbox").0;
        }
        inbox
    }

    /// Sends a ping and waits for its pong: how many had arrived by then, or None once the
    /// connection has ended.
    #[track_caller]
    fn round_trip(&self) -> Option<u64> {
        let ping = self.pings.fetch_add(1, Ordering::SeqCst) + 1;
        // A connection that has ended takes none; its end arrives.
        let _ = self.write(PING, &ping.to_be_bytes());
        let answered = |inbox: &Inbox| inbox.answered.filter(|(of, _)| *of == ping);
        let inbox = self.wait_while(|i| !i.ended && answered(i).is_none());
        let count = answered(&inbox).map(|(_, count)| count);
        assert!(count.is_some() || inbox.ended, "the ping is answered");
        count.filter(|_| !inbox.ended)
    }

    /// Waits until the link has worked off all it was given before the call and what it sent has
    /// arrived, or the connection has ended.
    ///
    /// The link answers a ping before it sends more, sends all that is due at the time on the
    /// clock, and only then takes in the changes it was given. So what was given before a ping is
    /// taken in after its pong at the latest and arrives before the pong of the ping after the
    /// next; a round trip that brings something may leave more, and the count begins anew.
    #[track_caller]
    fn settle(&self) {
        let (mut before, mut quiet) = (None, 0);
        while quiet < 2 {
            let Some(count) = self.round_trip() else {
                return;
            };
            quiet = if before == Some(count) { quiet + 1 } else { 0 };
            before = Some(count);
        }
    }
}

/// A socket to settle whoever holds it; nothing happens once it is gone.
pub struct Settling(Weak<PageEnd>);

impl Settling {
    /// `Socket::settle`.
    #[track_caller]
    pub fn settle(&self) {
        if let Some(end) = self.0.upgrade() {
            end.settle();
        }
    }
}

impl Socket {
    /// Opens a socket; else the answer that refuses it.
    #[track_caller]
    pub fn open(address: &str, request: &Request) -> Result<Self, Answer> {
        Ok(Self::over(upgrade(address, request, |_| ())?))
    }

    /// Opens a socket over a link that carries only while the test runs it: `run` is called until
    /// the answer has come.
    #[track_caller]
    pub fn open_while(address: &str, request: &Request, mut run: impl FnMut()) -> Self {
        let opened = upgrade(address, request, |stream| {
            while !head_has_come(stream) {
                run();
            }
        });
        Self::over(opened.expect("the socket opens"))
    }

    fn over((stream, waiting, came): (TcpStream, Vec<u8>, u64)) -> Self {
        let from = stream.try_clone().expect("the reading end");
        from.set_read_timeout(None).expect("no time limit");
        let end = Arc::new(PageEnd {
            stream: Mutex::new(stream),
            answers_pings: AtomicBool::new(true),
            pings: AtomicU64::new(0),
            worked_off: AtomicU64::new(0),
            inbox: Mutex::default(),
            came: Condvar::new(),
        });
        let page = end.clone();
        thread::spawn(move || {
            let mut from = Reading {
                stream: from,
                came,
                page: page.clone(),
            };
            let mut incoming = Incoming::new(waiting);
            while page.take(read_frame(&mut from, &mut incoming)) {}
        });
        Socket(end)
    }

    /// How many bytes of its connection the page has worked off, the answer that opened it among
    /// them: what they bring has arrived, and the pings among them are answered.
    pub fn worked_off(&self) -> u64 {
        self.0.worked_off.load(Ordering::SeqCst)
    }

    /// Everything that has arrived so far.
    pub fn arrived(&self) -> Vec<Arrived> {
        let mut inbox = self.0.inbox.lock().expect("the inbox");
        inbox.waiting.drain(..).collect()
    }

    /// From now on a ping gets no answer, or gets one again.
    pub fn answer_pings(&self, answered: bool) {
        self.0.answers_pings.store(answered, Ordering::SeqCst);
    }

    /// Waits until the link has worked off all it was given and what it sent has arrived: at the
    /// time on the clock nothing more comes. What has arrived stays for the reads after it.
    #[track_caller]
    pub fn settle(&self) {
        self.0.settle();
    }

    /// The same for another holder.
    pub fn settling(&self) -> Settling {
        Settling(Arc::downgrade(&self.0))
    }

    #[track_caller]
    pub fn send(&self, text: &str) {
        self.frame(TEXT, text.as_bytes());
    }

    #[track_caller]
    pub fn send_binary(&self, bytes: &[u8]) {
        self.frame(BINARY, bytes);
    }

    #[track_caller]
    fn frame(&self, opcode: u8, payload: &[u8]) {
        let sent = self.0.write(opcode, payload);
        sent.expect("the message goes out");
    }

    /// The next that comes; Ended again and again once the connection has ended.
    #[track_caller]
    pub fn next(&self) -> Arrived {
        let mut inbox = self.0.wait_while(|i| i.waiting.is_empty() && !i.ended);
        let next = inbox.waiting.pop_front();
        assert!(next.is_some() || inbox.ended, "something comes");
        next.unwrap_or(Arrived::Ended)
    }

    /// Everything that comes at the time on the clock, once the link has settled.
    #[track_caller]
    pub fn arrived_settled(&self) -> Vec<Arrived> {
        self.settle();
        self.arrived()
    }

    /// The next text message, as JSON; the pings before it are passed over.
    #[track_caller]
    pub fn message(&self) -> Json {
        loop {
            match self.next() {
                Arrived::Text(text) => return Json::read(&text),
                Arrived::Ping => {}
                other => panic!("no message: {other:?}"),
            }
        }
    }

    /// The next message of this type, and those before it are passed over.
    #[track_caller]
    pub fn message_of(&self, kind: &str) -> Json {
        loop {
            let mut message = self.message();
            if *message.at(&["type"]) == Json::text(kind) {
                return message;
            }
        }
    }

    /// Every message that comes at the time on the clock, once the link has settled; the socket is
    /// still open.
    #[track_caller]
    pub fn messages_settled(&self) -> Vec<Json> {
        let mut messages = Vec::new();
        for arrived in self.arrived_settled() {
            match arrived {
                Arrived::Text(text) => messages.push(Json::read(&text)),
                Arrived::Ping => {}
                other => panic!("the socket stays open: {other:?}"),
            }
        }
        messages
    }

    /// How the socket ends: the code of its close message, or None without one.
    #[track_caller]
    pub fn end(&self) -> Option<u16> {
        loop {
            match self.next() {
                Arrived::Close(code) => return Some(code.unwrap_or(1005)),
                Arrived::Ended => return None,
                _ => {}
            }
        }
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        if let Ok(stream) = self.0.stream.lock() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

/// A socket whose BrowserPage takes nothing by itself: it is open, and nothing of it is read but by
/// `send_taken`, `take_some` and `message_of`.
pub struct StuckSocket(TcpStream, Incoming);

impl StuckSocket {
    #[track_caller]
    pub fn open(address: &str, request: &Request) -> Self {
        let (stream, waiting, _) = upgrade(address, request, |_| ()).expect("the socket opens");
        StuckSocket(stream, Incoming::new(waiting))
    }

    /// Sends a message and returns once the link has taken it: it reads until the pong of a ping
    /// sent after it, and nothing from then on.
    #[track_caller]
    pub fn send_taken(&mut self, text: &str) {
        write_frame(&mut self.0, TEXT, text.as_bytes()).expect("the message goes out");
        write_frame(&mut self.0, PING, b"taken").expect("the ping goes out");
        loop {
            let frame = read_frame(&mut self.0, &mut self.1).expect("the socket stays open");
            if frame == (PONG, b"taken".to_vec()) {
                return;
            }
        }
    }

    /// Sends a message and reads nothing.
    #[track_caller]
    pub fn send(&mut self, text: &str) {
        write_frame(&mut self.0, TEXT, text.as_bytes()).expect("the message goes out");
    }

    /// Takes this many bytes more off the connection, and leaves the rest where it is.
    #[track_caller]
    pub fn take_some(&mut self, count: usize) {
        let mut bytes = vec![0; count];
        self.0.read_exact(&mut bytes).expect("so much more comes");
        self.1.waiting.extend(bytes);
    }

    /// Takes all that comes up to the next message of this type and answers each ping before it.
    #[track_caller]
    pub fn message_of(&mut self, kind: &str) -> Json {
        loop {
            let frame = read_frame(&mut self.0, &mut self.1).expect("the socket stays open");
            match frame {
                (PING, payload) => {
                    write_frame(&mut self.0, PONG, &payload).expect("the pong goes out");
                }
                (TEXT, payload) => {
                    let mut message = Json::read(&String::from_utf8(payload).expect("UTF-8"));
                    if *message.at(&["type"]) == Json::text(kind) {
                        return message;
                    }
                }
                (PONG, _) => {}
                (opcode, _) => panic!("no message: opcode {opcode}"),
            }
        }
    }

    /// Whether the far end has closed the connection: a write into it fails.
    pub fn ended(&mut self) -> bool {
        // A pong nobody asked for is allowed and answered by nothing (RFC 6455 section 5.5.3).
        write_frame(&mut self.0, PONG, &[]).is_err()
    }

    /// Takes all that still comes, and tells whether a close message is among it.
    pub fn drains_to_a_close_message(mut self) -> bool {
        while let Some((opcode, _)) = read_frame(&mut self.0, &mut self.1) {
            if opcode == CLOSE {
                return true;
            }
        }
        false
    }
}

/// The connection of a socket that has opened, what of it is read already, and how many bytes were
/// read so far. `wait` runs before the answer is read.
#[track_caller]
fn upgrade(
    address: &str,
    request: &Request,
    wait: impl FnOnce(&TcpStream),
) -> Result<(TcpStream, Vec<u8>, u64), Answer> {
    let stream = connect(address);
    let wire = stream.try_clone().expect("the same connection");
    let mut http = Connection::over(Box::new(wire), address);
    http.send(request).expect("the request goes out");
    wait(&stream);
    let answer = http.answer(&request.method).expect("an answer");
    let answer = answer.expect("an answer before the connection ends");
    if answer.status != 101 {
        return Err(answer);
    }
    assert_eq!(answer.one("Sec-WebSocket-Accept"), ACCEPT);
    Ok((stream, http.waiting, http.came))
}

/// Whether a whole head of an answer, or the end, has come; nothing of it is taken.
fn head_has_come(stream: &TcpStream) -> bool {
    let mut bytes = [0; 4096];
    match without_wait(stream, |stream| stream.peek(&mut bytes)) {
        Ok(count) => count == 0 || find(&bytes[..count], b"\r\n\r\n").is_some(),
        Err(e) => e.kind() != io::ErrorKind::WouldBlock,
    }
}

/// The reading end of a page. It tells the page how much it has worked off: all it had read once
/// it reads again.
struct Reading {
    stream: TcpStream,
    came: u64,
    page: Arc<PageEnd>,
}

impl Read for Reading {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.page.worked_off.store(self.came, Ordering::SeqCst);
        let count = self.stream.read(into)?;
        self.came += count as u64;
        Ok(count)
    }
}

fn write_frame(stream: &mut TcpStream, opcode: u8, payload: &[u8]) -> io::Result<()> {
    const MASK: [u8; 4] = [0x37, 0xFA, 0x21, 0x3D];
    let mut frame = vec![0x80 | opcode];
    match payload.len() {
        length @ 0..=125 => frame.push(0x80 | length as u8),
        length @ 126..=65_535 => {
            frame.push(0x80 | 126);
            frame.extend((length as u16).to_be_bytes());
        }
        length => {
            frame.push(0x80 | 127);
            frame.extend((length as u64).to_be_bytes());
        }
    }
    frame.extend(MASK);
    frame.extend(payload.iter().zip(MASK.iter().cycle()).map(|(b, m)| b ^ m));
    stream.write_all(&frame)
}

/// What has come of a socket and is not given yet.
struct Incoming {
    waiting: Vec<u8>,
    /// The fragments of a message so far; a ping may come between two of them.
    whole: Option<(u8, Vec<u8>)>,
}

impl Incoming {
    fn new(waiting: Vec<u8>) -> Self {
        let whole = None;
        Incoming { waiting, whole }
    }
}

/// The next message with its opcode, its fragments joined; None at the end of the connection.
fn read_frame(stream: &mut impl Read, incoming: &mut Incoming) -> Option<(u8, Vec<u8>)> {
    let Incoming { waiting, whole } = incoming;
    loop {
        let head = exactly(stream, waiting, 2)?;
        assert_eq!(head[1] & 0x80, 0, "the shack masks no frame");
        let length = match head[1] & 0x7F {
            126 => {
                let bytes = exactly(stream, waiting, 2)?;
                usize::from(u16::from_be_bytes([bytes[0], bytes[1]]))
            }
            127 => {
                let bytes = exactly(stream, waiting, 8)?;
                u64::from_be_bytes(bytes.try_into().expect("8 bytes")) as usize
            }
            length => usize::from(length),
        };
        let payload = exactly(stream, waiting, length)?;
        let (last, opcode) = (head[0] & 0x80 != 0, head[0] & 0x0F);
        if opcode >= CLOSE {
            return Some((opcode, payload));
        }
        match whole {
            Some((_, joined)) => joined.extend(payload),
            None => *whole = Some((opcode, payload)),
        }
        if last {
            return whole.take();
        }
    }
}

fn exactly(stream: &mut impl Read, waiting: &mut Vec<u8>, count: usize) -> Option<Vec<u8>> {
    let mut bytes = [0; 16_384];
    while waiting.len() < count {
        match stream.read(&mut bytes) {
            Ok(0) | Err(_) => return None,
            Ok(read) => waiting.extend_from_slice(&bytes[..read]),
        }
    }
    let rest = waiting.split_off(count);
    Some(std::mem::replace(waiting, rest))
}

/// A link of `bits_per_second` each way and `delay` on each way, to `to`: what two BrowserPages
/// share. It has no thread and reads no clock: it carries what is due whenever the test runs it, by
/// the time the test gives, so how long the PC takes changes neither its rate nor its delay.
pub struct ThinLink {
    listener: TcpListener,
    to: String,
    /// To the shack, and to the pages.
    ways: [Way; 2],
    ran_at_ms: Option<i64>,
}

/// One way of the link, which its connections share. Its times are in microseconds.
struct Way {
    bits_per_second: i64,
    delay: i64,
    /// When all it has begun to send is sent.
    free: i64,
    pieces_sent: u64,
    carried: Vec<Carried>,
}

/// One way of one connection. A piece without bytes is the end of the connection.
struct Carried {
    from: TcpStream,
    into: TcpStream,
    /// What the link has taken in, each piece with the time it came.
    waiting: VecDeque<(i64, Vec<u8>)>,
    /// What is sent, each piece with the time it arrives.
    flying: VecDeque<(i64, Vec<u8>)>,
    /// The number of its piece sent last: the connections take turns.
    turn: u64,
    ended: bool,
    /// How many bytes have arrived.
    given: u64,
}

impl ThinLink {
    /// The most the time may go on between two runs: the link takes in as much as it sends then.
    pub const STEP_MAX_MS: i64 = 1000;

    pub fn new(to: &str, bits_per_second: i64, delay_ms: i64) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        listener.set_nonblocking(true).expect("no wait");
        let way = || Way {
            bits_per_second,
            delay: delay_ms * 1000,
            free: 0,
            pieces_sent: 0,
            carried: Vec::new(),
        };
        ThinLink {
            listener,
            to: to.into(),
            ways: [way(), way()],
            ran_at_ms: None,
        }
    }

    /// The address to connect to.
    pub fn address(&self) -> String {
        let own = self.listener.local_addr().expect("its address");
        own.to_string()
    }

    /// Does all that is due until `now_ms`; whether there was anything to do.
    #[track_caller]
    pub fn run(&mut self, now_ms: i64) -> bool {
        let passed = now_ms - self.ran_at_ms.replace(now_ms).unwrap_or(now_ms);
        assert!(
            (0..=Self::STEP_MAX_MS).contains(&passed),
            "{passed} ms since the last run"
        );
        let mut did = false;
        while let Ok((near, _)) = self.listener.accept() {
            near.set_nodelay(true).expect("no delay");
            let far = connect(&self.to);
            let clone = |stream: &TcpStream| stream.try_clone().expect("the same connection");
            let [to_shack, to_pages] = &mut self.ways;
            to_shack
                .carried
                .push(Carried::new(clone(&near), clone(&far)));
            to_pages.carried.push(Carried::new(far, near));
            did = true;
        }
        for way in &mut self.ways {
            did |= way.run(now_ms * 1000);
        }
        did
    }

    /// How many pieces are on the link.
    pub fn carries(&self) -> usize {
        let carried = self.ways.iter().flat_map(|way| &way.carried);
        carried.map(|c| c.waiting.len() + c.flying.len()).sum()
    }

    /// How many bytes have arrived at the page of this connection, counted from 0 in the order they
    /// were opened.
    pub fn given_to_page(&self, connection: usize) -> u64 {
        self.ways[1].carried[connection].given
    }

    /// Whether the shack has ended one of the connections.
    pub fn shack_ended_one(&self) -> bool {
        self.ways[1].carried.iter().any(|c| c.ended)
    }
}

impl Way {
    fn run(&mut self, now: i64) -> bool {
        let bytes_max = (self.bits_per_second * ThinLink::STEP_MAX_MS / 8000) as usize;
        let mut did = false;
        loop {
            let mut did_now = false;
            for carried in &mut self.carried {
                did_now |= carried.take_in(now, bytes_max);
            }
            while self.send_one(now) {
                did_now = true;
            }
            for carried in &mut self.carried {
                did_now |= carried.arrive(now);
            }
            if !did_now {
                return did;
            }
            did = true;
        }
    }

    /// Sends the next piece, where its sending has begun by now: it waits for the way to be free
    /// and takes its time.
    fn send_one(&mut self, now: i64) -> bool {
        let came = |c: &Carried| c.waiting.front().map(|(came, _)| *came);
        let Some(first) = self.carried.iter().filter_map(came).min() else {
            return false;
        };
        let begins = first.max(self.free);
        if begins > now {
            return false;
        }
        let waits = |c: &&mut Carried| came(c).is_some_and(|came| came <= begins);
        let next = self.carried.iter_mut().filter(waits);
        let next = next.min_by_key(|c| c.turn).expect("the first at least");
        let (_, piece) = next.waiting.pop_front().expect("a piece");
        self.free = begins + piece.len() as i64 * 8_000_000 / self.bits_per_second;
        self.pieces_sent += 1;
        next.turn = self.pieces_sent;
        next.flying.push_back((self.free + self.delay, piece));
        true
    }
}

impl Carried {
    fn new(from: TcpStream, into: TcpStream) -> Self {
        Carried {
            from,
            into,
            waiting: VecDeque::new(),
            flying: VecDeque::new(),
            turn: 0,
            ended: false,
            given: 0,
        }
    }

    /// Takes in what has come, up to `bytes_max` waiting; the rest stays with its sender.
    fn take_in(&mut self, now: i64, bytes_max: usize) -> bool {
        let mut did = false;
        let mut waiting: usize = self.waiting.iter().map(|(_, piece)| piece.len()).sum();
        let mut bytes = [0; 256];
        while !self.ended && waiting < bytes_max {
            let count = match without_wait(&self.from, |mut from| from.read(&mut bytes)) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Ok(count) => count,
                Err(_) => 0,
            };
            self.ended = count == 0;
            self.waiting.push_back((now, bytes[..count].to_vec()));
            waiting += count;
            did = true;
        }
        did
    }

    /// Gives on what has arrived by now.
    fn arrive(&mut self, now: i64) -> bool {
        let mut did = false;
        while self.flying.front().is_some_and(|(at, _)| *at <= now) {
            let (_, piece) = self.flying.pop_front().expect("a piece");
            // An end that has closed takes nothing; its own way tells it.
            let taken = self.into.write_all(&piece).is_ok();
            if piece.is_empty() {
                let _ = self.into.shutdown(Shutdown::Both);
            } else if taken {
                self.given += piece.len() as u64;
            }
            did = true;
        }
        did
    }
}

/// One look at a connection that does not wait for its far end.
fn without_wait<T>(
    stream: &TcpStream,
    look: impl FnOnce(&TcpStream) -> io::Result<T>,
) -> io::Result<T> {
    stream.set_nonblocking(true).expect("no wait");
    let looked = look(stream);
    stream.set_nonblocking(false).expect("a wait again");
    looked
}
