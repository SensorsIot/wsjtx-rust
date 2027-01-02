//! TC-000-011 'Each OwnStation given to an external log' (FR-036): the real ShackLog with the real
//! Receive, BandPicture, Ranking, ShackTime and Settings of Receive's shack
//! (crates/receive/tests/shack/), the real settings and ShackTime of the shack log
//! (support/real.rs), the PC's UDP and the ExternalLog simulator. Suite shacklog-simulator.
//!
//! The entry point's part is done here: what the band picture gives the shack log
//! (stationDecode, decodesCleared) is handed on in the order given, and each change of the
//! OwnStation's Status is told. Receive's shack keeps its settings to itself, so the shack log
//! reads a second instance of the real settings, which holds the same callsign.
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
use wsjt_rust_settings::OperatingMode::{Ft4, Ft8};
use wsjt_rust_settings::{SettingChange, UDPTarget};
use wsjt_rust_shacklog::*;

const FT8_PERIOD_MS: i64 = Ft8.properties().period_ms;
const FT4_PERIOD_MS: i64 = Ft4.properties().period_ms;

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

/// The shack log beside an OwnStation of this Status, with the real settings naming `target`, the
/// PC's UDP, in service.
fn shack_log(status: bp::StationStatus, target: UDPTarget) -> support::Bench {
    let mut b =
        support::Bench::with_real_neighbours(vec![SettingChange::Callsign(SHACK_CALL.into())]);
    let settings = b.real_settings();
    settings.save(vec![SettingChange::UdpTargets(vec![target.clone()])]);
    let named = settings.values(|v| v.udp_targets.clone());
    if named != [target] {
        panic!("inconclusive: the real settings name other UDPTargets: {named:?}");
    }
    b.pc.udp = true;
    *b.reports.0.borrow_mut() = vec![status];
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
    give_status(b, status);
}

/// The OwnStation's Status becomes this one.
fn give_status(b: &mut support::Bench, status: bp::StationStatus) {
    *b.reports.0.borrow_mut() = vec![status];
    b.log().station_status_changed();
}

