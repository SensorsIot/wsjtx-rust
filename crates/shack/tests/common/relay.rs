//! A relay between a browser and the operator link, as a network between them: it can cut every
//! connection, refuse the next ones, hold every byte back with nothing closed, keep what the
//! BrowserPage sends on its sockets, and give the page another build in the station.status of a
//! socket.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

#[derive(Default)]
struct Shared {
    target: Mutex<String>,
    open: Mutex<Vec<TcpStream>>,
    refuse: AtomicUsize,
    openings: AtomicUsize,
    /// The Sec-WebSocket-Protocol of each socket opened, empty where it had none.
    subprotocols: Mutex<Vec<String>>,
    /// The text messages the pages sent on their sockets, in order.
    sent: Mutex<Vec<String>>,
    /// On a socket, every `from` the shack sends is given as `to`, of the same length.
    swap: Mutex<Option<(Vec<u8>, Vec<u8>)>>,
    /// While true nothing goes on: no byte and no end of a connection, either way.
    held: Mutex<bool>,
    released: Condvar,
}

impl Shared {
    /// Does `go_on` once nothing is held; a hold begins only before or after it.
    fn pass<T>(&self, go_on: impl FnOnce() -> T) -> T {
        let held = self.held.lock().expect("the hold");
        let _passes = self
            .released
            .wait_while(held, |held| *held)
            .expect("the hold");
        go_on()
    }
}

/// The relay; it ends with the test's process.
#[derive(Clone)]
pub struct Relay(Arc<Shared>);

impl Relay {
    /// A relay on a free port of 127.0.0.1 to `target` (`host:port`).
    pub fn to(target: &str) -> (Relay, String) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = listener.local_addr().expect("its address").to_string();
        let shared = Arc::new(Shared::default());
        *shared.target.lock().expect("the target") = target.into();
        let relay = Relay(shared.clone());
        thread::spawn(move || {
            for near in listener.incoming() {
                let Ok(near) = near else { continue };
                if take_one(&shared.refuse) {
                    let _ = near.shutdown(Shutdown::Both);
                    continue;
                }
                let target = shared.target.lock().expect("the target").clone();
                let Ok(far) = TcpStream::connect(&target) else {
                    let _ = near.shutdown(Shutdown::Both);
                    continue;
                };
                carry(shared.clone(), near, far);
            }
        });
        (relay, address)
    }

    /// From now on to another target, such as a shack started anew.
    pub fn retarget(&self, target: &str) {
        *self.0.target.lock().expect("the target") = target.into();
    }

    /// Cuts every connection open now, sockets among them.
    pub fn cut_all(&self) {
        for stream in self.0.open.lock().expect("the open").drain(..) {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    /// The next `count` connections are closed as they come.
    pub fn refuse_next(&self, count: usize) {
        self.0.refuse.store(count, Ordering::SeqCst);
    }

    /// From now on every byte is held back in both directions, on the connections open now and on
    /// those taken later, and nothing closes: an end that one side closes, the other does not
    /// learn. Only `cut_all` still closes.
    pub fn hold(&self) {
        *self.0.held.lock().expect("the hold") = true;
    }

    /// What was held goes on, in its order, and all after it.
    pub fn release(&self) {
        *self.0.held.lock().expect("the hold") = false;
        self.0.released.notify_all();
    }

    /// How many sockets the pages asked for through the relay, a held one too.
    pub fn socket_openings(&self) -> usize {
        self.0.openings.load(Ordering::SeqCst)
    }

    /// The subprotocol each socket opened through the relay asked for, in order.
    pub fn subprotocols(&self) -> Vec<String> {
        self.0.subprotocols.lock().expect("the names").clone()
    }

    /// The text messages the pages have sent on their sockets.
    pub fn sent(&self) -> Vec<String> {
        self.0.sent.lock().expect("the sent").clone()
    }

    /// On every socket from now on, `from` is given to the page as `to`.
    pub fn swap_on_sockets(&self, from: &str, to: &str) {
        assert_eq!(from.len(), to.len(), "the frames keep their lengths");
        let pair = (from.as_bytes().to_vec(), to.as_bytes().to_vec());
        *self.0.swap.lock().expect("the swap") = Some(pair);
    }
}

/// Writes what the sender gives, and after it the end, each once nothing is held. What comes in is
/// read meanwhile, so that the relay sees it while it is held.
fn way_into(shared: Arc<Shared>, mut into: TcpStream) -> Sender<Vec<u8>> {
    let (give, take) = mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        for bytes in take {
            if shared.pass(|| into.write_all(&bytes)).is_err() {
                break;
            }
        }
        shared.pass(|| {
            let _ = into.shutdown(Shutdown::Both);
        });
    });
    give
}

