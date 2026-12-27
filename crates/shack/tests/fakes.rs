//! The self-tests of `common`: each helper and TestFake does what the tests rely on.

mod common;

use std::io::{self, Cursor, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::band_sound::{packed, BandSound, BLOCK, BLOCK_BYTES, FORMAT};
use common::budget::{NotKeptUp, ThinPages, BUSY_STATIONS};
use common::gzip::{crc32, gunzip, unzlib};
use common::link::{Setup, TestLink};
use common::program::{
    self, Band, Calls, CatRadio, EdgeOfTheTest, FileMoves, FileToFetch, FlexStandIn, Gate,
    Happened, Keepings, OnlyPort, OtherShackOnDesktop, RadioSetup, Record, SessionWindow, Start,
    TestAudio, TestDesktop, TestDownload, TestFileMove, TestPace, TestProgram, TestStartProgram,
    TestStorage, WindowKind, WrittenDown, PERIOD_MS,
};
use common::relay::Relay;
use common::uis::{ranked_list, ranked_message, thin_row, TestUis};
use common::values::{opening_values, tab_values};
use common::web::{self, Arrived, Connection, Request, Socket, StuckSocket, ThinLink};
use common::{signal, TestClock, TestFolder, T0};
use wsjt_rust_radiocontroller::{
    AudioInputEvent, AudioInputSeam, AudioInputStream, AudioOutputSeam, AudioOutputState,
    ExchangeFailure, ExchangeTimes, FlexCommand, FlexPlace, FlexReport, FlexSessionSeam, FlexSetup,
    HamlibAnswer, HamlibExchange, HamlibSeam, NativeBuffer, RadioAbility, SerialPortsSeam,
};
use wsjt_rust_receive::{DecoderPaceSeam, DecoderPoint, DecoderStep, FT8DecoderRun};
use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_settings::{
    CountryFileQuery, CountryFileQueryId, CountryFileSeam, KeptPart, KeptPartKind, KeptRead,
    OperatingMode, SettingChange, StorageSeam,
};
use wsjt_rust_shack::thin_link_budget::BITS_PER_SECOND;
use wsjt_rust_shack::{
    app_window_limits, FileMoveSeam, MainWindow, OtherShackSeam, PageOpening, PassedTimeMs,
    PassedTimeSeam, PcSessionSeam, ShackLife, ShackThread, StartProgramSeam, ThreadPaceSeam, UiAct,
    UiChange, UisSeam, WindowPlace,
};
use wsjt_rust_shacktime::{PcTimeSeam, TimeOfDayMs};
use wsjt_rust_ui::{ActAnswer, SetAuto, ShackValue, ShackValueName, StationAct, StationValue};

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
fn a_free_port_is_one_the_listener_takes_and_stays_kept_from_other_processes() {
    let port = program::free_port();
    let kept = UdpSocket::bind((Ipv4Addr::LOCALHOST, port));
    assert!(kept.is_err(), "another process cannot keep it too");
    assert_ne!(program::free_port(), port);
    assert!(program::listener_takes(port));
    for address in [Ipv4Addr::LOCALHOST, Ipv4Addr::UNSPECIFIED] {
        let held = program::bound_tcp(address, port).unwrap();
        assert!(!program::listener_takes(port), "held at {address}");
        drop(held);
        assert!(program::listener_takes(port), "no longer held at {address}");
    }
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
    let icons = wsjt_rust_ui::PAGE_FILES.iter();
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
fn two_programs_on_a_test_desktop_find_each_others_windows_and_asking() {
    let desktop = TestDesktop::default();
    let record = Record::default();
    let seam = |at: i64| desktop.seam(record.clone(), TestClock::at(T0 + at));
    let (mut one, mut other) = (seam(0), seam(5));
    let origin = "http://127.0.0.1:1";
    assert!(one.ask(origin) && !other.ask(origin), "one asks at a time");
    assert!(other.look(origin).asked_for);
    other.ask_over();
    assert!(one.look(origin).asked_for, "only its own is over");
    drop(one);
    assert!(!other.look(origin).asked_for, "over with its program");

    assert_eq!(other.open(origin), PageOpening::AppWindow);
    let main = desktop.ids()[0];
    let there = other.look(origin);
    let connected = MainWindow {
        id: main,
        connected: true,
    };
    assert_eq!(there.main, [connected]);
    assert!(other.look("http://127.0.0.1:2").main.is_empty());
    let detached = desktop.stands(origin, WindowKind::Detached);
    let unloaded = desktop.stands(origin, WindowKind::Unloaded);
    let there = other.look(origin);
    assert_eq!(
        (there.detached, there.unloaded),
        (vec![detached], vec![unloaded])
    );

    desktop.minimises(main);
    other.bring_to_front(main);
    assert_eq!(desktop.ids(), [main, unloaded, detached]);
    assert!(!desktop.window(main).minimised);
    desktop.refuses_front();
    other.bring_to_front(detached);
    assert_eq!(desktop.ids()[0], main, "the front refused");

    let elsewhere = WindowPlace {
        left: 500,
        ..TestDesktop::FIRST_PLACE
    };
    assert_eq!(other.place(main), Some(TestDesktop::FIRST_PLACE));
    other.set_place(main, elsewhere);
    assert_eq!(other.place(main), Some(elsewhere));

    desktop.stays(main);
    other.close(main);
    other.close(detached);
    assert_eq!(desktop.ids(), [main, unloaded], "one stays");
    assert_eq!(desktop.window(main).asked_to_close, Some(T0 + 5));
    desktop.opens_later();
    other.open(origin);
    assert_eq!((desktop.awaited(), desktop.ids().len()), (1, 2));
    desktop.one_stands(WindowKind::Main { connected: false });
    assert_eq!((desktop.awaited(), desktop.ids().len()), (0, 3));
    let closed = record.count(|h| matches!(h, Happened::WindowToClose(_)));
    assert_eq!(closed, 2);
}

/// Only those connected lose the link, but for one that shows no end of it, and only those that have
/// lost it connect again, each with its own origin.
#[test]
fn the_pages_on_a_test_desktop_have_the_link_as_long_as_their_origin_is_given() {
    let folder = TestFolder::new();
    let desktop = TestDesktop::default();
    let mut shack = OtherShackOnDesktop::new(folder.join("shack.lock"), desktop.clone());
    let origin = "http://127.0.0.1:1";
    let main = |connected| WindowKind::Main { connected };
    let connected = desktop.stands(origin, main(true));
    let late = desktop.stands(origin, main(true));
    desktop.shows_no_end_of_the_link(late);
    let never = desktop.stands(origin, main(false));
    let of_other = desktop.stands("http://127.0.0.1:2", main(true));
    let are = |kinds: [bool; 4]| {
        let ids = [connected, late, never, of_other];
        assert_eq!(ids.map(|id| desktop.window(id).kind), kinds.map(main));
    };
    assert!(shack.claim());
    shack.give_origin(Some(origin));
    assert_eq!(shack.origin().as_deref(), Some(origin));
    are([true, true, false, true]);
    shack.give_origin(None);
    assert_eq!(shack.origin(), None);
    are([false, true, false, true]);
    desktop.loses_the_link(late);
    are([false, false, false, true]);
    shack.give_origin(Some(origin));
    are([true, true, false, true]);
    shack.give_origin(None);
    are([false, false, false, true]);
}

/// Its clock stands while the shack still closes its windows, and only its steps end that.
#[test]
fn a_program_closes_on_as_long_as_a_window_stays() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    program.shack_settles();
    start.desktop.stays(start.desktop.ids()[0]);
    program.closes_to_its_windows();
    assert_eq!(program.life(), ShackLife::Ended);
    assert!(program.closes_on(0) && !program.pc_released());
    assert!(!program.closes_on(app_window_limits::CLOSES_MS));
    assert!(program.pc_released());
    program.run_to_end();
}

/// The Edge of a test is started with a profile of its own, and never the operator's browser.
#[test]
fn the_edge_of_a_test_is_given_its_own_profile() {
    let arguments = program::own_edge_arguments(std::path::Path::new("C:/a test/edge"));
    let profile = "--user-data-dir=C:/a test/edge".to_owned();
    assert_eq!(arguments.iter().filter(|a| **a == profile).count(), 1);
}

/// The start is recorded and returns while the gate is held, and Edge itself, here a PC that only
/// writes its programs down, starts with its own profile once the gate is released.
#[test]
fn an_edge_held_back_starts_once_its_gate_is_released() {
    let (record, of_pc) = (Record::default(), Record::default());
    let pc = TestStartProgram {
        edge: true,
        default_browser: false,
        record: of_pc.clone(),
    };
    let mut edge = EdgeOfTheTest {
        profile: "C:/a test/edge".into(),
        record: record.clone(),
        gate: Arc::default(),
        pc: Arc::new(Mutex::new(Box::new(pc))),
    };
    let gate = Arc::clone(&edge.gate);
    edge.start("msedge", &["a".into()]).expect("a start");
    assert_eq!(of_pc.len(), 1, "at once while nobody holds it");
    gate.hold();
    edge.start("msedge", &["b".into()]).expect("a start");
    let asked = Happened::ProgramStarted("msedge".into(), vec!["b".into()]);
    assert_eq!(record.all().last(), Some(&asked));
    common::wait_until("the start at the gate", || gate.is_waiting());
    assert_eq!(of_pc.len(), 1, "held back");
    gate.release();
    common::wait_until("Edge itself", || of_pc.len() == 2);
    let own = program::own_edge_arguments(&edge.profile);
    let started = Happened::ProgramStarted("msedge".into(), [vec!["b".into()], own].concat());
    assert_eq!(of_pc.all().last(), Some(&started));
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
fn the_clock_counts_the_reads_of_each_thread_at_the_time_it_shows() {
    let clock = TestClock::at(T0);
    assert!(clock.readers().is_empty());
    let own = thread::current().id();
    let _ = (clock.read(), clock.read());
    assert_eq!(clock.reads_now(own), 2);
    clock.step(1);
    assert_eq!(clock.reads_now(own), 0, "none since the step");
    let _ = clock.read();
    assert_eq!(clock.reads_now(own), 1);
    let other = clock.clone();
    let read = thread::spawn(move || {
        let _ = other.read();
        thread::current().id()
    });
    let other = read.join().unwrap();
    assert_eq!(clock.reads_now(other), 1);
    assert_eq!(clock.readers(), [own, other].into());
}

#[test]
fn the_clock_knows_which_of_its_readers_have_ended() {
    let clock = TestClock::at(T0);
    let own = thread::current().id();
    let _ = clock.read();
    let (go_on, goes_on) = mpsc::channel::<()>();
    let (has_read, read) = mpsc::channel();
    let other = clock.clone();
    let reader = thread::spawn(move || {
        let _ = other.read();
        has_read.send(thread::current().id()).unwrap();
        let _ = goes_on.recv();
    });
    let other = read.recv().unwrap();
    assert!(!clock.reader_has_ended(other), "it still runs");
    drop(go_on);
    reader.join().unwrap();
    assert!(clock.reader_has_ended(other));
    assert!(!clock.reader_has_ended(own));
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

#[test]
fn a_folder_below_another_is_made_there_and_gone_with_it() {
    let parent = TestFolder::new();
    let below = TestFolder::below(parent.path());
    assert_eq!(below.path().parent(), Some(parent.path()));
    std::fs::write(below.join("a"), "x").unwrap();
    let path = below.path().to_path_buf();
    drop(below);
    assert!(!path.exists());
    assert!(parent.path().exists());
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
    let opening = web::opening("http://x", "/ws", "wsjt-rust.v1");
    let socket = Socket::open(&address, &opening).unwrap_or_else(|a| panic!("{a:?}"));
    assert_eq!(socket.next(), Arrived::Ping);
    assert_eq!(socket.next(), Arrived::Text("{\"a\"".into()));
    assert_eq!(socket.next(), Arrived::Close(Some(1003)));
    assert_eq!(socket.next(), Arrived::Ended);
}

/// The payload of the next masked ping of the page.
fn ping_payload(stream: &mut std::net::TcpStream, length: usize) -> Vec<u8> {
    let mut frame = vec![0; 6 + length];
    stream.read_exact(&mut frame).unwrap();
    assert_eq!(frame[..2], [0x89, 0x80 | length as u8], "a masked ping");
    let mask = frame[2..6].to_vec();
    let payload = frame[6..].iter().zip(mask.iter().cycle());
    payload.map(|(byte, mask)| byte ^ mask).collect()
}

fn pong(stream: &mut std::net::TcpStream, payload: &[u8]) {
    let head = [0x8A, payload.len() as u8];
    stream.write_all(&[&head, payload].concat()).unwrap();
}

/// A slow far end: what comes late, and in a later round trip, is there all the same; and the end
/// of the connection ends the wait.
#[test]
fn a_socket_settles_once_two_round_trips_bring_nothing() {
    let (seen, pings) = std::sync::mpsc::channel();
    let address = socket_server(move |mut stream| {
        for text in [b'a', b'b', 0, 0] {
            let payload = ping_payload(&mut stream, 8);
            if text != 0 {
                thread::sleep(Duration::from_millis(300));
                stream.write_all(&[0x81, 1, text]).unwrap();
            }
            seen.send(()).unwrap();
            pong(&mut stream, &payload);
        }
        // The next ping is met by the end.
        ping_payload(&mut stream, 8);
        stream.write_all(&[0x81, 1, b'c']).unwrap();
    });
    let opening = web::opening("http://x", "/ws", "wsjt-rust.v1");
    let socket = Socket::open(&address, &opening).unwrap_or_else(|a| panic!("{a:?}"));
    let settling = socket.settling();
    settling.settle();
    assert_eq!(pings.try_iter().count(), 4);
    let text = |text: &str| Arrived::Text(text.into());
    assert_eq!(socket.next(), text("a"), "what settling took in stays");
    assert_eq!(
        socket.arrived_settled(),
        [text("b"), text("c"), Arrived::Ended]
    );
    assert_eq!(socket.next(), Arrived::Ended);
    drop(socket);
    settling.settle();
}

#[test]
fn a_stuck_socket_returns_once_its_message_is_taken() {
    let address = socket_server(|mut stream| {
        let mut text = [0; 7];
        stream.read_exact(&mut text).unwrap();
        assert_eq!(text[..2], [0x81, 0x81], "a masked text of one byte");
        let payload = ping_payload(&mut stream, 5);
        stream.write_all(&[0x81, 1, b'a']).unwrap();
        pong(&mut stream, &payload);
        stream.write_all(&[0x88, 0]).unwrap();
    });
    let opening = web::opening("http://x", "/ws", "wsjt-rust.v1");
    let mut socket = StuckSocket::open(&address, &opening);
    socket.send_taken("x");
    assert!(socket.drains_to_a_close_message(), "the rest is unread");
}

/// It takes as much as it is told and no more; then the messages come whole, and a ping before
/// them is answered.
#[test]
fn a_stuck_socket_takes_some_and_then_its_messages_whole() {
    let address = socket_server(|mut stream| {
        let texts = [r#"{"type":"a","n":1}"#, r#"{"type":"b","n":2}"#];
        let frame = |text: &str| [&[0x81, text.len() as u8], text.as_bytes()].concat();
        stream.write_all(&frame(texts[0])).unwrap();
        stream.write_all(&[0x89, 1, b'p']).unwrap();
        let mut pong = [0; 7];
        stream.read_exact(&mut pong).unwrap();
        assert_eq!(pong[..2], [0x8A, 0x81], "a masked pong of one byte");
        stream.write_all(&frame(texts[1])).unwrap();
    });
    let opening = web::opening("http://x", "/ws", "wsjt-rust.v1");
    let mut socket = StuckSocket::open(&address, &opening);
    socket.take_some(5);
    let mut second = socket.message_of("b");
    assert_eq!(second.at(&["n"]).write(), "2", "the first is passed over");
}

#[test]
fn values_that_belong_together_reach_a_follower_together() {
    let uis = TestUis::new(&[A]);
    let (give, changes) = std::sync::mpsc::channel();
    uis.follow(give);
    let giving = uis.clone();
    let giver = thread::spawn(move || {
        for revision in 0..200 {
            giving.shack_values(vec![
                ShackValue::HoldTx(revision % 2 == 0),
                ShackValue::Revision(revision),
            ]);
        }
    });
    let mut taken = 0;
    while taken < 400 {
        let mut count = 0;
        uis.between_changes(&mut || count += changes.try_iter().count());
        assert_eq!(count % 2, 0, "a setting without its revision");
        taken += count;
    }
    giver.join().unwrap();
}

#[test]
fn a_follower_stands_at_its_gate_while_the_uis_go_on() {
    let uis = TestUis::new(&[A]);
    let (give, changes) = std::sync::mpsc::channel();
    uis.follow(give);
    uis.follower_gate.hold();
    uis.shack_value(ShackValue::Revision(1));
    let (held, taken) = (uis.clone(), Arc::new(Mutex::new(0)));
    let count = taken.clone();
    let follower = thread::spawn(move || {
        held.between_changes(&mut || *count.lock().unwrap() += changes.try_iter().count());
    });
    common::wait_until("the follower at its gate", || {
        uis.follower_gate.is_waiting()
    });
    uis.shack_value(ShackValue::Revision(2));
    assert_eq!(*taken.lock().unwrap(), 0, "held");
    uis.follower_gate.release();
    follower.join().unwrap();
    assert_eq!(*taken.lock().unwrap(), 2);
}

#[test]
fn a_link_that_ends_is_seen_to_wait_and_to_have_ended() {
    let mut link = TestLink::start();
    let (_socket, _) = link.opened();
    link.uis.follower_gate.hold();
    link.uis.shack_value(ShackValue::ShackClosing(true));
    common::wait_until("the socket at its gate", || {
        link.uis.follower_gate.is_waiting()
    });
    let ending = link.begin_end();
    assert!(ending.waits(), "for the page not told yet");
    link.uis.follower_gate.release();
    common::wait_until("the end", || !ending.waits());
    ending.wait_ended();
}

/// Each name of the ShackUI's values stands once, at a tab or at the opening, with its own value.
#[test]
fn the_values_of_the_tabs_and_of_the_opening_are_every_value_of_the_shack_ui() {
    let mut names = Vec::new();
    for (name, value) in opening_values() {
        assert_eq!(value.name().as_str(), name);
        names.push(name);
    }
    for (name, value, _) in tab_values().into_iter().flat_map(|(_, values)| values) {
        assert_eq!(value.name().as_str(), name);
        names.push(name);
    }
    names.sort();
    let mut all: Vec<_> = ShackValueName::ALL.iter().map(|n| n.as_str()).collect();
    all.sort();
    assert_eq!(names, all);
}

#[test]
fn a_stuck_socket_sees_the_end_and_no_close_message() {
    let address = socket_server(drop);
    let opening = web::opening("http://x", "/ws", "wsjt-rust.v1");
    let mut socket = StuckSocket::open(&address, &opening);
    common::wait_until("the end", || socket.ended());
    assert!(!socket.drains_to_a_close_message());
}

/// A socket through a relay that holds back from the message `b` on; the far end gives `a`, `b` and
/// `c` in one piece.
fn held_socket() -> (Relay, Socket) {
    let address = socket_server(|mut stream| {
        let frames = ["a", "b", "c"].map(|kind| {
            let text = format!(r#"{{"type":"{kind}"}}"#);
            [&[0x81, text.len() as u8], text.as_bytes()].concat()
        });
        stream.write_all(&frames.concat()).unwrap();
        // Open until the page's end goes.
        let _ = stream.read(&mut [0]);
    });
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let (relay, address) = Relay::to(listener, &address);
    relay.hold_from("b");
    let opening = web::opening("http://x", "/ws", "wsjt-rust.v1");
    let socket = Socket::open(&address, &opening).unwrap_or_else(|a| panic!("{a:?}"));
    common::wait_until("the socket is held back", || relay.held().is_some());
    assert_eq!(relay.held(), Some(1), "one message went before");
    assert_eq!(socket.next(), Arrived::Text(r#"{"type":"a"}"#.into()));
    (relay, socket)
}

#[test]
fn a_relay_holds_back_from_a_message_on_until_released() {
    let (relay, socket) = held_socket();
    let is_released = Arc::new(Mutex::new(false));
    let (releases, set) = (relay.clone(), is_released.clone());
    let releaser = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        *set.lock().unwrap() = true;
        releases.release();
    });
    assert_eq!(socket.next(), Arrived::Text(r#"{"type":"b"}"#.into()));
    assert!(*is_released.lock().unwrap(), "nothing before the release");
    assert_eq!(socket.next(), Arrived::Text(r#"{"type":"c"}"#.into()));
    releaser.join().unwrap();
    assert_eq!(relay.held(), None);
}

#[test]
fn a_relay_cuts_a_socket_it_holds_back() {
    let (relay, socket) = held_socket();
    relay.cut_all();
    assert_eq!(socket.next(), Arrived::Ended, "what was held back is gone");
    assert_eq!(relay.held(), None);
}

/// A thin link of 80 000 bits a second, 10 bytes a ms, and 100 ms on each way, with where it leads.
fn thin_link() -> (ThinLink, TcpListener) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    (ThinLink::new(&address, 80_000, 100), listener)
}

/// Runs the link at this time until so many pieces of at most 256 bytes are on it.
fn run_until_it_carries(thin: &mut ThinLink, now_ms: i64, pieces: usize) {
    common::wait_until("the pieces on the link", || {
        thin.run(now_ms);
        thin.carries() == pieces
    });
}

/// How many bytes come before the connection has none for a while.
fn comes(stream: &mut std::net::TcpStream) -> usize {
    let wait = Some(Duration::from_millis(100));
    stream.set_read_timeout(wait).unwrap();
    let (mut count, mut bytes) = (0, [0; 10_000]);
    while let Ok(read @ 1..) = stream.read(&mut bytes) {
        assert!(bytes[..read].iter().all(|b| *b == 7));
        count += read;
    }
    count
}

/// By the time the test gives, however long the test takes between two runs.
#[test]
fn a_thin_link_takes_its_time_on_the_clock_of_the_test() {
    let (mut thin, listener) = thin_link();
    let mut near = web::connect(&thin.address());
    near.write_all(&[7; 5120]).unwrap();
    run_until_it_carries(&mut thin, 0, 20);
    let (mut far, _) = listener.accept().unwrap();
    // 512 ms for its bytes, and the way; the last piece alone takes 25.6 ms.
    thin.run(300);
    assert_eq!(comes(&mut far), 7 * 256, "those sent within 200 ms");
    thin.run(611);
    assert_eq!(comes(&mut far), 12 * 256);
    thin.run(612);
    assert_eq!(comes(&mut far), 256);
    assert_eq!(thin.carries(), 0);
    // The time without anything to send is not made up for.
    near.write_all(&[7; 256]).unwrap();
    run_until_it_carries(&mut thin, 1000, 1);
    thin.run(1125);
    assert_eq!(comes(&mut far), 0);
    thin.run(1126);
    assert_eq!(comes(&mut far), 256);
    // The end arrives like all else.
    assert!(!thin.shack_ended_one());
    drop(far);
    common::wait_until("the end", || {
        thin.run(1126);
        thin.shack_ended_one()
    });
    thin.run(1225);
    near.set_nonblocking(true).unwrap();
    let nothing = near.read(&mut [0]).unwrap_err();
    assert_eq!(nothing.kind(), io::ErrorKind::WouldBlock);
    near.set_nonblocking(false).unwrap();
    thin.run(1226);
    assert!(matches!(near.read(&mut [0]), Ok(0) | Err(_)));
}

#[test]
fn two_connections_take_turns_on_a_way_of_a_thin_link_and_its_other_way_is_free() {
    let (mut thin, listener) = thin_link();
    let mut near = [0, 1].map(|_| web::connect(&thin.address()));
    for near in &mut near {
        near.write_all(&[7; 1024]).unwrap();
    }
    run_until_it_carries(&mut thin, 0, 8);
    let mut far = [0, 1].map(|_| listener.accept().unwrap().0);
    far[0].write_all(&[7; 1024]).unwrap();
    run_until_it_carries(&mut thin, 0, 12);
    // Four pieces are sent of each way.
    thin.run(203);
    assert_eq!(far.each_mut().map(comes), [512, 512]);
    assert_eq!(thin.given_to_page(0) + thin.given_to_page(1), 1024);
    thin.run(305);
    assert_eq!(far.each_mut().map(comes), [512, 512]);
}

#[test]
fn a_socket_over_a_thin_link_tells_what_it_has_worked_off() {
    let (sent, all) = std::sync::mpsc::channel();
    let address = socket_server(move |mut stream| {
        stream.write_all(&[0x81, 1, b'a', 0x89, 0]).unwrap();
        let mut pong = [0; 6];
        stream.read_exact(&mut pong).unwrap();
        sent.send(pong[0]).unwrap();
        let _ = stream.read(&mut pong);
    });
    let mut thin = ThinLink::new(&address, 80_000, 100);
    let mut now = 0;
    let mut run = |thin: &mut ThinLink| {
        now += i64::from(thin.carries() > 0);
        thin.run(now);
    };
    let opening = web::opening("http://x", "/ws", "wsjt-rust.v1");
    let socket = Socket::open_while(&thin.address(), &opening, || run(&mut thin));
    let answered = common::wait_for("the pong", || {
        run(&mut thin);
        all.try_recv().ok()
    });
    assert_eq!(answered, 0x8A);
    common::wait_until("all worked off", || {
        socket.worked_off() == thin.given_to_page(0)
    });
    assert_eq!(socket.arrived(), [Arrived::Text("a".into()), Arrived::Ping]);
    assert_eq!(socket.arrived(), []);
    assert!(now >= 300, "three ways of the link: {now}");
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

// ---------------------------------------------------------------------------------------------
// The TestFakes of the assembled program.

fn times() -> ExchangeTimes {
    ExchangeTimes {
        answer_max_ms: 500,
        exchange_max_ms: 2000,
    }
}

fn open_at(port: &str) -> HamlibExchange {
    HamlibExchange::Open {
        model: program::ic_7300().model,
        serial_port: port.into(),
        serial_rate: 115_200,
    }
}

#[test]
fn the_radio_over_cat_opens_on_com4_alone_and_keeps_what_it_is_set_to() {
    let clock = TestClock::at(T0);
    let record = Record::default();
    let mut cat = CatRadio::new(clock.clone(), record.clone());
    cat.begin(open_at("COM3"), times());
    assert_eq!(cat.ended(), Some(Err(ExchangeFailure::PortFailed)));
    assert!(!cat.open());
    cat.begin(open_at(program::COM4), times());
    assert!(matches!(cat.ended(), Some(Ok(HamlibAnswer::Opened(_)))));
    cat.begin(HamlibExchange::SetFrequency(7_074_000.0), times());
    assert_eq!(cat.ended(), Some(Ok(HamlibAnswer::Done)));
    cat.begin(HamlibExchange::ReadFrequency, times());
    assert_eq!(cat.ended(), Some(Ok(HamlibAnswer::Frequency(7_074_000.0))));
    // A difference it cannot set back: the command is taken and nothing changes.
    cat.set(|c| {
        c.takes_only
            .push(|x| matches!(x, HamlibExchange::SetFrequency(_)))
    });
    cat.begin(HamlibExchange::SetFrequency(14_074_000.0), times());
    assert_eq!(cat.ended(), Some(Ok(HamlibAnswer::Done)));
    assert_eq!(cat.get(|c| c.dial_hz), 7_074_000.0);
    cat.begin(HamlibExchange::Key { data_input: true }, times());
    assert_eq!(cat.ended(), Some(Ok(HamlibAnswer::Done)));
    assert!(cat.transmitting());
    assert_eq!(record.count(program::is_key), 1);
}

#[test]
fn the_serial_ports_are_the_one_port_named() {
    let record = Record::default();
    let mut ports = OnlyPort::new("COM3", record.clone());
    assert_eq!(
        ports.reading(),
        None,
        "nothing read before a reading begins"
    );
    ports.begin_reading();
    let read = ports.reading().expect("the reading's end").expect("read");
    let names: Vec<&str> = read.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["COM3"]);
    assert_eq!(ports.reading(), None, "one end for one reading");
    assert_eq!(record.all(), [Happened::PortsRead]);
}

#[test]
fn the_written_down_hamlib_writes_each_end_of_its_port() {
    let clock = TestClock::at(T0);
    let cat = CatRadio::new(clock, Record::default());
    let ends = Arc::default();
    let mut hamlib = WrittenDown::new(program::COM4, Box::new(cat), Arc::clone(&ends));
    hamlib.begin(open_at(program::COM4), times());
    assert!(matches!(hamlib.ended(), Some(Ok(HamlibAnswer::Opened(_)))));
    hamlib.begin(HamlibExchange::ReadFrequency, times());
    let read = hamlib.ended();
    assert_eq!(
        read,
        Some(Ok(HamlibAnswer::Frequency(program::DIAL_20M_FT8)))
    );
    let ends = ends.lock().unwrap().clone();
    assert_eq!(ends.len(), 2);
    assert!(matches!(ends[0].0, HamlibExchange::Open { .. }));
    assert_eq!(
        ends[1],
        (
            HamlibExchange::ReadFrequency,
            Ok(HamlibAnswer::Frequency(program::DIAL_20M_FT8))
        )
    );
}

/// The tests with the simulators call CQ, so the real radio's port stops them, alone or beside the
/// simulator's.
#[test]
fn only_the_simulators_port_alone_is_a_port_for_a_qso() {
    for unset in [None, Some("")] {
        assert_eq!(
            program::simulator_port(Some("COM7"), unset),
            Ok("COM7".into())
        );
    }
    let cases = [
        (None, Some("COM3")),
        (Some(""), Some("COM3")),
        (Some("COM7"), Some("COM3")),
        (Some("COM7"), Some("COM7")),
        (None, None),
        (Some(""), None),
        (None, Some("")),
        (Some(""), Some("")),
    ];
    for (simulator, radio) in cases {
        let why = program::simulator_port(simulator, radio).expect_err("no port");
        assert!(why.starts_with("inconclusive:"), "{why}");
        for name in ["WSJT_RUST_TEST_SIMULATOR_PORT", "WSJT_RUST_TEST_RADIO_PORT"] {
            assert!(why.contains(name), "{why}");
        }
    }
}

/// A test of another name, or none, would leave the order unproven.
#[test]
#[should_panic(expected = "no_such_test: ")]
fn the_order_of_a_test_that_is_not_there_is_not_proven() {
    program::judges_its_port_first("no_such_test");
}

#[test]
fn the_program_on_the_simulators_has_the_port_given_as_its_only_one() {
    let folder = TestFolder::new();
    let (_band, sound) = BandEnd::joined();
    let cat =
        || -> Box<dyn HamlibSeam> { Box::new(CatRadio::new(TestClock::at(T0), Record::default())) };
    let (data, lock) = (folder.join("data"), folder.join("shack.lock"));
    let on = program::on_the_pc(&sound, "COM7", data, lock, cat);
    let mut ports = (on.seams.serial_ports)();
    ports.begin_reading();
    let read = ports.reading().expect("the reading's end").expect("read");
    let names: Vec<&str> = read.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["COM7"]);
    // Hamlib is asked for that port; another one stops the test (WrittenDown).
    let mut hamlib = (on.seams.hamlib)();
    hamlib.begin(open_at("COM7"), times());
    assert!(hamlib.ended().is_some());
}

#[test]
#[should_panic(expected = "no other port is opened")]
fn the_written_down_hamlib_opens_no_other_port() {
    let cat = CatRadio::new(TestClock::at(T0), Record::default());
    let mut hamlib = WrittenDown::new("COM3", Box::new(cat), Arc::default());
    hamlib.begin(open_at(program::COM4), times());
}

/// An address of the simulator; nothing connects to it here.
const ADDRESS: &str = "127.0.0.1:12926";

#[test]
fn the_program_given_an_address_has_the_made_up_port_alone_and_hamlib_gets_the_address() {
    let folder = TestFolder::new();
    let (_band, sound) = BandEnd::joined();
    let record = Record::default();
    let asked = record.clone();
    let cat = move || -> Box<dyn HamlibSeam> {
        Box::new(CatRadio::new(TestClock::at(T0), asked.clone()))
    };
    let (data, lock) = (folder.join("data"), folder.join("shack.lock"));
    let on = program::on_the_pc(&sound, ADDRESS, data, lock, cat);
    let mut ports = (on.seams.serial_ports)();
    ports.begin_reading();
    let read = ports.reading().expect("the reading's end").expect("read");
    let names: Vec<&str> = read.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["COM200"]);
    let mut hamlib = (on.seams.hamlib)();
    hamlib.begin(open_at("COM200"), times());
    assert_eq!(record.all(), [Happened::Exchange(open_at(ADDRESS))]);
}

#[test]
fn the_written_down_hamlib_given_an_address_refuses_every_port_but_the_made_up_one() {
    for port in ["COM7", ADDRESS] {
        let record = Record::default();
        let cat = CatRadio::new(TestClock::at(T0), record.clone());
        let mut hamlib = WrittenDown::new(ADDRESS, Box::new(cat), Arc::default());
        let opens = std::panic::AssertUnwindSafe(|| hamlib.begin(open_at(port), times()));
        let refused = std::panic::catch_unwind(opens).expect_err("refused");
        let why = refused.downcast_ref::<String>().expect("a text");
        assert!(why.contains("no other port is opened"), "{port}: {why}");
        assert_eq!(record.all(), [], "Hamlib is asked nothing");
    }
}

#[test]
fn a_silent_radio_times_out_and_a_close_that_hangs_holds_hamlib() {
    let clock = TestClock::at(T0);
    let mut cat = CatRadio::new(clock.clone(), Record::default());
    cat.begin(open_at(program::COM4), times());
    assert!(cat.ended().is_some());
    cat.set(|c| c.silent = true);
    cat.begin(HamlibExchange::ReadFrequency, times());
    assert_eq!(cat.ended(), None);
    clock.step(499);
    assert_eq!(cat.ended(), None);
    clock.step(1);
    assert_eq!(cat.ended(), Some(Err(ExchangeFailure::Timeout)));
    assert!(cat.ready());
    cat.set(|c| c.close_hangs = true);
    cat.begin(HamlibExchange::Close, times());
    clock.step(1999);
    assert_eq!(cat.ended(), None);
    clock.step(1);
    assert_eq!(cat.ended(), Some(Err(ExchangeFailure::Timeout)));
    assert!(!cat.ready(), "Hamlib's call still runs");
    cat.call_returns();
    assert!(cat.ready());
}

#[test]
fn the_band_gives_its_period_at_the_rate_of_the_audio_endpoint() {
    let clock = TestClock::at(T0);
    let band = Band::default();
    band.put(
        T0,
        OperatingMode::Ft8,
        &[signal::signal("CQ K1ABC FN42", 1500.0)],
    );
    let mut audio = TestAudio::new(clock.clone(), band, Record::default());
    let mut input = AudioInputSeam::open(&mut audio, program::INPUT);
    assert_eq!(
        input.events(),
        vec![AudioInputEvent::Opened(program::FLOAT_STEREO)]
    );
    clock.step(1000);
    let events = input.events();
    let [AudioInputEvent::Buffer(buffer)] = &events[..] else {
        panic!("{events:?}");
    };
    assert_eq!((buffer.first_frame, buffer.frames), (0, 48_000));
    assert_eq!(buffer.data.len(), 48_000 * 8);
    let samples = |buffer: &wsjt_rust_radiocontroller::NativeBuffer| -> Vec<f32> {
        let bytes = buffer.data.as_chunks::<4>().0.iter();
        bytes.map(|s| f32::from_le_bytes(*s)).collect()
    };
    assert!(samples(buffer).iter().any(|&s| s != 0.0), "the period put");
    clock.step(15_000);
    let events = input.events();
    let [AudioInputEvent::Buffer(later)] = &events[..] else {
        panic!("{events:?}");
    };
    let next_period = &samples(later)[2 * 14 * 48_000..];
    assert!(
        next_period.iter().all(|&s| s == 0.0),
        "a period not put is still"
    );
    let mut other = AudioInputSeam::open(&mut audio, "{another}");
    assert_eq!(other.events(), vec![AudioInputEvent::Missing]);
}

#[test]
fn a_call_not_answered_comes_again_in_every_second_period() {
    const AGAIN: i64 = PERIOD_MS + Calls::UNHEARD_AFTER_MS;
    let band = Band::default();
    let cq = [signal::signal("CQ W9XYZ EN37", 1200.0)];
    let mut calls = Calls::begin(&band, T0, OperatingMode::Ft8, &cq);
    calls.unanswered(T0 + AGAIN - 1);
    assert_eq!(band.periods(), [T0], "the first may still be heard");
    calls.unanswered(T0 + AGAIN);
    let second = T0 + 2 * PERIOD_MS;
    assert_eq!(band.periods(), [T0, second]);
    calls.unanswered(second + AGAIN - 1);
    assert_eq!(calls.periods(), [T0, second], "once for each call unheard");
    calls.unanswered(second + AGAIN);
    let third = second + 2 * PERIOD_MS;
    assert_eq!(calls.periods(), [T0, second, third]);
    calls.answered(third - 1);
    assert_eq!(band.periods(), [T0, second], "the third had not begun");
}

#[test]
fn an_answered_call_stays_on_the_band_once_it_has_begun_and_the_first_always() {
    let band = Band::default();
    let cq = [signal::signal("CQ W9XYZ EN37", 1200.0)];
    Calls::begin(&band, T0, OperatingMode::Ft8, &cq).answered(T0 - 1);
    assert_eq!(band.periods(), [T0]);
    let mut calls = Calls::begin(&band, T0, OperatingMode::Ft8, &cq);
    let second = T0 + 2 * PERIOD_MS;
    calls.unanswered(second);
    calls.answered(second);
    assert_eq!(band.periods(), [T0, second]);
}

/// The first of OTHER's calls at each step of the QSO is lost, and the next one is decoded: our
/// station repeats its message meanwhile, and the QSO goes to its end.
#[test]
fn a_qso_whose_first_calls_are_lost_goes_to_its_end_by_the_next_ones() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let program = TestProgram::start_active(&start);
    program
        .band
        .first_calls_lost
        .store(true, std::sync::atomic::Ordering::SeqCst);
    program.qso_completed(A);
    program.run_until("the QSO logged", |p| p.logged(A));
    let sent = program.sent(A);
    let times = |is_it: &dyn Fn(&str) -> bool| sent.iter().filter(|m| is_it(m)).count();
    assert!(times(&|m| m.starts_with("CQ ")) >= 2, "{sent:?}");
    assert!(times(&|m| m.ends_with(" RRR")) >= 2, "{sent:?}");
    let to_other = format!("{} {}", program::OTHER, program::CALLSIGN);
    let is_report = |m: &str| m.starts_with(&to_other) && !m.ends_with(" RRR");
    assert!(times(&is_report) >= 2, "{sent:?}");
}

/// The session window of a program that runs is found, and the end of the PC's session sent to it
/// ends the program, with which the window goes.
#[test]
fn the_session_end_sent_to_the_products_window_ends_the_program_and_the_window_goes() {
    let folder = TestFolder::new();
    let mut program = TestProgram::start(&Start {
        product_session: true,
        ..Start::in_folder(&folder, RadioSetup::Cat).with_settings()
    });
    program.wait_in_service();
    let window = program.session_window();
    assert!(window.is_there());
    program.run(PERIOD_MS);
    assert_eq!(program.life(), ShackLife::InService, "it runs on");
    let returned = program.session_ends();
    program.run_to_end();
    returned
        .recv_timeout(common::HANGS)
        .expect("the PC's call returns");
    assert!(!window.is_there(), "the window goes with the program");
}

/// The collector's name leads to the test's own socket, and the settings allow the reports. Without
/// a collector they stay forbidden.
#[test]
fn a_collector_of_the_test_gets_the_reception_reports() {
    let folder = TestFolder::new();
    let collector = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    collector.set_nonblocking(true).unwrap();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    let forbidden = TestStorage::new(
        start.data_directory.clone(),
        std::sync::mpsc::channel().0,
        Arc::default(),
        Arc::default(),
        Arc::default(),
        None,
    );
    let KeptRead::Read(KeptPart::ShackSettings(first)) =
        forbidden.read(None, KeptPartKind::ShackSettings)
    else {
        panic!("the first settings");
    };
    assert!(!first.reception_reports_sent);
    start.reports_to = Some(collector.local_addr().unwrap());
    let program = TestProgram::start_active(&start);
    assert!(program.settings_kept().reception_reports_sent);
    program.hears_cq(A);
    let mut datagram = [0; 2000];
    let mut length = 0;
    program.run_until("a datagram at the collector", |_| {
        length = collector.recv(&mut datagram).unwrap_or(0);
        length > 0
    });
    let other = program::OTHER.as_bytes();
    assert!(
        datagram[..length].windows(other.len()).any(|w| w == other),
        "the station decoded is reported"
    );
}

#[test]
fn an_output_plays_what_it_is_given_as_the_clock_goes() {
    let clock = TestClock::at(T0);
    let record = Record::default();
    let mut audio = TestAudio::new(clock.clone(), Band::default(), record.clone());
    let mut output = AudioOutputSeam::open(&mut audio, program::OUTPUT, 48_000);
    assert_eq!(
        output.state(),
        AudioOutputState::Open(program::FLOAT_STEREO)
    );
    output.write(&[0; 8 * 4800]);
    clock.step(50);
    assert_eq!(output.frames_played(), 2400);
    output.drop_unplayed();
    clock.step(50);
    assert_eq!(output.frames_played(), 2400);
    assert_eq!(record.count(|h| *h == Happened::OutputDropped), 1);
    audio
        .output_refuses
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let mut refused = AudioOutputSeam::open(&mut audio, program::OUTPUT, 48_000);
    assert_eq!(refused.state(), AudioOutputState::Refused);
}

// ---------------------------------------------------------------------------------------------
// The program's end of the band's sound. The test is the band: it gives blocks and reads what
// comes back. That the band finds wrong blocks of the program is proven in
// project-settings/tests/test_band_sound.py.

/// The time of the first block a test gives.
const FIRST_AT_S: f64 = 1_760_000_000.0;

struct BandEnd {
    listener: TcpListener,
    link: Option<TcpStream>,
}

impl BandEnd {
    fn joined() -> (BandEnd, BandSound) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let sound = BandSound::join(&listener.local_addr().unwrap().to_string()).unwrap();
        let (link, _) = listener.accept().unwrap();
        link.set_read_timeout(Some(common::HANGS)).unwrap();
        let link = Some(link);
        (BandEnd { listener, link }, sound)
    }

    fn link(&mut self) -> &mut TcpStream {
        self.link.as_mut().expect("the band is there")
    }

    fn gives(&mut self, bytes: &[u8]) {
        self.link().write_all(bytes).unwrap();
    }

    fn takes(&mut self) -> Vec<u8> {
        let mut block = vec![0; BLOCK_BYTES];
        self.link().read_exact(&mut block).unwrap();
        block
    }

    /// Gives the block of this number and takes what the program played in it.
    fn block(&mut self, number: u64) -> Vec<f32> {
        self.gives(&band_block(number));
        let back = self.takes();
        let played = back[BLOCK_BYTES - 4 * BLOCK..].to_vec();
        let own = packed(at_s(number), number, &played);
        assert_eq!(back, own, "the time and the number of the block it answers");
        samples(&played)
    }

    /// The program has closed its end: nothing more comes.
    fn sees_the_end(&mut self) -> bool {
        // A close over bytes nobody read is a reset.
        !matches!(self.link().read(&mut [0]), Ok(1..))
    }
}

fn at_s(number: u64) -> f64 {
    FIRST_AT_S + number as f64 * 0.01
}

/// The samples of the band in the block of this number: no two of a test are the same, none is 0.
fn of_band(number: u64) -> Vec<f32> {
    let first = number as usize * BLOCK + 1;
    let samples = first..first + BLOCK;
    samples.map(|i| i as f32 / 8_388_608.0).collect()
}

fn bytes(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

fn samples(bytes: &[u8]) -> Vec<f32> {
    let samples = bytes.as_chunks::<4>().0.iter();
    samples.map(|s| f32::from_le_bytes(*s)).collect()
}

fn band_block(number: u64) -> Vec<u8> {
    packed(at_s(number), number, &bytes(&of_band(number)))
}

/// The buffers an input gives until it has given as many.
fn buffers(input: &mut dyn AudioInputStream, count: usize) -> Vec<NativeBuffer> {
    let mut given = Vec::new();
    common::wait_until("the buffers", || {
        given.extend(input.events().into_iter().filter_map(|e| match e {
            AudioInputEvent::Buffer(buffer) => Some(buffer),
            _ => None,
        }));
        given.len() >= count
    });
    given
}

/// The bytes are those test_band_sound.py asserts, so the two ends name one form; its CRC-32 is
/// zlib's.
#[test]
fn a_block_of_the_band_has_the_form_its_other_end_reads() {
    let block = packed(1.5, 7, &[0; 4 * BLOCK]);
    assert_eq!(block.len(), 1940);
    let head = [
        [0, 0, 0, 0, 0, 0, 0xF8, 0x3F].as_slice(),
        &[7, 0, 0, 0, 0, 0, 0, 0],
        &[0xEC, 0xD3, 0xBD, 0x0A],
    ];
    assert_eq!(block[..20], head.concat());
    assert_eq!(block[20..], [0; 4 * BLOCK]);
}

/// What is sent arrives with the same samples in the same order, both ways, and nothing else.
#[test]
fn the_band_and_the_program_hear_each_other_sample_for_sample() {
    let (mut band, mut sound) = BandEnd::joined();
    let mut input = AudioInputSeam::open(&mut sound, program::INPUT);
    let mut output = AudioOutputSeam::open(&mut sound, program::OUTPUT, 48_000);
    assert_eq!(input.events(), [AudioInputEvent::Opened(FORMAT)]);
    assert_eq!(output.state(), AudioOutputState::Open(FORMAT));
    let spoken: Vec<f32> = (0..20).flat_map(|n| of_band(1000 + n)).collect();
    // Written in pieces that are no blocks.
    for piece in spoken.chunks(700) {
        output.write(&bytes(piece));
    }
    // The program may join a band that plays already: the first block has any number.
    let played: Vec<f32> = (5..25).flat_map(|n| band.block(n)).collect();
    assert!(played == spoken, "each sample once, in its place");
    assert_eq!(output.frames_played(), 20 * BLOCK as u64);
    let given = buffers(&mut *input, 20);
    assert_eq!(given.len(), 20);
    for (i, buffer) in given.iter().enumerate() {
        let first = (i * BLOCK) as u64;
        assert_eq!((buffer.first_frame, buffer.frames), (first, BLOCK));
        assert!(samples(&buffer.data) == of_band(5 + i as u64), "block {i}");
        assert!(!buffer.silent && !buffer.discontinuity);
    }
    assert_eq!(sound.lost(), None);
}

/// Silence where the program has written nothing in time, and nothing else added: it begins right
/// after the last sample written and ends right before the next one.
#[test]
fn the_band_hears_silence_where_the_program_has_written_nothing() {
    let (mut band, mut sound) = BandEnd::joined();
    let silence = [0.0; BLOCK];
    assert_eq!(band.block(0), silence, "no output open");
    let mut output = AudioOutputSeam::open(&mut sound, program::OUTPUT, 48_000);
    assert_eq!(band.block(1), silence, "nothing written yet");
    let spoken = of_band(1000);
    output.write(&bytes(&spoken[..100]));
    let played = band.block(2);
    assert_eq!(played[..100], spoken[..100]);
    assert_eq!(played[100..], silence[100..]);
    assert_eq!(output.frames_played(), 100, "no frame of the silence");
    output.write(&bytes(&spoken));
    assert_eq!(band.block(3), spoken);
    // What is dropped is not played, and neither is what a closed output had left.
    output.write(&bytes(&spoken));
    output.drop_unplayed();
    assert_eq!(band.block(4), silence, "dropped");
    output.write(&bytes(&spoken));
    drop(output);
    assert_eq!(band.block(5), silence, "closed");
    assert_eq!(sound.lost(), None);
}

/// The age of a buffer follows from the block's own time: a block the socket brings late is
/// that much older, and one that comes at once is not.
#[test]
fn the_age_of_a_buffer_counts_from_the_time_of_its_block() {
    let (mut band, mut sound) = BandEnd::joined();
    let mut input = AudioInputSeam::open(&mut sound, program::INPUT);
    let now_s = || {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        now.as_secs_f64()
    };
    let still = [0; 4 * BLOCK];
    for (number, late_ms) in [(0, 0), (1, 400)] {
        let at = now_s();
        let block = packed(at, number, &still);
        // Half of the block is under way while the socket delays the rest.
        band.gives(&block[..BLOCK_BYTES / 2]);
        thread::sleep(Duration::from_millis(late_ms));
        band.gives(&block[BLOCK_BYTES / 2..]);
        let buffer = buffers(&mut *input, 1).remove(0);
        let passed_ms = (now_s() - at) * 1000.0;
        let age_ms = buffer.age_ms.expect("an age");
        assert!(
            (late_ms as f64 - 1.0..=passed_ms + 1.0).contains(&age_ms),
            "{age_ms} ms, given {passed_ms} ms after its time"
        );
        band.takes();
    }
    assert_eq!(sound.lost(), None);
}

/// After right blocks the band gives these bytes: the loss is named, the program gets nothing of
/// them and nothing more, and gives the band nothing more.
#[track_caller]
fn lost_by(wrong: &[u8], reason: &str) {
    let (mut band, mut sound) = BandEnd::joined();
    let mut input = AudioInputSeam::open(&mut sound, program::INPUT);
    let mut output = AudioOutputSeam::open(&mut sound, program::OUTPUT, 48_000);
    for number in 0..5 {
        band.block(number);
    }
    assert_eq!(buffers(&mut *input, 5).len(), 5);
    output.write(&bytes(&of_band(1000)));
    band.gives(wrong);
    common::wait_until("the loss", || sound.lost().is_some());
    let lost = sound.lost().expect("the loss");
    assert!(lost.contains(reason), "{lost}");
    assert!(band.sees_the_end());
    assert_eq!(input.events(), [], "nothing more flows");
    assert_eq!(output.frames_played(), 0, "nothing more is played");
}

/// The bytes of the next block move up, as they do where a sample is left out on the way.
#[test]
fn a_block_of_the_band_with_one_sample_left_out_is_a_loss() {
    for left_out in [0, 200, BLOCK - 1] {
        let mut wrong = band_block(5);
        let at = BLOCK_BYTES - 4 * (BLOCK - left_out);
        wrong.drain(at..at + 4);
        wrong.extend(&band_block(6)[..4]);
        lost_by(&wrong, "came changed");
    }
}

#[test]
fn a_block_of_the_band_with_one_sample_altered_is_a_loss() {
    let mut altered = of_band(5);
    altered[200] += 1.0 / 8_388_608.0;
    let mut wrong = band_block(5);
    wrong.splice(BLOCK_BYTES - 4 * BLOCK.., bytes(&altered));
    lost_by(&wrong, "came changed");
}

#[test]
fn two_swapped_blocks_of_the_band_are_a_loss() {
    let wrong = [band_block(6), band_block(5)].concat();
    lost_by(&wrong, "block 6 of the band came after Some(4)");
}

/// The same block twice is no next one either.
#[test]
fn a_block_of_the_band_given_again_is_a_loss() {
    lost_by(&band_block(4), "block 4 of the band came after Some(4)");
}

#[test]
fn the_end_of_the_band_while_the_program_has_its_sound_is_a_loss() {
    let (mut band, sound) = BandEnd::joined();
    band.block(0);
    band.link = None;
    common::wait_until("the loss", || sound.lost().is_some());
    let lost = sound.lost().expect("the loss");
    assert!(
        lost.contains("no block of the band after Some(0)"),
        "{lost}"
    );
}

/// A program that leaves between two blocks has given each one whole: the band reads its end and
/// no part of a block. It stays as long as one of its streams does, and may join again.
#[test]
fn a_program_that_leaves_between_two_blocks_leaves_none_half_given() {
    let (mut band, mut sound) = BandEnd::joined();
    let input = AudioInputSeam::open(&mut sound, program::INPUT);
    drop(sound);
    band.block(0);
    drop(input);
    band.gives(&band_block(1));
    assert!(band.sees_the_end());
    let again = band.listener.local_addr().unwrap().to_string();
    let sound = BandSound::join(&again).unwrap();
    band.link = Some(band.listener.accept().unwrap().0);
    band.block(2);
    assert_eq!(sound.lost(), None);
}

#[test]
fn no_other_audio_endpoint_has_the_sound_of_the_band() {
    let (mut band, mut sound) = BandEnd::joined();
    let mut input = AudioInputSeam::open(&mut sound, "{another}");
    let mut output = AudioOutputSeam::open(&mut sound, "{another}", 48_000);
    assert_eq!(output.state(), AudioOutputState::Missing);
    output.write(&bytes(&of_band(1000)));
    assert_eq!(band.block(0), [0.0; BLOCK]);
    assert_eq!(input.events(), [AudioInputEvent::Missing]);
}

#[test]
fn what_an_output_plays_is_heard_from_the_listening_on_and_what_it_drops_is_not() {
    let clock = TestClock::at(T0);
    let mut audio = TestAudio::new(clock.clone(), Band::default(), Record::default());
    let mut output = AudioOutputSeam::open(&mut audio, program::OUTPUT, 48_000);
    // 10 ms of each value on the first channel; the second channel is another.
    let frames = |value: f32| {
        [value.to_le_bytes(), 9f32.to_le_bytes()]
            .concat()
            .repeat(480)
    };
    output.write(&frames(1.0));
    clock.step(10);
    assert_eq!(output.frames_played(), 480);
    audio.listen();
    output.write(&frames(2.0));
    output.write(&frames(3.0));
    clock.step(15);
    output.drop_unplayed();
    output.write(&frames(4.0));
    clock.step(10);
    assert_eq!(output.frames_played(), 480 + 720 + 480);
    let expected = [vec![2.0; 480], vec![3.0; 240], vec![4.0; 480]].concat();
    assert_eq!(audio.heard(), expected);
}

#[test]
fn the_flex_stand_in_opens_slices_up_to_its_offer() {
    let clock = TestClock::at(T0);
    let record = Record::default();
    let mut flex = FlexStandIn::new(2, clock, Band::default(), record.clone());
    let place = FlexPlace {
        flex_radio_address: None,
        flex_discovery_address: None,
    };
    flex.begin_search(place.clone());
    assert!(
        matches!(&flex.reports()[..], [FlexReport::RadioFound(found)]
        if found.slices_offered == 2)
    );
    flex.begin_attempt(FlexSetup {
        place,
        flex_register_port: None,
        gui_client: None,
        slices_before: Vec::new(),
    });
    let opened = flex.reports();
    let Some(FlexReport::SessionOpened { abilities, .. }) = opened.last() else {
        panic!("{opened:?}");
    };
    assert!(
        !abilities.contains(&RadioAbility::KeyOverLink),
        "keyed over no link"
    );
    assert!(abilities.contains(&RadioAbility::DataRadioMode));
    for _ in 0..2 {
        flex.begin_command(FlexCommand::OpenSlice);
        assert!(matches!(
            &flex.reports()[..],
            [FlexReport::SliceOpened(_), FlexReport::CommandEnded(Ok(()))]
        ));
    }
    flex.begin_command(FlexCommand::OpenSlice);
    assert!(matches!(
        &flex.reports()[..],
        [FlexReport::CommandEnded(Err(_))]
    ));
    assert_eq!(flex.slices(), vec!['A', 'B']);
    flex.slice_goes('B');
    assert_eq!(flex.reports(), vec![FlexReport::SliceGone('B')]);
}

/// A reader that is held up gets the audio that waited, stamped with the moment its first frame
/// came and not with that of the read.
#[test]
fn an_audio_packet_of_the_flex_read_late_is_stamped_with_the_moment_of_its_first_frame() {
    let clock = TestClock::at(T0);
    let mut flex = FlexStandIn::new(2, clock.clone(), Band::default(), Record::default());
    flex.begin_attempt(FlexSetup {
        place: FlexPlace {
            flex_radio_address: None,
            flex_discovery_address: None,
        },
        flex_register_port: None,
        gui_client: None,
        slices_before: Vec::new(),
    });
    flex.begin_command(FlexCommand::OpenSlice);
    flex.begin_command(FlexCommand::OpenAudioStreams);
    // The wait before each read, the first frame read and its moment after the opening.
    for (waited_ms, first_frame, came_ms) in [(100, 0, 0), (2500, 4800, 100), (20, 124_800, 2600)] {
        clock.step(waited_ms);
        let packets = flex.audio_packets('A', TimeOfDayMs(clock.now()));
        let [packet] = &packets[..] else {
            panic!("one packet: {}", packets.len());
        };
        assert_eq!(packet.first_frame, first_frame);
        // Two channels at 48 000 frames a second.
        assert_eq!(packet.samples.len(), waited_ms as usize * 48 * 2);
        assert_eq!(packet.arrival_time_ms, Some((T0 + came_ms) as f64));
    }
}

#[test]
fn a_flex_slice_that_keeps_its_dial_ends_a_tuning_with_readback_mismatch() {
    let clock = TestClock::at(T0);
    let mut flex = FlexStandIn::new(2, clock, Band::default(), Record::default());
    let place = FlexPlace {
        flex_radio_address: None,
        flex_discovery_address: None,
    };
    flex.begin_attempt(FlexSetup {
        place,
        flex_register_port: None,
        gui_client: None,
        slices_before: Vec::new(),
    });
    flex.begin_command(FlexCommand::OpenSlice);
    let _ = flex.reports();
    let tune = |dial: f64| FlexCommand::TuneSlice {
        letter: 'A',
        dial_frequency_hz: Some(dial),
        radio_mode: program::USB_DATA,
    };
    flex.begin_command(tune(14_074_000.0));
    assert_eq!(
        flex.reports().last(),
        Some(&FlexReport::CommandEnded(Ok(()))),
        "a dial taken"
    );
    flex.dial_kept('A', 14_100_000.0);
    let _ = flex.reports();
    flex.begin_command(tune(14_074_000.0));
    let ended = flex.reports();
    assert!(
        ended.contains(&FlexReport::DialFrequency {
            letter: 'A',
            dial_frequency_hz: 14_100_000.0
        }),
        "the status shows the dial kept: {ended:?}"
    );
    assert_eq!(
        ended.last(),
        Some(&FlexReport::CommandEnded(Err(
            wsjt_rust_radiocontroller::FlexCommandFailure::ReadbackMismatch
        ))),
    );
    flex.begin_command(tune(14_100_000.0));
    assert_eq!(
        flex.reports().last(),
        Some(&FlexReport::CommandEnded(Ok(()))),
        "the dial it keeps is confirmed"
    );
}

#[test]
fn a_flex_search_that_takes_time_answers_at_its_time_and_not_after_a_close() {
    let clock = TestClock::at(T0);
    let mut flex = FlexStandIn::new(2, clock.clone(), Band::default(), Record::default());
    flex.set(|f| f.search_takes_ms = 1000);
    let place = FlexPlace {
        flex_radio_address: None,
        flex_discovery_address: None,
    };
    flex.begin_search(place.clone());
    clock.step(999);
    assert!(flex.reports().is_empty(), "nothing before its time");
    clock.step(1);
    assert!(matches!(&flex.reports()[..], [FlexReport::RadioFound(_)]));
    assert!(flex.reports().is_empty(), "answered once");
    flex.begin_search(place);
    flex.close();
    assert_eq!(flex.reports(), vec![FlexReport::Closed]);
    clock.step(2000);
    assert!(flex.reports().is_empty(), "a closed search does not answer");
}

#[test]
fn a_download_gives_the_tests_file_and_without_one_no_connection() {
    let (answers, answered) = std::sync::mpsc::channel();
    let file = FileToFetch::default();
    let mut download = TestDownload::new(answers, file.clone());
    let mut asked = |id: u64| {
        download.country_file_query(CountryFileQuery {
            query: CountryFileQueryId(id),
            source_url: CountryFileQuery::SOURCE_URL.into(),
            answer_max_seconds: 1,
        });
        answered.try_recv().expect("an answer at once")
    };
    let without = asked(1);
    assert_eq!(without.query, CountryFileQueryId(1));
    assert_eq!((without.status, without.body), (None, None));
    file.is("a file");
    let with = asked(2);
    assert_eq!(with.query, CountryFileQueryId(2));
    assert_eq!(with.status, Some(200));
    assert_eq!(with.body.expect("a body").bytes, b"a file");
}

#[test]
fn the_settings_of_a_test_listen_on_a_port_of_their_own() {
    let folder = TestFolder::new();
    let (ends, _kept) = std::sync::mpsc::channel();
    let storage = TestStorage::new(
        folder.path().to_owned(),
        ends,
        Arc::default(),
        Arc::default(),
        Arc::default(),
        None,
    );
    let KeptRead::Read(KeptPart::ShackSettings(first)) =
        storage.read(None, KeptPartKind::ShackSettings)
    else {
        panic!("the first settings");
    };
    assert_ne!(first.web_bind, wsjt_rust_settings::ShackSettings::WEB_BIND);
    assert!(first.web_bind.starts_with("127.0.0.1:"));
    assert_eq!(first.callsign, program::CALLSIGN);
    // The settings a test puts are read back with the port of the run.
    program::put_settings(
        folder.path(),
        program::first_settings("127.0.0.1:8080".into()),
    );
    let kept = program::kept_settings(folder.path()).expect("the settings kept");
    assert_eq!(kept.web_bind, "127.0.0.1:8080");
    let KeptRead::Read(KeptPart::ShackSettings(read)) =
        storage.read(None, KeptPartKind::ShackSettings)
    else {
        panic!("the settings read");
    };
    assert_eq!(read.web_bind, first.web_bind);
    // Settings nobody can read: the first ones, never the product's own port.
    std::fs::write(folder.join("shack_settings.json"), "unusable").expect("a file of the test");
    let KeptRead::Read(KeptPart::ShackSettings(read)) =
        storage.read(None, KeptPartKind::ShackSettings)
    else {
        panic!("the first settings");
    };
    assert_eq!(read, first);
}

/// Moves the files a, link-traffic.log, b and c in this order into a folder of their own, and gives
/// which of the moves were made.
fn moved(moves: FileMoves, record: &Record) -> Vec<bool> {
    let folder = TestFolder::new();
    let into = folder.join("into");
    std::fs::create_dir(&into).expect("a folder of the test");
    let mut seam = TestFileMove::new(moves, record.clone());
    let names = ["a", "link-traffic.log", "b", "c"];
    names
        .map(|name| {
            let (from, to) = (folder.join(name), into.join(name));
            std::fs::write(&from, name).expect("a file of the test");
            let made = seam.move_file(&from, &to).is_ok();
            assert_eq!((from.exists(), to.exists()), (!made, made), "{name}");
            made
        })
        .to_vec()
}

#[test]
fn the_moves_of_files_are_made_fail_or_end_the_program_where_the_test_says() {
    let record = Record::default();
    let moved = |moves| moved(moves, &record);
    assert_eq!(moved(FileMoves::Made), [true; 4]);
    let one = FileMoves::OneFails { after: 0 };
    assert_eq!(moved(one), [false, true, true, true]);
    // The second one is of the link byte log, whose loss is no failure: the next one fails.
    let one = FileMoves::OneFails { after: 1 };
    assert_eq!(moved(one), [true, true, false, true]);
    let all = FileMoves::AllFail { after: 1 };
    assert_eq!(moved(all), [true, false, false, false]);
    assert_eq!(record.len(), 0, "no end of the program yet");
    let ends = || moved(FileMoves::ProgramEnds { after: 2 });
    let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(ends));
    assert!(ended.is_err());
    assert_eq!(record.all(), [Happened::ProgramEndsInMiddle]);
}

/// As at the starts of one program: the move that fails is the second of them all.
#[test]
fn a_clone_of_the_file_moves_counts_on() {
    let folder = TestFolder::new();
    let first = TestFileMove::new(FileMoves::OneFails { after: 1 }, Record::default());
    let mut made = Vec::new();
    for name in ["a", "b", "c"] {
        std::fs::write(folder.join(name), name).expect("a file of the test");
        let to = folder.join(&format!("{name}-moved"));
        made.push(first.clone().move_file(&folder.join(name), &to).is_ok());
    }
    assert_eq!(made, [true, false, true]);
}

#[test]
fn the_log_file_of_a_callsign_and_its_station_location_are_named() {
    let folder = TestFolder::new();
    let name = |callsign| {
        let path = program::log_file_of(folder.path(), callsign);
        assert_eq!(path.parent(), Some(folder.path()));
        path.file_name().unwrap().to_string_lossy().into_owned()
    };
    assert_eq!(name("K2DEF"), "wsjt-rust-shacklog-K2DEF.adi");
    assert_eq!(
        program::log_file(folder.path()),
        folder.join(&name("K1ABC"))
    );
    let change = program::station_locations(&[("K1ABC", "Home"), ("K2DEF", "Hut")]);
    let SettingChange::LotwStationLocations(locations) = change else {
        panic!("{change:?}");
    };
    let read: Vec<_> = locations.iter().map(|l| (&*l.callsign, &*l.name)).collect();
    assert_eq!(read, [("K1ABC", "Home"), ("K2DEF", "Hut")]);
}

/// The operator's first start: no callsign while the settings ask, nor in those created.
#[test]
fn a_start_without_settings_has_the_first_callsign_the_test_gives() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    assert_eq!(start.first_callsign, program::CALLSIGN);
    start.first_callsign = String::new();
    let program = TestProgram::start(&start);
    program.wait_asking();
    assert_eq!(program.callsign().as_deref(), Some(""));
    assert!(program::taken(&program.create_settings()));
    program.wait_in_service();
    assert_eq!(program.settings_kept().callsign, "");
}

/// The restart of the shack as the tests follow it: what is shown is the new run's, and an end of
/// the program that does not come is told.
#[test]
fn a_test_program_follows_the_new_run_and_sees_its_end() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    assert!(!program.run_ended());
    let before = Arc::clone(&program.uis);
    program.callsign_changed(program::NEW_CALLSIGN);
    assert!(
        !Arc::ptr_eq(&before, &program.uis),
        "the UIs of the new run"
    );
    program.wait_in_service();
    assert!(!program.run_ended());
    assert_eq!(program.callsign().as_deref(), Some(program::NEW_CALLSIGN));
    program.close();
    assert!(program.run_ended());
}

#[test]
#[should_panic(expected = "the program did not end with the shack")]
fn a_shack_that_starts_again_is_no_end_of_the_program() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    let _answer = program.save(vec![SettingChange::Callsign(program::NEW_CALLSIGN.into())]);
    // The last life of the run before, or the new run's: neither is the program's end.
    program.ends_within(Duration::from_secs(2));
}

#[test]
fn the_programs_of_the_pc_start_where_the_test_has_them_and_are_recorded() {
    let start = |edge, default_browser| {
        let record = Record::default();
        let mut programs = TestStartProgram {
            edge,
            default_browser,
            record: record.clone(),
        };
        let started = [
            programs.start("msedge", &["a".into()]).is_ok(),
            programs.open_in_default_browser("http://a").is_ok(),
        ];
        assert_eq!(started, [edge, default_browser]);
        record.all()
    };
    let by_edge = Happened::ProgramStarted("msedge".into(), vec!["a".into()]);
    let by_default = Happened::DefaultBrowser("http://a".into());
    assert_eq!(start(true, false), [by_edge]);
    assert_eq!(start(false, true), [by_default]);
    assert_eq!(start(false, false), []);
}

#[test]
fn a_gate_stops_a_shack_until_released() {
    let gate = Arc::new(Gate::default());
    assert!(!gate.is_reached());
    // An earlier run went through: reached, and nobody stands there.
    gate.pass();
    assert!(gate.is_reached() && !gate.is_waiting());
    gate.hold();
    assert!(!gate.is_waiting());
    let (went, gone) = std::sync::mpsc::channel();
    let passed = Arc::clone(&gate);
    thread::spawn(move || {
        passed.pass();
        let _ = went.send(());
    });
    common::wait_until("a shack at the gate", || gate.is_waiting());
    assert!(gone.recv_timeout(Duration::from_millis(100)).is_err());
    gate.release();
    gone.recv_timeout(common::HANGS).expect("it goes on");
    assert!(!gate.is_waiting());
}

/// First between the runs, then, held anew, before the new run listens.
#[test]
fn a_test_program_stops_between_its_runs_and_before_the_new_one_listens() {
    let folder = TestFolder::new();
    let mut program =
        TestProgram::start(&Start::in_folder(&folder, RadioSetup::Cat).with_settings());
    program.wait_in_service();
    let address = program.program().origin().expect("the origin");
    let address = address.trim_start_matches("http://").to_owned();
    program.listen_gate.hold();
    program.stops_between_two_runs(program::NEW_CALLSIGN);
    assert!(program.run_ended());
    assert!(!program.listen_gate.is_waiting(), "no new run yet");
    drop(TcpListener::bind(&address).expect("nothing listens"));
    program.restart_gate.release();
    common::wait_until("the new run before it listens", || {
        program.listen_gate.is_waiting()
    });
    assert_eq!(program.program().origin(), None);
    program.listen_gate.release();
    program.runs_again();
    program.wait_in_service();
    assert_eq!(program.callsign().as_deref(), Some(program::NEW_CALLSIGN));
}

#[test]
fn settings_files_are_untouched_until_one_is_read_or_kept() {
    let folder = TestFolder::new();
    let touched_by = |touch: &dyn Fn(&mut TestStorage)| {
        let keepings: Arc<Keepings> = Arc::default();
        let mut storage = TestStorage::new(
            folder.path().to_owned(),
            std::sync::mpsc::channel().0,
            Arc::default(),
            Arc::default(),
            Arc::clone(&keepings),
            None,
        );
        assert!(keepings.untouched());
        touch(&mut storage);
        !keepings.untouched()
    };
    assert!(touched_by(&|s| {
        let _ = s.named_directory();
    }));
    assert!(touched_by(&|s| {
        let _ = s.holds_settings(None);
    }));
    assert!(touched_by(&|s| {
        let _ = s.read(None, KeptPartKind::ShackSettings);
    }));
    let nothing = || wsjt_rust_settings::KeepStep::Parts {
        directory: None,
        set_aside: Vec::new(),
        removed: Vec::new(),
        parts: Vec::new(),
    };
    assert!(touched_by(
        &|s| s.keep(wsjt_rust_settings::KeepingId(1), nothing())
    ));
}

/// A keeping of the first settings of a test.
fn first_settings_kept() -> wsjt_rust_settings::KeepStep {
    let first = program::first_settings("127.0.0.1:8080".into());
    wsjt_rust_settings::KeepStep::Parts {
        directory: None,
        set_aside: Vec::new(),
        removed: Vec::new(),
        parts: vec![KeptPart::ShackSettings(Box::new(first))],
    }
}

/// The keepings are those of a storage beside the program's, counted and held with them. Written one
/// after the other, so many take the PC far longer than the threads need to follow a step.
#[test]
fn the_clock_stands_while_the_settings_are_being_kept_but_not_while_an_end_is_held() {
    use std::sync::atomic::Ordering;
    use wsjt_rust_settings::KeepingId;
    const MANY: u64 = 50;
    let folder = TestFolder::new();
    let program = TestProgram::start(&Start::in_folder(&folder, RadioSetup::Cat).with_settings());
    program.wait_in_service();
    let (ends, ended) = std::sync::mpsc::channel();
    let mut storage = TestStorage::new(
        folder.join("beside"),
        ends,
        Arc::clone(&program.storage_hold),
        Arc::clone(&program.storage_ends_held),
        Arc::clone(&program.keepings),
        None,
    );
    for id in 1..=MANY {
        storage.keep(KeepingId(id), first_settings_kept());
    }
    program.run(1);
    let ends_given = ended.try_iter().count() as u64;
    assert_eq!(ends_given, MANY, "the step waits for each");

    program.storage_hold.store(true, Ordering::SeqCst);
    let held = program.storage_ends_held.load(Ordering::SeqCst);
    // The second one waits behind the end held.
    for id in [MANY + 1, MANY + 2] {
        storage.keep(KeepingId(id), first_settings_kept());
    }
    common::wait_until("the end held", || {
        program.storage_ends_held.load(Ordering::SeqCst) > held
    });
    let before = program.clock.now();
    program.run(program::STEP_MS);
    assert_eq!(program.clock.now(), before + program::STEP_MS);
    assert!(ended.try_recv().is_err(), "still held");

    program.storage_hold.store(false, Ordering::SeqCst);
    program.run(1);
    assert_eq!(ended.try_iter().count(), 2, "let go, both are waited for");
}

#[test]
fn a_keeping_end_waits_while_held_and_is_counted() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let folder = TestFolder::new();
    let (ends, ended) = std::sync::mpsc::channel();
    let hold = Arc::new(AtomicBool::new(true));
    let ends_held: Arc<AtomicUsize> = Arc::default();
    let keepings: Arc<Keepings> = Arc::default();
    let mut storage = TestStorage::new(
        folder.path().to_owned(),
        ends,
        Arc::clone(&hold),
        Arc::clone(&ends_held),
        Arc::clone(&keepings),
        None,
    );
    // It gives the path of its directory, so that the settings can ask.
    let path = storage.absolute_path(None);
    assert_eq!(Some(path.as_str()), folder.path().to_str());
    let kept = || program::kept_settings(folder.path()).is_some();
    assert_eq!(keepings.read_between(kept), Some(false), "none asked for");
    let again = first_settings_kept();
    storage.keep(wsjt_rust_settings::KeepingId(1), first_settings_kept());
    common::wait_until("the end held", || ends_held.load(Ordering::SeqCst) == 1);
    assert_eq!(keepings.read_between(kept), Some(true), "it has ended");
    let read_while_one_begins =
        keepings.read_between(|| storage.keep(wsjt_rust_settings::KeepingId(2), again));
    assert_eq!(read_while_one_begins, None, "a read beside a keeping");
    assert!(
        ended.recv_timeout(Duration::from_millis(100)).is_err(),
        "it waits"
    );
    hold.store(false, Ordering::SeqCst);
    let (id, _) = ended.recv_timeout(common::HANGS).expect("the end given on");
    assert_eq!(id, wsjt_rust_settings::KeepingId(1));
    assert_eq!(ends_held.load(Ordering::SeqCst), 1);
}

