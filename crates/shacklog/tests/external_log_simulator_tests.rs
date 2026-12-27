//! The tests of the ExternalLog simulator, by the test cases of its specification
//! (external_log_simulator/external_log_simulator.md). They prove nothing of the product and carry
//! no TestTag.
//!
//! Safety: every datagram goes to a simulator's own port through the PC's loopback interface. The one
//! group joined where the system chooses is of ff01::/16, whose membership no host reports to the
//! network, and nothing is sent to it there.

mod external_log_simulator;

use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use external_log_simulator::{
    loopback_v6_index, ExternalLogSimulator, Listening, ReceivedDatagram, GROUP_V4,
    GROUP_V6_INTERFACE_LOCAL,
};
use socket2::SockRef;

/// A guard against a datagram that does not come, well above what one takes.
const HANG: Duration = Duration::from_secs(30);
const HERE: Ipv4Addr = Ipv4Addr::LOCALHOST;

#[track_caller]
fn simulator(listening: Listening) -> ExternalLogSimulator {
    ExternalLogSimulator::start(listening).expect("the simulator starts")
}

/// A socket of the test on 127.0.0.1.
fn sender() -> UdpSocket {
    let socket = UdpSocket::bind((HERE, 0)).expect("a socket of the test");
    socket.set_read_timeout(Some(HANG)).expect("its timeout");
    socket
}

fn sender_v6() -> UdpSocket {
    UdpSocket::bind((Ipv6Addr::LOCALHOST, 0)).expect("a socket of the test on ::1")
}

fn address_of(socket: &UdpSocket) -> SocketAddr {
    socket.local_addr().expect("the address of the socket")
}

fn loopback_index() -> u32 {
    loopback_v6_index().expect("the loopback interface")
}

/// The one datagram the simulator records.
#[track_caller]
fn only(sim: &ExternalLogSimulator) -> ReceivedDatagram {
    let received = sim.wait_for(1, HANG);
    assert_eq!(received.len(), 1, "errors: {:?}", sim.receive_errors());
    received[0].clone()
}

/// Sends these bytes to the simulator on 127.0.0.1 and waits until it has recorded them.
#[track_caller]
fn send(sim: &ExternalLogSimulator, from: &UdpSocket, bytes: &[u8]) {
    let count = sim.received().len() + 1;
    let sent = from.send_to(bytes, (HERE, sim.port()));
    assert_eq!(sent.expect("the datagram is sent"), bytes.len());
    let received = sim.wait_for(count, HANG);
    assert_eq!(received.len(), count, "errors: {:?}", sim.receive_errors());
}

// Test case: EXTLOG-SIM-01
#[test]
fn unicast_datagram_is_recorded_with_what_the_pc_reports() {
    let sim = simulator(Listening::Unicast);
    assert_eq!(sim.address(), IpAddr::V4(HERE));
    let from = sender();
    from.set_ttl(5).expect("the TTL");
    send(&sim, &from, b"one");
    let expected = ReceivedDatagram {
        bytes: b"one".to_vec(),
        source: address_of(&from),
        destination: Some(IpAddr::V4(HERE)),
        interface_index: Some(loopback_index()),
        hop_limit: Some(5),
    };
    assert_eq!(only(&sim), expected);
}

// Test case: EXTLOG-SIM-02
#[test]
fn multicast_v4_datagram_is_recorded_on_the_interface_named() {
    let sim = simulator(Listening::MulticastV4 {
        group: GROUP_V4,
        interface: Some(HERE),
    });
    assert_eq!(sim.address(), IpAddr::V4(GROUP_V4));
    let from = sender();
    let options = SockRef::from(&from);
    options
        .set_multicast_if_v4(&HERE)
        .expect("the loopback interface");
    options.set_multicast_ttl_v4(1).expect("the TTL");
    from.send_to(b"one", (GROUP_V4, sim.port()))
        .expect("the datagram is sent");
    let expected = ReceivedDatagram {
        bytes: b"one".to_vec(),
        source: address_of(&from),
        destination: Some(IpAddr::V4(GROUP_V4)),
        interface_index: Some(loopback_index()),
        hop_limit: Some(1),
    };
    assert_eq!(only(&sim), expected);
}

