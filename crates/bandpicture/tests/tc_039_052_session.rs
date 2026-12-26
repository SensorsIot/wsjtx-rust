//! TC-039-052 'The session with a broker' (CL-039-27, FeedLife): the band picture with the
//! product's own PSKSpotLink, over TCP and TLS to the TestFake of PSK Reporter's broker on
//! 127.0.0.1 (common/broker.rs). The run with the PSK Reporter simulator stands in
//! pskr_simulator.rs.
//!
//! The clocks stand still while the network works, so that a wait ends only where a test lets
//! its time pass.

mod common;

use std::collections::BTreeSet;
use std::net::{SocketAddr, TcpListener};
use std::thread;
use std::time::Duration;

use common::broker::*;
use common::*;
use wsjt_rust_bandpicture::feed_session::*;
use wsjt_rust_bandpicture::*;

const STEP_WAIT_MS: i64 = STEP_WAIT_SECONDS * 1000;
const KEEP_ALIVE_MS: i64 = KEEP_ALIVE_SECONDS * 1000;
/// Nothing comes from the broker for one and a half times keepAliveSeconds.
const SILENCE_MS: i64 = KEEP_ALIVE_MS * 3 / 2;
const STABLE_MS: i64 = STABLE_SESSION_SECONDS * 1000;
const INTERVAL_MS: i64 = BandPicture::RUN_INTERVAL_MS as i64;

// ---------------------------------------------------------------------------------------------
// The bench with the real link.

/// A band picture whose broker names all lead to this broker, with the roots of the tests.
fn linked(setup: Setup, broker: &Broker) -> Bench {
    linked_with(setup, broker, Box::new(TestRoots))
}

fn linked_with(setup: Setup, broker: &Broker, roots: Box<dyn AcceptedRootsSeam>) -> Bench {
    Bench::filled(setup, |seams, names| {
        for host in [BROKER_HOST, NAMED_HOST, OTHER_HOST] {
            names.set(host, Resolved::To(vec![broker.address]));
        }
        seams.psk_spots = Box::new(PSKSpotLink::new(names.clone(), roots));
    })
}

fn heard_topic(callsign: &str) -> String {
    format!("pskr/filter/v2/+/+/{callsign}/+/#")
}

fn received_topic(callsign: &str) -> String {
    format!("pskr/filter/v2/+/+/+/{callsign}/#")
}

fn topics(heard: &str, received_by: &str) -> BTreeSet<String> {
    BTreeSet::from([heard_topic(heard), received_topic(received_by)])
}

/// Runs until the connection of this number holds a session with these subscriptions.
#[track_caller]
fn until_session(b: &mut Bench, broker: &Broker, connection: usize, wanted: &BTreeSet<String>) {
    b.until("a session with its subscriptions", |b| {
        b.bp.feed_condition() == FeedCondition::Connected
            && broker.subscribed(connection) == *wanted
    });
    // The answers of the broker are read.
    b.quiet();
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connected);
}

#[track_caller]
fn until_condition(b: &mut Bench, condition: FeedCondition) {
    b.until(&format!("{condition:?}"), |b| {
        b.bp.feed_condition() == condition
    });
}

#[track_caller]
fn until_event(b: &mut Bench, broker: &Broker, connection: usize, event: Event) {
    b.until(&format!("{event:?}"), |_| broker.has(connection, &event));
}

fn attempts(b: &Bench) -> usize {
    b.names.asked().len()
}

/// An end has just come: the next attempt begins after this wait, not before.
#[track_caller]
fn assert_waits(b: &mut Bench, seconds: i64) {
    let before = attempts(b);
    b.advance(seconds * 1000 - INTERVAL_MS);
    b.quiet();
    assert_eq!(attempts(b), before, "an attempt before {seconds} s");
    b.advance(INTERVAL_MS);
    b.until(&format!("an attempt after {seconds} s"), |b| {
        attempts(b) == before + 1
    });
}

/// The spot of PSK Reporter that the QSO's other station hears the shack.
fn spot_payload() -> String {
    let t = T0 / 1000 - 30;
    format!(
        r#"{{"sq":1,"f":14075500,"md":"FT8","rp":-12,"t":{t},"t_tx":{t},"sc":"{SHACK}","sl":"JN37VL","rc":"{OTHER}","rl":"FN42","sa":287,"ra":291,"b":"20m"}}"#
    )
}

#[track_caller]
fn until_heard(b: &mut Bench) {
    b.until("the spot", |b| b.heard_by() == names(&[OTHER]));
}

/// A station with its session held, and the broker.
fn session() -> (Bench, Broker) {
    let broker = Broker::default();
    let mut b = linked(Setup::default(), &broker);
    until_session(&mut b, &broker, 0, &topics(SHACK, OTHER));
    (b, broker)
}