#[test]
fn the_pcs_end_has_reached_the_session_window_and_its_call_waits_for_the_release() {
    let (session, window) = SessionWindow::made_by_the_product();
    let session = Mutex::new(session);
    assert!(!session.lock().unwrap().ends());
    let returned = window.session_ends(&session);
    assert!(session.lock().unwrap().ends(), "the end has reached it");
    assert!(
        returned.recv_timeout(Duration::from_millis(100)).is_err(),
        "the PC's call waits"
    );
    session.lock().unwrap().released();
    returned
        .recv_timeout(common::HANGS)
        .expect("the PC's call returns");
    drop(session);
    assert!(!window.is_there(), "the window goes with its session");
}

#[test]
fn the_thread_pace_holds_a_thread_until_released() {
    let pace = Arc::new(TestPace::default());
    pace.hold(ShackThread::Radio);
    let (went, gone) = std::sync::mpsc::channel();
    let held = Arc::clone(&pace);
    thread::spawn(move || {
        held.before_events(ShackThread::Radio);
        let _ = went.send(());
    });
    pace.wait_held(ShackThread::Radio);
    pace.before_events(ShackThread::Shack);
    assert!(gone.recv_timeout(Duration::from_millis(100)).is_err());
    pace.release(ShackThread::Radio);
    gone.recv_timeout(common::HANGS)
        .expect("the thread goes on");
}

