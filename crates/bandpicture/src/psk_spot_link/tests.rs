use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::channel;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use aws_lc_rs::digest::{digest, SHA256};
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};

use super::*;

const HOST: &str = "broker.test";

#[test]
fn the_broker_is_split_into_host_and_port() {
    for (named, host, port) in [
        (None, BROKER_HOST, BROKER_PORT),
        (Some("a.example"), "a.example", BROKER_PORT),
        (Some("a.example:65535"), "a.example", 65535),
        (Some("192.0.2.1:1"), "192.0.2.1", 1),
        (Some("[2001:db8::1]"), "2001:db8::1", BROKER_PORT),
        (Some("[2001:db8::1]:8883"), "2001:db8::1", 8883),
    ] {
        assert_eq!(broker(named), (host.to_owned(), port), "{named:?}");
    }
}

#[test]
fn the_built_in_roots_have_their_published_fingerprints() {
    // SHA-256 fingerprints as letsencrypt.org/certificates publishes them.
    let published = [
        "96bcec06264976f37460779acf28c5a7cfe8a3c0aae11a8ffcee05c0bddf08c6",
        "69729b8e15a86efc177a57afb7171dfc64add28c2fca8cf1507e34453ccb1470",
    ];
    let roots = BuiltInRoots.accepted_roots();
    let found: Vec<String> = roots
        .iter()
        .map(|root| {
            let digest = digest(&SHA256, &root.0);
            digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
        })
        .collect();
    assert_eq!(found, published);
}

struct Resolved(Vec<SocketAddr>);

impl NameResolutionSeam for Resolved {
    fn resolve(&self, _: &str, _: u16) -> io::Result<Vec<SocketAddr>> {
        Ok(self.0.clone())
    }
}

struct Roots(Vec<RootCertificate>);

impl AcceptedRootsSeam for Roots {
    fn accepted_roots(&self) -> Vec<RootCertificate> {
        self.0.clone()
    }
}

type BrokerStream = StreamOwned<ServerConnection, TcpStream>;

/// A broker on this PC that takes one connection and does `life` with it.
fn broker_here<T: Send + 'static>(
    life: impl FnOnce(BrokerStream) -> T + Send + 'static,
) -> (SocketAddr, RootCertificate, JoinHandle<T>) {
    let certified = rcgen::generate_simple_self_signed([HOST.to_owned()]).unwrap();
    let certificate = certified.cert.der().clone();
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(
        certified.signing_key.serialize_der(),
    ));
    let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certificate.clone()], key)
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let broker = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let tls = ServerConnection::new(Arc::new(config)).unwrap();
        life(StreamOwned::new(tls, stream))
    });
    (address, RootCertificate(certificate.to_vec()), broker)
}

fn inputs() -> FeedInputs {
    FeedInputs {
        slice_live: true,
        psk_spots_read: true,
        psk_spots_broker: Some(HOST.into()),
        callsign: "HB9ABC/P".into(),
        shack_id: "0123abc".into(),
        station_letter: "A".into(),
        spots_wanted: FeedSpotsWanted {
            heard: Some("HB9ABC/P".into()),
            received_by: None,
        },
    }
}

/// Runs the link at one moment until `done`, as its network goes in real time.
fn run_until(
    link: &mut PSKSpotLink,
    now: MonotonicMs,
    mut done: impl FnMut(&PSKSpotLink, &[PSKSpot]) -> bool,
) -> Vec<PSKSpot> {
    let end = Instant::now() + Duration::from_secs(20);
    let mut spots = Vec::new();
    while !done(link, &spots) {
        assert!(Instant::now() < end, "condition {:?}", link.condition);
        spots.extend(link.run(&inputs(), now));
        thread::sleep(Duration::from_millis(2));
    }
    spots
}

fn read_packet(stream: &mut BrokerStream) -> Vec<u8> {
    let mut packet = vec![0; 2];
    stream.read_exact(&mut packet).unwrap();
    let mut body = vec![0; packet[1].into()];
    stream.read_exact(&mut body).unwrap();
    packet.extend(body);
    packet
}

