//! TC-007-016 "The six messages".

mod common;

use common::*;
use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_qso::signal_report_range::{MAXIMUM_DB, MINIMUM_DB};
use wsjt_rust_qso::tu_window::{LAST_RR73_S, LAST_TRANSMISSION_S};
use wsjt_rust_settings::SettingChange;

const FULL: &str = "PJ4/K1ABC";
const OWN_FULL: &str = "PJ4/HB9BLA";

fn text(b: &Bench) -> String {
    b.text().expect("a message to send")
}

/// The message after each of these messages of the OtherStation.
fn texts_after(b: &mut Bench, messages: Vec<DecodedMessage>) -> Vec<String> {
    let mut texts = Vec::new();
    for message in messages {
        // Another SNR than the start's, which alone gives the report.
        b.hear(message.snr(5));
        texts.push(text(b));
    }
    texts
}

// The OtherStation needs the right reply at each step and the report from the selected signal; an
// RRR in place of RR73 would leave him waiting for our 73.
// Proves: TC-007-016
#[test]
fn a_qso_sends_tx1_to_tx5_as_its_state_changes() {
    let mut b = Bench::new();
    b.call(his_cq());
    assert_eq!(text(&b), "K1ABC HB9BLA JN47");
    let his = ["FN42", "-12", "R-12", "RR73"].map(to_me);
    let after = texts_after(&mut b, his.into());
    let expected = [
        "K1ABC HB9BLA -07",
        "K1ABC HB9BLA R-07",
        "K1ABC HB9BLA RR73",
        "K1ABC HB9BLA 73",
    ];
    assert_eq!(after, expected);
}

// A CQ must give whoever listens our callsign and grid locator so they can answer.
// Proves: TC-007-016
#[test]
fn a_cq_sends_tx6() {
    let mut b = Bench::new();
    b.start_cq();
    assert_eq!(text(&b), "CQ HB9BLA JN47");
}

// An OtherStation in FT4 must get RR73 at Tx4 so it knows the exchange is complete.
// Proves: TC-007-016
#[test]
fn an_ft4_qso_sends_rr73_as_tx4() {
    let mut b = Bench::ft4();
    b.call(to_me("R-12"));
    assert_eq!(text(&b), "K1ABC HB9BLA RR73");
}

// A report needs the correct sign, width and range for the OtherStation to decode it.
// Proves: TC-007-016
#[test]
fn the_report_is_the_snr_in_its_range_with_sign_and_two_digits() {
    for (snr, report) in [
        (MINIMUM_DB - 1, "-50"),
        (MINIMUM_DB, "-50"),
        (-5, "-05"),
        (0, "+00"),
        (3, "+03"),
        (MAXIMUM_DB, "+49"),
        (MAXIMUM_DB + 1, "+49"),
    ] {
        let mut b = Bench::new();
        b.call(to_me("FN42").snr(snr));
        assert_eq!(text(&b), format!("K1ABC HB9BLA {report}"), "{snr} dB");
    }
}

/// Tx6 and Tx2 to Tx5 of an activity whose exchange is the grid locator.
fn grid_exchange(activity: Activity, cq_word: &str) {
    let mut b = Bench::under(activity);
    b.start_cq();
    assert_eq!(text(&b), format!("CQ {cq_word} HB9BLA JN47"));
    b.call(standard(&format!("CQ {cq_word}"), HIS, "FN42"));
    assert_eq!(text(&b), "K1ABC HB9BLA JN47");
    assert_eq!(b.step(), 2, "Tx1 is skipped");
    let after = texts_after(&mut b, ["FN42", "R FN42", "RR73"].map(to_me).into());
    let expected = [
        "K1ABC HB9BLA R JN47",
        "K1ABC HB9BLA RR73",
        "K1ABC HB9BLA 73",
    ];
    assert_eq!(after, expected, "{activity:?}");
}

// OtherStations in NA VHF and ARRL Digi need the TEST call and our grid locator to score the QSO.
// Proves: TC-007-016
#[test]
fn the_na_vhf_and_arrl_digi_messages_carry_the_grid_locator_and_test() {
    grid_exchange(Activity::NaVhf, "TEST");
    grid_exchange(Activity::ArrlDigi, "TEST");
}