/// A station whose CONNECT waits for its answer, and the broker.
fn attempt() -> (Bench, Broker) {
    let broker = Broker::start(Script {
        conn_ack: ConnAck::Never,
        ..Script::default()
    });
    let mut b = linked(Setup::default(), &broker);
    b.until("a CONNECT", |_| broker.connect(0).is_some());
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connecting);
    broker.script(Script::default());
    (b, broker)
}

/// A station that waits after the broker ended its session, and the broker.
fn wait_after_end() -> (Bench, Broker) {
    let (mut b, broker) = session();
    broker.close(0);
    until_condition(&mut b, FeedCondition::Error);
    (b, broker)
}

// ---------------------------------------------------------------------------------------------
// The base run and the broker's names.

// Proves: TC-039-052-P
#[test]
fn session_is_made_subscribes_and_gives_the_spots() {
    let broker = Broker::default();
    let mut b = linked(Setup::default(), &broker);
    until_session(&mut b, &broker, 0, &topics(SHACK, OTHER));
    assert_eq!(b.names.asked(), [(BROKER_HOST.to_string(), BROKER_PORT)]);
    let packets = broker.packets(0);
    assert_eq!(
        packets[0],
        Packet::Connect(Connect {
            protocol: "MQTT".into(),
            level: 4,
            // A clean session; no will, no user name, no password.
            flags: 0b0000_0010,
            keep_alive: KEEP_ALIVE_SECONDS as u16,
            client_id: format!("wsjtrust{SHACK}{SHACK_ID}A"),
            rest: Vec::new(),
        })
    );
    let mut filters = Vec::new();
    for packet in &packets[1..] {
        match packet {
            Packet::Subscribe(some) => filters.extend(some.iter().cloned()),
            other => panic!("{other:?} of a subscriber"),
        }
    }
    let asked: BTreeSet<String> = filters.iter().map(|(filter, _)| filter.clone()).collect();
    assert_eq!(filters.len(), asked.len(), "one subscription each");
    assert_eq!(asked, topics(SHACK, OTHER));
    assert!(filters.iter().all(|(_, qos)| *qos == 0), "QoS 0");

    let sent = broker.packets(0).len();
    broker.send(0, publish(spot_payload().as_bytes()));
    until_heard(&mut b);
    b.quiet();
    assert_eq!(broker.packets(0).len(), sent, "nothing else is sent");
    assert_eq!(broker.opened(), 1);
}

// Factor: brokerNamed=true
// Proves: TC-039-052-P
#[test]
fn broker_the_settings_name_is_reached_at_its_host_and_port() {
    for (named, host, port) in [
        (NAMED_HOST.to_string(), NAMED_HOST, BROKER_PORT),
        (format!("{NAMED_HOST}:8883"), NAMED_HOST, 8883),
        ("127.0.0.1:65535".to_string(), "127.0.0.1", 65535),
        ("[::1]".to_string(), "::1", BROKER_PORT),
        ("[::1]:1".to_string(), "::1", 1),
    ] {
        let broker = Broker::default();
        let mut setup = Setup::default();
        setup.settings.psk_spots_broker = Some(named.clone());
        let mut b = Bench::filled(setup, |seams, names| {
            names.set(host, Resolved::To(vec![broker.address]));
            seams.psk_spots = Box::new(PSKSpotLink::new(names.clone(), Box::new(TestRoots)));
        });
        until_session(&mut b, &broker, 0, &topics(SHACK, OTHER));
        assert_eq!(b.names.asked(), [(host.to_string(), port)], "{named}");
    }
}

// ---------------------------------------------------------------------------------------------
// The callsigns.

// Factor: callsignForm=withSlash
// Proves: TC-039-052-P
#[test]
fn slash_of_a_callsign_is_a_dot_in_its_topic() {
    let broker = Broker::default();
    let mut setup = Setup::default();
    setup.settings.callsign = "F/HB9BLA/P".into();
    setup.station.other_callsign = Some("K1ABC/QRP".into());
    let mut b = linked(setup, &broker);
    let wanted = topics("F.HB9BLA.P", "K1ABC.QRP");
    until_session(&mut b, &broker, 0, &wanted);
    let connect = broker.connect(0).expect("a CONNECT");
    assert_eq!(connect.client_id, format!("wsjtrustFHB9BLA{SHACK_ID}A"));
}

// Factor: callsignForm=otherStationNotWanted
// Proves: TC-039-052-N
#[test]
fn other_station_with_an_unresolved_hash_is_not_subscribed_to() {
    let broker = Broker::default();
    let mut setup = Setup::default();
    setup.station.other_callsign = Some("<...>".into());
    let mut b = linked(setup, &broker);
    until_session(&mut b, &broker, 0, &BTreeSet::from([heard_topic(SHACK)]));
}

// Factor: callsignForm=noCallsign
// Proves: TC-039-052-N
#[test]
fn without_a_callsign_no_attempt_begins_until_the_shack_has_one() {
    let broker = Broker::default();
    let mut setup = Setup::default();
    setup.settings.callsign = String::new();
    let mut b = linked(setup, &broker);
    b.advance(MAX_RETRY_SECONDS * 1000);
    b.quiet();
    assert_eq!(attempts(&b), 0);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connecting);
    b.callsign(SHACK);
    until_session(&mut b, &broker, 0, &topics(SHACK, OTHER));
}

