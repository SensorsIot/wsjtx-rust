//! The self-tests of the relay's silence, of the running clock and of the mark that tells a reload:
//! each does what these tests rely on.

use std::io::{self, Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_settings::Json;

use crate::common::relay::Relay;
use crate::common::{wait_until, web, TestClock, T0};
use crate::running_clock::run_on;
use crate::LinkedPage;

/// Whether nothing comes on the stream for a moment, neither a byte nor its end.
fn is_silent(stream: &mut std::net::TcpStream) -> bool {
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let read = stream.read(&mut [0]);
    stream.set_read_timeout(None).unwrap();
    let silent = [io::ErrorKind::WouldBlock, io::ErrorKind::TimedOut];
    matches!(read, Err(e) if silent.contains(&e.kind()))
}

/// Silent, the relay takes connections and shows what a page asks, and gives neither side a byte or
/// the other's end; the silence ended, all of it goes on in its order.
#[test]
fn a_silent_relay_gives_no_byte_and_no_end_until_the_silence_ends() {
    const OPENING: &[u8] = b"GET /ws HTTP/1.1\r\nUpgrade: websocket\r\n\r\n";
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let (relay, address) = Relay::to(
        TcpListener::bind("127.0.0.1:0").unwrap(),
        &listener.local_addr().unwrap().to_string(),
    );
    let read = |stream: &mut std::net::TcpStream, length: usize| {
        let mut bytes = vec![0; length];
        stream.read_exact(&mut bytes).unwrap();
        bytes
    };
    let mut near = web::connect(&address);
    let (mut far, _) = listener.accept().unwrap();
    near.write_all(b"ab").unwrap();
    far.write_all(b"cd").unwrap();
    assert_eq!(read(&mut far, 2), b"ab");
    assert_eq!(read(&mut near, 2), b"cd");

    relay.go_silent();
    near.write_all(b"ef").unwrap();
    far.write_all(b"gh").unwrap();
    assert!(is_silent(&mut far) && is_silent(&mut near));
    let mut later = web::connect(&address);
    let (mut later_far, _) = listener.accept().unwrap();
    later.write_all(OPENING).unwrap();
    wait_until("the socket asked for", || relay.socket_openings() == 1);
    // The page closes the one, the shack the other.
    near.shutdown(std::net::Shutdown::Write).unwrap();
    later_far.shutdown(std::net::Shutdown::Write).unwrap();
    assert!(is_silent(&mut far) && is_silent(&mut near));
    assert!(is_silent(&mut later_far) && is_silent(&mut later));

    relay.end_silence();
    let mut rest = Vec::new();
    far.read_to_end(&mut rest).unwrap();
    assert_eq!(rest, b"ef", "and then its end");
    assert_eq!(read(&mut later_far, OPENING.len()), OPENING);
    let mut again = web::connect(&address);
    let (mut again_far, _) = listener.accept().unwrap();
    again.write_all(b"ij").unwrap();
    assert_eq!(read(&mut again_far, 2), b"ij", "nothing is held any more");
    relay.go_silent();
    relay.cut_all();
    assert_eq!(again.read(&mut [0]).unwrap_or(0), 0, "a cut closes at once");
}

#[test]
fn a_clock_that_runs_on_goes_with_real_time_until_it_is_dropped() {
    let clock = TestClock::at(T0);
    let start = Instant::now();
    let runs = run_on(&clock);
    wait_until("half a second", || clock.now() >= T0 + 500);
    assert!(
        start.elapsed() >= Duration::from_millis(500),
        "not faster than real time"
    );
    clock.step(60_000);
    wait_until("a step on top", || clock.now() >= T0 + 61_000);
    assert!(start.elapsed() >= Duration::from_millis(1_000));
    drop(runs);
    let stands = clock.now();
    thread::sleep(Duration::from_millis(100));
    assert_eq!(clock.now(), stands);
}

/// `marked` tells a reload from its beginning, while the page still stands.
#[test]
fn a_reload_begun_takes_the_mark() {
    let mut page = LinkedPage::open();
    page.mark();
    assert!(page.marked());
    let begun = page.eval("window.location.reload(); window.wsjtRustTestLeaves === true");
    assert_eq!(begun, Json::Bool(true));
    page.wait("reloaded", "window.wsjtRustTestMark === undefined");
}