// An OtherStation in WW Digi needs the WW call and our locator to recognise the contest exchange.
// Proves: TC-007-016
#[test]
fn the_ww_digi_messages_carry_the_grid_locator_and_ww() {
    grid_exchange(Activity::WwDigi, "WW");
}

/// Tx6 and Tx2 to Tx5 of an activity with a written exchange; `his` makes his message with it,
/// without and with R.
fn written_exchange(
    activity: Activity,
    exchange: &str,
    cq: &str,
    sent: &str,
    his: impl Fn(bool) -> DecodedMessage,
) {
    let mut b = Bench::exchanging(activity, exchange);
    b.start_cq();
    assert_eq!(text(&b), cq);
    b.call(his_cq());
    assert_eq!(text(&b), format!("K1ABC HB9BLA {sent}"));
    let after = texts_after(&mut b, vec![his(false), his(true), to_me("RR73")]);
    let tx3 = format!("K1ABC HB9BLA R {sent}");
    let expected = [tx3.as_str(), "K1ABC HB9BLA RR73", "K1ABC HB9BLA 73"];
    assert_eq!(after, expected, "{activity:?}");
}

// OtherStations in Field Day need our FD call, class and section to log the exchange.
// Proves: TC-007-016
#[test]
fn the_field_day_messages_carry_the_station_s_exchange_and_fd() {
    let his = |ack| field_day(OWN, HIS, ack, "3A EMA");
    let cq = "CQ FD HB9BLA JN47";
    written_exchange(Activity::FieldDay, "1D DX", cq, "1D DX", his);
}

// An OtherStation in the Roundup needs our RU call, SignalReport and location to claim credit.
// Proves: TC-007-016
#[test]
fn the_rtty_messages_carry_the_rst_with_the_station_s_exchange_and_ru() {
    let his = |ack| rtty(OWN, HIS, ack, 579, "MA");
    let cq = "CQ RU HB9BLA JN47";
    written_exchange(Activity::Rtty, "CT", cq, "549 CT", his);
}

// Roundup must send the operator's chosen serial so the other log matches ours.
// Proves: TC-007-016
#[test]
fn the_rtty_messages_carry_the_contest_serial_or_a_fixed_one() {
    let his = |ack| rtty(OWN, HIS, ack, 579, "0013");
    let cq = "CQ RU HB9BLA JN47";
    written_exchange(Activity::Rtty, "#", cq, "549 0001", his);
    written_exchange(Activity::Rtty, "DX", cq, "549 0001", his);
    written_exchange(Activity::Rtty, "0123", cq, "549 0123", his);
}

// EU VHF needs both callsigns, the report, serial and full locator to identify the exchange.
// Proves: TC-007-016
#[test]
fn the_eu_vhf_messages_carry_rs_serial_and_locator_of_six() {
    let mut b = Bench::under(Activity::EuVhf);
    b.start_cq();
    assert_eq!(text(&b), "CQ TEST HB9BLA JN47");
    b.call(standard("CQ TEST", HIS, "FN42"));
    assert_eq!(text(&b), "K1ABC HB9BLA JN47");
    let his = |ack| eu_vhf(OWN, HIS, ack, 57, 13, "FN42AX");
    let his = vec![to_me("FN42"), his(false), his(true), to_me("RR73")];
    let after = texts_after(&mut b, his);
    let expected = [
        "<K1ABC> <HB9BLA> 540001 JN47PN",
        "<K1ABC> <HB9BLA> R 540001 JN47PN",
        "K1ABC HB9BLA RR73",
        "K1ABC HB9BLA 73",
    ];
    assert_eq!(after, expected);
}

// A weak or strong signal must still yield a valid strength digit for Roundup.
// Proves: TC-007-016
#[test]
fn the_digit_of_the_rst_follows_the_report_from_2_to_9() {
    for (snr, digit) in [
        (-50, 2),
        (-19, 2),
        (-18, 3),
        (-13, 3),
        (-12, 4),
        (17, 8),
        (18, 9),
        (49, 9),
    ] {
        let mut b = Bench::exchanging(Activity::Rtty, "CT");
        b.call(his_cq().snr(snr));
        assert_eq!(text(&b), format!("K1ABC HB9BLA 5{digit}9 CT"), "{snr} dB");
    }
}

