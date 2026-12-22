//! TC-012-001 'The UDPTargets' links carried over UDP' ('CL-040-01'), on the ExternalLog
//! simulator with the PC's UDP (OperatingSystemUdp). Suite shacklog-simulator.
//!
//! Base run: address unicast, multicastInterface noInterface, datagram noDatagram: a UDPTarget at
//! the simulator's 127.0.0.1 port gets the Heartbeat of the link's opening.
//!
//! Safety: every target is the simulator's own address and port, checked before the shack comes
//! into service; a port of 2237 stops the test as inconclusive.

mod external_log_simulator;
mod support;

use std::net::IpAddr;
use std::time::{Duration, Instant};

use external_log_simulator::{
    loopback_v6_index, ExternalLogSimulator, Listening, ReceivedDatagram, GROUP_V4,
    GROUP_V6_INTERFACE_LOCAL, GROUP_V6_LINK_LOCAL,
};
use support::adif::PROGRAM_VERSION;
use support::wire::{self, Message};
use support::*;
use wsjt_rust_settings::UDPTarget;
use wsjt_rust_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const PULSE_MS: i64 = protocol_values::PULSE_SECONDS * 1000;
const FIRST: u32 = protocol_values::FIRST_SCHEMA;
const MAX: u32 = protocol_values::SCHEMA_MAX;
/// WSJT-X's own UDP port, which Log4OM and GridTracker take on this PC.
const WSJTX_PORT: u16 = 2237;
const WITHIN: Duration = Duration::from_secs(5);

fn simulator(listening: Listening) -> ExternalLogSimulator {
    ExternalLogSimulator::start(listening)
        .unwrap_or_else(|e| panic!("inconclusive: the ExternalLog simulator cannot start: {e}"))
}

/// The UDPTarget of the simulator, checked before anything is sent to it.
fn target_of(sim: &ExternalLogSimulator, ttl: i64, interface: Option<String>) -> UDPTarget {
    let port = sim.port();
    if port == WSJTX_PORT || port == 0 {
        panic!("inconclusive: the simulator's port {port} is not one a test may send to");
    }
    let address = sim.address();
    let own = match address {
        IpAddr::V4(a) => a.is_loopback() || a == GROUP_V4,
        IpAddr::V6(a) => a == GROUP_V6_INTERFACE_LOCAL || a == GROUP_V6_LINK_LOCAL,
    };
    if !own {
        panic!("inconclusive: {address} is not the simulator's own address");
    }
    UDPTarget {
        address: address.to_string(),
        port: i64::from(port),
        enabled: true,
        messages: ALL_MESSAGES.to_vec(),
        multicast_ttl: ttl,
        multicast_interface: interface,
    }
}

/// The shack log with the PC's UDP, in service with the target; runs until `count` datagrams
/// have arrived or WITHIN has passed.
fn sent_to(
    target: UDPTarget,
    sim: &ExternalLogSimulator,
    count: usize,
) -> (Bench, Vec<ReceivedDatagram>) {
    let mut b = Bench::unstarted();
    b.pc.udp = true;
    b.start();
    b.in_service(vec![target]);
    let received = run_until(&mut b, sim, count);
    (b, received)
}

fn run_until(b: &mut Bench, sim: &ExternalLogSimulator, count: usize) -> Vec<ReceivedDatagram> {
    let until = Instant::now() + WITHIN;
    while sim.received().len() < count && Instant::now() < until {
        b.run();
        std::thread::sleep(Duration::from_millis(10));
    }
    sim.wait_for(count, Duration::from_millis(200))
}

/// The opening's Heartbeat of station A among what arrived.
#[track_caller]
fn opening_heartbeat(received: &[ReceivedDatagram]) -> ReceivedDatagram {
    received
        .iter()
        .find(|d| wire::read(&d.bytes).is_ok_and(|w| w.kind() == "Heartbeat"))
        .unwrap_or_else(|| panic!("a Heartbeat arrived: {received:?}"))
        .clone()
}

/// The Heartbeats that have arrived so far, in their order.
fn heartbeats(sim: &ExternalLogSimulator) -> Vec<ReceivedDatagram> {
    let mut received = sim.received();
    received.retain(|d| wire::read(&d.bytes).is_ok_and(|w| w.kind() == "Heartbeat"));
    received
}

#[track_caller]
fn assert_heartbeat(d: &ReceivedDatagram, schema: u32) {
    let w = wire::read_sent(&d.bytes);
    assert_eq!(w.id, "wsjt-rust - A");
    assert_eq!(w.schema, schema);
    assert_eq!(
        w.message,
        Message::Heartbeat {
            maximum_schema: MAX,
            version: PROGRAM_VERSION.into(),
            revision: String::new(),
        }
    );
}