/// The client identifier of the session a shack of this callsign makes.
#[track_caller]
fn client_id_of(callsign: &str) -> String {
    let broker = Broker::default();
    let mut setup = Setup::default();
    setup.settings.callsign = callsign.into();
    let mut b = linked(setup, &broker);
    let in_topic = callsign.replace('/', ".");
    until_session(&mut b, &broker, 0, &topics(&in_topic, OTHER));
    broker.connect(0).expect("a CONNECT").client_id
}

// Factor: callsignLonger=true
// The "/" is left out before the 7 are counted.
// Proves: TC-039-052-P
#[test]
fn client_identifier_takes_the_first_7_letters_and_digits_of_a_longer_callsign() {
    for (callsign, expected) in [
        // 8 letters and digits, one more than fit.
        ("VP2EDL1A", "wsjtrustVP2EDL1"),
        ("VP2E/DL1A", "wsjtrustVP2EDL1"),
        ("VP2EDL1ABCDE", "wsjtrustVP2EDL1"),
        ("VP2E/DL1ABCD", "wsjtrustVP2EDL1"),
    ] {
        let client_id = client_id_of(callsign);
        assert_eq!(client_id, format!("{expected}{SHACK_ID}A"), "{callsign}");
        assert_eq!(client_id.len(), 23, "{callsign}");
    }
}

// With the "/" counted, the second would lose its last character.
// Proves: TC-039-052-E
#[test]
fn client_identifier_holds_a_callsign_of_7_letters_and_digits_whole() {
    for (callsign, expected) in [
        ("HB9ABCD", "wsjtrustHB9ABCD"),
        ("HB9BLA/P", "wsjtrustHB9BLAP"),
    ] {
        let client_id = client_id_of(callsign);
        assert_eq!(client_id, format!("{expected}{SHACK_ID}A"), "{callsign}");
        assert_eq!(client_id.len(), 23, "{callsign}");
    }
}

// Factor: otherShackSameCallsign=true
// Another station of the one shack has a session of its own beside them.
// Proves: TC-039-052-P
#[test]
fn band_pictures_of_one_callsign_end_no_session_of_one_another() {
    let broker = Broker::default();
    let mut benches = Vec::new();
    for (n, (shack_id, letter)) in [(SHACK_ID, "A"), ("fedcba9", "A"), (SHACK_ID, "B")]
        .into_iter()
        .enumerate()
    {
        let mut setup = Setup::default();
        setup.settings.shack_id = shack_id.into();
        setup.station.station_letter = letter.into();
        let mut b = linked(setup, &broker);
        until_session(&mut b, &broker, n, &topics(SHACK, OTHER));
        benches.push(b);
    }
    for (n, b) in benches.iter_mut().enumerate() {
        b.quiet();
        assert_eq!(b.bp.feed_condition(), FeedCondition::Connected);
        assert!(!broker.has(n, &Event::Closed), "session {n}");
    }
}

// ---------------------------------------------------------------------------------------------
// The certificate chain.

// Factor: chainAccepted=false
// The roots are the two built into the program.
// Proves: TC-039-052-N
#[test]
fn broker_whose_chain_ends_at_another_root_gets_no_connect() {
    let broker = Broker::default();
    let mut b = linked_with(Setup::default(), &broker, Box::new(BuiltInRoots));
    until_condition(&mut b, FeedCondition::Error);
    until_event(&mut b, &broker, 0, Event::Closed);
    assert!(broker.packets(0).is_empty());
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
}

// A broker the settings name gets the same check.
// Proves: TC-039-052-N
#[test]
fn chain_not_valid_or_not_for_the_name_gets_no_connect() {
    for chain in [
        Chain::OtherName,
        Chain::Expired,
        Chain::OtherRoot,
        Chain::Broken,
    ] {
        for named in [None, Some(NAMED_HOST)] {
            let broker = Broker::start(Script {
                tls: Tls::Serve(chain),
                ..Script::default()
            });
            let mut setup = Setup::default();
            setup.settings.psk_spots_broker = named.map(String::from);
            let mut b = linked(setup, &broker);
            until_condition(&mut b, FeedCondition::Error);
            until_event(&mut b, &broker, 0, Event::Closed);
            assert!(broker.packets(0).is_empty(), "{chain:?} of {named:?}");
        }
    }
}