/// Tx3 of an RTTY Roundup QSO whose CallStation comes so many ms after the OwnStation's last
/// transmission and the last RR73 it counted.
fn tx3_after(mode: OperatingMode, transmission_ms: i64, rr73_ms: i64) -> String {
    let mut b = Bench::with(|s| {
        s.values.mode = mode;
        s.values.activity = Activity::Rtty;
        s.values.qso_exchange = Some("CT".into());
    });
    let at_call = T0 + b.period_ms();
    b.values.borrow_mut().last_transmission_start_ms = Some(at_call - transmission_ms);
    b.values.borrow_mut().previous_rr73_ms = Some(at_call - rr73_ms);
    b.call(rtty(OWN, HIS, false, 579, "MA"));
    text(&b)
}

const TRANSMISSION_MS: i64 = LAST_TRANSMISSION_S * 1000;
const RR73_MS: i64 = LAST_RR73_S * 1000;

// A prompt FT4 Roundup reply must thank the OtherStation that just signed off.
// Proves: TC-007-016
#[test]
fn tx3_to_the_next_station_in_time_begins_with_the_thanks_to_the_previous_one() {
    let tx3 = tx3_after(Ft4, TRANSMISSION_MS, RR73_MS);
    assert_eq!(tx3, "TU; K1ABC HB9BLA R 549 CT");
}

// A delayed reply or an FT8 reply must not thank an unrelated OtherStation.
// Proves: TC-007-016
#[test]
fn tx3_thanks_nobody_outside_either_time_or_in_ft8() {
    for (mode, transmission_ms, rr73_ms) in [
        (Ft4, TRANSMISSION_MS + 1, RR73_MS),
        (Ft4, TRANSMISSION_MS, RR73_MS + 1),
        (Ft8, TRANSMISSION_MS, RR73_MS),
    ] {
        let tx3 = tx3_after(mode, transmission_ms, rr73_ms);
        assert_eq!(tx3, "K1ABC HB9BLA R 549 CT", "{transmission_ms} {rr73_ms}");
    }
}

// Only a relevant RR73 should let the next Roundup reply thank the OtherStation we worked.
// Proves: TC-007-016
#[test]
fn a_transmission_and_a_counted_rr73_set_the_times_the_station_keeps() {
    let mut b = Bench::with(|s| {
        s.values.mode = Ft4;
        s.values.activity = Activity::Rtty;
        s.values.qso_exchange = Some("CT".into());
    });
    b.call(rtty(OWN, HIS, false, 579, "MA"));
    b.transmit();
    let started = T0 + b.now();
    assert_eq!(b.values.borrow().last_transmission_start_ms, Some(started));
    assert_eq!(b.values.borrow().previous_rr73_ms, None);
    b.hear(standard(OTHER, HIS, "RR73"));
    assert_eq!(b.values.borrow().previous_rr73_ms, None, "not counted");
    b.hear(to_me("RR73"));
    assert_eq!(b.values.borrow().previous_rr73_ms, Some(T0 + b.now()));
    b.halt();
    assert_eq!(b.values.borrow().last_transmission_start_ms, Some(started));
}

// An RR73 selected by the operator must also let the next reply acknowledge the last OtherStation.
// Proves: TC-007-016
#[test]
fn an_rr73_to_the_station_in_the_received_message_of_a_start_opens_the_window() {
    let mut b = Bench::with(|s| {
        s.values.mode = Ft4;
        s.values.activity = Activity::Rtty;
        s.values.qso_exchange = Some("CT".into());
    });
    let period = b.next_period(Even);
    let at_call = T0 + period + b.period_ms();
    b.values.borrow_mut().last_transmission_start_ms = Some(at_call - TRANSMISSION_MS);
    b.call_of(to_me("RR73"), period);
    assert!(b.active(), "the start on his RR73");
    assert_eq!(b.values.borrow().previous_rr73_ms, Some(at_call));
    b.halt();
    b.call_of(rtty(OWN, OTHER, false, 579, "MA"), period);
    assert_eq!(text(&b), "TU; W9XYZ HB9BLA R 549 CT");
}

