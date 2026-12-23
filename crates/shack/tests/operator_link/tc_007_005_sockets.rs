//! TC-007-005: one socket for each BrowserPage, its values, events and rows at the pace of
//! SocketProtocol, its refusals, and a socket that is silent or does not take its output
//! ('CL-003-02').

use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_shack::link_limits::MAX_COUNT;
use wsjt_rust_shack::socket_protocol::{
    COUNTDOWN_THIN_MS, EVENT_DELAY_MS, HEARTBEAT_MS, OUTPUT_MS, SILENT_MS, SOCKETS_MAX,
    THIN_ROW_MS, TICK_DETAIL_MS, TICK_THIN_MS,
};
use wsjt_rust_ui::{StationItem, StationValue};

use crate::common::json::Json;
use crate::common::link::{spectrum, TestLink};
use crate::common::uis::{detailed_row, thin_row};
use crate::common::web::{Arrived, Socket, StuckSocket};
use crate::common::{wait_until, HANGS};

fn number(n: u64) -> Json {
    Json::Number(n.to_string())
}

/// The messages of this type among all that come at the time on the clock.
fn of_type(socket: &Socket, kind: &str) -> Vec<Json> {
    let mut messages = socket.messages_settled();
    messages.retain_mut(|m| *m.at(&["type"]) == Json::text(kind));
    messages
}

/// The first samples of the rows of a station among the messages.
fn rows(messages: &mut [Json], name: &str, station: &str) -> Vec<Json> {
    let mut found = Vec::new();
    for message in messages.iter_mut() {
        let item = *message.at(&["type"]) == Json::text("item");
        if item
            && *message.at(&["name"]) == Json::text(name)
            && *message.at(&["station"]) == Json::text(station)
        {
            found.push(message.at(&["item", "first_sample"]).clone());
        }
    }
    found
}

/// The values of a station among the messages, in the order they came.
fn values_of(messages: &mut [Json], station: &str, name: &str) -> Vec<Json> {
    let mut found = Vec::new();
    for message in messages.iter_mut() {
        if *message.at(&["type"]) != Json::text("values") {
            continue;
        }
        if message.members().get("station") != Some(&Json::text(station)) {
            continue;
        }
        if let Some(value) = message.at(&["values"]).members().get(name) {
            found.push(value.clone());
        }
    }
    found
}

/// A link with one socket whose opening is over.
fn opened() -> (TestLink, Socket) {
    let link = TestLink::start();
    let (socket, _) = link.opened();
    (link, socket)
}

// ---------------------------------------------------------------------------------------------
// The rows of a station at its detail.

// Proves: TC-007-005-P
// Factor: spectrumDetail=detail
#[test]
fn at_detail_every_row_of_the_station_goes() {
    let link = TestLink::start();
    let opening = link
        .opening()
        .instead("Sec-WebSocket-Protocol", "wsjt-rust.v1");
    let socket = Socket::open(&link.address(), &opening).unwrap_or_else(|a| panic!("{a:?}"));
    socket.messages_settled();
    link.subscribe(&socket, "detail", 7, "A");
    for first_sample in [0, 512, 1024, 1536] {
        link.uis.item(A, detailed_row(first_sample));
    }
    link.pass(EVENT_DELAY_MS);
    let mut messages = socket.messages_settled();
    let found = rows(&mut messages, "detailed_spectrum_row", "A");
    assert_eq!(found, [0, 512, 1024, 1536].map(number));
}

// Proves: TC-007-005-P
// Factor: spectrumDetail=thin
#[test]
fn at_thin_a_row_goes_at_most_once_per_thin_row_ms() {
    let (link, socket) = opened();
    link.subscribe(&socket, "thin", 1, "A");
    link.uis.item(A, thin_row(0));
    link.pass(EVENT_DELAY_MS);
    let mut first = socket.messages_settled();
    assert_eq!(rows(&mut first, "spectrum_row", "A").len(), 1);
    // More rows just before thinRowMs has gone: none of them yet.
    for first_sample in [512, 1024, 1536] {
        link.uis.item(A, thin_row(first_sample));
    }
    link.pass(THIN_ROW_MS - EVENT_DELAY_MS - 1);
    let mut before = socket.messages_settled();
    assert_eq!(rows(&mut before, "spectrum_row", "A"), Vec::<Json>::new());
    link.pass(1);
    link.uis.item(A, thin_row(2048));
    link.pass(EVENT_DELAY_MS);
    let mut at = socket.messages_settled();
    assert_eq!(
        rows(&mut at, "spectrum_row", "A").len(),
        1,
        "one at thinRowMs"
    );
}

