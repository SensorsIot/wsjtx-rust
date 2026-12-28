//! The far end of the operator link: a WebSocket client (RFC 6455, opened by HTTP/1.1, RFC 9112),
//! written for the tests, so that the product's HTTP is judged by another.

use std::collections::VecDeque;
<<<<<<< HEAD
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
=======
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
>>>>>>> 06ea8d6cc4bba5e218da0835f15162631ad67a3c
use std::thread;
use std::time::Duration;

use super::json::Json;
use super::{HangGuard, HANGS};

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

<<<<<<< HEAD
    fn write(&self, opcode: u8, payload: &[u8]) -> io::Result<()> {
        write_frame(
            &mut self.stream.lock().expect("the socket"),
            opcode,
            payload,
        )
    }

    /// The inbox once it no longer `waits`, or once a HangGuard of HANGS is over.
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
=======
    /// The payload of a ping is 125 bytes at most.
    fn pong(&self, payload: &[u8]) -> std::io::Result<()> {
        const MASK: [u8; 4] = [0x37, 0xFA, 0x21, 0x3D];
        let mut frame = vec![0x80 | PONG, 0x80 | payload.len() as u8];
        frame.extend(MASK);
        frame.extend(payload.iter().zip(MASK.iter().cycle()).map(|(b, m)| b ^ m));
        self.stream.lock().expect("the socket").write_all(&frame)
>>>>>>> 06ea8d6cc4bba5e218da0835f15162631ad67a3c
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

    /// The next text message, as JSON.
    #[track_caller]
<<<<<<< HEAD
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
=======
    fn message(&self) -> Json {
        let inbox = self.0.inbox.lock().expect("the inbox");
        let (mut inbox, _) = self
            .0
            .came
            .wait_timeout_while(inbox, HANGS, |i| i.waiting.is_empty() && !i.ended)
            .expect("the inbox");
        Json::read(&inbox.waiting.pop_front().expect("a message comes"))
>>>>>>> 06ea8d6cc4bba5e218da0835f15162631ad67a3c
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