// Proves: TC-012-001-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn unicast_target_gets_the_heartbeat_of_its_opening() {
    let sim = simulator(Listening::Unicast);
    let (_b, received) = sent_to(target_of(&sim, 1, None), &sim, 1);
    assert!(
        sim.receive_errors().is_empty(),
        "{:?}",
        sim.receive_errors()
    );
    let d = opening_heartbeat(&received);
    assert_heartbeat(&d, FIRST);
    assert!(d.source.ip().is_loopback());
}

// Factor: address=multicastV4
// Proves: TC-012-001-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn multicast_v4_target_gets_it_with_its_ttl_and_loopback() {
    let sim = simulator(Listening::MulticastV4 {
        group: GROUP_V4,
        interface: None,
    });
    let (_b, received) = sent_to(target_of(&sim, 1, None), &sim, 1);
    let d = opening_heartbeat(&received);
    assert_heartbeat(&d, FIRST);
    if let Some(destination) = d.destination {
        assert_eq!(destination, IpAddr::V4(GROUP_V4));
    }
    if let Some(ttl) = d.hop_limit {
        assert_eq!(ttl, 1);
    }
}

// Factor: address=multicastV6
// Proves: TC-012-001-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn multicast_v6_target_gets_it_with_its_hop_limit() {
    let sim = simulator(Listening::MulticastV6 {
        group: GROUP_V6_LINK_LOCAL,
        interface_index: None,
    });
    let (_b, received) = sent_to(target_of(&sim, 2, None), &sim, 1);
    let d = opening_heartbeat(&received);
    assert_heartbeat(&d, FIRST);
    if let Some(destination) = d.destination {
        assert_eq!(destination, IpAddr::V6(GROUP_V6_LINK_LOCAL));
    }
    if let Some(hops) = d.hop_limit {
        assert_eq!(hops, 2);
    }
}

// Factor: multicastInterface=v4Address, address=multicastV4
// Proves: TC-012-001-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn multicast_v4_target_goes_through_the_interface_of_its_address() {
    let interface = std::net::Ipv4Addr::LOCALHOST;
    let sim = simulator(Listening::MulticastV4 {
        group: GROUP_V4,
        interface: Some(interface),
    });
    let (_b, received) = sent_to(target_of(&sim, 1, Some(interface.to_string())), &sim, 1);
    let d = opening_heartbeat(&received);
    assert_heartbeat(&d, FIRST);
    assert_eq!(
        d.source.ip(),
        IpAddr::V4(interface),
        "sent through that interface"
    );
}

// Factor: multicastInterface=v6Index, address=multicastV6
// Proves: TC-012-001-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn multicast_v6_target_goes_through_the_interface_of_its_index() {
    let index = loopback_v6_index()
        .unwrap_or_else(|e| panic!("inconclusive: no IPv6 loopback interface: {e}"));
    let sim = simulator(Listening::MulticastV6 {
        group: GROUP_V6_INTERFACE_LOCAL,
        interface_index: Some(index),
    });
    let (_b, received) = sent_to(target_of(&sim, 1, Some(index.to_string())), &sim, 1);
    let d = opening_heartbeat(&received);
    assert_heartbeat(&d, FIRST);
    if let Some(arrived_on) = d.interface_index {
        assert_eq!(arrived_on, index);
    }
}

// Factor: datagram=higherSchema
// Proves: TC-012-001-P
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn higher_schema_from_the_external_log_raises_the_header_schema() {
    let sim = simulator(Listening::Unicast);
    let (mut b, received) = sent_to(target_of(&sim, 1, None), &sim, 1);
    assert!(!received.is_empty());
    sim.send_to_last_source(&wire::heartbeat_bytes(MAX, "JTAlert", MAX))
        .unwrap_or_else(|e| panic!("inconclusive: the simulator cannot send: {e}"));
    let until = Instant::now() + WITHIN;
    while b.pc.udp_taken.get() == 0 {
        assert!(Instant::now() < until, "the shack log takes the datagram");
        b.run();
        std::thread::sleep(Duration::from_millis(10));
    }
    // Counted by their kind: the Status of the opening may arrive at any time after its Heartbeat.
    let before = heartbeats(&sim).len();
    assert_eq!(before, 1, "the opening's Heartbeat: {:?}", sim.received());
    b.wait(PULSE_MS + RUN_MS);
    let until = Instant::now() + WITHIN;
    while heartbeats(&sim).len() == before && Instant::now() < until {
        b.run();
        std::thread::sleep(Duration::from_millis(10));
    }
    let after = heartbeats(&sim);
    let conditions = b.log().udp_conditions().to_vec();
    let pulse = after.get(before).unwrap_or_else(|| {
        panic!(
            "the pulse's Heartbeat arrived; the link's conditions {conditions:?}, the simulator's \
             errors {:?}, arrived {:?}",
            sim.receive_errors(),
            sim.received()
        )
    });
    assert_heartbeat(pulse, MAX);
}
