//! TC-012-030 'What each UDPTarget gets and when' ('CL-040-01').
//!
//! Base run: enabled true, selection allMessages, trigger pulse, datagram noDatagram: the shack
//! comes into service with one enabled UDPTarget of every message; its link opens and gets a
//! Heartbeat at once and every pulseSeconds after.

mod support;

use std::net::Ipv4Addr;

use support::adif::*;
use support::wire::{self, Message};
use support::*;
use wstx_settings::{UDPMessage, UDPTarget};
use wstx_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const PULSE_MS: i64 = protocol_values::PULSE_SECONDS * 1000;
const FIRST: u32 = protocol_values::FIRST_SCHEMA;
const MAX: u32 = protocol_values::SCHEMA_MAX;
const ADDRESS: &str = "192.0.2.1";

fn heartbeats(b: &Bench, link: usize) -> Vec<wire::Datagram> {
    b.udp
        .on_link(link)
        .into_iter()
        .filter(|d| d.kind() == "Heartbeat")
        .collect()
}

fn kinds(b: &Bench, link: usize) -> Vec<String> {
    b.udp.kinds_on(link).into_iter().map(|(k, _)| k).collect()
}

fn selecting(messages: &[UDPMessage]) -> UDPTarget {
    target(ADDRESS, messages)
}

/// A started shack log of stations A and B, not yet in service.
fn two_stations() -> Bench {
    let mut b = Bench::started();
    b.stations(&["A", "B"]);
    b
}

// Proves: TC-012-030-P
#[test]
fn link_gets_a_heartbeat_for_each_station_at_its_opening_and_every_pulse() {
    let mut b = two_stations();
    b.settings.0.borrow_mut().udp_targets = vec![selecting(&ALL_MESSAGES)];
    // An IP address: the link opens, and its Heartbeat goes out, in this call.
    b.log().shack_in_service_turns_true();

    let openings = b.udp.openings();
    assert_eq!(openings.len(), 1);
    assert_eq!(
        (openings[0].address.as_str(), openings[0].port),
        (ADDRESS, TARGET_PORT as u16)
    );
    let first = heartbeats(&b, 0);
    assert_eq!(first.len(), 2, "one for each station");
    let ids: Vec<&str> = first.iter().map(|d| d.id.as_str()).collect();
    assert!(ids.contains(&station_id("A").as_str()) && ids.contains(&station_id("B").as_str()));
    for d in &first {
        assert_eq!(d.schema, FIRST);
        assert_eq!(
            d.message,
            Message::Heartbeat {
                maximum_schema: MAX,
                version: PROGRAM_VERSION.into(),
                revision: String::new(),
            }
        );
    }

    b.wait(PULSE_MS - 2 * RUN_MS);
    assert_eq!(heartbeats(&b, 0).len(), 2, "none before pulseSeconds");
    b.wait(3 * RUN_MS);
    assert_eq!(heartbeats(&b, 0).len(), 4, "a pulse later");
    b.wait(PULSE_MS);
    assert_eq!(heartbeats(&b, 0).len(), 6);
}