// The reference of the two roots is Mozilla's list (the crate webpki-roots): the subject and the
// public key of each.
// Proves: TC-039-052-P
#[test]
fn roots_built_in_are_isrg_root_x1_and_x2() {
    let roots = BuiltInRoots.accepted_roots();
    assert_eq!(roots.len(), 2);
    let holds = |root: &RootCertificate, part: &[u8]| {
        root.0.windows(part.len()).any(|window| window == part)
    };
    for name in ["ISRG Root X1", "ISRG Root X2"] {
        let reference = webpki_roots::TLS_SERVER_ROOTS
            .iter()
            .find(|anchor| {
                let subject = String::from_utf8_lossy(&anchor.subject);
                subject.contains(name)
            })
            .unwrap_or_else(|| panic!("{name} in Mozilla's list"));
        let key = reference.subject_public_key_info.as_ref();
        let found = roots
            .iter()
            .filter(|root| holds(root, key) && holds(root, name.as_bytes()));
        assert_eq!(found.count(), 1, "{name}");
    }
}

// ---------------------------------------------------------------------------------------------
// Changes while a session is held.

/// The session of this connection ended with DISCONNECT and nothing after it.
#[track_caller]
fn assert_disconnected(b: &mut Bench, broker: &Broker, connection: usize) {
    until_event(b, broker, connection, Event::Closed);
    let events = broker.events(connection);
    assert_eq!(
        events[events.len() - 2..],
        [Event::Packet(Packet::Disconnect), Event::Closed]
    );
}

// Factor: change=readOffAndOn
// Proves: TC-039-052-P
#[test]
fn reading_switched_off_disconnects_at_once_and_on_again_waits() {
    let (mut b, broker) = session();
    b.spots_read(false);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Off);
    assert_disconnected(&mut b, &broker, 0);
    b.spots_read(true);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connecting);
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
    until_session(&mut b, &broker, 1, &topics(SHACK, OTHER));
}

// Factor: change=spotsWantedChanged
// Proves: TC-039-052-P
#[test]
fn change_of_the_callsigns_wanted_changes_the_subscriptions_of_the_session() {
    let (mut b, broker) = session();
    let before = broker.packets(0).len();
    b.other_station(Some("DL1AA"));
    until_session(&mut b, &broker, 0, &topics(SHACK, "DL1AA"));
    b.other_station(None);
    let only_shack = BTreeSet::from([heard_topic(SHACK)]);
    until_session(&mut b, &broker, 0, &only_shack);
    let mut removed = Vec::new();
    let mut made = Vec::new();
    for packet in broker.packets(0).split_off(before) {
        match packet {
            Packet::Unsubscribe(filters) => removed.extend(filters),
            Packet::Subscribe(filters) => made.extend(filters),
            other => panic!("{other:?} for a change of the subscriptions"),
        }
    }
    assert_eq!(removed, [received_topic(OTHER), received_topic("DL1AA")]);
    assert_eq!(made, [(received_topic("DL1AA"), 0)]);
    assert_eq!(broker.opened(), 1, "the session stays");
}

// Factor: change=callsignChanged
// Proves: TC-039-052-P
#[test]
fn change_of_the_callsign_ends_the_session_and_the_next_has_the_new_one() {
    let (mut b, broker) = session();
    b.callsign("HB9XYZ");
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connecting);
    assert_disconnected(&mut b, &broker, 0);
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
    until_session(&mut b, &broker, 1, &topics("HB9XYZ", OTHER));
    let connect = broker.connect(1).expect("a CONNECT");
    assert_eq!(connect.client_id, format!("wsjtrustHB9XYZ{SHACK_ID}A"));
}

// Factor: change=brokerChanged
// Proves: TC-039-052-P
#[test]
fn another_broker_is_reached_by_the_next_attempt() {
    let (mut b, broker) = session();
    b.settings.borrow_mut().psk_spots_broker = Some(format!("{OTHER_HOST}:8883"));
    b.advance(1_000);
    b.quiet();
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connected);
    assert_eq!(attempts(&b), 1, "the session stays with its broker");
    broker.close(0);
    until_condition(&mut b, FeedCondition::Error);
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
    until_session(&mut b, &broker, 1, &topics(SHACK, OTHER));
    assert_eq!(b.names.asked()[1], (OTHER_HOST.to_string(), 8883));
}

// Factor: change=stationNotActive
// Proves: TC-039-052-P
#[test]
fn station_not_active_disconnects_and_active_again_connects_without_a_wait() {
    let (mut b, broker) = session();
    b.deactivate();
    assert_eq!(b.bp.feed_condition(), FeedCondition::Off);
    assert_disconnected(&mut b, &broker, 0);
    b.activate();
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connecting);
    // The clocks stand still.
    until_session(&mut b, &broker, 1, &topics(SHACK, OTHER));
}

// ---------------------------------------------------------------------------------------------
// Changes while an attempt runs.

// Factor: change=readOffAndOn, moment=inAttempt
// Proves: TC-039-052-P
#[test]
fn reading_switched_off_gives_up_the_attempt_and_on_again_waits() {
    let (mut b, broker) = attempt();
    b.spots_read(false);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Off);
    until_event(&mut b, &broker, 0, Event::Closed);
    b.spots_read(true);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connecting);
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
    until_session(&mut b, &broker, 1, &topics(SHACK, OTHER));
}