// Proves: TC-007-005-P
// Factor: spectrumDetail=off
#[test]
fn at_off_no_row_goes() {
    let (link, socket) = opened();
    // Off is every station's at the opening; then off again after detail.
    link.uis.item(A, detailed_row(0));
    link.uis.item(A, thin_row(0));
    link.subscribe(&socket, "detail", 1, "A");
    link.subscribe(&socket, "off", 2, "A");
    link.uis.item(A, detailed_row(512));
    link.uis.item(A, thin_row(512));
    link.pass(THIN_ROW_MS);
    let mut messages = socket.messages_settled();
    assert!(rows(&mut messages, "detailed_spectrum_row", "A").is_empty());
    assert!(rows(&mut messages, "spectrum_row", "A").is_empty());
}

/// Only the station asked for has its rows; every other station keeps its own detail.
// Proves: TC-007-005-P
// Factor: stationNotAsked=true
#[test]
fn the_rows_of_a_station_not_asked_for_do_not_go() {
    let (link, socket) = opened();
    link.subscribe(&socket, "detail", 1, "A");
    link.uis.item(B, detailed_row(0));
    link.uis.item(A, detailed_row(0));
    link.pass(EVENT_DELAY_MS);
    let mut messages = socket.messages_settled();
    assert!(rows(&mut messages, "detailed_spectrum_row", "B").is_empty());
    assert_eq!(rows(&mut messages, "detailed_spectrum_row", "A").len(), 1);
}

/// The detail is the socket's: another socket that asked nothing gets no row.
// Proves: TC-007-005-P
// Factor: stationNotAsked=true
#[test]
fn the_detail_of_one_socket_is_not_anothers() {
    let link = TestLink::start();
    let (asking, _) = link.opened();
    let (other, _) = link.opened();
    link.subscribe(&asking, "detail", 1, "A");
    link.uis.item(A, detailed_row(0));
    link.pass(EVENT_DELAY_MS);
    let mut messages = other.messages_settled();
    assert!(rows(&mut messages, "detailed_spectrum_row", "A").is_empty());
    let mut asked = asking.messages_settled();
    assert_eq!(rows(&mut asked, "detailed_spectrum_row", "A").len(), 1);
}

// Proves: TC-007-005-P
// Factor: transmitRow=true
#[test]
fn a_row_of_a_transmit_period_is_carried() {
    let (link, socket) = opened();
    link.subscribe(&socket, "detail", 1, "A");
    let StationItem::DetailedSpectrumRow(mut row) = detailed_row(0) else {
        unreachable!()
    };
    row.transmit_period = true;
    link.uis.item(A, StationItem::DetailedSpectrumRow(row));
    link.pass(EVENT_DELAY_MS);
    let mut message = socket.message_of("item");
    assert_eq!(
        message.at(&["item", "transmit_period"]).clone(),
        Json::Bool(true)
    );
}

// ---------------------------------------------------------------------------------------------
// The values.

/// A value that changes faster than eventDelayMs goes at most once per eventDelayMs, with its
/// latest.
// Proves: TC-007-005-P
// Factor: change=fast
#[test]
fn a_value_that_changes_fast_goes_once_per_event_delay_with_its_latest() {
    let (link, socket) = opened();
    for band in ["20m", "40m", "15m"] {
        link.uis.value(A, StationValue::Band(Some(band.into())));
    }
    link.pass(EVENT_DELAY_MS - 1);
    let mut early = socket.messages_settled();
    let early = values_of(&mut early, "A", "band");
    assert!(
        early.len() <= 1,
        "at most once before eventDelayMs: {early:?}"
    );
    link.pass(1);
    let mut all = early;
    let mut after = socket.messages_settled();
    all.extend(values_of(&mut after, "A", "band"));
    assert!(all.len() <= 2, "at most once per eventDelayMs: {all:?}");
    assert_eq!(all.last(), Some(&Json::text("15m")));
}

