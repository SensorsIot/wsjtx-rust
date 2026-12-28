//! The TLS front of the PSK Reporter simulator carries what the simulator says, unchanged. It needs no
//! band picture and carries no TestTag.

mod common;

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::broker::*;
use common::*;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use wsjt_rust_bandpicture::feed_session::BROKER_HOST;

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