// Factor: change=callsignChanged, moment=inAttempt
// Proves: TC-039-052-P
#[test]
fn change_of_the_callsign_gives_up_the_attempt() {
    let (mut b, broker) = attempt();
    b.callsign("HB9XYZ");
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connecting);
    until_event(&mut b, &broker, 0, Event::Closed);
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
    until_session(&mut b, &broker, 1, &topics("HB9XYZ", OTHER));
}

// Factor: change=spotsWantedChanged, moment=inAttempt
// Proves: TC-039-052-P
#[test]
fn change_of_the_callsigns_wanted_in_an_attempt_is_taken_at_the_acceptance() {
    let (mut b, broker) = attempt();
    b.other_station(Some("DL1AA"));
    b.quiet();
    assert_eq!(broker.packets(0).len(), 1, "nothing before the CONNACK");
    broker.send(0, CONNACK_ACCEPTED.to_vec());
    until_session(&mut b, &broker, 0, &topics(SHACK, "DL1AA"));
    assert!(!broker.packets(0).iter().any(|p| match p {
        Packet::Subscribe(filters) => filters.contains(&(received_topic(OTHER), 0)),
        _ => false,
    }));
}

// The broker's name is still being resolved when the attempt is given up.
// Proves: TC-039-052-E
#[test]
fn attempt_given_up_while_its_name_resolves_opens_no_connection() {
    let broker = Broker::default();
    let mut setup = Setup::default();
    setup.settings.psk_spots_read = false;
    let mut b = linked(setup, &broker);
    b.names.hold();
    b.spots_read(true);
    b.until("a resolution", |b| attempts(b) == 1);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connecting);
    b.spots_read(false);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Off);
    b.names.release();
    b.quiet();
    assert_eq!(broker.opened(), 0);
}

// FeedLife: of several that come at one moment the feed not wanted goes first, then the change
// of the callsign; the acceptance of the CONNECT does nothing then.
// Proves: TC-039-052-E
#[test]
fn acceptance_that_comes_with_the_end_of_the_attempt_does_nothing() {
    for (change, condition) in [
        ("read off", FeedCondition::Off),
        ("another callsign", FeedCondition::Connecting),
    ] {
        let (mut b, broker) = attempt();
        broker.send(0, CONNACK_ACCEPTED.to_vec());
        // The CONNACK lies at the PC before the band picture runs again.
        thread::sleep(Duration::from_millis(50));
        match condition {
            FeedCondition::Off => b.spots_read(false),
            _ => b.callsign("HB9XYZ"),
        }
        assert_eq!(b.bp.feed_condition(), condition, "{change}");
        until_event(&mut b, &broker, 0, Event::Closed);
        b.quiet();
        assert_eq!(b.bp.feed_condition(), condition, "{change}");
        assert!(broker.subscribed(0).is_empty(), "{change}");
    }
}

// ---------------------------------------------------------------------------------------------
// Changes in the wait after an end.

// Factor: change=readOffAndOn, moment=inWait
// Proves: TC-039-052-P
#[test]
fn reading_switched_off_and_on_in_the_wait_leaves_the_wait_as_it_is() {
    let (mut b, broker) = wait_after_end();
    let half = FIRST_RETRY_SECONDS * 1000 / 2;
    b.advance(half);
    b.spots_read(false);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Off);
    b.spots_read(true);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connecting);
    b.advance(FIRST_RETRY_SECONDS * 1000 - half - INTERVAL_MS);
    b.quiet();
    assert_eq!(attempts(&b), 1, "not before the wait is over");
    b.advance(INTERVAL_MS);
    until_session(&mut b, &broker, 1, &topics(SHACK, OTHER));
}

// Factor: change=callsignChanged, moment=inWait
// Proves: TC-039-052-P
#[test]
fn change_of_the_callsign_in_the_wait_goes_into_the_next_connect() {
    let (mut b, broker) = wait_after_end();
    b.callsign("HB9XYZ");
    assert_eq!(b.bp.feed_condition(), FeedCondition::Error);
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
    until_session(&mut b, &broker, 1, &topics("HB9XYZ", OTHER));
    let connect = broker.connect(1).expect("a CONNECT");
    assert_eq!(connect.client_id, format!("wsjtrustHB9XYZ{SHACK_ID}A"));
}

// Factor: change=spotsWantedChanged, moment=inWait
// Proves: TC-039-052-P
#[test]
fn change_of_the_callsigns_wanted_in_the_wait_is_taken_at_the_acceptance() {
    let (mut b, broker) = wait_after_end();
    b.other_station(Some("DL1AA"));
    assert_eq!(b.bp.feed_condition(), FeedCondition::Error);
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
    until_session(&mut b, &broker, 1, &topics(SHACK, "DL1AA"));
}