/// A change of the Tune's seconds left alone at thin and at off: once per countdownThinMs.
// Proves: TC-007-005-P
// Factor: change=countdownOnly
// Factor: spectrumDetail=thin
#[test]
fn the_tunes_seconds_alone_go_once_per_countdown_ms_at_thin() {
    countdown_once_per_countdown_ms(Some("thin"));
}

// Proves: TC-007-005-P
// Factor: change=countdownOnly
// Factor: spectrumDetail=off
#[test]
fn the_tunes_seconds_alone_go_once_per_countdown_ms_at_off() {
    countdown_once_per_countdown_ms(None);
}

fn countdown_once_per_countdown_ms(detail: Option<&str>) {
    let (link, socket) = opened();
    if let Some(detail) = detail {
        link.subscribe(&socket, detail, 1, "A");
    }
    // 30 goes out within eventDelayMs; the next one countdownThinMs after it at the earliest.
    link.uis.value(A, StationValue::TuneOn(true));
    link.uis.value(A, StationValue::TuneRemainingSeconds(30));
    link.pass(EVENT_DELAY_MS);
    let mut first = socket.messages_settled();
    let first = values_of(&mut first, "A", "tune_remaining_seconds");
    assert_eq!(first, [Json::Number("30".into())]);
    // One second at a time, the seconds alone, until just before countdownThinMs from T0.
    let mut seen = Vec::new();
    for left in [29, 28, 27] {
        link.uis.value(A, StationValue::TuneRemainingSeconds(left));
        link.pass(1000);
        let mut messages = socket.messages_settled();
        seen.extend(values_of(&mut messages, "A", "tune_remaining_seconds"));
    }
    assert!(seen.is_empty(), "none before countdownThinMs: {seen:?}");
    // By countdownThinMs after the first at the latest: one, with the latest seconds.
    link.uis.value(A, StationValue::TuneRemainingSeconds(26));
    link.pass(COUNTDOWN_THIN_MS - 3000);
    let mut messages = socket.messages_settled();
    let at = values_of(&mut messages, "A", "tune_remaining_seconds");
    assert_eq!(at, [Json::Number("26".into())]);
}

/// At detail every change of the seconds goes, as every other value.
// Proves: TC-007-005-P
// Factor: change=countdownOnly
#[test]
fn at_detail_the_tunes_seconds_go_as_they_change() {
    let (link, socket) = opened();
    link.subscribe(&socket, "detail", 1, "A");
    link.uis.value(A, StationValue::TuneRemainingSeconds(30));
    link.pass(EVENT_DELAY_MS);
    link.uis.value(A, StationValue::TuneRemainingSeconds(29));
    link.pass(EVENT_DELAY_MS);
    let mut messages = socket.messages_settled();
    let seen = values_of(&mut messages, "A", "tune_remaining_seconds");
    assert_eq!(seen.last(), Some(&Json::Number("29".into())));
    assert_eq!(seen.len(), 2, "{seen:?}");
}

/// A change of whether the station transmits is carried.
// Proves: TC-007-005-P
// Factor: change=transmittingChange
#[test]
fn a_change_of_on_air_is_carried() {
    let (link, socket) = opened();
    link.uis.value(A, StationValue::OnAir(true));
    link.pass(EVENT_DELAY_MS);
    link.uis.value(A, StationValue::OnAir(false));
    link.pass(EVENT_DELAY_MS);
    let mut messages = socket.messages_settled();
    let seen = values_of(&mut messages, "A", "on_air");
    assert_eq!(seen, [Json::Bool(true), Json::Bool(false)]);
}

// ---------------------------------------------------------------------------------------------
// Heartbeat, silence and tick.