// The OtherStation must see its full nonstandard callsign when we acknowledge and sign off.
// Proves: TC-007-016
#[test]
fn a_nonstandard_other_station_stands_in_full_in_tx4_and_tx5_and_hashed_before() {
    let mut b = Bench::new();
    b.call(nonstandard("CQ PJ4/K1ABC"));
    assert_eq!(text(&b), "<PJ4/K1ABC> HB9BLA JN47");
    let hashed = format!("<{FULL}>");
    let his = vec![
        standard(OWN, &hashed, "FN42"),
        standard(OWN, &hashed, "-12"),
        standard(OWN, &hashed, "R-12"),
        nonstandard("<HB9BLA> PJ4/K1ABC RR73"),
    ];
    let expected = [
        "<PJ4/K1ABC> HB9BLA -07",
        "<PJ4/K1ABC> HB9BLA R-07",
        "PJ4/K1ABC <HB9BLA> RR73",
        "PJ4/K1ABC <HB9BLA> 73",
    ];
    assert_eq!(texts_after(&mut b, his), expected);
}

/// A shack of this callsign and grid locator.
fn shack(activity: Activity, callsign: &str, grid: &str) -> Bench {
    Bench::with(|s| {
        s.values.activity = activity;
        s.settings[0] = SettingChange::Callsign(callsign.into());
        s.settings[1] = SettingChange::GridLocator(grid.into());
    })
}

// A nonstandard shack callsign must still identify us in calls and signoffs that omit the grid.
// Proves: TC-007-016
#[test]
fn a_nonstandard_own_callsign_stands_in_full_in_tx1_tx4_tx5_and_tx6_without_grid() {
    let mut b = shack(Activity::None, OWN_FULL, OWN_GRID);
    b.start_cq();
    assert_eq!(text(&b), "CQ PJ4/HB9BLA");
    b.call(his_cq());
    assert_eq!(text(&b), "<K1ABC> PJ4/HB9BLA");
    let me = format!("<{OWN_FULL}>");
    let his = ["FN42", "-12", "R-12", "RR73"].map(|tail| standard(&me, HIS, tail));
    let expected = [
        "K1ABC <PJ4/HB9BLA> -07",
        "K1ABC <PJ4/HB9BLA> R-07",
        "<K1ABC> PJ4/HB9BLA RR73",
        "<K1ABC> PJ4/HB9BLA 73",
    ];
    assert_eq!(texts_after(&mut b, his.into()), expected);
}

// Two nonstandard callsigns must not start a QSO whose messages cannot be sent.
// Proves: TC-007-016
#[test]
fn two_nonstandard_callsigns_make_no_message_and_start_no_qso() {
    let mut b = shack(Activity::None, OWN_FULL, OWN_GRID);
    b.call(nonstandard("CQ PJ4/K1ABC"));
    b.assert_not_started();
}

// EU VHF must refuse calls that cannot fit both callsigns and the required locator.
// Proves: TC-007-016
#[test]
fn eu_vhf_messages_need_a_locator_of_six_and_callsigns_that_fit() {
    // Callsigns of 10, 11 and 12 characters.
    let cases = [
        ("HB9BLA", "JN47", HIS, false),
        ("PJ4/HB9BLAX", OWN_GRID, "K1ABC", true),
        ("PJ4/HB9BLAX", OWN_GRID, "K1ABCD", false),
        ("PJ4/HB9BLAXY", OWN_GRID, "K1AB", false),
    ];
    for (own, grid, other, starts) in cases {
        let mut b = shack(Activity::EuVhf, own, grid);
        let me = match own.len() {
            6 => own.to_string(),
            _ => format!("<{own}>"),
        };
        b.call(standard(&me, other, "FN42"));
        match starts {
            true => {
                let tx2 = format!("<{other}> <{own}> 540001 {grid}");
                assert_eq!(b.text(), Some(tx2));
            }
            false => b.assert_not_started(),
        }
    }
}