/// A thread of the stand-in shack: it takes rounds until the test says it ends, and counts them.
fn rounds_of(pace: &Arc<TestPace>, thread: ShackThread) -> std::sync::mpsc::Sender<()> {
    let (end, ends) = std::sync::mpsc::channel::<()>();
    let pace = Arc::clone(pace);
    thread::spawn(move || {
        while matches!(ends.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)) {
            pace.before_events(thread);
            thread::sleep(Duration::from_millis(2));
        }
    });
    end
}

#[test]
fn the_thread_pace_lets_a_held_thread_take_one_round() {
    let pace = Arc::new(TestPace::default());
    pace.hold(ShackThread::Log);
    let _end = rounds_of(&pace, ShackThread::Log);
    pace.wait_held(ShackThread::Log);
    let before = pace.rounds(ShackThread::Log);
    pace.let_one_round(ShackThread::Log);
    assert_eq!(pace.rounds(ShackThread::Log), before + 1, "one round");
    thread::sleep(Duration::from_millis(100));
    assert_eq!(pace.rounds(ShackThread::Log), before + 1, "held again");
    pace.release(ShackThread::Log);
    common::wait_until("the thread goes on", || {
        pace.rounds(ShackThread::Log) > before + 2
    });
}

/// A thread slower than any fixed wait: the step ends with its next round.
#[test]
fn a_step_of_the_clock_waits_for_the_round_of_a_slow_thread() {
    let pace = Arc::new(TestPace::default());
    let (go, goes) = std::sync::mpsc::channel::<()>();
    let taken = Arc::clone(&pace);
    let slow = thread::spawn(move || {
        taken.before_events(ShackThread::Log);
        goes.recv().unwrap();
        thread::sleep(Duration::from_millis(700));
        taken.before_events(ShackThread::Log);
    });
    common::wait_until("its first round", || pace.rounds(ShackThread::Log) == 1);
    let step = || go.send(()).unwrap();
    pace.follow(1, step, || false);
    assert_eq!(pace.rounds(ShackThread::Log), 2);
    slow.join().unwrap();
}