// Proves: TC-007-005-P
#[test]
fn a_heartbeat_and_a_ping_go_every_heartbeat_ms() {
    let (link, socket) = opened();
    link.pass(HEARTBEAT_MS - 1);
    assert!(of_type(&socket, "heartbeat").is_empty());
    link.pass(1);
    let arrived = socket.arrived_settled();
    let heartbeats = arrived
        .iter()
        .filter(|a| matches!(a, Arrived::Text(t) if t.contains("\"heartbeat\"")))
        .count();
    assert_eq!(heartbeats, 1, "{arrived:?}");
    assert!(arrived.contains(&Arrived::Ping), "{arrived:?}");
}

/// A socket that answers no ping is closed at the heartbeat after silentMs, without a close
/// message; one that answers stays, whatever its age.
// Proves: TC-007-005-N
#[test]
fn a_silent_socket_is_closed_at_the_heartbeat_after_silent_ms() {
    let link = TestLink::start();
    let (silent, _) = link.opened();
    let (answering, _) = link.opened();
    silent.answer_pings(false);
    let mut gone = 0;
    while gone + HEARTBEAT_MS < SILENT_MS {
        link.pass(HEARTBEAT_MS);
        gone += HEARTBEAT_MS;
        for next in silent.arrived_settled() {
            assert!(
                !matches!(next, Arrived::Ended | Arrived::Close(_)),
                "at {gone}"
            );
        }
    }
    link.pass(SILENT_MS - gone);
    assert_eq!(silent.end(), None, "closed without a close message");
    // No socket ends for its age.
    for _ in 0..12 {
        link.pass(HEARTBEAT_MS);
    }
    answering.messages_settled();
    link.uis.value(A, StationValue::AutoOn(true));
    link.pass(EVENT_DELAY_MS);
    let mut messages = answering.messages_settled();
    assert_eq!(values_of(&mut messages, "A", "auto_on"), [Json::Bool(true)]);
}

/// The shares of the period of the one station.tick the socket got, as JSON text.
#[track_caller]
fn one_tick_shares(socket: &Socket) -> String {
    let mut ticks = of_type(socket, "station.tick");
    assert_eq!(ticks.len(), 1);
    let tick = &mut ticks[0];
    assert!(matches!(tick.at(&["current_time_ms"]), Json::Number(_)));
    tick.at(&["period_gone_pct"]).clone().write()
}

/// station.tick once per tickDetailMs at detail; a station whose periodGonePct was never given is
/// left out, and once transmit gives it the tick carries it.
// Proves: TC-007-005-P
// Factor: spectrumDetail=detail
#[test]
fn a_tick_goes_once_per_tick_detail_ms_at_detail() {
    let (link, socket) = opened();
    link.subscribe(&socket, "detail", 1, "A");
    socket.messages_settled();
    link.pass(TICK_DETAIL_MS);
    let shares = one_tick_shares(&socket);
    assert!(!shares.contains('A'), "A never given: {shares}");
    link.uis.value(A, StationValue::PeriodGonePct(37));
    link.uis.value(B, StationValue::PeriodGonePct(64));
    link.pass(TICK_DETAIL_MS);
    let shares = one_tick_shares(&socket);
    assert!(shares.contains('A') && shares.contains("37"), "{shares}");
    assert!(!shares.contains('B'), "B is at off: {shares}");
    link.pass(TICK_DETAIL_MS - 1);
    assert!(of_type(&socket, "station.tick").is_empty());
    link.pass(1);
    assert_eq!(of_type(&socket, "station.tick").len(), 1);
}

/// At thin and at off once per tickThinMs.
// Proves: TC-007-005-P
// Factor: spectrumDetail=off
#[test]
fn a_tick_goes_once_per_tick_thin_ms_at_off() {
    let (link, socket) = opened();
    link.pass(TICK_THIN_MS);
    socket.messages_settled();
    let mut ticks = 0;
    for _ in 0..TICK_THIN_MS / TICK_DETAIL_MS - 1 {
        link.pass(TICK_DETAIL_MS);
        ticks += of_type(&socket, "station.tick").len();
    }
    assert_eq!(ticks, 0, "none before tickThinMs");
    link.pass(TICK_DETAIL_MS);
    assert_eq!(of_type(&socket, "station.tick").len(), 1);
}

