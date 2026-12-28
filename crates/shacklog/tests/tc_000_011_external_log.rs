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
//! Safety: udpTargets name only the simulator's own address and port, never 2237; they are checked
//! before the link opens.

#[path = "../../receive/tests/common/mod.rs"]
mod common;
mod external_log_simulator;
#[path = "../../receive/tests/shack/mod.rs"]
mod shack;
mod support;

use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

use external_log_simulator::{ExternalLogSimulator, Listening};
use shack::{Given, Shack};
use support::adif::*;
use support::wire::{self, Datagram, DateTime, Message, QsoLogged};
use wsjt_rust_bandpicture as bp;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_receive::operating_mode_figures::FT8_PERIOD_MS;
use wsjt_rust_receive::OperatingMode::Ft8;
use wsjt_rust_settings::{SettingChange, UDPTarget};
use wsjt_rust_shacklog::*;

const WSJTX_PORT: u16 = 2237;
const WITHIN: Duration = Duration::from_secs(5);
const DIAL_40M: f64 = 7_074_000.0;

/// The simulator, and the UDPTarget at its port of 127.0.0.1 with every message.
fn simulator() -> (ExternalLogSimulator, UDPTarget) {
    let sim = ExternalLogSimulator::start(Listening::Unicast)
        .unwrap_or_else(|e| panic!("inconclusive: the ExternalLog simulator cannot start: {e}"));
    if sim.address() != IpAddr::V4(Ipv4Addr::LOCALHOST) {
        panic!("inconclusive: the simulator is not at 127.0.0.1");
    }
    let port = sim.port();
    if port == WSJTX_PORT || port == 0 {
        panic!("inconclusive: port {port} is not one a test may send to");
    }
    let target = UDPTarget {
        address: Ipv4Addr::LOCALHOST.to_string(),
        port: i64::from(port),
        enabled: true,
        messages: support::ALL_MESSAGES.to_vec(),
        multicast_ttl: 1,
        multicast_interface: None,
    };
    (sim, target)
}

/// The shack log beside this station, with the real settings naming `target`, the PC's UDP, in
/// service.
fn shack_log(s: &Shack, target: UDPTarget) -> support::Bench {
    let mut b =
        support::Bench::with_real_neighbours(vec![SettingChange::Callsign(SHACK_CALL.into())]);
    let settings = b.real_settings();
    settings.save(vec![SettingChange::UdpTargets(vec![target.clone()])]);
    let named = settings.values(|v| v.udp_targets.clone());
    if named != [target] {
        panic!("inconclusive: the real settings name other UDPTargets: {named:?}");
    }
    b.pc.udp = true;
    *b.reports.0.borrow_mut() = vec![s.parts.band_picture.borrow().station_status()];
    b.start();
    b.log().shack_in_service_turns_true();
    b
}

