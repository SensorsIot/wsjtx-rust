//! TC-112-003 'Each decoded message sent once as a Decode' ('CL-040-04').
//!
//! Base run: decode ft8, moment afterHold, trigger given, selected true: station A's band picture
//! gives an FT8 message, no DecodesCleared before it; it goes out once as Decode.

mod support;

use support::adif::*;
use support::wire::{self, Message};
use support::*;
use wstx_bandpicture as bp;
use wstx_receive::operating_mode_figures::{FT4_PERIOD_MS, FT8_PERIOD_MS};
use wstx_settings::UDPMessage;
use wstx_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;

fn hold_ms(period_ms: i64) -> i64 {
    (protocol_values::DECODE_HOLD_SHARE * period_ms as f64).round() as i64
}

fn bench(letters: &[&str]) -> Bench {
    let mut b = Bench::started();
    b.stations(letters);
    b.in_service(vec![target("192.0.2.1", &ALL_MESSAGES)]);
    b.udp.clear();
    b
}

fn decodes(b: &Bench) -> Vec<wire::Datagram> {
    b.udp
        .on_link(0)
        .into_iter()
        .filter(|d| d.kind() == "Decode")
        .collect()
}

fn decode_of(d: &wire::Datagram) -> wire::Decode {
    match &d.message {
        Message::Decode(m) => m.clone(),
        other => panic!("{other:?}"),
    }
}

/// A period start with a part of a second: 12:34:45.678 UTC on the day of T0.
fn period_start() -> i64 {
    utc_ms(2026, 12, 14, 12, 34, 45) + 678
}

fn expected(m: &bp::DecodedMessage, mode: &str) -> wire::Decode {
    wire::Decode {
        new: true,
        time_ms: ((m.period_start_ms.rem_euclid(DAY_MS) / 1000) * 1000) as u32,
        snr: m.snr_db,
        delta_time_s: m.dt_s,
        delta_frequency_hz: m.frequency_hz as u32,
        mode: mode.into(),
        message: m.content.clone(),
        low_confidence: m.low_confidence,
        off_air: false,
    }
}

#[track_caller]
fn assert_decode(d: &wire::Datagram, letter: &str, m: &bp::DecodedMessage, mode: &str) {
    assert_eq!(d.id, station_id(letter));
    let got = decode_of(d);
    assert!(
        (got.delta_time_s - m.dt_s).abs() < 1e-6,
        "dt {}",
        got.delta_time_s
    );
    assert_eq!(
        wire::Decode {
            delta_time_s: m.dt_s,
            ..got
        },
        expected(m, mode)
    );
}

// Proves: TC-112-003-P
#[test]
fn decoded_message_goes_out_once_as_decode() {
    let mut b = bench(&["A"]);
    let m = decoded("CQ DL1ABC JO62", period_start());
    b.decode("A", bp::OperatingMode::Ft8, m.clone());
    b.wait(RUN_MS);
    let sent = decodes(&b);
    assert_eq!(sent.len(), 1);
    assert_decode(&sent[0], "A", &m, "~");
    b.wait(protocol_values::PULSE_SECONDS * 1000);
    assert_eq!(decodes(&b).len(), 1, "never again");
}

// Factor: decode=ft4
// Proves: TC-112-003-P
#[test]
fn ft4_message_goes_with_mode_plus() {
    let mut b = bench(&["A"]);
    let m = decoded("CQ DL1ABC JO62", period_start());
    b.decode("A", bp::OperatingMode::Ft4, m.clone());
    b.wait(RUN_MS);
    assert_decode(&decodes(&b)[0], "A", &m, "+");
}

// Factor: decode=lowConfidence
// Proves: TC-112-003-P
#[test]
fn low_confidence_goes_with_the_message() {
    let mut b = bench(&["A"]);
    let m = bp::DecodedMessage {
        low_confidence: true,
        ..decoded("CQ DL1ABC JO62", period_start())
    };
    b.decode("A", bp::OperatingMode::Ft8, m.clone());
    b.wait(RUN_MS);
    let d = decodes(&b);
    assert_decode(&d[0], "A", &m, "~");
    assert!(decode_of(&d[0]).low_confidence);
}

// Factor: decode=twoStations
// Proves: TC-112-003-P
#[test]
fn each_station_message_goes_under_its_id() {
    let mut b = bench(&["A", "B"]);
    let (ma, mb) = (
        decoded("CQ DL1ABC JO62", period_start()),
        decoded("CQ K1ABC FN42", period_start()),
    );
    b.decode("A", bp::OperatingMode::Ft8, ma.clone());
    b.decode("B", bp::OperatingMode::Ft4, mb.clone());
    b.wait(RUN_MS);
    let sent = decodes(&b);
    assert_eq!(sent.len(), 2);
    assert_decode(&sent[0], "A", &ma, "~");
    assert_decode(&sent[1], "B", &mb, "+");
}