// ---------------------------------------------------------------------------------------------
// A socket that does not take its output.

/// Closed outputMs after its output stopped being taken, not before, without a close message;
/// the other socket goes on meanwhile.
// Proves: TC-007-005-N
// Factor: slowSocket=true
#[test]
fn a_socket_that_takes_nothing_is_closed_at_output_ms_and_delays_no_other() {
    // Far more than the buffers of the connection hold.
    const ROWS: u64 = 3000;
    let (link, other) = opened();
    let before = link.clock.readers();
    let mut stuck = StuckSocket::open(&link.address(), &link.opening());
    stuck.send_taken(&spectrum("detail", 1, "A"));
    let threads: Vec<_> = link.clock.readers().difference(&before).copied().collect();
    let [stuck_thread] = threads[..] else {
        panic!("the one thread of the stuck socket: {threads:?}");
    };
    let stuck_page = link.last_page();
    link.subscribe(&other, "detail", 1, "B");
    for row in 0..ROWS {
        link.uis.item(A, detailed_row(row * 512));
    }
    // Its output stops being taken at the time on the clock now.
    link.wait_output_held(stuck_thread, stuck_page);
    let sent = link.messages_to(stuck_page);
    assert!((sent as u64) < ROWS, "the connection took every row");
    other.messages_settled();
    // The other socket goes on while the stuck one holds its output.
    link.uis.value(B, StationValue::AutoOn(true));
    link.pass(EVENT_DELAY_MS);
    let mut messages = other.messages_settled();
    assert_eq!(values_of(&mut messages, "B", "auto_on"), [Json::Bool(true)]);
    link.pass(OUTPUT_MS - EVENT_DELAY_MS - 1);
    // A socket that ends at a look at the clock has no second look at the same time.
    wait_until("the stuck socket at the time just before outputMs", || {
        stuck.ended() || link.clock.reads_now(stuck_thread) >= 2
    });
    assert!(!stuck.ended(), "open just before outputMs");
    link.pass(1);
    wait_until("the stuck socket is closed", || stuck.ended());
    assert!(!stuck.drains_to_a_close_message());
}

// ---------------------------------------------------------------------------------------------
// The opening and its refusals.

#[track_caller]
fn refused_opening(link: &TestLink, request: crate::common::web::Request, status: u16) {
    match Socket::open(&link.address(), &request) {
        Ok(_) => panic!("the opening is refused with {status}"),
        Err(answer) => {
            assert_eq!(answer.status, status, "{answer:?}");
            assert!(answer.body.is_empty(), "{answer:?}");
        }
    }
}

// Proves: TC-007-005-N
#[test]
fn an_opening_of_another_origin_or_subprotocol_is_refused() {
    let link = TestLink::start();
    let opening = link.opening();
    refused_opening(&link, opening.clone().instead("Origin", "http://x"), 403);
    refused_opening(&link, opening.clone().without("Origin"), 403);
    refused_opening(
        &link,
        opening
            .clone()
            .instead("Sec-WebSocket-Protocol", "wsjt-rust.v2"),
        400,
    );
    refused_opening(
        &link,
        opening.clone().without("Sec-WebSocket-Protocol"),
        400,
    );
    // 1 and 2.
    let both = opening
        .instead("Origin", "http://x")
        .instead("Sec-WebSocket-Protocol", "wsjt-rust.v2");
    refused_opening(&link, both, 403);
}

/// socketsMax sockets are taken; one more is refused, and taken again once one has gone.
// Proves: TC-007-005-N
#[test]
fn one_socket_beyond_sockets_max_is_refused() {
    let link = TestLink::start();
    let mut sockets: Vec<Socket> = (0..SOCKETS_MAX).map(|_| link.socket()).collect();
    refused_opening(&link, link.opening(), 503);
    // 2 and 3.
    let both = link
        .opening()
        .instead("Sec-WebSocket-Protocol", "wsjt-rust.v2");
    refused_opening(&link, both, 400);
    drop(sockets.pop());
    let start = Instant::now();
    loop {
        match Socket::open(&link.address(), &link.opening()) {
            Ok(_) => break,
            Err(answer) => assert_eq!(answer.status, 503),
        }
        assert!(start.elapsed() < HANGS, "the place is free again");
        thread::sleep(Duration::from_millis(20));
    }
}