// Factor: trigger=openedLate
// Proves: TC-012-030-P
#[test]
fn link_to_a_host_name_opening_late_gets_heartbeat_and_status_then_not_the_status_due_before() {
    let mut b = two_stations();
    let host = "logger.invalid";
    let at = endpoint(host, TARGET_PORT);
    b.udp.0.borrow_mut().pending.push(at.clone());
    b.in_service(vec![target(host, &ALL_MESSAGES)]);
    assert_eq!(b.udp.begun().len(), 1, "its opening has begun");
    assert!(
        b.udp.openings().is_empty(),
        "not open until the name resolves"
    );
    assert!(
        b.log().udp_conditions().is_empty(),
        "no condition until then"
    );

    // A Status falls due while the link is not open.
    b.change_status("A", |s| s.rx_offset_hz = 900.0);
    b.wait(RUN_MS);
    assert!(b.udp.datagrams().is_empty());

    b.udp.resolve(&at);
    b.run();
    assert_eq!(b.udp.open_links(), [0], "it opens");
    let statuses = |b: &Bench| -> Vec<wire::Datagram> {
        b.udp
            .on_link(0)
            .into_iter()
            .filter(|d| d.kind() == "Status")
            .collect()
    };
    assert_eq!(heartbeats(&b, 0).len(), 2, "a Heartbeat for each station");
    let sent = statuses(&b);
    assert_eq!(sent.len(), 2, "the Status of each station, once: {sent:?}");
    let of_a = sent
        .iter()
        .find(|d| d.id == station_id("A"))
        .expect("the Status of A");
    match &of_a.message {
        Message::Status(s) => assert_eq!(s.rx_df, 900, "the Status now"),
        other => panic!("{other:?}"),
    }
    b.wait(RUN_MS);
    assert_eq!(
        statuses(&b).len(),
        2,
        "the Status due before is not sent later"
    );
}

// Factor: enabled=false
// Proves: TC-012-030-P
#[test]
fn disabled_target_gets_no_link() {
    let mut b = two_stations();
    let mut t = selecting(&ALL_MESSAGES);
    t.enabled = false;
    b.in_service(vec![t]);
    b.complete("A", qso(1));
    b.wait(PULSE_MS + RUN_MS);
    assert!(b.udp.events().is_empty());
}

// Factor: selection=statusAndClose
// Proves: TC-012-030-P
#[test]
fn target_gets_only_the_messages_it_selects() {
    let mut b = two_stations();
    b.in_service(vec![selecting(&[UDPMessage::Status, UDPMessage::Close])]);
    b.complete("A", qso(1));
    b.until(|log| !log.saving());
    b.wait(PULSE_MS + RUN_MS);
    b.log().shack_in_service_turns_false();

    let all = kinds(&b, 0);
    assert!(all.iter().all(|k| k == "Status" || k == "Close"), "{all:?}");
    assert_eq!(
        all.iter().filter(|k| *k == "Status").count(),
        2,
        "at the opening"
    );
    assert_eq!(&all[all.len() - 2..], ["Close", "Close"]);
}

// Factor: trigger=messagesOnly
// Proves: TC-012-030-P
#[test]
fn target_whose_selection_alone_changes_keeps_its_link() {
    let mut b = two_stations();
    b.in_service(vec![selecting(&[UDPMessage::Heartbeat, UDPMessage::Close])]);
    b.udp.clear();
    b.targets(vec![selecting(&ALL_MESSAGES)]);
    b.complete("A", qso(1));
    b.until(|log| !log.saving());

    let events = b.udp.events();
    assert!(
        events.iter().all(|e| matches!(e, UdpEvent::Sent(0, _))),
        "no Close, no new link: {events:?}"
    );
    assert_eq!(
        kinds(&b, 0),
        ["QSO Logged", "Logged ADIF"],
        "the new selection counts from the next datagram"
    );
}

/// A change of one of address, port, multicastTtl and multicastInterface gives Close for each
/// station by the selection before, then a new link with the values after, and its Heartbeat,
/// all in the call that changes the list: the addresses are IP addresses.
fn changed_target_is_closed_and_opened_anew(before: UDPTarget, after: UDPTarget) {
    let mut b = two_stations();
    b.in_service(vec![before]);
    b.udp.clear();
    b.targets(vec![after.clone()]);

    let events = b.udp.events();
    let closed_at = events
        .iter()
        .position(|e| *e == UdpEvent::Closed(0))
        .expect("the old link closes");
    let sent_before: Vec<String> = events[..closed_at]
        .iter()
        .map(|e| match e {
            UdpEvent::Sent(0, bytes) => wire::read_sent(bytes).kind().to_string(),
            other => panic!("only Close on the old link before it closes: {other:?}"),
        })
        .collect();
    assert_eq!(sent_before, ["Close", "Close"]);
    let openings = b.udp.openings();
    assert_eq!(openings.len(), 1, "a new link");
    assert_eq!(
        (openings[0].address.as_str(), i64::from(openings[0].port)),
        (after.address.as_str(), after.port),
        "opened with the values after"
    );
    assert_eq!(b.udp.open_links(), [1]);
    assert_eq!(
        heartbeats(&b, 1).len(),
        2,
        "its Heartbeat, one for each station"
    );
}