// Proves: TC-039-052-E
#[test]
fn callsign_that_goes_in_the_wait_leaves_the_error_until_it_is_back() {
    let (mut b, broker) = wait_after_end();
    b.callsign("");
    assert_eq!(b.bp.feed_condition(), FeedCondition::Error);
    b.advance(2 * FIRST_RETRY_SECONDS * 1000);
    b.quiet();
    assert_eq!(attempts(&b), 1);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Error);
    b.callsign(SHACK);
    until_session(&mut b, &broker, 1, &topics(SHACK, OTHER));
}

// The doubling of the waits goes on: the wait after the next end is the second one.
// Proves: TC-039-052-E
#[test]
fn station_active_again_in_the_wait_connects_at_once_and_the_next_wait_is_doubled() {
    let (mut b, broker) = wait_after_end();
    b.deactivate();
    assert_eq!(b.bp.feed_condition(), FeedCondition::Off);
    b.activate();
    until_session(&mut b, &broker, 1, &topics(SHACK, OTHER));
    broker_ends(&mut b, &broker, 1);
    assert_waits(&mut b, 2 * FIRST_RETRY_SECONDS);
}

// ---------------------------------------------------------------------------------------------
// The waits.

/// The broker ends the session of this connection.
#[track_caller]
fn broker_ends(b: &mut Bench, broker: &Broker, connection: usize) {
    broker.close(connection);
    until_condition(b, FeedCondition::Error);
}

// Factor: ends=beforeStable
// Proves: TC-039-052-P
#[test]
fn each_wait_is_twice_the_one_before_up_to_the_longest() {
    let (mut b, broker) = session();
    let mut wait = FIRST_RETRY_SECONDS;
    let mut longest = 0;
    for connection in 0.. {
        broker_ends(&mut b, &broker, connection);
        assert_waits(&mut b, wait);
        until_session(&mut b, &broker, connection + 1, &topics(SHACK, OTHER));
        longest += i32::from(wait == MAX_RETRY_SECONDS);
        if longest == 2 {
            break;
        }
        wait = (wait * 2).min(MAX_RETRY_SECONDS);
    }
}

/// Two sessions end at once, the third after `lasting_ms`; the wait after it.
fn assert_wait_after_lasting(lasting_ms: i64, leap_ms: i64, wait: i64) {
    let (mut b, broker) = session();
    for connection in 0..2 {
        broker_ends(&mut b, &broker, connection);
        assert_waits(&mut b, FIRST_RETRY_SECONDS << connection);
        until_session(&mut b, &broker, connection + 1, &topics(SHACK, OTHER));
    }
    b.leap_shack_time(leap_ms);
    b.advance_live(lasting_ms);
    broker_ends(&mut b, &broker, 2);
    assert_waits(&mut b, wait);
}

// Factor: ends=afterStable
// Proves: TC-039-052-P
#[test]
fn wait_is_the_first_again_after_a_connection_that_lasted() {
    assert_wait_after_lasting(STABLE_MS, 0, FIRST_RETRY_SECONDS);
}

// Proves: TC-039-052-E
#[test]
fn wait_goes_on_doubling_after_a_connection_just_short_of_lasting() {
    assert_wait_after_lasting(STABLE_MS - INTERVAL_MS, 0, FIRST_RETRY_SECONDS * 4);
}

// ---------------------------------------------------------------------------------------------
// The ends of an attempt.

/// An attempt that ends by itself gives error, and the next one waits.
#[track_caller]
fn assert_attempt_fails(b: &mut Bench) {
    until_condition(b, FeedCondition::Error);
    assert_eq!(attempts(b), 1);
    assert_waits(b, FIRST_RETRY_SECONDS);
    assert_ne!(b.bp.feed_condition(), FeedCondition::Connected);
}

// Proves: TC-039-052-N
#[test]
fn name_that_does_not_resolve_ends_the_attempt() {
    for answer in [Resolved::Failure, Resolved::Nothing] {
        let mut b = Bench::filled(Setup::default(), |seams, names| {
            names.set(BROKER_HOST, answer);
            seams.psk_spots = Box::new(PSKSpotLink::new(names.clone(), Box::new(TestRoots)));
        });
        assert_attempt_fails(&mut b);
    }
}

/// An address of 127.0.0.1 whose port nothing listens at.
fn closed_address() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener.local_addr().expect("its address")
}

// Proves: TC-039-052-N
#[test]
fn addresses_that_take_no_connection_end_the_attempt() {
    let mut b = Bench::filled(Setup::default(), |seams, names| {
        names.set(
            BROKER_HOST,
            Resolved::To(vec![closed_address(), closed_address()]),
        );
        seams.psk_spots = Box::new(PSKSpotLink::new(names.clone(), Box::new(TestRoots)));
    });
    assert_attempt_fails(&mut b);
}