/// Neither a thread that has ended, nor one held, nor any once the shack is over.
#[test]
fn a_step_of_the_clock_does_not_wait_for_a_thread_that_begins_no_round() {
    let pace = Arc::new(TestPace::default());
    let (end, ends) = std::sync::mpsc::channel::<()>();
    let taken = Arc::clone(&pace);
    let ending = thread::spawn(move || {
        taken.before_events(ShackThread::Station(A));
        let _ = ends.recv();
    });
    common::wait_until("its round", || pace.rounds(ShackThread::Station(A)) == 1);
    // Over before its end, then its end while the step waits.
    pace.follow(1, || {}, || true);
    pace.follow(1, || end.send(()).unwrap(), || false);
    ending.join().unwrap();
    pace.follow(1, || {}, || false);
    pace.hold(ShackThread::Log);
    let _log = rounds_of(&pace, ShackThread::Log);
    pace.wait_held(ShackThread::Log);
    pace.follow(1, || {}, || false);
    pace.release_all();
}

/// A decoder's thread with a decoder run at work, begun when this returns: the run goes on to its
/// end once the test says so or drops the sender. As after a restart, its EndGiven never comes.
fn decoder_run(
    pace: &Arc<TestPace>,
    ft8_decoder_run: Option<FT8DecoderRun>,
    before_end: impl FnOnce() + Send + 'static,
) -> std::sync::mpsc::Sender<()> {
    let (end, ends) = std::sync::mpsc::channel::<()>();
    let (begun, begins) = std::sync::mpsc::channel();
    let pace = Arc::clone(pace);
    let at = move |point| DecoderStep {
        period_start_ms: T0,
        ft8_decoder_run,
        point,
    };
    thread::spawn(move || {
        pace.reached(at(DecoderPoint::Begun));
        begun.send(()).unwrap();
        let _ = ends.recv();
        pace.reached(at(DecoderPoint::MessageGiven));
        pace.reached(at(DecoderPoint::HaltPoint));
        before_end();
        pace.reached(at(DecoderPoint::BeforeEnd));
    });
    begins.recv_timeout(common::HANGS).expect("the run begun");
    end
}