#[test]
fn a_session_carries_spots_split_over_reads_and_ends_with_disconnect() {
    let (proceed, may_proceed) = channel();
    let (address, root, broker) = broker_here(move |mut stream| {
        let connect = read_packet(&mut stream);
        stream.write_all(&[0x20, 2, 0, 0]).unwrap();
        let subscribe = read_packet(&mut stream);
        stream
            .write_all(&[0x90, 3, subscribe[2], subscribe[3], 0])
            .unwrap();
        let payload = br#"{"sc":"HB9ABC/P","rc":"K1ABC","t":5}"#;
        let mut publish = vec![0x30, payload.len() as u8 + 3, 0, 1, b't'];
        publish.extend(payload);
        for byte in publish {
            stream.write_all(&[byte]).unwrap();
            stream.flush().unwrap();
        }
        may_proceed.recv().unwrap();
        // Something the link has not read when it closes.
        stream.write_all(&[0x30, 4, 0, 1, b't', 1]).unwrap();
        stream.flush().unwrap();
        let disconnect = read_packet(&mut stream);
        let after = stream.read(&mut [0; 1]);
        (connect, subscribe, disconnect, after.unwrap_or(0))
    });
    // The first address takes no connection: the next one is asked.
    let nobody = TcpListener::bind("127.0.0.1:0").unwrap();
    let refusing = nobody.local_addr().unwrap();
    drop(nobody);
    let mut link = PSKSpotLink::new(
        Arc::new(Resolved(vec![refusing, address])),
        Box::new(Roots(vec![root])),
    );

    let now = MonotonicMs(1000);
    let spots = run_until(&mut link, now, |_, spots| !spots.is_empty());
    assert_eq!(spots[0].receiver, "K1ABC");
    assert_eq!(link.feed_condition(), FeedCondition::Connected);
    proceed.send(()).unwrap();
    thread::sleep(Duration::from_millis(50));
    let mut off = inputs();
    off.psk_spots_read = false;
    assert_eq!(link.run(&off, now), []);
    assert_eq!(link.feed_condition(), FeedCondition::Off);

    let (connect, subscribe, disconnect, after) = broker.join().unwrap();
    assert_eq!(connect, mqtt::connect("wstxHB9ABCP0123abcA", 60));
    assert_eq!(
        subscribe,
        mqtt::subscribe(1, "pskr/filter/v2/+/+/HB9ABC.P/+/#")
    );
    assert_eq!(disconnect, mqtt::DISCONNECT);
    assert_eq!(after, 0);
}

#[test]
fn a_chain_of_another_root_ends_the_attempt_before_the_connect() {
    let (address, _, broker) = broker_here(|mut stream| stream.read(&mut [0; 1]).is_err());
    let other = rcgen::generate_simple_self_signed([HOST.to_owned()]).unwrap();
    let roots = Roots(vec![RootCertificate(other.cert.der().to_vec())]);
    let mut link = PSKSpotLink::new(Arc::new(Resolved(vec![address])), Box::new(roots));
    run_until(&mut link, MonotonicMs(0), |link, _| {
        link.feed_condition() == FeedCondition::Error
    });
    assert!(broker.join().unwrap(), "nothing came over TLS");
}

#[test]
fn an_attempt_without_an_answer_ends_on_the_monotonic_time() {
    // It takes the connection and says nothing.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = silent.local_addr().unwrap();
    let mut link = PSKSpotLink::new(Arc::new(Resolved(vec![address])), Box::new(BuiltInRoots));
    let is_open = |link: &PSKSpotLink, _: &[PSKSpot]| matches!(link.stage, Stage::Open(_));
    run_until(&mut link, MonotonicMs(0), is_open);
    link.run(&inputs(), MonotonicMs(STEP_WAIT_MS - 1));
    assert_eq!(link.feed_condition(), FeedCondition::Connecting);
    link.run(&inputs(), MonotonicMs(STEP_WAIT_MS));
    assert_eq!(link.feed_condition(), FeedCondition::Error);
    assert_eq!(
        link.wait,
        Some((
            MonotonicMs(STEP_WAIT_MS + FIRST_RETRY_SECONDS * 1000),
            FIRST_RETRY_SECONDS
        ))
    );
}

#[test]
fn packet_identifiers_skip_zero_and_those_in_use() {
    let mut session = Session {
        filters: Vec::new(),
        last_packet_id: u16::MAX - 1,
        unanswered: HashMap::from([(1, Asked::Subscribe)]),
        pings_unanswered: 0,
        last_came: MonotonicMs(0),
        last_sent: MonotonicMs(0),
    };
    assert_eq!(session.ask(Asked::Subscribe), u16::MAX);
    assert_eq!(session.ask(Asked::Unsubscribe), 2);
}
