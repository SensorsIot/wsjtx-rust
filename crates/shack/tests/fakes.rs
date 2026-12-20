//! The self-tests of `common`: each helper and TestFake does what the tests rely on.

mod common;

use std::io::{self, Cursor, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use common::gzip::{crc32, gunzip, unzlib};
use common::link::Setup;
use common::uis::{ranked_list, ranked_message, thin_row, TestUis};
use common::web::{self, Arrived, Connection, Request, Socket, StuckSocket};
use common::{TestClock, TestFolder, T0};
use wstx_settings::StationLetter::{A, B};
use wstx_shack::{PassedTimeMs, PassedTimeSeam, UiAct, UiChange, UisSeam};
use wstx_shacktime::{PcTimeSeam, TimeOfDayMs};
use wstx_ui::{ActAnswer, SetAuto, StationAct, StationValue};

/// A wire whose far end has already said everything; what goes out is kept.
struct Script(Cursor<Vec<u8>>, Arc<Mutex<Vec<u8>>>);

impl Read for Script {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        // In small pieces, as a network may give them.
        let few = into.len().min(7);
        self.0.read(&mut into[..few])
    }
}

impl Write for Script {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.1.lock().unwrap().write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn scripted(says: &[u8]) -> (Connection, Arc<Mutex<Vec<u8>>>) {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let script = Script(Cursor::new(says.to_vec()), sent.clone());
    (Connection::over(Box::new(script), "shack:1"), sent)
}

#[test]
fn a_request_goes_out_as_it_stands() {
    let (mut connection, sent) = scripted(b"");
    let request = Request::post("http://shack:1", "/shack/x", "{}").instead("Origin", "null");
    connection.send(&request).unwrap();
    let sent = String::from_utf8(sent.lock().unwrap().clone()).unwrap();
    assert_eq!(
        sent,
        "POST /shack/x HTTP/1.1\r\nHost: shack:1\r\nContent-Type: application/json\r\n\
         Origin: null\r\nContent-Length: 2\r\n\r\n{}"
    );
}

#[test]
fn two_answers_come_one_after_the_other_and_then_the_end() {
    let (mut connection, _) = scripted(
        b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nvary: a\r\nVary: b\r\n\r\nabcHTTP/1.1 202 \
          Accepted\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nde\r\n1\r\nf\r\n0\r\n\r\n",
    );
    let first = connection.answer("GET").unwrap().unwrap();
    assert_eq!((first.status, first.text()), (200, "abc"));
    assert_eq!(first.all("VARY"), ["a", "b"]);
    let second = connection.answer("GET").unwrap().unwrap();
    assert_eq!((second.status, second.text()), (202, "def"));
    assert_eq!(connection.answer("GET").unwrap(), None);
}

#[test]
fn an_answer_cut_off_is_an_error_and_one_to_head_has_no_body() {
    let (mut connection, _) = scripted(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nab");
    assert!(connection.answer("GET").is_err());
    let (mut connection, _) = scripted(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n");
    let answer = connection.answer("HEAD").unwrap().unwrap();
    assert_eq!(answer.body, b"");
}

/// The page's icons are PNG files, whose pixels another program wrote as zlib streams: each brings
/// its sizes and its Adler-32.
#[test]
fn a_stream_another_program_wrote_is_read() {
    let icons = wstx_ui::PAGE_FILES.iter();
    let icons: Vec<_> = icons.filter(|f| f.content_type == "image/png").collect();
    assert!(!icons.is_empty());
    for icon in icons {
        let number = |at: usize| {
            let bytes = icon.bytes[at..at + 4].try_into().unwrap();
            u32::from_be_bytes(bytes) as usize
        };
        let (width, height) = (number(16), number(20));
        let (mut at, mut stream) = (8, Vec::new());
        while at < icon.bytes.len() {
            if &icon.bytes[at + 4..at + 8] == b"IDAT" {
                stream.extend_from_slice(&icon.bytes[at + 8..at + 8 + number(at)]);
            }
            at += 12 + number(at);
        }
        let pixels = unzlib(&stream);
        assert_eq!(pixels.len() % height, 0, "{}", icon.name);
        assert!(pixels.len() >= height * (width / 8 + 1), "{}", icon.name);
    }
}

/// A stored and a fixed block around the same text; the CRC-32 tells a misread one.
#[test]
fn gzip_is_read_with_its_sums() {
    let text = b"hello hello hello hello";
    let mut stored = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 255, 1];
    stored.extend((text.len() as u16).to_le_bytes());
    stored.extend((!(text.len() as u16)).to_le_bytes());
    stored.extend(text);
    stored.extend(crc32(text).to_le_bytes());
    stored.extend((text.len() as u32).to_le_bytes());
    assert_eq!(gunzip(&stored), text);

    // By RFC 1951 section 3.2.6: "a", a copy of 3 bytes from 1 before, the end of the block.
    let mut fixed = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 255];
    fixed.extend([0x4B, 0x04, 0x02, 0x00]);
    fixed.extend(crc32(b"aaaa").to_le_bytes());
    fixed.extend(4u32.to_le_bytes());
    assert_eq!(gunzip(&fixed), b"aaaa");

    assert_eq!(
        crc32(b"123456789"),
        0xCBF4_3926,
        "the check value of CRC-32"
    );
}

/// The test vectors of RFC 4648 section 10.
#[test]
fn base64_is_written_with_its_padding() {
    let vectors = [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ];
    for (bytes, text) in vectors {
        assert_eq!(common::base64(bytes.as_bytes()), text);
    }
    assert_eq!(common::base64(&[0xFB, 0xFF]), "+/8=");
}

#[test]
fn the_clock_steps_both_times_together() {
    let clock = TestClock::at(T0);
    clock.step(1500);
    assert_eq!(clock.read(), PassedTimeMs(1500));
    assert_eq!(clock.time_of_day(), TimeOfDayMs(T0 + 1500));
    clock.step_to(T0 + 2000);
    assert_eq!(clock.read(), PassedTimeMs(2000));
}

#[test]
fn a_folder_is_the_tests_own_and_gone_with_it() {
    let (one, other) = (TestFolder::new(), TestFolder::new());
    assert_ne!(one.path(), other.path());
    std::fs::write(one.join("a"), "x").unwrap();
    assert_eq!(one.names(), ["a"]);
    let path = one.path().to_path_buf();
    drop(one);
    assert!(!path.exists());
}

/// A far end that takes one socket and then does as `then` says.
fn socket_server(then: impl FnOnce(std::net::TcpStream) + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            head.push(byte[0]);
        }
        let accept = format!(
            "HTTP/1.1 101 Switching\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            web::ACCEPT
        );
        stream.write_all(accept.as_bytes()).unwrap();
        then(stream);
    });
    address
}