/// Beside a thread that takes its rounds, and with no thread to wait for.
#[test]
fn a_step_of_the_clock_waits_for_the_end_of_a_decoder_run_at_work() {
    use std::sync::atomic::{AtomicBool, Ordering};
    for with_thread in [true, false] {
        let pace = Arc::new(TestPace::default());
        let _log = with_thread.then(|| rounds_of(&pace, ShackThread::Log));
        common::wait_until("a round", || {
            !with_thread || pace.rounds(ShackThread::Log) > 0
        });
        let ending = Arc::new(AtomicBool::new(false));
        let ends = Arc::clone(&ending);
        let end = decoder_run(&pace, Some(FT8DecoderRun::First), move || {
            thread::sleep(Duration::from_millis(700));
            ends.store(true, Ordering::SeqCst);
        });
        pace.follow(1, || end.send(()).unwrap(), || false);
        assert!(ending.load(Ordering::SeqCst), "thread: {with_thread}");
        assert!(pace.decoders_at_work().is_empty());
        assert_eq!(pace.decoder_runs(), 1);
        // The next step has no decoder run to wait for.
        pace.follow(1, || {}, || false);
    }
}

/// Neither where it is over before the step, nor where it is over while the step waits.
#[test]
fn a_step_of_the_clock_does_not_wait_for_a_decoder_run_once_the_shack_is_over() {
    let pace = Arc::new(TestPace::default());
    let _end = decoder_run(&pace, Some(FT8DecoderRun::Final), || {});
    pace.follow(1, || {}, || true);
    let looks = std::cell::Cell::new(0);
    let over_later = || {
        looks.set(looks.get() + 1);
        looks.get() > 5
    };
    pace.follow(1, || {}, over_later);
    assert_eq!(looks.get(), 6, "it waited until then");
    assert_eq!(pace.decoders_at_work().len(), 1, "still at work");
}

