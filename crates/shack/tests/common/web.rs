//! The far end of the operator link: a WebSocket client (RFC 6455, opened by HTTP/1.1, RFC 9112),
//! written for the tests, so that the product's HTTP is judged by another.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use super::json::Json;
use super::HANGS;

/// The opcodes of RFC 6455.
const TEXT: u8 = 1;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

/// The key of the opening, and the Sec-WebSocket-Accept that answers it (RFC 6455 section 1.3).
const KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";
const ACCEPT: &str = "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=";

/// The socket of a BrowserPage.
pub struct Socket(Arc<PageEnd>);

/// The page's end of a socket: its connection and what has arrived over it.
struct PageEnd {
    stream: Mutex<TcpStream>,
    inbox: Mutex<Inbox>,
    came: Condvar,
}

#[derive(Default)]
struct Inbox {
    /// The text messages not taken yet.
    waiting: VecDeque<String>,
    ended: bool,
}

impl PageEnd {
    /// Takes in what one frame gives; false where no further text message comes.
    fn take(&self, frame: Option<(u8, Vec<u8>)>) -> bool {
        let text = match frame {
            Some((PONG, _)) => return true,
            Some((PING, payload)) => {
                // A connection that has ended takes none; the next read tells it.
                let _ = self.pong(&payload);
                return true;
            }
            Some((TEXT, payload)) => Some(String::from_utf8(payload).expect("UTF-8")),
            _ => None,
        };
        let mut inbox = self.inbox.lock().expect("the inbox");
        inbox.ended = text.is_none();
        inbox.waiting.extend(text);
        self.came.notify_all();
        !inbox.ended
    }

    /// The payload of a ping is 125 bytes at most.
    fn pong(&self, payload: &[u8]) -> std::io::Result<()> {
        const MASK: [u8; 4] = [0x37, 0xFA, 0x21, 0x3D];
        let mut frame = vec![0x80 | PONG, 0x80 | payload.len() as u8];
        frame.extend(MASK);
        frame.extend(payload.iter().zip(MASK.iter().cycle()).map(|(b, m)| b ^ m));
        self.stream.lock().expect("the socket").write_all(&frame)
    }
}

impl Socket {
    /// Opens a socket at `host:port`, as the BrowserPage's browser opens it.
    #[track_caller]
    pub fn open(address: &str, origin: &str, path: &str, subprotocol: &str) -> Self {
        let mut stream = TcpStream::connect(address).unwrap_or_else(|e| panic!("{address}: {e}"));
        stream.set_read_timeout(Some(HANGS)).expect("a time limit");
        stream.set_nodelay(true).expect("no delay");
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {address}\r\nOrigin: {origin}\r\nConnection: Upgrade\r\n\
             Upgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {KEY}\r\n\
             Sec-WebSocket-Protocol: {subprotocol}\r\n\r\n"
        );
        stream
            .write_all(request.as_bytes())
            .expect("the request goes out");
        let (head, waiting) = answer_head(&mut stream);
        assert!(head.starts_with("HTTP/1.1 101 "), "opened: {head}");
        let accept = head.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            let is_accept = name.eq_ignore_ascii_case("Sec-WebSocket-Accept");
            is_accept.then_some(value.trim())
        });
        assert_eq!(accept, Some(ACCEPT), "{head}");
        stream.set_read_timeout(None).expect("no time limit");
        Self::over(stream, waiting)
    }

    /// The socket that has opened on this connection, of which this is read already.
    fn over(stream: TcpStream, waiting: Vec<u8>) -> Self {
        let mut from = stream.try_clone().expect("the reading end");
        let end = Arc::new(PageEnd {
            stream: Mutex::new(stream),
            inbox: Mutex::default(),
            came: Condvar::new(),
        });
        let page = end.clone();
        thread::spawn(move || {
            let mut incoming = Incoming {
                waiting,
                whole: None,
            };
            while page.take(read_frame(&mut from, &mut incoming)) {}
        });
        Socket(end)
    }

    /// Closes the page, and returns once the shack has ended its side of the socket.
    #[track_caller]
    pub fn closes(self) {
        let stream = self.0.stream.lock().expect("the socket");
        let _ = stream.shutdown(Shutdown::Write);
        drop(stream);
        let inbox = self.0.inbox.lock().expect("the inbox");
        let waited = self.0.came.wait_timeout_while(inbox, HANGS, |i| !i.ended);
        let (inbox, _) = waited.expect("the inbox");
        assert!(inbox.ended, "the shack ends its side of a closed page");
    }

    /// The next text message, as JSON.
    #[track_caller]
    fn message(&self) -> Json {
        let inbox = self.0.inbox.lock().expect("the inbox");
        let (mut inbox, _) = self
            .0
            .came
            .wait_timeout_while(inbox, HANGS, |i| i.waiting.is_empty() && !i.ended)
            .expect("the inbox");
        Json::read(&inbox.waiting.pop_front().expect("a message comes"))
    }

    /// The messages up to the next one of this type, that one the last.
    #[track_caller]
    pub fn messages_to(&self, kind: &str) -> Vec<Json> {
        let mut messages = Vec::new();
        loop {
            let mut message = self.message();
            let is_it = *message.at(&["type"]) == Json::text(kind);
            messages.push(message);
            if is_it {
                return messages;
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

/// The head of the HTTP answer, and what of the connection behind it is read already.
#[track_caller]
fn answer_head(stream: &mut TcpStream) -> (String, Vec<u8>) {
    const END: &[u8] = b"\r\n\r\n";
    let mut head = Vec::new();
    let mut bytes = [0; 16_384];
    loop {
        if let Some(at) = head.windows(END.len()).position(|w| w == END) {
            let waiting = head.split_off(at + END.len());
            return (String::from_utf8(head).expect("a head of text"), waiting);
        }
        let count = stream.read(&mut bytes).expect("an answer");
        assert!(count > 0, "the connection ends within the head");
        head.extend_from_slice(&bytes[..count]);
    }
}

/// What has come of a socket and is not given yet.
struct Incoming {
    waiting: Vec<u8>,
    /// The fragments of a message so far; a ping may come between two of them.
    whole: Option<(u8, Vec<u8>)>,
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