// Test case: EXTLOG-SIM-03
#[test]
fn two_simulators_record_each_what_goes_to_its_own_port() {
    let one = simulator(Listening::Unicast);
    let two = simulator(Listening::Unicast);
    assert_ne!(one.port(), two.port());
    let from = sender();
    send(&one, &from, b"one");
    send(&two, &from, b"two");
    assert_eq!(only(&one).bytes, b"one");
    assert_eq!(only(&two).bytes, b"two");
}

// Test case: EXTLOG-SIM-04
#[test]
fn multicast_v6_datagram_is_recorded_on_the_interface_named() {
    let index = loopback_index();
    let group = GROUP_V6_INTERFACE_LOCAL;
    let sim = simulator(Listening::MulticastV6 {
        group,
        interface_index: Some(index),
    });
    assert_eq!(sim.address(), IpAddr::V6(group));
    let from = sender_v6();
    let options = SockRef::from(&from);
    options
        .set_multicast_if_v6(index)
        .expect("the loopback interface");
    options.set_multicast_hops_v6(3).expect("the hop limit");
    from.send_to(b"one", SocketAddrV6::new(group, sim.port(), 0, index))
        .expect("the datagram is sent");
    let datagram = only(&sim);
    assert_eq!(datagram.bytes, b"one");
    assert_eq!(datagram.source.ip(), IpAddr::V6(Ipv6Addr::LOCALHOST));
    assert_eq!(datagram.source.port(), address_of(&from).port());
    assert_eq!(datagram.destination, Some(IpAddr::V6(group)));
    assert_eq!(datagram.interface_index, Some(index));
    assert_eq!(datagram.hop_limit, Some(3));
}

// Test case: EXTLOG-SIM-05
#[test]
fn multicast_v6_without_an_index_receives_at_its_port() {
    let group = GROUP_V6_INTERFACE_LOCAL;
    let sim = simulator(Listening::MulticastV6 {
        group,
        interface_index: None,
    });
    assert_eq!(sim.address(), IpAddr::V6(group));
    let from = sender_v6();
    from.send_to(b"one", (Ipv6Addr::LOCALHOST, sim.port()))
        .expect("the datagram is sent");
    let datagram = only(&sim);
    assert_eq!(datagram.bytes, b"one");
    assert_eq!(datagram.source.port(), address_of(&from).port());
}

// Test case: EXTLOG-SIM-06
#[test]
fn datagrams_are_recorded_in_their_order_each_with_its_source() {
    let sim = simulator(Listening::Unicast);
    let (first, second) = (sender(), sender());
    send(&sim, &first, b"one");
    send(&sim, &second, b"two");
    send(&sim, &first, b"three");
    let received = sim.received().into_iter();
    let received: Vec<_> = received.map(|d| (d.bytes, d.source)).collect();
    let expected = [
        (b"one".to_vec(), address_of(&first)),
        (b"two".to_vec(), address_of(&second)),
        (b"three".to_vec(), address_of(&first)),
    ];
    assert_eq!(received, expected);
}

// Test case: EXTLOG-SIM-07
#[test]
fn empty_and_largest_datagram_are_recorded_whole() {
    let sim = simulator(Listening::Unicast);
    let from = sender();
    // What UDP over IPv4 carries: 65535 bytes without the headers of IP (20) and UDP (8).
    let largest: Vec<u8> = (0..65_507u32).map(|n| (n % 251) as u8).collect();
    send(&sim, &from, b"");
    send(&sim, &from, &largest);
    let received = sim.received();
    assert_eq!(received[0].bytes, b"");
    assert!(
        received[1].bytes == largest,
        "{} bytes of {}",
        received[1].bytes.len(),
        largest.len()
    );
}

