//! The tests of the TestFakes themselves: the broker, its certificates, the collector and the
//! reader of a ReceptionReport, which need no band picture, and the settings and Receive. They
//! carry no TestTag.

mod common;

use std::collections::BTreeSet;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::broker::{self, *};
use common::ipfix::{self, Receiver, Sender};
use common::*;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use wsjt_rust_bandpicture::feed_session::BROKER_HOST;
use wsjt_rust_bandpicture::OperatingMode;

/// An MQTT client of the tests over TLS.
struct Client {
    tls: StreamOwned<ClientConnection, TcpStream>,
    unread: Vec<u8>,
}

impl Client {
    fn open(address: SocketAddr, host: &str) -> std::io::Result<Self> {
        let mut roots = RootCertStore::empty();
        roots.add(CertificateDer::from(test_root())).expect("root");
        let config = ClientConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .expect("the TLS versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name = ServerName::try_from(host.to_string()).expect("a name");
        let connection = ClientConnection::new(Arc::new(config), name).expect("a client");
        let stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(HANGS))?;
        let mut tls = StreamOwned::new(connection, stream);
        while tls.conn.is_handshaking() {
            tls.conn.complete_io(&mut tls.sock)?;
        }
        Ok(Client {
            tls,
            unread: Vec::new(),
        })
    }

    fn send(&mut self, bytes: &[u8]) {
        self.tls.write_all(bytes).expect("sent");
        self.tls.flush().expect("sent");
    }

    /// The next packet; None at the connection's end.
    fn next(&mut self) -> Option<(u8, Vec<u8>)> {
        self.next_within(HANGS)
            .unwrap_or_else(|| panic!("no packet within {HANGS:?}"))
    }

    /// The next packet, None at the connection's end, within `wait`; None when none came.
    #[allow(clippy::option_option)]
    fn next_within(&mut self, wait: Duration) -> Option<Option<(u8, Vec<u8>)>> {
        self.tls
            .sock
            .set_read_timeout(Some(wait))
            .expect("a timeout");
        let mut buffer = [0u8; 4096];
        loop {
            if let Some(packet) = next_packet(&mut self.unread) {
                return Some(Some(packet));
            }
            match self.tls.read(&mut buffer) {
                Ok(0) => return Some(None),
                Ok(n) => self.unread.extend_from_slice(&buffer[..n]),
                Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Some(None),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    return None
                }
                Err(e) => panic!("{e}"),
            }
        }
    }
}

fn text(t: &str) -> Vec<u8> {
    let mut bytes = (t.len() as u16).to_be_bytes().to_vec();
    bytes.extend_from_slice(t.as_bytes());
    bytes
}

fn connect(client_id: &str) -> Vec<u8> {
    let mut body = text("MQTT");
    body.extend_from_slice(&[4, 2, 0, 60]);
    body.extend(text(client_id));
    packet(0x10, &body)
}

fn subscribe(filter: &str) -> Vec<u8> {
    let mut body = vec![0, 7];
    body.extend(text(filter));
    body.push(0);
    packet(0x82, &body)
}