/// Everything the shack log has sent until now, in the order it arrived: a last Status, told by a
/// DialFrequency 1 kHz higher and left out here, shows that nothing more is on its way.
#[track_caller]
fn all_arrived(b: &mut support::Bench, sim: &ExternalLogSimulator) -> Vec<Datagram> {
    let mut status = b.reports.0.borrow()[0].clone();
    let last_dial = status.dial_frequency_hz.expect("a dial frequency") + 1000.0;
    status.dial_frequency_hz = Some(last_dial);
    give_status(b, status);
    let until = Instant::now() + WITHIN;
    loop {
        let received = sim.received();
        let mut read: Vec<Datagram> = received.iter().map(|d| wire::read_sent(&d.bytes)).collect();
        if dials(&read).last() == Some(&(last_dial as u64)) {
            read.pop();
            return read;
        }
        assert!(Instant::now() < until, "the last Status: {read:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The content of each Decode, in alphabetical order.
fn decoded(read: &[Datagram]) -> Vec<String> {
    let contents = of_kind(read, "Decode").into_iter().map(|m| match m {
        Message::Decode(d) => d.message,
        other => panic!("{other:?}"),
    });
    common::sorted(contents.collect())
}

/// The DialFrequency of each Status, in the order they arrived.
fn dials(read: &[Datagram]) -> Vec<u64> {
    let dials = of_kind(read, "Status").into_iter().map(|m| match m {
        Message::Status(s) => s.dial_frequency_hz,
        other => panic!("{other:?}"),
    });
    dials.collect()
}

/// A moment in ms of UTC as QSO Logged carries it, a QDateTime: the day from Julian day 2440588,
/// 1970-01-01.
fn date_time(ms: i64) -> DateTime {
    DateTime {
        julian_day: ms.div_euclid(DAY_MS) + 2_440_588,
        ms_of_day: ms.rem_euclid(DAY_MS) as u32,
        time_spec: 1,
    }
}

/// QSO Logged of the record of a QSO in FT8 with this start and end: its fields as WSJT-X names them
/// (Network/NetworkMessage.hpp, QSO Logged), each from the record's field of the same meaning.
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

/// The log program beside the shack gets every OtherStation decoded and every QSO once and follows
/// the change of the band, so that the operator's other log is as right as this one.
// Proves: TC-000-011
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn station_that_decodes_changes_its_band_and_logs_a_qso_gives_the_external_log_each_once() {
    let (sim, target) = simulator();
    let mut s = Shack::start(false);
    let status = s.parts.band_picture.borrow().station_status();
    let mut b = shack_log(status, target);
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
    // A Heartbeat after the QSO shows that nothing more comes of what was given before it.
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

/// The log program beside the shack gets only QSOs this OwnStation has made and logged, and the
/// last of them again when the operator asks for it, so that it holds no wrong QSO and misses none.
// Proves: TC-000-011
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn external_log_gets_no_imported_and_no_unlogged_qso_and_the_last_one_once_more_at_log_again() {
    let (sim, target) = simulator();
    let mut b = shack_log(support::status("A"), target);
    let [first, last, lost, imported] = [1, 2, 3, 7].map(qso);
    let [first_record, last_record, imported_record] = [&first, &last, &imported].map(record_of);
    let file = format!("<eoh>\n{}", record_line(&imported_record));
    let answer = b.import(file.as_bytes());
    let [support::UiItem::Result(result)] = answer.as_slice() else {
        panic!("one ImportResult: {answer:?}");
    };
    assert_eq!(result.added, 1);
    b.complete("A", first);
    b.complete("A", last);
    let held = support::open_in_another_program(&b.log_file());
    b.complete("A", lost.clone());
    b.wait(support::FILE_WAIT_MS);
    assert_eq!(b.log().not_logged_qsos(), [support::log_qso("A", &lost)]);
    drop(held);

    // What the external log gets of QSO n of the test.
    let given = |n: i64, record: &ShackLogRecord| {
        let start = T0 + n * MINUTE_MS;
        let text = logged_adif_text(record);
        [
            qso_logged(record, start, start + 45_000, 14_075_500),
            Message::LoggedAdif { text },
        ]
    };
    let logged = |read: Vec<Datagram>| {
        let messages = read.into_iter().map(|d| d.message);
        let of_a_qso =
            |m: &Message| matches!(m, Message::QsoLogged(_) | Message::LoggedAdif { .. });
        messages.filter(of_a_qso).collect::<Vec<_>>()
    };
    let mut expected = [given(1, &first_record), given(2, &last_record)].concat();
    let read = logged(all_arrived(&mut b, &sim));
    assert_eq!(read, expected, "each QSO logged here once and no other");

    let records = [imported_record, first_record, last_record];
    assert_eq!(b.records(), records);
    let content = std::fs::read(b.log_file()).expect("the log file");
    b.log().log_again(LogAgain {
        station_letter: "A".into(),
    });
    expected.extend(given(2, &records[2]));
    let read = logged(all_arrived(&mut b, &sim));
    assert_eq!(read, expected, "the last QSO logged, once more");
    assert_eq!(b.records(), records, "Log again adds no QSO");
    let after = std::fs::read(b.log_file()).expect("the log file");
    assert!(after == content, "Log again leaves the log file as it is");
}

/// The log program beside the shack shows this OwnStation as it is and the callsign the operator
/// has clicked, and never an OtherStation heard on the band before as one on the new band.
// Proves: TC-000-011
#[test]
#[ignore = "the ExternalLog simulator: suite shacklog-simulator"]
fn external_log_sees_the_station_as_it_is_and_no_message_of_the_band_before() {
    let (sim, target) = simulator();
    let in_qso = bp::StationStatus {
        dial_frequency_hz: Some(14_080_000.0),
        operating_mode: bp::OperatingMode::Ft4,
        other_callsign: Some("K1ABC".into()),
        other_grid: Some("FN42".into()),
        report_sent: Some(bp::QSOExchange {
            exchange_kind: bp::QSOExchangeKind::Report,
            text_value: None,
            numeric_value: Some(-5),
        }),
        auto_on: true,
        on_air: false,
        decoding: true,
        rx_offset_hz: 1498.0,
        tx_offset_hz: 1203.0,
        activity_in_force: bp::Activity::ArrlDigi,
        message_to_send: Some("K1ABC HB9BLA R JN47".into()),
        ..support::status("A")
    };
    let mut b = shack_log(in_qso.clone(), target);
    b.log().dx_call_given(DXCallGiven {
        station_letter: "A".into(),
        callsign: "JA3DEF".into(),
    });
    let on_air = bp::StationStatus {
        auto_on: false,
        on_air: true,
        ..in_qso
    };
    give_status(&mut b, on_air);

    // The numbers and the forms of the values are those of WSJT-X (Network/NetworkMessage.hpp,
    // Status and Decode; widgets/mainwindow.cpp, statusUpdate).
    let of_qso = wire::Status {
        dial_frequency_hz: 14_080_000,
        mode: "FT4".into(),
        dx_call: "K1ABC".into(),
        report: "-5".into(),
        tx_mode: "FT4".into(),
        tx_enabled: true,
        transmitting: false,
        decoding: true,
        rx_df: 1498,
        tx_df: 1203,
        de_call: SHACK_CALL.into(),
        de_grid: SHACK_GRID.into(),
        dx_grid: "FN42".into(),
        tx_watchdog: false,
        sub_mode: String::new(),
        fast_mode: false,
        special_operation_mode: 8,
        frequency_tolerance: u32::MAX,
        tr_period: u32::MAX,
        configuration_name: support::station_id("A"),
        tx_message: "K1ABC HB9BLA R JN47".into(),
    };
    let clicked = wire::Status {
        dx_call: "JA3DEF".into(),
        dx_grid: String::new(),
        ..of_qso.clone()
    };
    let transmitting = wire::Status {
        tx_enabled: false,
        transmitting: true,
        ..clicked.clone()
    };
    let read = all_arrived(&mut b, &sim);
    let expected = [of_qso, clicked, transmitting].map(Message::Status);
    assert_eq!(
        of_kind(&read, "Status"),
        expected,
        "the OwnStation's values"
    );

    // A period of FT4 starts on a half second, which WSJT-X cuts off.
    let heard = |content: &str| bp::StationDecode {
        station_letter: "A".into(),
        operating_mode: bp::OperatingMode::Ft4,
        decoded_message: bp::DecodedMessage {
            content: content.into(),
            frequency_hz: 1234.0,
            period_start_ms: T0 + FT4_PERIOD_MS,
            snr_db: -13,
            dt_s: 0.25,
            a_priori: None,
            low_confidence: true,
            family: None,
            fields: None,
            message_number: 1,
            for_rx_frequency: false,
        },
    };
    let decode = |content: &str| {
        Message::Decode(wire::Decode {
            new: true,
            time_ms: 12 * 3_600_000 + 7_000,
            snr: -13,
            delta_time_s: 0.25,
            delta_frequency_hz: 1234,
            mode: "+".into(),
            message: content.into(),
            low_confidence: true,
            off_air: false,
        })
    };
    let [before, late, new] = ["CQ DL1ABC JO62", "CQ G4ABC IO91", "CQ VK2XYZ QF56"];
    bp::ShackLogSeam::station_decode(b.log(), heard(before));
    let station_letter = "A".into();
    bp::ShackLogSeam::decodes_cleared(b.log(), bp::DecodesCleared { station_letter });
    bp::ShackLogSeam::station_decode(b.log(), heard(late));
    b.wait(FT4_PERIOD_MS);
    bp::ShackLogSeam::station_decode(b.log(), heard(new));
    let read = all_arrived(&mut b, &sim);
    let decodes = of_kind(&read, "Decode");
    assert_eq!(
        decodes,
        [decode(before), decode(new)],
        "each message but the one right after the band change"
    );
}
