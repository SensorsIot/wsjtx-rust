//! TC-012-007 'The Status of each station sent' ('CL-040-07').
//!
//! Base run: trigger valueChanged, dxCallSource clicked, activity none, stations oneStation: the
//! operator clicks a callsign in station A's Band Activity; A's Status goes out with it.

mod support;

use support::adif::*;
use support::wire::{self, Message};
use support::*;
use wsjt_rust_bandpicture as bp;
use wsjt_rust_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const NOT_APPLICABLE: u32 = u32::MAX;

fn bench(letters: &[&str]) -> Bench {
    let mut b = Bench::started();
    b.stations(letters);
    b.in_service(vec![target("192.0.2.1", &ALL_MESSAGES)]);
    b.udp.clear();
    b
}

fn statuses(b: &Bench) -> Vec<wire::Datagram> {
    b.udp
        .on_link(0)
        .into_iter()
        .filter(|d| d.kind() == "Status")
        .collect()
}

fn status_of(d: &wire::Datagram) -> wire::Status {
    match &d.message {
        Message::Status(s) => s.clone(),
        other => panic!("{other:?}"),
    }
}

/// The Status of support::status(letter), with this DX call and DX grid.
fn expected(letter: &str, dx_call: &str, dx_grid: &str) -> wire::Status {
    wire::Status {
        dial_frequency_hz: 14_074_000,
        mode: "FT8".into(),
        dx_call: dx_call.into(),
        report: String::new(),
        tx_mode: "FT8".into(),
        tx_enabled: false,
        transmitting: false,
        decoding: false,
        rx_df: 1500,
        tx_df: 1200,
        de_call: SHACK_CALL.into(),
        de_grid: SHACK_GRID.into(),
        dx_grid: dx_grid.into(),
        tx_watchdog: false,
        sub_mode: String::new(),
        fast_mode: false,
        special_operation_mode: 0,
        frequency_tolerance: NOT_APPLICABLE,
        tr_period: NOT_APPLICABLE,
        configuration_name: station_id(letter),
        tx_message: String::new(),
    }
}

fn click(b: &mut Bench, letter: &str, call: &str) {
    b.log().dx_call_given(DXCallGiven {
        station_letter: letter.into(),
        callsign: call.into(),
    });
    b.run();
}

/// The one Status sent since the last clear.
#[track_caller]
fn one_status(b: &Bench) -> wire::Datagram {
    let sent = statuses(b);
    assert_eq!(sent.len(), 1, "{sent:?}");
    sent[0].clone()
}

// Proves: TC-012-007-P
#[test]
fn clicked_callsign_goes_out_in_the_station_status() {
    let mut b = bench(&["A"]);
    click(&mut b, "A", "DL1ABC");
    let d = one_status(&b);
    assert_eq!(d.id, station_id("A"));
    assert_eq!(status_of(&d), expected("A", "DL1ABC", ""));
}

// Factor: trigger=sameValues
// Proves: TC-012-007-P
#[test]
fn status_told_with_the_same_values_is_not_sent() {
    let mut b = bench(&["A"]);
    b.change_status("A", |_| {});
    b.wait(RUN_MS);
    assert!(statuses(&b).is_empty());
}

// Factor: trigger=linkOpens
// Proves: TC-012-007-P
#[test]
fn status_goes_out_when_a_link_opens() {
    let mut b = Bench::started();
    b.in_service(vec![target("192.0.2.1", &ALL_MESSAGES)]);
    let d = one_status(&b);
    assert_eq!(status_of(&d), expected("A", "", ""));
    b.udp.clear();
    b.targets(vec![
        target("192.0.2.1", &ALL_MESSAGES),
        target("192.0.2.2", &ALL_MESSAGES),
    ]);
    b.run();
    assert_eq!(b.udp.on_link(0).len(), 0, "the kept link gets none");
    let new: Vec<_> = b
        .udp
        .on_link(1)
        .into_iter()
        .filter(|d| d.kind() == "Status")
        .collect();
    assert_eq!(new.len(), 1);
}

// Factor: dxCallSource=noneYet
// Proves: TC-012-007-P
#[test]
fn dx_call_is_empty_before_a_click_or_a_qso() {
    let mut b = bench(&["A"]);
    b.change_status("A", |s| s.auto_on = true);
    b.run();
    let s = status_of(&one_status(&b));
    assert_eq!(
        (s.dx_call.as_str(), s.dx_grid.as_str(), s.tx_enabled),
        ("", "", true)
    );
}

// Factor: dxCallSource=qsoOther
// Proves: TC-012-007-P
#[test]
fn qso_other_station_is_the_dx_call_with_its_grid() {
    let mut b = bench(&["A"]);
    b.change_status("A", |s| {
        s.other_callsign = Some("K1ABC".into());
        s.other_grid = Some("FN42".into());
    });
    b.run();
    assert_eq!(status_of(&one_status(&b)), expected("A", "K1ABC", "FN42"));
}

// Factor: dxCallSource=clickedAfterQSO
// Proves: TC-012-007-P
#[test]
fn click_after_the_qso_other_station_makes_the_click_the_dx_call() {
    let mut b = bench(&["A"]);
    b.change_status("A", |s| {
        s.other_callsign = Some("K1ABC".into());
        s.other_grid = Some("FN42".into());
    });
    b.run();
    b.udp.clear();
    click(&mut b, "A", "DL1ABC");
    assert_eq!(status_of(&one_status(&b)), expected("A", "DL1ABC", ""));
}

