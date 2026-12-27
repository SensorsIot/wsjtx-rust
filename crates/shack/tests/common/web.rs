//! The far end of the operator link: an HTTP/1.1 client and a WebSocket client (RFC 9112, RFC
//! 6455), written for the tests, so that the product's HTTP is judged by another.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use super::json::Json;
use super::HANGS;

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

    /// With one more header; a name may come more than once.
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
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
}

/// An HTTP connection, for several requests one after the other.
pub struct Connection {
    wire: Box<dyn Wire>,
    host: String,
    waiting: Vec<u8>,
}

impl Connection {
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

// ---------------------------------------------------------------------------------------------
// WebSocket.

/// The opcodes of RFC 6455.
const TEXT: u8 = 1;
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
}

impl Socket {
    /// Opens a socket; else the answer that refuses it.
    #[track_caller]
    pub fn open(address: &str, request: &Request) -> Result<Self, Answer> {
        Ok(Self::over(upgrade(address, request)?))
    }

    fn over((stream, waiting): (TcpStream, Vec<u8>)) -> Self {
        let mut from = stream.try_clone().expect("the reading end");
        from.set_read_timeout(None).expect("no time limit");
        let end = Arc::new(PageEnd {
            stream: Mutex::new(stream),
            answers_pings: AtomicBool::new(true),
            pings: AtomicU64::new(0),
            inbox: Mutex::default(),
            came: Condvar::new(),
        });
        let page = end.clone();
        thread::spawn(move || {
            let mut incoming = Incoming::new(waiting);
            while page.take(read_frame(&mut from, &mut incoming)) {}
        });
        Socket(end)
    }

    /// The next that comes; Ended again and again once the connection has ended.
    #[track_caller]
    pub fn next(&self) -> Arrived {
        let inbox = self.0.inbox.lock().expect("the inbox");
        let (mut inbox, _) = self
            .0
            .came
            .wait_timeout_while(inbox, HANGS, |i| i.waiting.is_empty() && !i.ended)
            .expect("the inbox");
        let next = inbox.waiting.pop_front();
        assert!(next.is_some() || inbox.ended, "something comes");
        next.unwrap_or(Arrived::Ended)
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
}

impl Drop for Socket {
    fn drop(&mut self) {
        if let Ok(stream) = self.0.stream.lock() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

/// The connection of a socket that has opened, and what of it is read already.
#[track_caller]
fn upgrade(address: &str, request: &Request) -> Result<(TcpStream, Vec<u8>), Answer> {
    let stream = connect(address);
    let wire = stream.try_clone().expect("the same connection");
    let mut http = Connection::over(Box::new(wire), address);
    http.send(request).expect("the request goes out");
    let answer = http.answer(&request.method).expect("an answer");
    let answer = answer.expect("an answer before the connection ends");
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
