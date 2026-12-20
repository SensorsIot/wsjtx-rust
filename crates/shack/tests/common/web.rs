//! The far end of the operator link: an HTTP/1.1 client and a WebSocket client (RFC 9112, RFC
//! 6455), written for the tests, so that the product's HTTP is judged by another.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::json::Json;
use super::{HANGS, SILENCE};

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
pub struct Socket {
    stream: Arc<Mutex<TcpStream>>,
    arrived: Receiver<Arrived>,
    answers_pings: Arc<AtomicBool>,
}

impl Socket {
    /// Opens a socket; else the answer that refuses it.
    #[track_caller]
    pub fn open(address: &str, request: &Request) -> Result<Self, Answer> {
        let (stream, waiting) = upgrade(address, request)?;
        let answers_pings = Arc::new(AtomicBool::new(true));
        let (give, arrived) = channel();
        let mut from = stream.try_clone().expect("the reading end");
        from.set_read_timeout(None).expect("no time limit");
        let stream = Arc::new(Mutex::new(stream));
        let (to, pongs) = (stream.clone(), answers_pings.clone());
        thread::spawn(move || {
            let mut incoming = Incoming::new(waiting);
            loop {
                let frame = match read_frame(&mut from, &mut incoming) {
                    Some((PING, payload)) => {
                        if pongs.load(Ordering::SeqCst) {
                            // A connection that has ended takes none; the next read tells it.
                            let _ =
                                write_frame(&mut to.lock().expect("the socket"), PONG, &payload);
                        }
                        Arrived::Ping
                    }
                    Some((TEXT, payload)) => {
                        Arrived::Text(String::from_utf8(payload).expect("UTF-8"))
                    }
                    Some((CLOSE, payload)) => Arrived::Close(
                        payload
                            .get(..2)
                            .map(|code| u16::from_be_bytes([code[0], code[1]])),
                    ),
                    Some((PONG, _)) => continue,
                    Some(_) => Arrived::Binary,
                    None => Arrived::Ended,
                };
                let last = frame == Arrived::Ended;
                if give.send(frame).is_err() || last {
                    return;
                }
            }
        });
        Ok(Socket {
            stream,
            arrived,
            answers_pings,
        })
    }

    /// From now on a ping gets no answer, or gets one again.
    pub fn answer_pings(&self, answered: bool) {
        self.answers_pings.store(answered, Ordering::SeqCst);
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
        write_frame(
            &mut self.stream.lock().expect("the socket"),
            opcode,
            payload,
        )
        .expect("the message goes out");
    }

    /// The next that comes.
    #[track_caller]
    pub fn next(&self) -> Arrived {
        self.arrived.recv_timeout(HANGS).expect("something comes")
    }

    /// The next that comes within SILENCE.
    pub fn next_soon(&self) -> Option<Arrived> {
        match self.arrived.recv_timeout(SILENCE) {
            Ok(arrived) => Some(arrived),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Arrived::Ended),
        }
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

    /// Every message that comes until none comes for SILENCE.
    #[track_caller]
    pub fn messages_until_silence(&self) -> Vec<Json> {
        let mut messages = Vec::new();
        while let Some(arrived) = self.next_soon() {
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
        if let Ok(stream) = self.stream.lock() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

/// A socket whose BrowserPage takes nothing: it is open, and nothing of it is read.
pub struct StuckSocket(TcpStream);

impl StuckSocket {
    #[track_caller]
    pub fn open(address: &str, request: &Request) -> Self {
        let (stream, _) = upgrade(address, request).expect("the socket opens");
        StuckSocket(stream)
    }

    #[track_caller]
    pub fn send(&mut self, text: &str) {
        write_frame(&mut self.0, TEXT, text.as_bytes()).expect("the message goes out");
    }

    /// Whether the far end has closed the connection: a write into it fails.
    pub fn ended(&mut self) -> bool {
        // A pong nobody asked for is allowed and answered by nothing (RFC 6455 section 5.5.3).
        write_frame(&mut self.0, PONG, &[]).is_err()
    }

    /// Takes all that still comes, and tells whether a close message is among it.
    pub fn drains_to_a_close_message(mut self) -> bool {
        let mut incoming = Incoming::new(Vec::new());
        while let Some((opcode, _)) = read_frame(&mut self.0, &mut incoming) {
            if opcode == CLOSE {
                return true;
            }
        }
        false
    }
}

#[track_caller]
fn upgrade(address: &str, request: &Request) -> Result<(TcpStream, Vec<u8>), Answer> {
    let stream = connect(address);
    let wire = stream.try_clone().expect("the same connection");
    let mut http = Connection::over(Box::new(wire), address);
    let answer = http.ask(request);
    if answer.status != 101 {
        return Err(answer);
    }
    assert_eq!(answer.one("Sec-WebSocket-Accept"), ACCEPT);
    Ok((stream, http.waiting))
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

/// A link of `bits_per_second` each way and `delay` on each way, to `address`: what two
/// BrowserPages share. Returns the address to connect to.
pub fn thin_link(address: &str, bits_per_second: i64, delay: Duration) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let own = listener.local_addr().expect("its address").to_string();
    let to = address.to_string();
    let ways = [0, 1].map(|_| Arc::new(Mutex::new(std::time::Instant::now())));
    thread::spawn(move || {
        for near in listener.incoming() {
            let (near, far) = (near.expect("a connection"), connect(&to));
            far.set_read_timeout(None).expect("no time limit");
            let pairs = [
                (
                    near.try_clone().expect("near"),
                    far.try_clone().expect("far"),
                ),
                (far, near),
            ];
            for ((from, into), way) in pairs.into_iter().zip(&ways) {
                carry(from, into, way.clone(), bits_per_second, delay);
            }
        }
    });
    own
}

/// Carries one way of a connection: each piece waits for the way to be free, takes its time and
/// comes `delay` later.
fn carry(
    mut from: TcpStream,
    mut into: TcpStream,
    way: Arc<Mutex<std::time::Instant>>,
    bits_per_second: i64,
    delay: Duration,
) {
    let (give, take) = channel::<(std::time::Instant, Vec<u8>)>();
    thread::spawn(move || {
        let mut bytes = [0; 256];
        while let Ok(count @ 1..) = from.read(&mut bytes) {
            let takes = Duration::from_secs_f64(count as f64 * 8.0 / bits_per_second as f64);
            let sent = {
                let mut free = way.lock().expect("the way");
                *free = (*free).max(std::time::Instant::now()) + takes;
                *free
            };
            thread::sleep(sent.saturating_duration_since(std::time::Instant::now()));
            if give.send((sent + delay, bytes[..count].to_vec())).is_err() {
                return;
            }
        }
    });
    thread::spawn(move || {
        for (at, bytes) in take {
            thread::sleep(at.saturating_duration_since(std::time::Instant::now()));
            if into.write_all(&bytes).is_err() {
                break;
            }
        }
        let _ = into.shutdown(Shutdown::Both);
    });
}