/// Of three decoder runs the one that has ended is not named.
#[test]
fn a_step_of_the_clock_that_waits_too_long_says_for_what() {
    let pace = Arc::new(TestPace::default());
    pace.before_events(ShackThread::Log);
    let _second = decoder_run(&pace, Some(FT8DecoderRun::Second), || {});
    let _ft4 = decoder_run(&pace, None, || {});
    drop(decoder_run(&pace, Some(FT8DecoderRun::First), || {}));
    common::wait_until("the end of the first", || {
        pace.decoders_at_work().len() == 2
    });
    let followed = pace.try_follow(1, || {}, || false, Duration::from_millis(50));
    let mut missing = followed.expect_err("nothing came");
    missing.sort();
    let expected = [
        "a round of Log".to_owned(),
        format!("the end of the decoder run FT4 of the period {T0}"),
        format!("the end of the decoder run FT8 Second of the period {T0}"),
    ];
    assert_eq!(missing, expected);
}

/// The thread that waits is itself held up for longer than the guard allows, as where the PC gives
/// the process no time. A round that begins only after that ends the step all the same, and one that
/// never begins is still a hang, for which the time held up does not count.
#[test]
fn a_step_of_the_clock_held_up_itself_waits_on_and_still_finds_a_thread_that_hangs() {
    const MAX: Duration = Duration::from_millis(1000);
    const HELD_UP: Duration = Duration::from_millis(1500);
    for round_comes in [true, false] {
        let pace = Arc::new(TestPace::default());
        let (go, goes) = mpsc::channel::<()>();
        let (end, ends) = mpsc::channel::<()>();
        let taken = Arc::clone(&pace);
        let late = thread::spawn(move || {
            taken.before_events(ShackThread::Log);
            if goes.recv().is_ok() {
                taken.before_events(ShackThread::Log);
            }
            // It has not ended while the step waits: an end would do as well as a round.
            let _ = ends.recv();
        });
        common::wait_until("its first round", || pace.rounds(ShackThread::Log) == 1);
        // `over` is asked by the thread that waits: once before its first look at the rounds, then at
        // each look.
        let asked = std::cell::Cell::new(0);
        let over = || {
            asked.set(asked.get() + 1);
            match asked.get() {
                1 => thread::sleep(HELD_UP),
                3 if round_comes => go.send(()).unwrap(),
                _ => {}
            }
            false
        };
        let began = std::time::Instant::now();
        let followed = pace.try_follow(1, || {}, over, MAX);
        if round_comes {
            assert_eq!(followed, Ok(()));
            assert_eq!(pace.rounds(ShackThread::Log), 2);
        } else {
            assert_eq!(followed, Err(vec!["a round of Log".to_owned()]));
            let least = HELD_UP + MAX - common::HangGuard::LOOK_COUNTS_MAX;
            assert!(began.elapsed() >= least, "the time held up counted");
        }
        drop((go, end));
        late.join().unwrap();
    }
}