// Test case: EXTLOG-SIM-08
#[test]
fn wait_for_returns_once_the_count_has_arrived() {
    let sim = simulator(Listening::Unicast);
    let (from, port) = (sender(), sim.port());
    let begun = Instant::now();
    let sending = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        for bytes in [b"one", b"two"] {
            from.send_to(bytes, (HERE, port))
                .expect("the datagram is sent");
        }
    });
    assert_eq!(sim.wait_for(2, HANG).len(), 2);
    assert_eq!(sim.wait_for(1, HANG).len(), 2, "every one recorded");
    assert!(begun.elapsed() < HANG, "before the time has passed");
    sending.join().expect("the sender ends");
}

// Test case: EXTLOG-SIM-09
#[test]
fn wait_for_returns_what_arrived_when_its_time_has_passed() {
    let sim = simulator(Listening::Unicast);
    send(&sim, &sender(), b"one");
    let within = Duration::from_millis(200);
    let begun = Instant::now();
    assert_eq!(sim.wait_for(2, within).len(), 1);
    assert!(begun.elapsed() >= within);
}

// Test case: EXTLOG-SIM-10
#[test]
fn answer_goes_to_the_source_of_the_last_datagram_alone() {
    let sim = simulator(Listening::Unicast);
    let (first, last) = (sender(), sender());
    send(&sim, &first, b"one");
    send(&sim, &last, b"two");
    sim.send_to_last_source(b"answer")
        .expect("the answer is sent");
    let mut bytes = [0; 100];
    let (length, source) = last.recv_from(&mut bytes).expect("the answer arrives");
    assert_eq!(&bytes[..length], b"answer");
    assert_eq!(source, SocketAddr::from((HERE, sim.port())));
    first.set_nonblocking(true).expect("no waiting");
    let other = first.recv_from(&mut bytes).map_err(|e| e.kind());
    assert_eq!(other, Err(ErrorKind::WouldBlock));
}

// Test case: EXTLOG-SIM-11
#[test]
fn answer_before_any_datagram_is_refused() {
    let sim = simulator(Listening::Unicast);
    let refused = sim.send_to_last_source(b"answer").map_err(|e| e.kind());
    assert_eq!(refused, Err(ErrorKind::NotFound));
}

// Test case: EXTLOG-SIM-12
#[test]
fn start_that_cannot_bind_or_join_returns_the_error_of_the_pc() {
    // 192.0.2.0/24 is kept for documentation: no PC has an address of it.
    let not_here = Listening::MulticastV4 {
        group: GROUP_V4,
        interface: Some(Ipv4Addr::new(192, 0, 2, 1)),
    };
    let no_group_v4 = Listening::MulticastV4 {
        group: HERE,
        interface: Some(HERE),
    };
    let no_group_v6 = Listening::MulticastV6 {
        group: Ipv6Addr::LOCALHOST,
        interface_index: Some(loopback_index()),
    };
    for listening in [not_here, no_group_v4, no_group_v6] {
        let Err(error) = ExternalLogSimulator::start(listening) else {
            panic!("{listening:?} started");
        };
        assert!(error.raw_os_error().is_some(), "{listening:?}: {error}");
    }
}

// Test case: EXTLOG-SIM-13
#[test]
fn port_is_its_own_until_it_is_dropped() {
    let sim = simulator(Listening::Unicast);
    let port = sim.port();
    let other = UdpSocket::bind((HERE, port)).map_err(|e| e.kind());
    assert_eq!(other.err(), Some(ErrorKind::AddrInUse));
    drop(sim);
    UdpSocket::bind((HERE, port)).expect("the port is free after the drop");
}

// Test case: EXTLOG-SIM-14
#[test]
fn error_of_the_receiving_is_kept_and_the_receiving_goes_on() {
    let sim = simulator(Listening::Unicast);
    let gone = sender();
    send(&sim, &gone, b"one");
    assert_eq!(sim.receive_errors(), [""; 0]);
    drop(gone);
    sim.send_to_last_source(b"answer")
        .expect("the answer is sent");
    let until = Instant::now() + HANG;
    while sim.receive_errors().is_empty() && Instant::now() < until {
        thread::sleep(Duration::from_millis(5));
    }
    let errors = sim.receive_errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("10054"), "the PC's words: {errors:?}");
    send(&sim, &sender(), b"two");
    assert_eq!(sim.received()[1].bytes, b"two");
}
