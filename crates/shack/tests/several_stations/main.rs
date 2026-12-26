//! TC-000-014 'The decoded stations reported while the operator allows it', the run
//! `stations=severalStations`, on the assembled program: two stations of the stand-in FlexRadio on
//! different bands, and a collector of the test on the loopback that takes the datagrams of both.
//!
//! The runs with one station are in crates/receive/tests/tc_000_real_neighbours.rs.

#[path = "../common/mod.rs"]
mod common;

/// The reader of the ReceptionReports, of the band picture's own tests.
#[path = "../../../bandpicture/tests/common/ipfix.rs"]
#[allow(dead_code, reason = "the tests of the band picture use more of it")]
mod ipfix;

use std::collections::{BTreeMap, BTreeSet};
use std::net::{Ipv4Addr, UdpSocket};

use common::program::{
    taken, RadioSetup, Start, TestProgram, CALLSIGN, DIAL_20M_FT8, DIAL_40M_FT8, PERIOD_MS,
};
use common::{signal, TestFolder};
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::{A, B};

/// The stations on the band: callsign, grid locator and the audio frequency of the lowest tone.
const HEARD: [(&str, &str, f64); 3] = [
    ("W9XYZ", "EN37", 700.0),
    ("DL1XYZ", "JO31", 1300.0),
    ("G4ABC", "IO91", 1900.0),
];

/// The datagrams that have come, read as ReceptionReports.
fn reports(collector: &UdpSocket) -> Vec<ipfix::Report> {
    let mut reports = Vec::new();
    let mut datagram = [0; 2000];
    while let Ok(length) = collector.recv(&mut datagram) {
        reports.push(ipfix::read(&datagram[..length]).expect("a ReceptionReport"));
    }
    reports
}

// Proves: TC-000-014-P
// Factor: stations=severalStations
#[test]
fn each_station_reports_its_own_decodes_on_the_frequencies_of_its_band() {
    let folder = TestFolder::new();
    let collector = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("the collector");
    collector.set_nonblocking(true).expect("no wait");
    let mut start = Start::in_folder(&folder, RadioSetup::Flex(2));
    start.reports_to = Some(collector.local_addr().expect("its address"));
    let program = TestProgram::start_active(&start);
    for (letter, band) in [(A, "20m"), (B, "40m")] {
        let answer = program.choose_band(letter, band);
        assert!(taken(&answer), "{letter:?} to {band}: {answer:?}");
        program.run_until("the band", |p| p.band_of(letter).as_deref() == Some(band));
    }
    // A decode counts at a dial that has stood for its period ('CL-039-28').
    program.run(2 * PERIOD_MS);

    let cqs = HEARD.map(|(callsign, grid, _)| format!("CQ {callsign} {grid}"));
    let signals: Vec<signal::Signal> = HEARD
        .iter()
        .zip(&cqs)
        .map(|((_, _, hz), cq)| signal::signal(cq, *hz).snr(-5.0))
        .collect();
    program.called_until(
        "both stations decode",
        OperatingMode::Ft8,
        &signals,
        |p, _| {
            [A, B]
                .iter()
                .all(|&l| cqs.iter().all(|cq| p.ranked(l, cq).is_some()))
        },
    );

    // What each observation domain has reported: the callsign and the frequency.
    let mut reported: BTreeMap<u32, BTreeSet<(String, u64)>> = BTreeMap::new();
    program.run_until("the reports of both stations", |_| {
        for report in reports(&collector) {
            assert_eq!(report.receiver.callsign, CALLSIGN);
            let senders = report.senders.into_iter();
            reported
                .entry(report.observation_domain)
                .or_default()
                .extend(senders.map(|s| (s.callsign, s.frequency_hz)));
        }
        reported.values().filter(|r| r.len() >= HEARD.len()).count() >= 2
    });
    assert_eq!(reported.len(), 2, "one domain a station: {reported:?}");

    let mut dials = Vec::new();
    for senders in reported.values() {
        let callsigns: Vec<&str> = senders.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(callsigns, ["DL1XYZ", "G4ABC", "W9XYZ"], "{senders:?}");
        let dial = [DIAL_20M_FT8, DIAL_40M_FT8].into_iter().find(|dial| {
            senders.iter().all(|(callsign, hz)| {
                let heard = HEARD.iter().find(|(c, _, _)| c == callsign);
                heard.is_some_and(|(_, _, audio)| (*hz as f64 - dial - audio).abs() < 10.0)
            })
        });
        dials.push(dial.unwrap_or_else(|| panic!("one band alone: {senders:?}")));
    }
    dials.sort_by(f64::total_cmp);
    assert_eq!(dials, [DIAL_40M_FT8, DIAL_20M_FT8], "each its own band");
}