/// One long stop between two looks counts as one look, and looks that find nothing end the guard.
#[test]
fn a_hang_guard_counts_no_stop_between_two_looks_and_ends_all_the_same() {
    let mut guard = common::HangGuard::new(Duration::from_millis(500));
    thread::sleep(Duration::from_millis(800));
    assert!(!guard.is_over(), "held up: {}", guard.times());
    let mut looks = 1;
    while !guard.is_over() {
        looks += 1;
        assert!(looks < 1000, "it never ends: {}", guard.times());
        thread::sleep(Duration::from_millis(5));
    }
    assert!(looks >= 4, "{looks} looks, {}", guard.times());
}

#[test]
fn what_comes_over_a_channel_is_received_and_what_never_comes_is_not_waited_for_without_end() {
    let (give, take) = mpsc::channel();
    give.send(1).unwrap();
    assert_eq!(common::receive(&take, common::HANGS), Some(1));
    // The sender is there and gives nothing.
    assert_eq!(common::receive(&take, Duration::from_millis(50)), None);
    drop(give);
    assert_eq!(common::receive(&take, common::HANGS), None);
}

/// The decoders of a TestProgram are at its pace: a decoder slower than many steps of the clock
/// has ended its run when the step ends.
#[test]
fn the_clock_of_a_test_program_waits_for_its_decoder() {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    program.pace.slow_decoder(Duration::from_secs(2));
    let before = program.pace.decoder_runs();
    program.run_until("a decoder run", |p| p.pace.decoder_runs() > before);
    program.run(program::STEP_MS);
    assert_eq!(program.pace.decoders_at_work(), Vec::<String>::new());
}