// Factor: trigger=settingsDropClose
// Proves: TC-012-030-E
#[test]
fn target_whose_port_alone_changes_gets_close_by_its_selection_before_then_a_new_link() {
    let mut after = selecting(&[UDPMessage::Heartbeat]);
    after.port = TARGET_PORT + 1;
    changed_target_is_closed_and_opened_anew(selecting(&ALL_MESSAGES), after);
}

// Factor: trigger=settingsChanged
// Proves: TC-012-030-P
#[test]
fn target_whose_address_changes_gets_close_then_a_new_link() {
    let mut after = selecting(&ALL_MESSAGES);
    after.address = "192.0.2.2".into();
    changed_target_is_closed_and_opened_anew(selecting(&ALL_MESSAGES), after);
}

// Factor: trigger=settingsChanged
// Proves: TC-012-030-E
#[test]
fn target_whose_ttl_or_interface_changes_gets_close_then_a_new_link() {
    let multicast = target("239.255.77.77", &ALL_MESSAGES);
    let mut ttl = multicast.clone();
    ttl.multicast_ttl = 5;
    changed_target_is_closed_and_opened_anew(multicast.clone(), ttl);
    let mut interface = multicast.clone();
    interface.multicast_interface = Some("192.0.2.7".into());
    changed_target_is_closed_and_opened_anew(multicast, interface);
}

// Factor: trigger=settingsDropClose
// Proves: TC-012-030-P
#[test]
fn changed_target_gets_close_by_its_selection_before() {
    let mut after = selecting(&[UDPMessage::Heartbeat]);
    after.address = "192.0.2.2".into();
    changed_target_is_closed_and_opened_anew(selecting(&ALL_MESSAGES), after);
}

// Factor: trigger=removed
// Proves: TC-012-030-P
#[test]
fn target_that_leaves_the_list_gets_close_and_its_link_closes() {
    let mut b = two_stations();
    b.in_service(vec![selecting(&ALL_MESSAGES)]);
    b.udp.clear();
    b.targets(vec![]);
    b.run();
    assert_eq!(kinds(&b, 0), ["Close", "Close"]);
    assert_eq!(b.udp.events().last(), Some(&UdpEvent::Closed(0)));
    b.wait(PULSE_MS + RUN_MS);
    assert_eq!(kinds(&b, 0).len(), 2, "nothing after");
}

// Factor: trigger=shackEnded
// Proves: TC-012-030-P
#[test]
fn going_out_of_service_sends_close_last_and_closes_every_link_in_the_call() {
    let mut b = two_stations();
    let mut other = selecting(&[UDPMessage::Heartbeat]);
    other.address = "192.0.2.2".into();
    b.in_service(vec![selecting(&ALL_MESSAGES), other]);
    b.udp.clear();
    b.log().shack_in_service_turns_false();

    assert_eq!(kinds(&b, 0), ["Close", "Close"]);
    let ids: Vec<String> = b.udp.kinds_on(0).into_iter().map(|(_, id)| id).collect();
    assert!(ids.contains(&station_id("A")) && ids.contains(&station_id("B")));
    assert!(kinds(&b, 1).is_empty(), "Close only where it is selected");
    assert!(b.udp.open_links().is_empty(), "closed in the call");
    b.complete("A", qso(1));
    b.wait(PULSE_MS + RUN_MS);
    assert_eq!(b.udp.datagrams().len(), 2, "nothing after");
    b.targets(vec![selecting(&ALL_MESSAGES)]);
    b.run();
    assert!(b.udp.openings().is_empty(), "no link opens after");
}

