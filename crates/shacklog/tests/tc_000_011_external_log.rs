//! TC-000-011 'Each station given to an external log' (FR-036): the real ShackLog with the real
//! Receive, BandPicture, Ranking, ShackTime and Settings of Receive's shack
//! (crates/receive/tests/shack/), the real settings and ShackTime of the shack log
//! (support/real.rs), the PC's UDP and the ExternalLog simulator. Suite shacklog-simulator.
//!
//! The entry point's part is done here: what the band picture gives the shack log
//! (stationDecode, decodesCleared) is handed on in the order given, and each change of the
//! station's Status is told. Receive's shack keeps its settings to itself, so the shack log reads
//! a second instance of the real settings, which holds the same callsign.
//!
//! Base run: given qsoLogged, stations oneStation, externalLogListens true: station A's QSO hands
//! over a CompletedQSO; QSO Logged and Logged ADIF arrive at the simulator.
//!
//! Safety: udpTargets name only the simulator's own address and port, or a port of 127.0.0.1
//! the test bound and freed itself, never 2237; they are checked before the link opens.

#[path = "../../receive/tests/common/mod.rs"]
#[allow(unused_imports)]
mod common;
mod external_log_simulator;
#[path = "../../receive/tests/shack/mod.rs"]
#[allow(unused_imports)]
mod shack;
mod support;

use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

use external_log_simulator::{ExternalLogSimulator, Listening};
use shack::{Given, Shack};
use support::adif::{qso, SHACK_CALL};
use support::wire::{self, Message};
use wsjt_rust_bandpicture as bp;
use wsjt_rust_receive::operating_mode_figures::FT8_PERIOD_MS;
use wsjt_rust_receive::OperatingMode::Ft8;
use wsjt_rust_settings::{SettingChange, UDPTarget};
use wsjt_rust_shacklog::*;

const WSJTX_PORT: u16 = 2237;
const WITHIN: Duration = Duration::from_secs(5);

/// A UDPTarget at a port of 127.0.0.1, every message; never WSJT-X's port.
fn target_at(port: u16) -> UDPTarget {
    if port == WSJTX_PORT || port == 0 {
        panic!("inconclusive: port {port} is not one a test may send to");
    }
    UDPTarget {
        address: Ipv4Addr::LOCALHOST.to_string(),
        port: i64::from(port),
        enabled: true,
        messages: support::ALL_MESSAGES.to_vec(),
        multicast_ttl: 1,
        multicast_interface: None,
    }
}

fn simulator() -> ExternalLogSimulator {
    let sim = ExternalLogSimulator::start(Listening::Unicast)
        .unwrap_or_else(|e| panic!("inconclusive: the ExternalLog simulator cannot start: {e}"));
    if sim.address() != IpAddr::V4(Ipv4Addr::LOCALHOST) {
        panic!("inconclusive: the simulator is not at 127.0.0.1");
    }
    sim
}

/// The shack log with the real settings naming `target`, the PC's UDP, in service.
fn shack_log(target: UDPTarget) -> support::Bench {
    let mut b =
        support::Bench::with_real_neighbours(vec![SettingChange::Callsign(SHACK_CALL.into())]);
    let settings = b.real_settings();
    settings.save(vec![SettingChange::UdpTargets(vec![target.clone()])]);
    let named = settings.values(|v| v.udp_targets.clone());
    if named != [target] {
        panic!("inconclusive: the real settings name other UDPTargets: {named:?}");
    }
    b.pc.udp = true;
    b.start();
    b.log().shack_in_service_turns_true();
    b
}

/// Runs the shack log until what arrived holds `wanted`, or WITHIN has passed.
fn arrived(
    b: &mut support::Bench,
    sim: &ExternalLogSimulator,
    wanted: impl Fn(&[wire::Datagram]) -> bool,
) -> Vec<wire::Datagram> {
    let until = Instant::now() + WITHIN;
    loop {
        b.run();
        let read: Vec<wire::Datagram> = sim
            .received()
            .iter()
            .filter_map(|d| wire::read(&d.bytes).ok())
            .collect();
        if wanted(&read) || Instant::now() >= until {
            return read;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn of_kind<'a>(read: &'a [wire::Datagram], kind: &str) -> Vec<&'a wire::Datagram> {
    read.iter().filter(|d| d.kind() == kind).collect()
}

/// Hands on to the shack log what Receive's band picture gave it, in the order given; a period
/// passes after each clearing, as the next period's messages come a period later.
fn hand_on(s: &Shack, b: &mut support::Bench) {
    for given in s.parts.given() {
        match given {
            Given::ShackLogDecode(d) => bp::ShackLogSeam::station_decode(b.log(), d),
            Given::ShackLogCleared(c) => {
                bp::ShackLogSeam::decodes_cleared(b.log(), c);
                b.wait(FT8_PERIOD_MS);
            }
            _ => {}
        }
    }
}

/// The real band picture's Status of station A, told to the shack log.
fn tell_status(s: &Shack, b: &mut support::Bench) -> bp::StationStatus {
    let status = s.parts.band_picture.borrow().station_status();
    *b.reports.0.borrow_mut() = vec![status.clone()];
    b.log().station_status_changed();
    status
}

// Proves: TC-000-011-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn qso_kept_arrives_as_qso_logged_then_logged_adif() {
    let sim = simulator();
    let mut b = shack_log(target_at(sim.port()));
    let q = qso(1);
    b.complete("A", q.clone());
    let read = arrived(&mut b, &sim, |r| !of_kind(r, "Logged ADIF").is_empty());

    let logged: Vec<&wire::Datagram> = read
        .iter()
        .filter(|d| {
            matches!(
                d.message,
                Message::QsoLogged(_) | Message::LoggedAdif { .. }
            )
        })
        .collect();
    assert_eq!(logged.len(), 2, "{read:?}");
    assert_eq!(logged[0].kind(), "QSO Logged");
    assert_eq!(logged[1].kind(), "Logged ADIF");
    for d in &logged {
        assert_eq!(d.id, support::station_id("A"));
    }
    match &logged[0].message {
        Message::QsoLogged(l) => assert_eq!(l.dx_call, q.call),
        other => panic!("{other:?}"),
    }
}