/// Whether a message given `after_ms` after the station's DecodesCleared goes out.
fn sent_after_clear(mode: bp::OperatingMode, after_ms: i64) -> bool {
    let mut b = bench(&["A", "B"]);
    b.cleared("A");
    b.wait(after_ms);
    b.decode("A", mode, decoded("CQ DL1ABC JO62", period_start()));
    b.run();
    !decodes(&b).is_empty()
}

// Factor: moment=withinHold
// Proves: TC-112-003-P
#[test]
fn message_within_the_hold_after_a_clear_is_not_sent() {
    assert!(!sent_after_clear(
        bp::OperatingMode::Ft8,
        hold_ms(FT8_PERIOD_MS) / 2
    ));
}

// Factor: moment=withinHold
// Proves: TC-112-003-E
#[test]
fn hold_ends_at_its_share_of_the_period_of_the_mode() {
    let ft8 = hold_ms(FT8_PERIOD_MS);
    assert!(!sent_after_clear(bp::OperatingMode::Ft8, ft8 - 1));
    assert!(sent_after_clear(bp::OperatingMode::Ft8, ft8));
    let ft4 = hold_ms(FT4_PERIOD_MS);
    assert!(!sent_after_clear(bp::OperatingMode::Ft4, ft4 - 1));
    assert!(sent_after_clear(bp::OperatingMode::Ft4, ft4));
}

// Factor: moment=withinHold
// Proves: TC-112-003-E
#[test]
fn hold_of_one_station_holds_not_the_other() {
    let mut b = bench(&["A", "B"]);
    b.cleared("A");
    b.decode(
        "B",
        bp::OperatingMode::Ft8,
        decoded("CQ K1ABC FN42", period_start()),
    );
    b.run();
    let sent = decodes(&b);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].id, station_id("B"));
}

// Factor: trigger=logAgain
// Proves: TC-112-003-P
#[test]
fn log_again_sends_no_decode_again() {
    let mut b = bench(&["A"]);
    b.decode(
        "A",
        bp::OperatingMode::Ft8,
        decoded("CQ DL1ABC JO62", period_start()),
    );
    b.complete("A", qso(1));
    b.until(|log| !log.saving());
    b.log().log_again(LogAgain {
        station_letter: "A".into(),
    });
    b.wait(RUN_MS);
    assert_eq!(decodes(&b).len(), 1);
}

// Factor: trigger=linkOpensLater
// Proves: TC-112-003-P
#[test]
fn link_opening_later_gets_no_earlier_decode() {
    let mut b = bench(&["A"]);
    b.decode(
        "A",
        bp::OperatingMode::Ft8,
        decoded("CQ DL1ABC JO62", period_start()),
    );
    b.run();
    b.targets(vec![
        target("192.0.2.1", &ALL_MESSAGES),
        target("192.0.2.2", &ALL_MESSAGES),
    ]);
    b.wait(RUN_MS);
    let later: Vec<_> = b
        .udp
        .on_link(1)
        .into_iter()
        .filter(|d| d.kind() == "Decode")
        .collect();
    assert!(later.is_empty());
}

// Factor: selected=false
// Proves: TC-112-003-P
#[test]
fn target_without_decode_gets_none() {
    let mut b = Bench::started();
    let all_but_decode: Vec<UDPMessage> = ALL_MESSAGES
        .iter()
        .copied()
        .filter(|m| *m != UDPMessage::Decode)
        .collect();
    b.in_service(vec![target("192.0.2.1", &all_but_decode)]);
    b.decode(
        "A",
        bp::OperatingMode::Ft8,
        decoded("CQ DL1ABC JO62", period_start()),
    );
    b.wait(RUN_MS);
    assert!(decodes(&b).is_empty());
}

// Proves: TC-112-003-E
#[test]
fn decode_carries_negative_dt_and_the_frequency_in_hz() {
    let mut b = bench(&["A"]);
    let m = bp::DecodedMessage {
        dt_s: -1.7,
        frequency_hz: 2987.0,
        snr_db: 12,
        ..decoded("DL1ABC HB9BLA -10", period_start())
    };
    b.decode("A", bp::OperatingMode::Ft8, m.clone());
    b.wait(RUN_MS);
    assert_decode(&decodes(&b)[0], "A", &m, "~");
}