#[test]
fn the_thread_pace_releases_every_held_thread_at_once() {
    let pace = Arc::new(TestPace::default());
    pace.hold(ShackThread::Log);
    pace.hold(ShackThread::Radio);
    let _log = rounds_of(&pace, ShackThread::Log);
    let _radio = rounds_of(&pace, ShackThread::Radio);
    pace.wait_held(ShackThread::Log);
    pace.wait_held(ShackThread::Radio);
    let (log, radio) = (
        pace.rounds(ShackThread::Log),
        pace.rounds(ShackThread::Radio),
    );
    pace.release_all();
    common::wait_until("both go on", || {
        pace.rounds(ShackThread::Log) > log + 1 && pace.rounds(ShackThread::Radio) > radio + 1
    });
}

// ---------------------------------------------------------------------------------------------
// The judgement of the thin link (common::budget).

/// The judgement of the run above can fail: a link of half the width does not keep up with the same
/// load.
#[test]
fn half_the_width_does_not_keep_up_with_the_busy_band() {
    let half = BITS_PER_SECOND / 2;
    let mut shown = ThinPages::open_at(half);
    let measured = shown.keeps_up(BUSY_STATIONS);
    println!("{BUSY_STATIONS} stations at {half} bit/s: {measured:?}");
    measured.expect_err("half the width is refused");
}

/// A socket the shack ends is a refusal of the judgement, not its panic: here that of a page that
/// answers no ping, after silentMs.
#[test]
fn a_socket_the_shack_ends_is_told_as_not_kept_up() {
    let mut shown = ThinPages::open();
    shown.pages[0].answer_pings(false);
    let measured = shown.keeps_up(BUSY_STATIONS);
    let ended = matches!(measured, Err(NotKeptUp::SocketEnded { .. }));
    assert!(ended, "{measured:?}");
}