// Proves: TC-012-007-E
#[test]
fn qso_other_station_changing_after_a_click_makes_it_the_dx_call_again() {
    let mut b = bench(&["A"]);
    click(&mut b, "A", "DL1ABC");
    b.udp.clear();
    b.change_status("A", |s| {
        s.other_callsign = Some("K1ABC".into());
        s.other_grid = Some("FN42".into());
    });
    b.run();
    assert_eq!(status_of(&one_status(&b)), expected("A", "K1ABC", "FN42"));
}

fn special_operation_mode(activity: bp::Activity) -> u8 {
    let mut b = bench(&["A"]);
    b.change_status("A", |s| s.activity_in_force = activity);
    b.run();
    status_of(&one_status(&b)).special_operation_mode
}

// Factor: activity=naVHF
// Proves: TC-012-007-P
#[test]
fn na_vhf_is_special_operation_mode_1() {
    assert_eq!(special_operation_mode(bp::Activity::NaVhf), 1);
}

// Factor: activity=euVHF
// Proves: TC-012-007-P
#[test]
fn eu_vhf_is_special_operation_mode_2() {
    assert_eq!(special_operation_mode(bp::Activity::EuVhf), 2);
}

// Factor: activity=fieldDay
// Proves: TC-012-007-P
#[test]
fn field_day_is_special_operation_mode_3() {
    assert_eq!(special_operation_mode(bp::Activity::FieldDay), 3);
}

// Factor: activity=rtty
// Proves: TC-012-007-P
#[test]
fn rtty_is_special_operation_mode_4() {
    assert_eq!(special_operation_mode(bp::Activity::Rtty), 4);
}

// Factor: activity=wwDigi
// Proves: TC-012-007-P
#[test]
fn ww_digi_is_special_operation_mode_5() {
    assert_eq!(special_operation_mode(bp::Activity::WwDigi), 5);
}

// Factor: activity=hound
// Proves: TC-012-007-P
#[test]
fn hound_is_special_operation_mode_7() {
    assert_eq!(special_operation_mode(bp::Activity::Hound), 7);
}

// Factor: activity=arrlDigi
// Proves: TC-012-007-P
#[test]
fn arrl_digi_is_special_operation_mode_8() {
    assert_eq!(special_operation_mode(bp::Activity::ArrlDigi), 8);
}

// Factor: stations=severalStations
// Proves: TC-012-007-P
#[test]
fn each_station_has_its_own_status_and_id() {
    let mut b = Bench::started();
    b.stations(&["A", "B"]);
    b.in_service(vec![target("192.0.2.1", &ALL_MESSAGES)]);
    let at_opening: Vec<String> = statuses(&b).iter().map(|d| d.id.clone()).collect();
    assert_eq!(at_opening.len(), 2);
    assert!(at_opening.contains(&station_id("A")) && at_opening.contains(&station_id("B")));
    b.udp.clear();
    click(&mut b, "B", "DL1ABC");
    let d = one_status(&b);
    assert_eq!(d.id, station_id("B"));
    assert_eq!(status_of(&d), expected("B", "DL1ABC", ""));
}

// Proves: TC-012-007-E
#[test]
fn status_carries_every_value_of_the_station() {
    let mut b = bench(&["A"]);
    b.change_status("A", |s| {
        s.dial_frequency_hz = None;
        s.operating_mode = bp::OperatingMode::Ft4;
        s.report_sent = Some(bp::QSOExchange {
            exchange_kind: bp::QSOExchangeKind::Report,
            text_value: None,
            numeric_value: Some(-10),
        });
        s.auto_on = true;
        s.on_air = true;
        s.decoding = true;
        s.rx_offset_hz = 900.0;
        s.tx_offset_hz = 2100.0;
        s.message_to_send = Some("CQ HB9BLA JN47".into());
    });
    b.run();
    let s = status_of(&one_status(&b));
    assert_eq!(
        s,
        wire::Status {
            dial_frequency_hz: 0,
            mode: "FT4".into(),
            tx_mode: "FT4".into(),
            report: "-10".into(),
            tx_enabled: true,
            transmitting: true,
            decoding: true,
            rx_df: 900,
            tx_df: 2100,
            tx_message: "CQ HB9BLA JN47".into(),
            ..expected("A", "", "")
        }
    );
}

// Proves: TC-012-007-E
#[test]
fn report_is_a_plain_decimal_number_with_a_sign_only_when_negative() {
    let mut b = bench(&["A"]);
    for (report, text) in [(-12, "-12"), (-5, "-5"), (0, "0"), (5, "5")] {
        b.udp.clear();
        b.change_status("A", |s| {
            s.report_sent = Some(bp::QSOExchange {
                exchange_kind: bp::QSOExchangeKind::Report,
                text_value: None,
                numeric_value: Some(report),
            });
        });
        b.run();
        assert_eq!(status_of(&one_status(&b)).report, text, "{report}");
    }
}

// Proves: TC-012-007-E
#[test]
fn report_sent_that_is_no_signal_report_leaves_report_empty() {
    let mut b = bench(&["A"]);
    b.change_status("A", |s| {
        s.report_sent = Some(bp::QSOExchange {
            exchange_kind: bp::QSOExchangeKind::Grid,
            text_value: Some("JN47".into()),
            numeric_value: None,
        });
    });
    b.run();
    let sent = statuses(&b);
    for d in &sent {
        assert_eq!(status_of(d).report, "");
    }
}

// Proves: TC-012-007-N
#[test]
fn target_without_status_gets_none() {
    let mut b = Bench::started();
    b.in_service(vec![target(
        "192.0.2.1",
        &[wsjt_rust_settings::UDPMessage::Heartbeat],
    )]);
    click(&mut b, "A", "DL1ABC");
    b.change_status("A", |s| s.auto_on = true);
    b.run();
    assert!(statuses(&b).is_empty());
}