// Factor: given=status
// Proves: TC-000-011-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn station_status_of_the_band_picture_arrives_as_status() {
    let sim = simulator();
    let mut s = Shack::start(false);
    s.b.feed(&common::signal::period(Ft8, &common::cqs(1), 1));
    let mut b = shack_log(target_at(sim.port()));
    // The opening sends the Heartbeat and then station A's one Status, still of the old band. It is
    // waited for by its kind, so that it is not taken for the answer to the change.
    let opening = arrived(&mut b, &sim, |r| !of_kind(r, "Status").is_empty());
    let before = of_kind(&opening, "Status").len();
    assert_eq!(before, 1, "the opening's Status: {opening:?}");
    s.change_band("40m", 7_074_000.0);
    let status = tell_status(&s, &mut b);
    let read = arrived(&mut b, &sim, |r| of_kind(r, "Status").len() > before);

    let statuses = of_kind(&read, "Status");
    assert!(statuses.len() > before, "a Status of the change: {read:?}");
    let last = *statuses.last().expect("a Status");
    match &last.message {
        Message::Status(st) => {
            let dial = status.dial_frequency_hz.map_or(0, |hz| hz as u64);
            assert_eq!(st.dial_frequency_hz, dial);
            assert_eq!(st.de_call, status.callsign);
            assert_eq!(st.mode, "FT8");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(last.id, support::station_id("A"));
}

// Factor: given=decodedMessage
// Proves: TC-000-011-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn decoded_messages_of_the_audio_arrive_as_decodes() {
    let sim = simulator();
    let mut s = Shack::start(false);
    let signals = common::cqs(3);
    s.b.feed(&common::signal::period(Ft8, &signals, 1));
    let mut b = shack_log(target_at(sim.port()));
    hand_on(&s, &mut b);
    let read = arrived(&mut b, &sim, |r| {
        of_kind(r, "Decode").len() >= signals.len()
    });

    let contents: Vec<String> = of_kind(&read, "Decode")
        .iter()
        .map(|d| match &d.message {
            Message::Decode(m) => m.message.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(common::sorted(contents), common::said(&signals));
}

// Factor: given=bandChanged
// Proves: TC-000-011-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn change_of_the_band_arrives_as_clear() {
    let sim = simulator();
    let mut s = Shack::start(false);
    s.b.feed(&common::signal::period(Ft8, &common::cqs(1), 1));
    s.change_band("40m", 7_074_000.0);
    let mut b = shack_log(target_at(sim.port()));
    hand_on(&s, &mut b);
    let read = arrived(&mut b, &sim, |r| !of_kind(r, "Clear").is_empty());
    let clears = of_kind(&read, "Clear");
    assert_eq!(clears.len(), 1, "{read:?}");
    assert_eq!(clears[0].id, support::station_id("A"));
}

// Factor: stations=severalStations
// Proves: TC-000-011-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn each_station_arrives_as_its_own_instance() {
    let sim = simulator();
    let s = Shack::start(false);
    let mut b = shack_log(target_at(sim.port()));
    let a = s.parts.band_picture.borrow().station_status();
    *b.reports.0.borrow_mut() = vec![a, support::status("B")];
    b.shack.0.borrow_mut().auto_on = vec![false, false];
    b.log().station_status_changed();
    b.complete("B", qso(2));
    let read = arrived(&mut b, &sim, |r| !of_kind(r, "Logged ADIF").is_empty());

    let ids: Vec<&str> = of_kind(&read, "Status")
        .iter()
        .map(|d| d.id.as_str())
        .collect();
    assert!(ids.contains(&support::station_id("B").as_str()), "{ids:?}");
    let logged = of_kind(&read, "QSO Logged");
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].id, support::station_id("B"));
}

// Factor: externalLogListens=false
// Proves: TC-000-011-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn shack_goes_on_when_no_external_log_listens() {
    let freed = {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap_or_else(|e| panic!("inconclusive: no port of 127.0.0.1: {e}"));
        socket.local_addr().expect("its address").port()
    };
    let mut b = shack_log(target_at(freed));
    let q = qso(1);
    b.complete("A", q.clone());
    b.wait(protocol_values::PULSE_SECONDS * 1000);
    assert_eq!(b.kept(), [support::log_qso("A", &q)]);
    assert!(b.log().not_logged_qsos().is_empty());
}