fn wait(what: &str, done: impl Fn() -> bool) {
    let begun = Instant::now();
    while !done() {
        assert!(begun.elapsed() < HANGS, "never came: {what}");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn broker_holds_a_session_and_records_it() {
    let broker = Broker::default();
    let mut client = Client::open(broker.address, BROKER_HOST).expect("accepted");
    client.send(&connect("me"));
    assert_eq!(client.next(), Some((0x20, vec![0, 0])));
    client.send(&subscribe("a/+/#"));
    assert_eq!(client.next(), Some((0x90, vec![0, 7, 0])));
    wait("SUBSCRIBE", || broker.subscribed(0).len() == 1);
    assert_eq!(broker.subscribed(0), BTreeSet::from(["a/+/#".to_string()]));
    client.send(&[0xC0, 0]);
    assert_eq!(client.next(), Some((0xD0, vec![])));
    broker.send(0, publish(b"{}"));
    let (first, body) = client.next().expect("a PUBLISH");
    assert_eq!(first, 0x30);
    assert_eq!(body.len(), publish_overhead() + 2);
    assert!(body.ends_with(b"{}"));
    client.send(&[0xE0, 0]);
    wait("DISCONNECT", || {
        broker.has(0, &Event::Packet(Packet::Disconnect))
    });
    assert_eq!(broker.pings(0), 1);
    assert_eq!(broker.connect(0).expect("its CONNECT").client_id, "me");
    drop(client);
    wait("the end", || broker.has(0, &Event::Closed));
}

#[test]
fn broker_ends_the_older_session_of_one_client_identifier() {
    let broker = Broker::default();
    let mut older = Client::open(broker.address, BROKER_HOST).expect("accepted");
    older.send(&connect("same"));
    older.next().expect("a CONNACK");
    let mut other = Client::open(broker.address, NAMED_HOST).expect("accepted");
    other.send(&connect("another"));
    other.next().expect("a CONNACK");
    assert!(!broker.has(0, &Event::Closed));
    let mut newer = Client::open(broker.address, "127.0.0.1").expect("accepted");
    newer.send(&connect("same"));
    newer.next().expect("a CONNACK");
    assert_eq!(older.next(), None);
    wait("the older one's end", || broker.has(0, &Event::Closed));
    assert!(!broker.has(1, &Event::Closed));
}

#[test]
fn each_wrong_chain_fails_at_a_client_that_checks_it() {
    for chain in [
        Chain::OtherName,
        Chain::Expired,
        Chain::OtherRoot,
        Chain::Broken,
    ] {
        let broker = Broker::start(Script {
            tls: Tls::Serve(chain),
            ..Script::default()
        });
        assert!(
            Client::open(broker.address, BROKER_HOST).is_err(),
            "{chain:?}"
        );
        wait("the failed handshake", || {
            broker.has(0, &Event::HandshakeFailed)
        });
        assert!(broker.connect(0).is_none());
    }
}

#[test]
fn packets_of_every_length_keep_their_body() {
    for length in [0, 1, 127, 128, 4096, 4097, 16_384] {
        let body = vec![7u8; length];
        let mut bytes = packet(0x30, &body);
        bytes.push(0xFF);
        assert_eq!(next_packet(&mut bytes), Some((0x30, body)), "{length}");
        assert_eq!(bytes, [0xFF]);
    }
    let mut part = packet(0x30, &[1, 2, 3]);
    part.pop();
    assert_eq!(broker::next_packet(&mut part), None);
}

#[test]
fn reader_gives_the_hand_made_report_and_refuses_anything_else() {
    let bytes = ipfix::bytes_of(ipfix::REPORT);
    let report = ipfix::read(&bytes).expect("a report");
    assert_eq!(
        (
            report.export_time,
            report.sequence_number,
            report.observation_domain
        ),
        (1_797_249_721, 17, 23)
    );
    assert!(!report.templates);
    assert_eq!(
        report.receiver,
        Receiver {
            callsign: "K1ABC".into(),
            grid: "FN20".into(),
            software: "W".into(),
            antenna: "".into(),
            rig: "R".into(),
        }
    );
    assert_eq!(
        report.senders,
        [Sender {
            callsign: "K2DEF".into(),
            frequency_hz: 14_075_500,
            snr_db: -10,
            mode: "FT8".into(),
            grid: "FN21".into(),
            flow_start_seconds: 1_797_249_600,
        }]
    );

    let mut longer = bytes.clone();
    longer.extend_from_slice(&[0, 0, 0, 0]);
    longer[3] += 4;
    assert!(ipfix::read(&longer).is_err(), "bytes after the sets");
    let mut unpadded = bytes.clone();
    *unpadded.last_mut().expect("bytes") = 1;
    assert!(ipfix::read(&unpadded).is_err(), "a padding that is no zero");
    assert!(ipfix::read(&bytes[..bytes.len() - 4]).is_err(), "cut short");
    let mut source = bytes;
    let at = source.len() - 7;
    assert_eq!(source[at], 1);
    source[at] = 2;
    assert!(ipfix::read(&source).is_err(), "another information source");
}

#[test]
fn simulator_is_at_the_address_given_and_at_port_1883_of_the_pc_without_one() {
    let at = |given| simulator_address(given).to_string();
    assert_eq!(at(Some("127.0.0.1:12883")), "127.0.0.1:12883");
    assert_eq!(at(Some("127.0.0.2:1883")), "127.0.0.2:1883");
    for not_set in [None, Some("")] {
        assert_eq!(at(not_set), "127.0.0.1:1883");
    }
}

#[test]
#[should_panic(expected = "inconclusive: WSJT_RUST_TEST_PSKREPORTER_ADDRESS holds no address")]
fn a_value_that_is_no_address_of_the_simulator_stops_the_test() {
    simulator_address(Some("COM7"));
}

/// The front in front of the PSK Reporter simulator; see `pskr_simulator.rs` for how it is
/// started and what it publishes. No spot published within TESTER_HANGS: the run is
/// INCONCLUSIVE; one published that the front does not carry, unchanged: it fails.
#[test]
#[ignore = "works with the PSK Reporter simulator; runs in the suite bandpicture-simulator"]
fn tls_front_carries_a_session_and_a_spot_of_the_simulator() {
    let simulator = simulator_address_given();
    ask_simulator("pskr_start");
    let filter = "pskr/filter/v2/+/+/HB9BLA/+/#";
    let witness = Witness::subscribe(simulator, "wsjt-rust-front-witness", filter);
    let front = tls_front_of(simulator);
    let mut client = Client::open(front.address, BROKER_HOST).expect("accepted");
    client.send(&connect("wsjt-rust-front-test"));
    assert_eq!(client.next(), Some((0x20, vec![0, 0])));
    client.send(&subscribe(filter));
    assert_eq!(client.next(), Some((0x90, vec![0, 7, 0])));
    client.send(&[0xC0, 0]);
    assert_eq!(client.next(), Some((0xD0, vec![])));
    ask_simulator("pskr_spot");
    let begun = Instant::now();
    let mut published: Option<Instant> = None;
    let mut pinged = Instant::now();
    let carried = loop {
        // Within the keep-alive of 60 s of `connect`, the broker would end the session.
        if pinged.elapsed() >= HANGS {
            client.send(&[0xC0, 0]);
            pinged = Instant::now();
        }
        match client.next_within(Duration::from_millis(100)) {
            Some(Some((0xD0, _))) => {}
            Some(got) => break got.expect("the front ended the session before a spot"),
            None => {}
        }
        if published.is_none() && !witness.published().is_empty() {
            published = Some(Instant::now());
        }
        match published {
            Some(at) => assert!(
                at.elapsed() < HANGS,
                "the simulator published {}, the front carried none",
                readable(&witness.published())
            ),
            None if begun.elapsed() >= TESTER_HANGS => inconclusive(&format!(
                "the simulator published no spot to {filter} within {TESTER_HANGS:?}: no pskr_spot"
            )),
            None => {}
        }
    };
    ask_simulator("spot seen");
    println!("{}", String::from_utf8_lossy(&carried.1));
    wait("the witness's spot", || !witness.published().is_empty());
    assert!(
        witness.published().contains(&carried),
        "the front carried {}, the simulator published {}",
        readable(std::slice::from_ref(&carried)),
        readable(&witness.published())
    );
}

/// PUBLISH packets as text, each its first byte and its body.
fn readable(packets: &[Published]) -> String {
    let each: Vec<String> = packets
        .iter()
        .map(|(first, body)| format!("{first:#04x} {}", String::from_utf8_lossy(body)))
        .collect();
    format!("[{}]", each.join(", "))
}

/// The witness against a plain MQTT broker of this test: its CONNECT and SUBSCRIBE, the
/// PUBLISHes it keeps, and the end of its session.
#[test]
fn witness_keeps_what_the_broker_publishes_and_sees_its_end() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("its address");
    let broker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("the witness");
        stream.set_read_timeout(Some(HANGS)).expect("a timeout");
        let mut unread = Vec::new();
        let mut got = Vec::new();
        while got.len() < 2 {
            let mut buffer = [0u8; 256];
            let n = stream.read(&mut buffer).expect("its packets");
            assert!(n > 0, "the witness ended");
            unread.extend_from_slice(&buffer[..n]);
            while let Some(packet) = next_packet(&mut unread) {
                got.push(packet);
            }
        }
        stream
            .write_all(&[0x20, 2, 0, 0, 0x90, 3, 0, 1, 0])
            .expect("answered");
        let one = publish(b"{\"rp\":-12}");
        // The second comes in two pieces: the witness keeps it whole.
        let two = packet(0x31, b"\x00\x01ab");
        stream.write_all(&one).expect("published");
        stream.write_all(&two[..3]).expect("published");
        thread::sleep(Duration::from_millis(100));
        stream.write_all(&two[3..]).expect("published");
        stream.write_all(&[0xD0, 0]).expect("a PINGRESP");
        got
    });
    let witness = Witness::subscribe(address, "me", "a/#");
    wait("two PUBLISHes", || witness.published().len() == 2);
    let got = broker.join().expect("the broker");
    assert_eq!(
        got,
        [
            (
                0x10,
                [&text("MQTT")[..], &[4, 2, 0, 0], &text("me")].concat()
            ),
            (0x82, [&[0, 1][..], &text("a/#"), &[0]].concat()),
        ]
    );
    let published = witness.published();
    assert_eq!(published[0], (0x30, publish(b"{\"rp\":-12}")[2..].to_vec()));
    assert_eq!(published[1], (0x31, b"\x00\x01ab".to_vec()));
    assert_eq!(
        topic_and_payload(&published[0].1),
        (SPOT_TOPIC.to_string(), b"{\"rp\":-12}".to_vec())
    );
    wait("the end of the session", || witness.ended());
}