// The first address refuses the connection, or is one of TEST-NET-1 (RFC 5737), where no host
// answers: each address has its own stepWaitSeconds.
// Proves: TC-039-052-E
#[test]
fn address_after_one_that_takes_no_connection_is_tried() {
    let silent: SocketAddr = "192.0.2.1:1884".parse().expect("an address");
    for first in [closed_address(), silent] {
        let broker = Broker::default();
        let mut b = Bench::filled(Setup::default(), |seams, names| {
            names.set(BROKER_HOST, Resolved::To(vec![first, broker.address]));
            seams.psk_spots = Box::new(PSKSpotLink::new(names.clone(), Box::new(TestRoots)));
        });
        b.until("a resolution", |b| attempts(b) == 1);
        b.quiet();
        // A PC without a network refuses the silent address at once; its wait is no part then.
        if first == silent && broker.opened() == 0 {
            b.advance(STEP_WAIT_MS);
        }
        until_session(&mut b, &broker, 0, &topics(SHACK, OTHER));
        assert_eq!(attempts(&b), 1, "one attempt");
    }
}

// Proves: TC-039-052-N
#[test]
fn answer_the_broker_does_not_give_as_it_should_ends_the_attempt() {
    let connack = |conn_ack: ConnAck| Script {
        conn_ack,
        ..Script::default()
    };
    let mut rows = vec![
        (
            "the handshake fails",
            Script {
                tls: Tls::Garbage,
                ..Script::default()
            },
        ),
        ("it closes before the CONNACK", connack(ConnAck::Close)),
        (
            "a PINGRESP before the CONNACK",
            connack(ConnAck::Instead(vec![0xD0, 0])),
        ),
        (
            "a spot before the CONNACK",
            connack(ConnAck::Instead(publish(spot_payload().as_bytes()))),
        ),
    ];
    for code in 1..=5 {
        rows.push(("the CONNACK refuses", connack(ConnAck::Refuse(code))));
    }
    for (why, script) in rows {
        let broker = Broker::start(script);
        let mut b = linked(Setup::default(), &broker);
        until_condition(&mut b, FeedCondition::Error);
        until_event(&mut b, &broker, 0, Event::Closed);
        assert!(broker.subscribed(0).is_empty(), "{why}");
        assert_eq!(b.heard_by(), names(&[]), "{why}");
        assert_waits(&mut b, FIRST_RETRY_SECONDS);
    }
}

/// Runs until the broker waits with its answer: of the TLS handshake, or the CONNACK.
fn unanswered(script: Script, seen: impl Fn(&Broker) -> bool) -> (Bench, Broker) {
    let broker = Broker::start(script);
    let mut b = linked(Setup::default(), &broker);
    b.until("the question", |_| seen(&broker));
    b.quiet();
    (b, broker)
}

/// The attempt ends stepWaitSeconds from now and not before, whatever the shack time does.
#[track_caller]
fn assert_ends_after_step_wait(b: &mut Bench, leap_ms: i64) {
    b.leap_shack_time(leap_ms);
    b.advance(STEP_WAIT_MS - INTERVAL_MS);
    b.quiet();
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connecting);
    b.advance(INTERVAL_MS);
    until_condition(b, FeedCondition::Error);
    assert_waits(b, FIRST_RETRY_SECONDS);
}

// Proves: TC-039-052-E
#[test]
fn handshake_without_an_answer_ends_the_attempt_after_the_step_wait() {
    let script = Script {
        tls: Tls::Silent,
        ..Script::default()
    };
    let (mut b, _broker) = unanswered(script, |broker| broker.has(0, &Event::HelloSeen));
    assert_ends_after_step_wait(&mut b, 0);
}

fn without_connack() -> (Bench, Broker) {
    let script = Script {
        conn_ack: ConnAck::Never,
        ..Script::default()
    };
    unanswered(script, |broker| broker.connect(0).is_some())
}

// Proves: TC-039-052-E
#[test]
fn connect_without_a_connack_ends_the_attempt_after_the_step_wait() {
    let (mut b, _broker) = without_connack();
    assert_ends_after_step_wait(&mut b, 0);
}

// ---------------------------------------------------------------------------------------------
// The ends of a session.

// Proves: TC-039-052-N
#[test]
fn subscription_refused_ends_the_session() {
    let broker = Broker::start(Script {
        grants: false,
        ..Script::default()
    });
    let mut b = linked(Setup::default(), &broker);
    until_condition(&mut b, FeedCondition::Error);
    until_event(&mut b, &broker, 0, Event::Closed);
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
}