/// Each refusal of a text message: the socket stays open.
// Proves: TC-007-005-N
#[test]
fn a_text_message_is_refused_by_each_check_and_the_socket_stays() {
    let (link, socket) = opened();
    let rows: [(&str, &str, Option<u64>); 13] = [
        ("not json", "invalidJSON", None),
        (
            r#"{"v":1,"type":"spectrum.thin","id":1}"#,
            "invalidRequest",
            Some(1),
        ),
        (
            r#"{"v":1,"type":"spectrum.thin","id":1,"station":"A","x":1}"#,
            "invalidRequest",
            Some(1),
        ),
        (
            r#"{"v":1,"type":"spectrum.thin","id":-1,"station":"A"}"#,
            "invalidRequest",
            None,
        ),
        (
            r#"{"v":1,"type":"spectrum.thin","id":1.5,"station":"A"}"#,
            "invalidRequest",
            None,
        ),
        (
            r#"{"v":1,"type":7,"id":1,"station":"A"}"#,
            "invalidRequest",
            Some(1),
        ),
        (r#"[1]"#, "invalidRequest", None),
        (
            r#"{"v":2,"type":"spectrum.thin","id":1,"station":"A"}"#,
            "unsupportedVersion",
            Some(1),
        ),
        (
            r#"{"v":1,"type":"spectrum.max","id":1,"station":"A"}"#,
            "unknownCommand",
            Some(1),
        ),
        (
            r#"{"v":1,"type":"spectrum.thin","id":1,"station":"C"}"#,
            "notFound",
            Some(1),
        ),
        (
            r#"{"v":1,"type":"spectrum.thin","id":1,"station":"Z"}"#,
            "notFound",
            Some(1),
        ),
        // Pairs: 3/4, 4/5.
        (
            r#"{"v":2,"type":"spectrum.max","id":2,"station":"A"}"#,
            "unsupportedVersion",
            Some(2),
        ),
        (
            r#"{"v":1,"type":"spectrum.max","id":3,"station":"C"}"#,
            "unknownCommand",
            Some(3),
        ),
    ];
    for (text, code, id) in rows {
        socket.send(text);
        let mut refusal = socket.message_of("refusal");
        assert_eq!(refusal.at(&["code"]).clone(), Json::text(code), "{text}");
        let Json::Text(message) = refusal.at(&["message"]).clone() else {
            panic!("a message");
        };
        assert!(!message.is_empty());
        if let Some(id) = id {
            assert_eq!(refusal.at(&["id"]).clone(), number(id), "{text}");
        }
    }
    // Pair 2/3: a member too many and v 2.
    socket.send(r#"{"v":2,"type":"spectrum.thin","id":4,"station":"A","x":1}"#);
    let mut refusal = socket.message_of("refusal");
    assert_eq!(refusal.at(&["code"]).clone(), Json::text("invalidRequest"));
    // The id at its edges.
    link.subscribe(&socket, "thin", MAX_COUNT, "A");
    link.subscribe(&socket, "off", 0, "A");
    let above = format!(
        r#"{{"v":1,"type":"spectrum.thin","id":{},"station":"A"}}"#,
        MAX_COUNT + 1
    );
    socket.send(&above);
    let mut refusal = socket.message_of("refusal");
    assert_eq!(refusal.at(&["code"]).clone(), Json::text("invalidRequest"));
}

/// A binary message closes the socket with 1003.
// Proves: TC-007-005-N
#[test]
fn a_binary_message_closes_the_socket_with_1003() {
    let (_link, socket) = opened();
    socket.send_binary(&[1, 2, 3]);
    assert_eq!(socket.end(), Some(1003));
}