// Factor: trigger=neverInService
// Proves: TC-012-030-P
#[test]
fn shack_never_in_service_opens_no_link_and_sends_nothing() {
    let mut b = two_stations();
    b.targets(vec![selecting(&ALL_MESSAGES)]);
    b.complete("A", qso(1));
    b.until(|log| !log.saving());
    b.change_status("A", |s| s.auto_on = true);
    b.wait(PULSE_MS + RUN_MS);
    assert!(b.udp.events().is_empty());
}

/// The header schema of the next Heartbeats after these datagrams arrived on the link.
fn schema_after(arrivals: &[Vec<u8>]) -> (u32, usize) {
    let mut b = two_stations();
    b.in_service(vec![selecting(&ALL_MESSAGES)]);
    b.udp.clear();
    for bytes in arrivals {
        b.udp.arrive(0, bytes.clone());
        b.run();
    }
    // No time has passed: anything sent now answers what arrived.
    let answered = b.udp.datagrams().len();
    b.wait(PULSE_MS + RUN_MS);
    let schemas: Vec<u32> = heartbeats(&b, 0).iter().map(|d| d.schema).collect();
    assert_eq!(schemas.len(), 2);
    assert_eq!(schemas[0], schemas[1]);
    (schemas[0], answered)
}

// Factor: datagram=higherSchema
// Proves: TC-012-030-P
#[test]
fn higher_schema_arriving_raises_the_header_schema_and_is_not_answered() {
    let (schema, answered) = schema_after(&[wire::heartbeat_bytes(MAX, "JTAlert", MAX)]);
    assert_eq!(schema, MAX);
    assert_eq!(answered, 0, "none is answered");
}

// Factor: datagram=higherSchemaElsewhere
// Proves: TC-012-030-P
#[test]
fn higher_schema_with_another_id_raises_it_too() {
    let (schema, _) = schema_after(&[wire::heartbeat_bytes(MAX, &station_id("Z"), MAX)]);
    assert_eq!(schema, MAX);
}

// Factor: datagram=lowerAfterHigher
// Proves: TC-012-030-P
#[test]
fn header_schema_is_never_lowered() {
    let (schema, _) = schema_after(&[
        wire::heartbeat_bytes(MAX, "JTAlert", MAX),
        wire::heartbeat_bytes(FIRST, "JTAlert", FIRST),
    ]);
    assert_eq!(schema, MAX);
}

// Factor: datagram=unreadableFirst
// Proves: TC-012-030-P
#[test]
fn unreadable_datagram_changes_nothing_and_a_readable_one_after_it_counts() {
    let (schema, _) = schema_after(&[b"\x01\x02not a datagram".to_vec()]);
    assert_eq!(schema, FIRST);
    let (schema, answered) = schema_after(&[
        b"\x01\x02not a datagram".to_vec(),
        wire::heartbeat_bytes(MAX, "JTAlert", MAX),
    ]);
    assert_eq!((schema, answered), (MAX, 0));
}

// Factor: datagram=aboveSchemaMax
// Proves: TC-012-030-P
#[test]
fn schema_above_schema_max_cannot_be_read_and_changes_nothing() {
    let (schema, answered) = schema_after(&[wire::heartbeat_bytes(MAX + 1, "JTAlert", MAX + 1)]);
    assert_eq!(schema, FIRST, "the header schema stays");
    assert_eq!(answered, 0);
}

