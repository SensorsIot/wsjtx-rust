//! TC-012-010 'Clear sent on a band change' ('CL-040-10').
//!
//! Base run: trigger bandChanged, selected true: station A's band picture gives DecodesCleared;
//! Clear goes out once under A's Id.

mod support;

use support::*;
use wsjt_rust_bandpicture as bp;
use wsjt_rust_settings::UDPMessage;
use wsjt_rust_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;

fn clears(b: &Bench) -> Vec<(String, String)> {
    b.udp
        .kinds_on(0)
        .into_iter()
        .filter(|(k, _)| k == "Clear")
        .collect()
}

fn bench(messages: &[UDPMessage]) -> Bench {
    let mut b = Bench::started();
    b.stations(&["A", "B"]);
    b.in_service(vec![target("192.0.2.1", messages)]);
    b.udp.clear();
    b
}

// Proves: TC-012-010-P
#[test]
fn decodes_cleared_sends_clear_once_under_the_station_id() {
    let mut b = bench(&ALL_MESSAGES);
    b.cleared("A");
    b.wait(RUN_MS);
    assert_eq!(clears(&b), [("Clear".to_string(), station_id("A"))]);
    b.wait(protocol_values::PULSE_SECONDS * 1000);
    assert_eq!(clears(&b).len(), 1, "at no other time");
}

// Factor: trigger=decodeOnly
// Proves: TC-012-010-P
#[test]
fn decoded_message_alone_sends_no_clear() {
    let mut b = bench(&ALL_MESSAGES);
    b.decode("A", bp::OperatingMode::Ft8, decoded("CQ DL1ABC JO62", 0));
    b.wait(RUN_MS);
    assert!(clears(&b).is_empty());
}

// Factor: selected=false
// Proves: TC-012-010-P
#[test]
fn target_without_clear_gets_none() {
    let all_but_clear: Vec<UDPMessage> = ALL_MESSAGES
        .iter()
        .copied()
        .filter(|m| *m != UDPMessage::Clear)
        .collect();
    let mut b = bench(&all_but_clear);
    b.cleared("A");
    b.wait(RUN_MS);
    assert!(clears(&b).is_empty());
}

// Proves: TC-012-010-E
#[test]
fn each_decodes_cleared_gives_its_own_clear() {
    let mut b = bench(&ALL_MESSAGES);
    b.cleared("A");
    b.cleared("B");
    b.cleared("A");
    b.wait(RUN_MS);
    assert_eq!(
        clears(&b),
        [
            ("Clear".to_string(), station_id("A")),
            ("Clear".to_string(), station_id("B")),
            ("Clear".to_string(), station_id("A")),
        ]
    );
}