/// Runs the shack log until `count` datagrams of this kind have arrived; what has arrived until
/// then.
#[track_caller]
fn arrived(
    b: &mut support::Bench,
    sim: &ExternalLogSimulator,
    kind: &str,
    count: usize,
) -> Vec<Datagram> {
    let until = Instant::now() + WITHIN;
    loop {
        b.run();
        let received = sim.received();
        let read: Vec<Datagram> = received.iter().map(|d| wire::read_sent(&d.bytes)).collect();
        if of_kind(&read, kind).len() >= count {
            return read;
        }
        assert!(Instant::now() < until, "{count} of {kind}: {read:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn of_kind(read: &[Datagram], kind: &str) -> Vec<Message> {
    let of_kind = read.iter().filter(|d| d.kind() == kind);
    of_kind.map(|d| d.message.clone()).collect()
}

/// Hands on to the shack log what Receive's band picture gave it from the `handed`th on, in the
/// order given; a period passes after each clearing, as the next period's messages come a period
/// later.
fn hand_on(s: &Shack, b: &mut support::Bench, handed: &mut usize) {
    let given = s.parts.given();
    for given in &given[*handed..] {
        match given.clone() {
            Given::ShackLogDecode(d) => bp::ShackLogSeam::station_decode(b.log(), d),
            Given::ShackLogCleared(c) => {
                bp::ShackLogSeam::decodes_cleared(b.log(), c);
                b.wait(FT8_PERIOD_MS);
            }
            _ => {}
        }
    }
    *handed = given.len();
    let status = s.parts.band_picture.borrow().station_status();
    *b.reports.0.borrow_mut() = vec![status];
    b.log().station_status_changed();
}

/// The content of each Decode, in alphabetical order.
fn decoded(read: &[Datagram]) -> Vec<String> {
    let contents = of_kind(read, "Decode").into_iter().map(|m| match m {
        Message::Decode(d) => d.message,
        other => panic!("{other:?}"),
    });
    common::sorted(contents.collect())
}

/// The dial frequency of each Status, in the order they arrived.
fn dials(read: &[Datagram]) -> Vec<u64> {
    let dials = of_kind(read, "Status").into_iter().map(|m| match m {
        Message::Status(s) => s.dial_frequency_hz,
        other => panic!("{other:?}"),
    });
    dials.collect()
}

/// A moment in ms of UTC as QSO Logged carries it: the day from Julian day 2440588, 1970-01-01.
fn date_time(ms: i64) -> DateTime {
    DateTime {
        julian_day: ms.div_euclid(DAY_MS) + 2_440_588,
        ms_of_day: ms.rem_euclid(DAY_MS) as u32,
        time_spec: 1,
    }
}

/// QSO Logged of the record of a QSO in FT8 with this start and end (LoggedFields).
fn qso_logged(r: &ShackLogRecord, start: i64, end: i64, tx_frequency_hz: u64) -> Message {
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    Message::QsoLogged(QsoLogged {
        time_off: date_time(end),
        dx_call: r.call.clone(),
        dx_grid: text(&r.gridsquare),
        tx_frequency_hz,
        mode: r.mode.clone(),
        report_sent: text(&r.rst_sent),
        report_received: text(&r.rst_rcvd),
        tx_power: text(&r.tx_pwr),
        comments: text(&r.comment),
        name: text(&r.name),
        time_on: date_time(start),
        operator_call: text(&r.operator),
        my_call: text(&r.station_callsign),
        my_grid: text(&r.my_gridsquare),
        exchange_sent: text(&r.stx_string),
        exchange_received: text(&r.srx_string),
        propagation_mode: text(&r.prop_mode),
        satellite: text(&r.sat_name),
        satellite_mode: text(&r.sat_mode),
        rx_frequency: text(&r.freq_rx),
    })
}

/// A Heartbeat after the QSO shows that nothing more comes of what was given before it.
// Proves: TC-000-011
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn station_that_decodes_changes_its_band_and_logs_a_qso_gives_the_external_log_each_once() {
    let (sim, target) = simulator();
    let mut s = Shack::start(false);
    let mut b = shack_log(&s, target);
    let mut handed = 0;
    arrived(&mut b, &sim, "Status", 1);

    let signals = common::cqs(3);
    s.b.feed(&common::signal::period(Ft8, &signals, 1));
    hand_on(&s, &mut b, &mut handed);
    let read = arrived(&mut b, &sim, "Decode", signals.len());
    assert_eq!(decoded(&read), common::said(&signals));
    assert_eq!(of_kind(&read, "Clear"), [], "none before the change");
    assert!(!dials(&read).contains(&(DIAL_40M as u64)), "{read:?}");

    s.change_band("40m", DIAL_40M);
    let statuses = dials(&read).len();
    hand_on(&s, &mut b, &mut handed);
    arrived(&mut b, &sim, "Clear", 1);
    let read = arrived(&mut b, &sim, "Status", statuses + 1);
    assert_eq!(dials(&read).last(), Some(&(DIAL_40M as u64)));

    let q = CompletedQSO {
        band: Some("40m".into()),
        freq: Some("7.075500".into()),
        prop_mode: Some("ES".into()),
        ..contest_qso(1, "ARRL-DIGI", "1", "2")
    };
    b.complete("A", q.clone());
    let read = arrived(&mut b, &sim, "Logged ADIF", 1);
    let heartbeats = of_kind(&read, "Heartbeat").len();
    b.wait(protocol_values::PULSE_SECONDS * 1000);
    let read = arrived(&mut b, &sim, "Heartbeat", heartbeats + 1);

    let records = b.records();
    assert_eq!(records, [record_of(&q)]);
    let start = T0 + MINUTE_MS;
    let logged = read.iter().map(|d| d.message.clone());
    let logged = logged.filter(|m| matches!(m, Message::QsoLogged(_) | Message::LoggedAdif { .. }));
    let expected = [
        qso_logged(&records[0], start, start + 45_000, 7_075_500),
        Message::LoggedAdif {
            text: logged_adif_text(&records[0]),
        },
    ];
    assert_eq!(logged.collect::<Vec<_>>(), expected);
    assert_eq!(decoded(&read), common::said(&signals), "each once");
    assert_eq!(of_kind(&read, "Clear").len(), 1, "one Clear: {read:?}");
    let id = support::station_id("A");
    assert!(read.iter().all(|d| d.id == id), "{read:?}");
}