/// A simulator that is still starting ends the first connection; the witness tries again.
#[test]
fn witness_gets_its_session_from_a_broker_that_ends_the_first_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("its address");
    let broker = thread::spawn(move || {
        drop(listener.accept().expect("the first connection"));
        let (mut stream, _) = listener.accept().expect("the second connection");
        stream.set_read_timeout(Some(HANGS)).expect("a timeout");
        let mut unread = Vec::new();
        for answer in [&[0x20, 2, 0, 0][..], &[0x90, 3, 0, 1, 0]] {
            while next_packet(&mut unread).is_none() {
                let mut buffer = [0u8; 256];
                let n = stream.read(&mut buffer).expect("its packets");
                assert!(n > 0, "the witness ended");
                unread.extend_from_slice(&buffer[..n]);
            }
            stream.write_all(answer).expect("answered");
        }
        stream.write_all(&publish(b"{}")).expect("published");
        stream
    });
    let witness = Witness::subscribe(address, "me", "a/#");
    let stream = broker.join().expect("the broker");
    wait("the PUBLISH", || witness.published().len() == 1);
    assert!(!witness.ended());
    drop(stream);
    wait("the end of the session", || witness.ended());
}

#[test]
fn collector_keeps_every_datagram_in_order() {
    let collector = Collector::start();
    let socket = UdpSocket::bind("127.0.0.1:0").expect("a free port");
    // Each burst of 45 kB fits the socket's buffer of 64 KiB, also while the collector gets no CPU.
    for burst in [0..50u8, 50..100] {
        let sent_by_then = usize::from(burst.end);
        for n in burst {
            let sent = socket.send_to(&[n; 900], collector.address);
            assert_eq!(sent.expect("sent"), 900);
        }
        wait("the datagrams", || {
            collector.datagrams().len() == sent_by_then
        });
    }
    let firsts: Vec<u8> = collector.datagrams().iter().map(|d| d[0]).collect();
    assert_eq!(firsts, (0..100).collect::<Vec<u8>>());
    let origin = socket.local_addr().expect("its address");
    assert_eq!(collector.origins(), vec![origin; 100]);
}