/// A PUBLISH whose Remaining Length is this long, with a spot in it.
fn publish_of_length(remaining_length: usize) -> Vec<u8> {
    let spot = spot_payload();
    let room = remaining_length - publish_overhead() - spot.len() - r#","x":"""#.len();
    let payload = spot.replacen('{', &format!(r#"{{"x":"{}","#, "y".repeat(room)), 1);
    assert_eq!(payload.len() + publish_overhead(), remaining_length);
    publish(payload.as_bytes())
}

// Proves: TC-039-052-N
#[test]
fn packet_a_subscriber_does_not_receive_then_ends_the_session() {
    let mut at_qos_1 = publish(spot_payload().as_bytes());
    at_qos_1[0] = 0x32;
    for (what, bytes) in [
        ("a second CONNACK", CONNACK_ACCEPTED.to_vec()),
        ("a SUBSCRIBE", packet(0x82, &[0, 1, 0, 1, b'a', 0])),
        ("a PUBACK", packet(0x40, &[0, 1])),
        ("a PINGREQ", vec![0xC0, 0]),
        ("a PUBLISH at QoS 1", at_qos_1),
        ("the reserved type 15", vec![0xF0, 0]),
    ] {
        let (mut b, broker) = session();
        broker.send(0, bytes);
        b.until(what, |b| b.bp.feed_condition() == FeedCondition::Error);
        until_event(&mut b, &broker, 0, Event::Closed);
        assert_waits(&mut b, FIRST_RETRY_SECONDS);
    }
}

// Proves: TC-039-052-E
#[test]
fn packet_of_the_longest_length_is_taken_and_a_longer_one_ends_the_session() {
    let (mut b, broker) = session();
    broker.send(0, publish_of_length(MAX_PACKET_BYTES));
    until_heard(&mut b);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connected);

    let (mut b, broker) = session();
    broker.send(0, publish_of_length(MAX_PACKET_BYTES + 1));
    until_condition(&mut b, FeedCondition::Error);
    assert_eq!(b.heard_by(), names(&[]));
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
}

// Proves: TC-039-052-N
#[test]
fn payload_that_is_no_spot_is_dropped_and_the_session_stays() {
    let (mut b, broker) = session();
    for payload in ["", "no JSON", r#"{"sc":"HB9BLA","rc":"K1ABC"}"#] {
        broker.send(0, publish(payload.as_bytes()));
    }
    // A spot of neither callsign is dropped by the band picture.
    let unrelated = spot_payload()
        .replace(SHACK, "W9XYZ")
        .replace(OTHER, "DL1AA");
    broker.send(0, publish(unrelated.as_bytes()));
    broker.send(0, publish(spot_payload().as_bytes()));
    until_heard(&mut b);
    assert_eq!(b.sending(), names(&[OTHER]));
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connected);
    assert!(!broker.has(0, &Event::Closed));
}

// Proves: TC-039-052-E
#[test]
fn pingreq_goes_before_the_connections_own_silence_is_the_keep_alive() {
    let (mut b, broker) = session();
    // Long enough for the broker's answers to keep the session.
    for _ in 0..3 {
        let before = broker.pings(0);
        b.advance_live(KEEP_ALIVE_MS - INTERVAL_MS);
        b.until("a PINGREQ before the keep-alive is over", |_| {
            broker.pings(0) > before
        });
        // The next silence is counted from a moment at or before this one.
        b.quiet();
    }
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connected);
    assert_eq!(broker.opened(), 1);
}

/// A session in which nothing more comes from the broker; its silence begins now. The last the
/// broker sends is a spot: once it is heard, all it sent before has been read too, whatever
/// delayed it.
#[track_caller]
fn silent_session() -> (Bench, Broker) {
    let broker = Broker::start(Script {
        answers_ping: false,
        ..Script::default()
    });
    let mut b = linked(Setup::default(), &broker);
    until_session(&mut b, &broker, 0, &topics(SHACK, OTHER));
    broker.send(0, publish(spot_payload().as_bytes()));
    until_heard(&mut b);
    (b, broker)
}

#[track_caller]
fn assert_ends_after_silence(b: &mut Bench, leap_ms: i64) {
    b.leap_shack_time(leap_ms);
    b.advance_live(SILENCE_MS - INTERVAL_MS);
    b.quiet();
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connected);
    b.advance(INTERVAL_MS);
    until_condition(b, FeedCondition::Error);
}

// Proves: TC-039-052-E
#[test]
fn silence_of_the_broker_ends_the_session_after_one_and_a_half_keep_alives() {
    let (mut b, broker) = silent_session();
    assert_ends_after_silence(&mut b, 0);
    until_event(&mut b, &broker, 0, Event::Closed);
    // The connection had lasted: the first wait.
    assert_waits(&mut b, FIRST_RETRY_SECONDS);
}

// Every wait, every silence and the time a connection lasted are taken on the monotonic time.
// Proves: TC-039-052-E
#[test]
fn leap_of_the_shack_time_moves_no_wait() {
    const HOUR_MS: i64 = 3_600_000;
    for leap_ms in [HOUR_MS, -HOUR_MS] {
        let (mut b, _broker) = wait_after_end();
        b.leap_shack_time(leap_ms);
        assert_waits(&mut b, FIRST_RETRY_SECONDS);

        let (mut b, _broker) = without_connack();
        assert_ends_after_step_wait(&mut b, leap_ms);

        let (mut b, _broker) = silent_session();
        assert_ends_after_silence(&mut b, leap_ms);

        assert_wait_after_lasting(STABLE_MS - INTERVAL_MS, leap_ms, FIRST_RETRY_SECONDS * 4);
        assert_wait_after_lasting(STABLE_MS, leap_ms, FIRST_RETRY_SECONDS);
    }
}