fn carry(shared: Arc<Shared>, near: TcpStream, far: TcpStream) {
    {
        let mut open = shared.open.lock().expect("the open");
        open.push(near.try_clone().expect("near"));
        open.push(far.try_clone().expect("far"));
    }
    let is_socket = Arc::new(Mutex::new(None::<bool>));
    // The page's way: whether it opens a socket, and its messages.
    {
        let mut from = near.try_clone().expect("near");
        let into = way_into(shared.clone(), far.try_clone().expect("far"));
        let (shared, is_socket) = (shared.clone(), is_socket.clone());
        thread::spawn(move || {
            let mut seen = Vec::new();
            let mut head_done = false;
            let mut bytes = [0; 16_384];
            while let Ok(count @ 1..) = from.read(&mut bytes) {
                seen.extend_from_slice(&bytes[..count]);
                // The kind is known before the head reaches the shack, so before its answer.
                if !head_done {
                    if let Some(end) = find(&seen, b"\r\n\r\n") {
                        let as_sent = String::from_utf8_lossy(&seen[..end]).into_owned();
                        let head = as_sent.to_ascii_lowercase();
                        let socket =
                            head.starts_with("get /ws ") && head.contains("upgrade: websocket");
                        *is_socket.lock().expect("the kind") = Some(socket);
                        if socket {
                            let asked = field(&as_sent, "Sec-WebSocket-Protocol");
                            shared.subprotocols.lock().expect("the names").push(asked);
                            shared.openings.fetch_add(1, Ordering::SeqCst);
                        }
                        head_done = true;
                        seen.drain(..end + 4);
                    }
                }
                if into.send(bytes[..count].to_vec()).is_err() {
                    break;
                }
                if !head_done {
                    continue;
                }
                if *is_socket.lock().expect("the kind") == Some(true) {
                    while let Some((text, used)) = client_text(&seen) {
                        if let Some(text) = text {
                            shared.sent.lock().expect("the sent").push(text);
                        }
                        seen.drain(..used);
                    }
                } else {
                    seen.clear();
                }
            }
        });
    }
    // The shack's way. On a socket it goes in whole frames, so that a swap sees each frame whole
    // and holds back no frame that is whole.
    thread::spawn(move || {
        let mut from = far;
        let into = way_into(shared.clone(), near);
        let mut waiting: Vec<u8> = Vec::new();
        let mut head_left = true;
        let mut bytes = [0; 16_384];
        while let Ok(count @ 1..) = from.read(&mut bytes) {
            waiting.extend_from_slice(&bytes[..count]);
            let socket = *is_socket.lock().expect("the kind") == Some(true);
            let out = if socket {
                let mut whole = 0;
                if head_left {
                    if let Some(end) = find(&waiting, b"\r\n\r\n") {
                        whole = end + 4;
                        head_left = false;
                    }
                }
                if !head_left {
                    while let Some((_, used)) = client_text(&waiting[whole..]) {
                        whole += used;
                    }
                }
                let swap = shared.swap.lock().expect("the swap").clone();
                if let Some((old, new)) = swap {
                    let mut at = 0;
                    while let Some(found) = find(&waiting[at..whole], &old) {
                        let place = at + found;
                        waiting[place..place + old.len()].copy_from_slice(&new);
                        at = place + old.len();
                    }
                }
                whole
            } else {
                waiting.len()
            };
            if into.send(waiting.drain(..out).collect()).is_err() {
                break;
            }
        }
        let _ = into.send(waiting);
    });
}

/// Takes one from the count where it is above 0.
fn take_one(count: &AtomicUsize) -> bool {
    let mut now = count.load(Ordering::SeqCst);
    while now > 0 {
        match count.compare_exchange(now, now - 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return true,
            Err(other) => now = other,
        }
    }
    false
}

/// The value of this header field as it was sent, empty where the head has none.
fn field(head: &str, name: &str) -> String {
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(field, _)| field.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim().into())
        .unwrap_or_default()
}

fn find(bytes: &[u8], part: &[u8]) -> Option<usize> {
    bytes.windows(part.len()).position(|w| w == part)
}

/// The first frame of a socket, a page's unmasked: its text where it is a text frame, and its
/// length; none while it is not whole.
fn client_text(bytes: &[u8]) -> Option<(Option<String>, usize)> {
    if bytes.len() < 2 {
        return None;
    }
    let opcode = bytes[0] & 0x0F;
    let (length, mut at) = match bytes[1] & 0x7F {
        126 if bytes.len() >= 4 => (usize::from(u16::from_be_bytes([bytes[2], bytes[3]])), 4),
        127 if bytes.len() >= 10 => {
            let length = u64::from_be_bytes(bytes[2..10].try_into().expect("8 bytes"));
            (length as usize, 10)
        }
        126 | 127 => return None,
        length => (usize::from(length), 2),
    };
    let masked = bytes[1] & 0x80 != 0;
    let mask = if masked {
        let mask = bytes.get(at..at + 4)?.to_vec();
        at += 4;
        mask
    } else {
        vec![0; 4]
    };
    let payload = bytes.get(at..at + length)?;
    let payload: Vec<u8> = payload
        .iter()
        .zip(mask.iter().cycle())
        .map(|(b, m)| b ^ m)
        .collect();
    let text = (opcode == 1).then(|| String::from_utf8_lossy(&payload).into_owned());
    Some((text, at + length))
}