#[test]
fn settings_take_only_the_forms_their_rules_allow() {
    for callsign in ["", "K1A", "HB9BLA/P", "VP2EDL1ABCDE"] {
        assert!(is_shacks_callsign(callsign), "{callsign}");
    }
    for callsign in ["K1", "VP2E/DL1ABCDE", "hb9bla", "HB/BLA", "1234", "K1-A"] {
        assert!(!is_shacks_callsign(callsign), "{callsign}");
    }
    for grid in ["", "JN37", "JN37VL", "JN37VL42"] {
        assert!(is_shacks_grid_locator(grid), "{grid}");
    }
    for grid in ["JN3", "JN37V", "SN37", "JN37YL", "jn37", "JN37VLAB"] {
        assert!(!is_shacks_grid_locator(grid), "{grid}");
    }
    assert!(is_shack_id("0a1b2c3"));
    assert!(!is_shack_id("0A1B2C3") && !is_shack_id("0a1b2c") && !is_shack_id("0a1b2cg"));
    for broker in ["a-b.example", "127.0.0.1:65535", "[::1]", "[::1]:1"] {
        assert!(is_broker(broker), "{broker}");
    }
    for broker in ["", "a:0", "a:65536", "a:", "::1", "[::1", "[a]", "a b"] {
        assert!(!is_broker(broker), "{broker}");
    }
}

