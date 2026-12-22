use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use wsjt_rust_bandpicture::{DecodedMessage, QSOExchange};

use super::*;

/// What the links of a FakeUdp sent and are to receive.
#[derive(Default)]
struct Wire {
    sent: Vec<(String, Vec<u8>)>,
    incoming: Vec<Vec<u8>>,
    refuse_open: bool,
    /// The openings to this port are refused.
    refuse_port: Option<u16>,
    refuse_send: bool,
    /// The openings stay pending until this turns false.
    pending: bool,
    /// The openings begun, by address and port.
    begun: Vec<(String, u16)>,
}

#[derive(Clone, Default)]
struct FakeUdp(Rc<RefCell<Wire>>);

struct FakeLink {
    address: String,
    wire: Rc<RefCell<Wire>>,
}

struct FakeOpening {
    address: String,
    port: u16,
    wire: Rc<RefCell<Wire>>,
}

impl UdpSeam for FakeUdp {
    fn open(&mut self, opening: &LinkOpening) -> Box<dyn UdpOpening> {
        self.0
            .borrow_mut()
            .begun
            .push((opening.address.clone(), opening.port));
        Box::new(FakeOpening {
            address: opening.address.clone(),
            port: opening.port,
            wire: self.0.clone(),
        })
    }
}

impl UdpOpening for FakeOpening {
    fn ended(&mut self) -> Option<io::Result<Box<dyn UdpLink>>> {
        let wire = self.wire.borrow();
        if wire.pending {
            return None;
        }
        if wire.refuse_open || wire.refuse_port == Some(self.port) {
            return Some(Err(io::Error::other("refused")));
        }
        Some(Ok(Box::new(FakeLink {
            address: self.address.clone(),
            wire: self.wire.clone(),
        })))
    }
}

impl UdpLink for FakeLink {
    fn send(&mut self, datagram: &[u8]) -> io::Result<()> {
        let mut wire = self.wire.borrow_mut();
        if wire.refuse_send {
            return Err(io::Error::other("refused"));
        }
        wire.sent.push((self.address.clone(), datagram.to_vec()));
        Ok(())
    }

    fn received(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.wire.borrow_mut().incoming)
    }
}

impl FakeUdp {
    /// The type and schema of each datagram sent, and the address it went to.
    fn sent(&self) -> Vec<(String, u32, u32)> {
        let word = |d: &[u8], at: usize| u32::from_be_bytes(d[at..at + 4].try_into().unwrap());
        self.0
            .borrow_mut()
            .sent
            .drain(..)
            .map(|(address, d)| (address, word(&d, 8), word(&d, 4)))
            .collect()
    }
}

fn target(address: &str) -> UDPTarget {
    UDPTarget {
        address: address.into(),
        port: 2237,
        enabled: true,
        messages: vec![
            UDPMessage::Heartbeat,
            UDPMessage::Status,
            UDPMessage::Decode,
            UDPMessage::Clear,
            UDPMessage::Close,
        ],
        multicast_ttl: 1,
        multicast_interface: None,
    }
}

fn status(letter: &str) -> StationStatus {
    StationStatus {
        station_letter: letter.into(),
        dial_frequency_hz: Some(14_074_000.0),
        operating_mode: OperatingMode::Ft8,
        other_callsign: None,
        other_grid: None,
        report_sent: None,
        auto_on: false,
        on_air: false,
        decoding: false,
        rx_offset_hz: 1500.0,
        tx_offset_hz: 1500.0,
        callsign: "W1AW".into(),
        grid_locator: "FN31".into(),
        activity_in_force: Activity::None,
        message_to_send: None,
    }
}

fn decode(letter: &str) -> StationDecode {
    StationDecode {
        station_letter: letter.into(),
        operating_mode: OperatingMode::Ft8,
        decoded_message: DecodedMessage {
            content: "CQ K1ABC FN42".into(),
            frequency_hz: 1200.4,
            period_start_ms: 1_000_015_000,
            snr_db: -10,
            dt_s: 0.2,
            a_priori: None,
            low_confidence: false,
            family: None,
            fields: None,
            message_number: 0,
            for_rx_frequency: false,
        },
    }
}

const HEARTBEAT: u32 = MessageType::Heartbeat as u32;
const STATUS: u32 = MessageType::Status as u32;
const DECODE: u32 = MessageType::Decode as u32;
const CLEAR: u32 = MessageType::Clear as u32;
const CLOSE: u32 = MessageType::Close as u32;

fn opened(udp: &mut FakeUdp) -> ExternalLog {
    let mut log = ExternalLog::new("1.0".into());
    log.open_all(
        vec![target("127.0.0.9")],
        udp,
        &[status("A")],
        PassedTimeMs(0),
    );
    log
}