#[test]
fn a_socket_gives_each_message_whole_answers_a_ping_and_tells_its_end() {
    let address = socket_server(|mut stream| {
        // A text in two fragments with a ping between them, a close with its code, the end.
        stream.write_all(&[0x01, 2, b'{', b'"']).unwrap();
        stream.write_all(&[0x89, 1, b'p']).unwrap();
        let mut pong = [0; 7];
        stream.read_exact(&mut pong).unwrap();
        assert_eq!(pong[..2], [0x8A, 0x81], "a masked pong of one byte");
        assert_eq!(pong[6] ^ pong[2], b'p');
        stream.write_all(&[0x80, 2, b'a', b'"']).unwrap();
        stream.write_all(&[0x88, 2, 0x03, 0xEB]).unwrap();
    });
    let opening = web::opening("http://x", "/ws", "wstx.v1");
    let socket = Socket::open(&address, &opening).unwrap_or_else(|a| panic!("{a:?}"));
    assert_eq!(socket.next(), Arrived::Ping);
    assert_eq!(socket.next(), Arrived::Text("{\"a\"".into()));
    assert_eq!(socket.next(), Arrived::Close(Some(1003)));
    assert_eq!(socket.next(), Arrived::Ended);
}

#[test]
fn a_stuck_socket_sees_the_end_and_no_close_message() {
    let address = socket_server(drop);
    let opening = web::opening("http://x", "/ws", "wstx.v1");
    let mut socket = StuckSocket::open(&address, &opening);
    common::wait_until("the end", || socket.ended());
    assert!(!socket.drains_to_a_close_message());
}

#[test]
fn a_thin_link_takes_its_time() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let thin = web::thin_link(&address, 80_000, Duration::from_millis(100));
    let start = Instant::now();
    let mut near = web::connect(&thin);
    near.write_all(&[7; 5000]).unwrap();
    let (mut far, _) = listener.accept().unwrap();
    let mut bytes = [0; 5000];
    far.read_exact(&mut bytes).unwrap();
    assert_eq!(bytes, [7; 5000]);
    // 40 000 bits at 80 000 a second, and the way.
    assert!(start.elapsed() >= Duration::from_millis(600));
}

#[test]
fn the_uis_hand_an_act_to_their_owner_and_its_answer_back() {
    let uis = TestUis::new(&[A, B]);
    assert!(uis.has_station(B));
    let (give, take) = std::sync::mpsc::channel();
    let act = UiAct::Station(B, StationAct::SetAuto(SetAuto { on: true }));
    uis.hold();
    uis.act(
        act.clone(),
        Box::new(move |answer| give.send(answer).unwrap()),
    );
    assert_eq!(uis.request(), act);
    assert!(take.recv_timeout(Duration::from_millis(100)).is_err());
    uis.answer_next(ActAnswer::NotFound);
    uis.release();
    assert_eq!(
        take.recv_timeout(common::HANGS).unwrap(),
        ActAnswer::NotFound
    );
}

#[test]
fn a_follower_is_given_what_is_shown_and_then_each_change_once() {
    let uis = TestUis::new(&[A]);
    uis.value(A, StationValue::AutoOn(false));
    let (give, changes) = std::sync::mpsc::channel();
    let shown = uis.follow(give);
    let shown: Vec<UiChange> = shown.iter().map(|change| (**change).clone()).collect();
    let station = UiChange::Station(A, true);
    let off = UiChange::StationValue(A, StationValue::AutoOn(false));
    assert_eq!(shown, [station, off]);
    uis.value(A, StationValue::AutoOn(true));
    uis.item(A, thin_row(1));
    uis.item(
        A,
        ranked_list(T0, 0, vec![ranked_message(0, "CQ K1ABC FN42", T0)]),
    );
    uis.remove_station(A);
    let next = || (*changes.recv_timeout(common::HANGS).unwrap()).clone();
    assert_eq!(
        next(),
        UiChange::StationValue(A, StationValue::AutoOn(true))
    );
    assert!(matches!(next(), UiChange::StationItem(A, _)));
    assert!(matches!(next(), UiChange::StationItem(A, _)));
    assert_eq!(next(), UiChange::Station(A, false));
}

#[test]
fn a_link_of_the_tests_listens_and_ends() {
    let folder = TestFolder::new();
    let clock = TestClock::at(T0);
    let mut link = match Setup::plain(&folder).listen(&clock) {
        Ok(link) => link,
        Err(refusal) => panic!("{refusal:?}"),
    };
    assert!(link.address().starts_with("127.0.0.1:"));
    link.end();
}