/// What the TestFakes of a band picture do panics.
fn refuses(what: &str, act: impl FnOnce(&mut Bench)) {
    let mut b = Bench::default();
    let act = std::panic::AssertUnwindSafe(|| act(&mut b));
    assert!(std::panic::catch_unwind(act).is_err(), "{what}");
}

/// The places of CL-007-05, 141696, 162432, 172800 and 72576 samples at 12000 in a second.
#[test]
fn receive_makes_each_decoder_run_at_its_place_and_once() {
    for (mode, places) in [
        (OperatingMode::Ft8, &[11_808, 13_536, 14_400][..]),
        (OperatingMode::Ft4, &[6_048, 13_548][..]),
    ] {
        let mut setup = Setup::default();
        setup.station.operating_mode = mode;
        let mut b = Bench::new(setup);
        for place in places {
            b.at(*place);
            b.make_run();
            b.end_run();
        }
    }
    for wrong in [0, 11_807, 11_809, 15_000] {
        refuses("no place of a decoder run", |b| {
            b.at(wrong);
            b.make_run();
        });
    }
    refuses("a decoder run made twice", |b| {
        b.at(11_808);
        b.make_run();
        b.end_run();
        b.make_run();
    });
    refuses("a period an earlier source had a decoder run of", |b| {
        b.at(11_808);
        b.make_run();
        b.end_run();
        b.slice_audio_starts_anew();
        b.at(14_400);
        b.make_run();
    });
    // The test makes no first decoder run; receive made it at its place.
    refuses("a period an earlier source passed a place of", |b| {
        b.at(11_809);
        b.slice_audio_starts_anew();
        b.at(14_400);
        b.make_run();
    });
}

#[test]
fn receive_begins_a_new_source_only_for_another_operating_mode() {
    let mut b = Bench::default();
    b.at(11_809);
    b.take_given();
    b.operating_mode(OperatingMode::Ft8);
    assert_eq!(b.take_given(), []);
    // The source goes on, and with it its period.
    b.at(14_400);
    b.make_run();
    b.end_run();
    b.take_given();
    b.operating_mode(OperatingMode::Ft4);
    assert_eq!(
        b.take_given(),
        [Given::RankingNewSource, Given::RxFrequencyNewSource]
    );
}

#[test]
fn receive_gives_no_message_after_a_time_limit_or_the_stall_time() {
    refuses("the time limit of the first decoder run", |b| {
        b.at(11_808);
        b.make_run();
        b.at(13_400);
        b.decode(cq(OTHER, None));
    });
    // Decoder runs went to their end before this one: it has ft8StallMs.
    let in_final_run = |b: &mut Bench, after_ms: i64| {
        b.at(14_400);
        b.make_run();
        b.advance(after_ms);
        b.decode(cq(OTHER, None));
    };
    in_final_run(&mut Bench::default(), 9_999);
    refuses("the stall time", |b| in_final_run(b, 10_000));
    refuses("a callsign the settings refuse", |b| b.callsign("hb9bla"));
}

#[test]
fn bench_goes_on_to_the_next_decoder_run_that_decodes_messages() {
    let mut b = Bench::default();
    for (from, place) in [(0, 11_808), (11_809, 14_400), (14_401, 26_808)] {
        b.at_decoder_run(from);
        assert_eq!(b.since_start(), place);
    }
    b.make_run();
    b.end_run();
    b.at_decoder_run(0);
    assert_eq!(b.since_start(), 29_400, "each once");
    b.at_decoder_run_before(60_000);
    assert_eq!(b.since_start(), 59_400);
}