#[test]
fn a_link_opens_with_heartbeat_and_status_then_pulses() {
    let mut udp = FakeUdp::default();
    let mut log = opened(&mut udp);
    let at = |t| ("127.0.0.9".to_owned(), t, FIRST_SCHEMA);
    assert_eq!(udp.sent(), [at(HEARTBEAT), at(STATUS)]);
    log.run(PassedTimeMs(PULSE_MS - 1));
    assert_eq!(udp.sent(), []);
    log.run(PassedTimeMs(PULSE_MS));
    assert_eq!(udp.sent(), [at(HEARTBEAT)]);
}

#[test]
fn a_readable_datagram_raises_the_schema_never_lowers_it() {
    let mut udp = FakeUdp::default();
    let mut log = opened(&mut udp);
    udp.sent();
    let incoming = |schema| Datagram::new(schema, MessageType::Heartbeat, "x").into_bytes();
    udp.0.borrow_mut().incoming = vec![incoming(3), incoming(1)];
    log.run(PassedTimeMs(PULSE_MS));
    assert_eq!(udp.sent(), [("127.0.0.9".to_owned(), HEARTBEAT, 3)]);
}

#[test]
fn a_status_goes_out_only_when_it_changed() {
    let mut udp = FakeUdp::default();
    let mut log = opened(&mut udp);
    udp.sent();
    log.status_changed(&[status("A")]);
    assert_eq!(udp.sent(), []);
    let mut changed = status("A");
    changed.on_air = true;
    log.status_changed(&[changed]);
    assert_eq!(udp.sent().len(), 1);
}

#[test]
fn decodes_are_held_after_a_clear() {
    let mut udp = FakeUdp::default();
    let mut log = opened(&mut udp);
    udp.sent();
    log.cleared("A", PassedTimeMs(1000));
    log.decode(&decode("A"), PassedTimeMs(1000 + 9000 - 1));
    log.decode(&decode("B"), PassedTimeMs(1001));
    log.decode(&decode("A"), PassedTimeMs(1000 + 9000));
    let types: Vec<u32> = udp.sent().into_iter().map(|(_, t, _)| t).collect();
    assert_eq!(types, [CLEAR, DECODE, DECODE]);
}

#[test]
fn a_target_that_changes_gets_close_and_a_new_link() {
    let mut udp = FakeUdp::default();
    let mut log = opened(&mut udp);
    udp.sent();
    let mut disabled = target("127.0.0.9");
    disabled.enabled = false;
    log.targets_changed(
        vec![disabled, target("127.0.0.8")],
        &mut udp,
        &[status("A")],
        PassedTimeMs(5),
    );
    let sent = udp.sent();
    assert_eq!(sent[0], ("127.0.0.9".to_owned(), CLOSE, FIRST_SCHEMA));
    assert!(sent[1..]
        .iter()
        .all(|(address, _, _)| address == "127.0.0.8"));
    log.close_all();
    assert_eq!(udp.sent(), [("127.0.0.8".to_owned(), CLOSE, FIRST_SCHEMA)]);
}

#[test]
fn a_refused_open_or_send_is_a_condition_of_its_target() {
    let mut udp = FakeUdp::default();
    udp.0.borrow_mut().refuse_open = true;
    let log = opened(&mut udp);
    assert_eq!(
        log.conditions(),
        [UDPTargetCondition {
            address: "127.0.0.9".into(),
            port: 2237,
            condition: UDPCondition::SocketUnavailable,
        }]
    );
    // Two targets on one address are told apart by their port.
    let mut udp = FakeUdp::default();
    udp.0.borrow_mut().refuse_port = Some(2238);
    let mut log = ExternalLog::new("1.0".into());
    let mut other_port = target("127.0.0.9");
    other_port.port = 2238;
    log.open_all(
        vec![target("127.0.0.9"), other_port],
        &mut udp,
        &[status("A")],
        PassedTimeMs(0),
    );
    assert_eq!(
        log.conditions(),
        [UDPTargetCondition {
            address: "127.0.0.9".into(),
            port: 2238,
            condition: UDPCondition::SocketUnavailable,
        }]
    );
    let mut udp = FakeUdp::default();
    udp.0.borrow_mut().refuse_send = true;
    let mut log = opened(&mut udp);
    assert_eq!(log.conditions()[0].condition, UDPCondition::SendFailed);
    udp.0.borrow_mut().refuse_send = false;
    log.run(PassedTimeMs(PULSE_MS));
    assert_eq!(log.conditions(), []);
}

