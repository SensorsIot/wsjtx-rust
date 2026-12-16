//! The tests of the TestFakes themselves: the broker, its certificates, the collector and the
//! reader of a ReceptionReport. They carry no TestTag and need no band picture.

mod common;

use std::collections::BTreeSet;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::broker::{self, *};
use common::ipfix::{self, Receiver, Sender};
use common::*;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use wstx_bandpicture::feed_session::BROKER_HOST;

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
        let mut buffer = [0u8; 4096];
        loop {
            if let Some(packet) = next_packet(&mut self.unread) {
                return Some(packet);
            }
            match self.tls.read(&mut buffer) {
                Ok(0) => return None,
                Ok(n) => self.unread.extend_from_slice(&buffer[..n]),
                Err(e) if e.kind() == ErrorKind::UnexpectedEof => return None,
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

/// The front in front of the PSK Reporter simulator; see `pskr_simulator.rs` for how it is
/// started and what the tester publishes.
#[test]
#[ignore = "works with the PSK Reporter simulator; runs in the suite bandpicture-simulator"]
fn tls_front_carries_a_session_and_a_spot_of_the_simulator() {
    let front = tls_front_of("127.0.0.1:1883".parse().expect("an address"));
    let mut client = Client::open(front, BROKER_HOST).expect("accepted");
    client.send(&connect("wstx-front-test"));
    assert_eq!(client.next(), Some((0x20, vec![0, 0])));
    client.send(&subscribe("pskr/filter/v2/+/+/HB9BLA/+/#"));
    assert_eq!(client.next(), Some((0x90, vec![0, 7, 0])));
    client.send(&[0xC0, 0]);
    assert_eq!(client.next(), Some((0xD0, vec![])));
    println!("now pskr_spot");
    let wait = Some(Duration::from_secs(180));
    client.tls.sock.set_read_timeout(wait).expect("a timeout");
    let (first, body) = client.next().expect("a PUBLISH");
    assert_eq!(first & 0xF0, 0x30);
    let body = String::from_utf8_lossy(&body);
    println!("{body}");
    assert!(body.contains("pskr/filter/v2/20m/FT8/HB9BLA/K1ABC/"));
}

#[test]
fn collector_keeps_every_datagram_in_order() {
    let collector = Collector::start();
    let socket = UdpSocket::bind("127.0.0.1:0").expect("a free port");
    for n in 0..100u8 {
        let sent = socket.send_to(&[n; 900], collector.address);
        assert_eq!(sent.expect("sent"), 900);
    }
    wait("the datagrams", || collector.datagrams().len() == 100);
    let firsts: Vec<u8> = collector.datagrams().iter().map(|d| d[0]).collect();
    assert_eq!(firsts, (0..100).collect::<Vec<u8>>());
}
