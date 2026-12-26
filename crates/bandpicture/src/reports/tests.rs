use std::sync::mpsc::channel;
use std::time::Duration;

use super::*;
use crate::operating_system::OperatingSystemNameResolution;

#[test]
fn the_base_of_a_callsign_loses_its_endings_and_its_prefix() {
    for (callsign, base) in [
        ("HB9ABC", "HB9ABC"),
        ("hb9abc/p", "HB9ABC"),
        ("HB9ABC/P/QRP", "HB9ABC"),
        ("HB9ABC/7", "HB9ABC"),
        ("HB9ABC/77", "HB9ABC"),
        ("DL/HB9ABC", "HB9ABC"),
        ("DL/HB9ABC/P", "HB9ABC"),
        ("HB9ABC/DL", "HB9ABC"),
        ("AB1/CD2", "CD2"),
        ("DL/HB9ABC/XX", "HB9ABC/XX"),
    ] {
        assert_eq!(base_callsign(callsign), base, "{callsign}");
    }
}

#[test]
fn moments_are_read_as_unix_time() {
    // The expected values are those of GNU date -u -d <moment> +%s.
    for (moment, expected) in [
        ("1970-01-01T00:00:00Z", Some(0)),
        ("2000-02-29T12:34:56Z", Some(951_827_696)),
        ("2024-03-01T00:00:00Z", Some(1_709_251_200)),
        ("2024-12-31T23:59:59Z", Some(1_735_689_599)),
        ("2024-12-31", None),
        ("2024-12T00:00:00Z", None),
    ] {
        assert_eq!(utc_seconds(moment), expected, "{moment}");
    }
    let read: Vec<i64> = ECLIPSE_MOMENTS
        .into_iter()
        .filter_map(utc_seconds)
        .collect();
    assert_eq!(read.len(), ECLIPSE_MOMENTS.len());
    assert!(read.windows(2).all(|pair| pair[0] < pair[1]));
}

fn receiver() -> Receiver {
    Receiver {
        callsign: "HB9ABC".into(),
        grid: "JN47".into(),
        decoding_software: String::new(),
        rig_information: String::new(),
    }
}

#[test]
fn a_send_moment_waits_for_the_resolution_of_the_one_before() {
    let collector = UdpSocket::bind("127.0.0.1:0").unwrap();
    collector
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let address = collector.local_addr().unwrap();
    let mut reports = ReceptionReports::new(Arc::new(OperatingSystemNameResolution), 1);
    reports.start_sending(MonotonicMs(0));
    let mut answers = Vec::new();
    for export_seconds in [1, 2] {
        let (answer, addresses) = channel();
        answers.push(answer);
        reports.outgoing.push_back(Outgoing {
            start: reports.starts,
            export_seconds,
            reports: ipfix::reports(&receiver(), &[], false),
            addresses,
        });
    }

    answers[1].send(Ok(vec![address])).unwrap();
    reports.deliver();
    assert_eq!(reports.outgoing.len(), 2, "the second waits");
    answers[0].send(Ok(vec![address])).unwrap();
    reports.deliver();
    assert!(reports.outgoing.is_empty() && !reports.reception_report_lost());

    let mut datagram = [0; 1500];
    let mut ports = Vec::new();
    for expected in [1_u32, 2] {
        let (_, from) = collector.recv_from(&mut datagram).unwrap();
        ports.push(from.port());
        assert_eq!(datagram[4..8], expected.to_be_bytes());
    }
    assert_eq!(
        ports[0], ports[1],
        "the collector knows the templates by the port"
    );
}