#[test]
fn a_pending_opening_sends_nothing_until_it_ends_then_heartbeat_and_the_status_now() {
    let mut udp = FakeUdp::default();
    udp.0.borrow_mut().pending = true;
    let mut log = opened(&mut udp);
    assert_eq!(udp.sent(), []);
    assert_eq!(log.conditions(), []);
    let mut changed = status("A");
    changed.on_air = true;
    log.status_changed(&[changed]);
    log.run(PassedTimeMs(PULSE_MS));
    assert_eq!(udp.sent(), []);
    udp.0.borrow_mut().pending = false;
    log.run(PassedTimeMs(PULSE_MS + 7));
    let at = |t| ("127.0.0.9".to_owned(), t, FIRST_SCHEMA);
    assert_eq!(udp.sent(), [at(HEARTBEAT), at(STATUS)]);
    log.run(PassedTimeMs(2 * PULSE_MS + 6));
    assert_eq!(udp.sent(), []);
    log.run(PassedTimeMs(2 * PULSE_MS + 7));
    assert_eq!(udp.sent(), [at(HEARTBEAT)]);
}

#[test]
fn a_pending_opening_that_fails_is_socket_unavailable() {
    let mut udp = FakeUdp::default();
    udp.0.borrow_mut().pending = true;
    let mut log = opened(&mut udp);
    {
        let mut wire = udp.0.borrow_mut();
        wire.pending = false;
        wire.refuse_open = true;
    }
    log.run(PassedTimeMs(1));
    assert_eq!(
        log.conditions()[0].condition,
        UDPCondition::SocketUnavailable
    );
    assert_eq!(udp.sent(), []);
}

#[test]
fn a_pending_opening_is_kept_by_an_unchanged_target_and_dropped_without_close_by_a_changed_one() {
    let mut udp = FakeUdp::default();
    udp.0.borrow_mut().pending = true;
    let mut log = opened(&mut udp);
    log.targets_changed(
        vec![target("127.0.0.9")],
        &mut udp,
        &[status("A")],
        PassedTimeMs(1),
    );
    assert_eq!(udp.0.borrow().begun.len(), 1);
    let mut other_port = target("127.0.0.9");
    other_port.port = 2238;
    log.targets_changed(vec![other_port], &mut udp, &[status("A")], PassedTimeMs(2));
    assert_eq!(
        udp.0.borrow().begun,
        [
            ("127.0.0.9".to_owned(), 2237),
            ("127.0.0.9".to_owned(), 2238)
        ]
    );
    assert_eq!(udp.sent(), []);
}

#[test]
fn the_dx_call_comes_from_what_changed_last() {
    let mut station = Station {
        letter: "A".into(),
        other_callsign: Some("K1ABC".into()),
        clicked: Some("G4XYZ".into()),
        dx_from_other: true,
        status: None,
    };
    let mut s = status("A");
    s.other_grid = Some("FN42".into());
    s.report_sent = Some(QSOExchange {
        exchange_kind: QSOExchangeKind::Report,
        text_value: None,
        numeric_value: Some(-5),
    });
    let fields = status_fields(&s, &station);
    assert_eq!(
        (
            fields.dx_call.as_str(),
            fields.dx_grid.as_str(),
            fields.report.as_str()
        ),
        ("K1ABC", "FN42", "-5")
    );
    station.dx_from_other = false;
    let fields = status_fields(&s, &station);
    assert_eq!(
        (fields.dx_call.as_str(), fields.dx_grid.as_str()),
        ("G4XYZ", "")
    );
}

#[test]
fn the_report_is_a_plain_decimal_number() {
    let station = Station {
        letter: "A".into(),
        other_callsign: None,
        clicked: None,
        dx_from_other: false,
        status: None,
    };
    let report = |numeric_value: Option<i32>| {
        let mut s = status("A");
        s.report_sent = numeric_value.map(|n| QSOExchange {
            exchange_kind: QSOExchangeKind::Report,
            text_value: None,
            numeric_value: Some(n),
        });
        status_fields(&s, &station).report
    };
    assert_eq!(
        [Some(-12), Some(-5), Some(0), Some(5), None].map(report),
        ["-12", "-5", "0", "5", ""]
    );
}

#[test]
fn a_multicast_interface_is_an_ipv4_address_or_an_index() {
    assert_eq!(
        multicast_interface("192.168.1.2"),
        Some(MulticastInterface::V4Address(Ipv4Addr::new(192, 168, 1, 2)))
    );
    assert_eq!(
        multicast_interface("3"),
        Some(MulticastInterface::V6Index(3))
    );
    assert_eq!(multicast_interface("0"), None);
    assert_eq!(multicast_interface("eth0"), None);
}