// Changing the grid locator must not give an OtherStation two different locations in one QSO.
// Proves: TC-007-016
#[test]
fn a_changed_grid_locator_changes_the_messages_of_the_next_qso() {
    let mut b = Bench::in_state(State::Replying);
    b.save(SettingChange::GridLocator("JN36AA".into()));
    assert_eq!(text(&b), "K1ABC HB9BLA JN47");
    assert_eq!(b.take(), [], "nothing new is given");
    b.halt();
    b.call(his_cq());
    assert_eq!(text(&b), "K1ABC HB9BLA JN36");
}

// A new activity must put its QSO exchange into the next reply before it goes out.
// Proves: TC-007-016
#[test]
fn a_changed_activity_makes_the_message_anew_at_once() {
    let mut b = Bench::in_state(State::SignalReport);
    b.set_activity(Activity::WwDigi);
    let anew = "K1ABC HB9BLA JN47";
    assert_eq!(b.take(), [message_call(anew, Some(HIS))]);
    assert_eq!(b.step(), State::SignalReport.step());
}

// An incomplete activity change must not leave the operator without a sendable reply.
// Proves: TC-007-016
#[test]
fn a_changed_activity_whose_messages_cannot_be_made_leaves_the_message() {
    let mut b = Bench::in_state(State::SignalReport);
    b.set_activity(Activity::FieldDay);
    assert_eq!(text(&b), "K1ABC HB9BLA -07");
    assert_eq!(b.take(), []);
}

/// A QSO with HIS in signalReport that sends the ContestSerial.
fn serial_qso() -> Bench {
    let mut b = Bench::exchanging(Activity::Rtty, "#");
    b.call(his_cq());
    assert_eq!(text(&b), "K1ABC HB9BLA 549 0001");
    b.take();
    b
}

// A number taken elsewhere before we transmit must not be issued a second time.
// Proves: TC-007-016
#[test]
fn a_serial_changed_before_the_message_is_sent_is_the_one_sent_and_told_once() {
    let mut b = serial_qso();
    b.serial_sent(6);
    b.run();
    let with_7 = "K1ABC HB9BLA 549 0007";
    assert_eq!(b.take(), [message_call(with_7, Some(HIS))]);
    b.transmit();
    assert_eq!(serials(&b.take()), [7]);
    assert_eq!(b.log.borrow().next_contest_serial(), 8);
}

// Repeats must carry the serial the OtherStation heard without spending another number.
// Proves: TC-007-016
#[test]
fn a_serial_once_sent_stays_the_qso_s_and_is_told_no_more() {
    let mut b = serial_qso();
    b.transmit();
    assert_eq!(serials(&b.take()), [1]);
    b.serial_sent(9);
    b.run();
    assert_eq!(text(&b), "K1ABC HB9BLA 549 0001");
    b.transmit();
    b.hear(rtty(OWN, HIS, false, 579, "MA"));
    assert_eq!(text(&b), "K1ABC HB9BLA R 549 0001");
    b.transmit();
    assert_eq!(serials(&b.take()), [0i64; 0]);
}

// A serial already on the air must stay used even when the operator halts the QSO.
// Proves: TC-007-016
#[test]
fn a_qso_halted_after_its_serial_leaves_the_next_one_to_the_next_qso() {
    let mut b = serial_qso();
    b.transmit();
    b.halt();
    b.call(standard("CQ", OTHER, "EN37"));
    assert_eq!(text(&b), "W9XYZ HB9BLA 549 0002");
}

// An edited Field Day exchange must reach the next reply without losing the last usable text.
// Proves: TC-007-016
#[test]
fn a_changed_exchange_of_the_station_stands_in_the_message_at_once() {
    let mut b = Bench::exchanging(Activity::FieldDay, "1D DX");
    b.call(his_cq());
    b.take();
    b.set_qso_exchange(Some("2B WMA"));
    let anew = "K1ABC HB9BLA 2B WMA";
    assert_eq!(b.take(), [message_call(anew, Some(HIS))]);
    b.set_qso_exchange(None);
    assert_eq!(text(&b), anew, "kept, since none can be made without it");
    assert_eq!(b.take(), []);
}