// Proves: TC-012-030-N
#[test]
fn target_whose_link_cannot_be_opened_shows_socket_unavailable_until_changed() {
    let mut b = two_stations();
    let refused_port = TARGET_PORT + 1;
    b.udp
        .0
        .borrow_mut()
        .refuse_open
        .push(endpoint(ADDRESS, refused_port));
    let mut refused = selecting(&ALL_MESSAGES);
    refused.port = refused_port;
    // Two UDPTargets on one address; only the one on the other port cannot be opened.
    b.in_service(vec![selecting(&ALL_MESSAGES), refused.clone()]);
    let unavailable = [UDPTargetCondition {
        address: ADDRESS.into(),
        port: refused_port,
        condition: UDPCondition::SocketUnavailable,
    }];
    assert_eq!(b.log().udp_conditions(), unavailable);
    assert_eq!(b.udp.open_links(), [0], "the other one opens");
    assert_eq!(heartbeats(&b, 0).len(), 2);
    b.wait(PULSE_MS + RUN_MS);
    assert_eq!(
        b.log().udp_conditions(),
        unavailable,
        "until the settings change it"
    );
    assert_eq!(b.udp.open_links(), [0], "sent nothing, no link");

    b.udp.0.borrow_mut().refuse_open.clear();
    refused.multicast_ttl = 2;
    b.targets(vec![selecting(&ALL_MESSAGES), refused]);
    b.run();
    assert!(b.log().udp_conditions().is_empty());
    assert_eq!(b.udp.open_links(), [0, 1]);
    assert!(!heartbeats(&b, 1).is_empty());
}

// Proves: TC-012-030-N
#[test]
fn datagram_that_cannot_be_sent_shows_send_failed_until_the_next_is_sent() {
    let mut b = two_stations();
    b.in_service(vec![selecting(&ALL_MESSAGES)]);
    b.udp
        .0
        .borrow_mut()
        .fail_send
        .push(endpoint(ADDRESS, TARGET_PORT));
    b.complete("A", qso(1));
    b.until(|log| !log.saving());
    assert_eq!(
        b.log().udp_conditions(),
        [UDPTargetCondition {
            address: ADDRESS.into(),
            port: TARGET_PORT,
            condition: UDPCondition::SendFailed,
        }]
    );
    b.udp.0.borrow_mut().fail_send.clear();
    b.udp.clear();
    b.wait(PULSE_MS + RUN_MS);
    assert!(b.log().udp_conditions().is_empty());
    let after = kinds(&b, 0);
    assert!(
        after.iter().all(|k| k == "Heartbeat"),
        "not sent again: {after:?}"
    );
}

// Proves: TC-012-030-E
#[test]
fn message_due_while_no_link_is_open_is_not_sent_later() {
    let mut b = two_stations();
    b.complete("A", qso(1));
    b.until(|log| !log.saving());
    b.in_service(vec![selecting(&ALL_MESSAGES)]);
    b.wait(RUN_MS);
    let all = kinds(&b, 0);
    assert!(
        !all.iter().any(|k| k == "QSO Logged" || k == "Logged ADIF"),
        "{all:?}"
    );
}

// Proves: TC-012-030-E
#[test]
fn multicast_link_opens_with_its_ttl_interface_and_loopback() {
    let mut b = two_stations();
    let mut v4 = target("239.255.77.77", &ALL_MESSAGES);
    v4.multicast_ttl = 0;
    v4.multicast_interface = Some("192.0.2.7".into());
    let mut v6 = target("ff02::77", &ALL_MESSAGES);
    v6.multicast_ttl = 255;
    v6.multicast_interface = Some("3".into());
    let mut chosen = target("239.255.77.78", &ALL_MESSAGES);
    chosen.multicast_ttl = 5;
    b.in_service(vec![v4, v6, chosen]);

    let openings = b.udp.openings();
    let options: Vec<MulticastOptions> = openings.iter().map(|o| o.multicast).collect();
    assert_eq!(
        options,
        [
            MulticastOptions {
                ttl: 0,
                interface: Some(MulticastInterface::V4Address(Ipv4Addr::new(192, 0, 2, 7))),
                loopback: true,
            },
            MulticastOptions {
                ttl: 255,
                interface: Some(MulticastInterface::V6Index(3)),
                loopback: true,
            },
            MulticastOptions {
                ttl: 5,
                interface: None,
                loopback: true,
            },
        ]
    );
    let addresses: Vec<&str> = openings.iter().map(|o| o.address.as_str()).collect();
    assert_eq!(addresses, ["239.255.77.77", "ff02::77", "239.255.77.78"]);
}
