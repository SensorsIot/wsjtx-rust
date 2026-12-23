//! TC-085-008 "A completed QSO handed over". Base run: an FT8 QSO without an activity and without a
//! contest whose first Tx2 or Tx3 is Tx3; receive gives the dial frequency, and the operator, his
//! comment, the Tx power and the propagation mode are set.

mod common;

use common::*;
use wsjt_rust_settings::SettingChange;
use wsjt_rust_shacklog::CompletedQSO;

/// The shack with the four values the record takes as they are set.
fn log_fields(s: &mut Start) {
    s.settings
        .push(SettingChange::OperatorCallsign(Some("HB9XYZ".into())));
    s.settings
        .push(SettingChange::QsoComment(Some("a comment".into())));
    s.values.tx_power = Some("50".into());
    s.values.propagation_mode = Some("ES".into());
}

/// The one CompletedQSO since the last take.
#[track_caller]
fn the_record(b: &mut Bench) -> CompletedQSO {
    let calls = b.take();
    let mut records = completed(&calls);
    assert_eq!(records.len(), 1, "{calls:?}");
    assert_eq!(ended(&calls), [true]);
    records.remove(0)
}

/// A QSO called on his CQ, whose Tx1 and Tx3 are sent and which ends with Tx5: his CQ at 12:00:00,
/// Tx1 at 12:00:15, his report at 12:00:30, Tx3 at 12:00:45, his RR73 at 12:01:00, Tx5 at 12:01:15.
fn from_cq_over_tx3(b: &mut Bench) -> CompletedQSO {
    b.values.borrow_mut().free_slots = Some(uncounted_slots());
    b.call(his_cq());
    b.transmit();
    b.hear(to_me("-12"));
    b.transmit();
    b.hear(to_me("RR73"));
    b.transmit();
    the_record(b)
}

/// The record of `from_cq_over_tx3` under `log_fields`.
fn expected(contact_id: String) -> CompletedQSO {
    let text = |t: &str| Some(t.to_string());
    CompletedQSO {
        app_wsjtrust_contact_id: contact_id,
        call: HIS.into(),
        gridsquare: text("FN42"),
        mode: "FT8".into(),
        submode: None,
        rst_sent: text("-07"),
        rst_rcvd: text("-12"),
        qso_date: "20250812".into(),
        // One period before Tx3.
        time_on: "120030".into(),
        qso_date_off: "20250812".into(),
        // Tx5 starts half a second later, which is cut off.
        time_off: "120115".into(),
        band: text("20m"),
        // The dial frequency and the Tx offset, which the start keeps: without a counted period
        // TxOffsetChoice takes the current Tx offset, clear of his signal ('CL-010-11').
        freq: Some(format!("{:.6}", (DIAL_HZ + TX_HZ) / 1e6)),
        station_callsign: OWN.into(),
        my_gridsquare: text(OWN_GRID),
        tx_pwr: text("50"),
        comment: text("a comment"),
        operator: text("HB9XYZ"),
        prop_mode: text("ES"),
        stx: None,
        stx_string: None,
        srx: None,
        srx_string: None,
        contest_id: None,
        class: None,
        arrl_sect: None,
        state: None,
    }
}

/// A random UUID of version 4 in lower case.
#[track_caller]
fn assert_uuid_v4(id: &str) {
    let groups: Vec<usize> = id.split('-').map(str::len).collect();
    assert_eq!(groups, [8, 4, 4, 4, 12], "{id}");
    let lower_hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    assert!(id.chars().all(|c| c == '-' || lower_hex(c)), "{id}");
    assert_eq!(id.as_bytes()[14], b'4', "{id}: the version");
    assert!(b"89ab".contains(&id.as_bytes()[19]), "{id}: the variant");
}

// Proves: TC-085-008-P
#[test]
fn a_completed_qso_is_given_once_with_every_field() {
    let mut b = Bench::with(log_fields);
    let record = from_cq_over_tx3(&mut b);
    assert_uuid_v4(&record.app_wsjtrust_contact_id);
    assert_eq!(record, expected(record.app_wsjtrust_contact_id.clone()));
    b.to(b.now() + 2 * MINUTE_MS);
    assert_eq!(completed(&b.take()), [], "once");
}

/// The contest fields and the signal reports of a record.
fn contest_fields(record: &CompletedQSO) -> Vec<(&'static str, &str)> {
    let fields = [
        ("rst_sent", &record.rst_sent),
        ("rst_rcvd", &record.rst_rcvd),
        ("stx", &record.stx),
        ("stx_string", &record.stx_string),
        ("srx", &record.srx),
        ("srx_string", &record.srx_string),
        ("contest_id", &record.contest_id),
        ("class", &record.class),
        ("arrl_sect", &record.arrl_sect),
        ("state", &record.state),
    ];
    let present = fields.into_iter();
    present
        .filter_map(|(name, value)| value.as_deref().map(|v| (name, v)))
        .collect()
}

/// The record of a QSO of this activity called on this message of his, whose Tx3 is sent.
fn under(
    activity: Activity,
    exchange: Option<&str>,
    his: wsjt_rust_bandpicture::DecodedMessage,
) -> CompletedQSO {
    let mut b = Bench::with(|s| {
        log_fields(s);
        s.values.activity = activity;
        s.values.qso_exchange = exchange.map(String::from);
    });
    b.call(his);
    assert_eq!(b.step(), State::RogerSignalReport.step());
    b.transmit();
    b.hear(to_me("RR73"));
    b.transmit();
    the_record(&mut b)
}

// Factor: activity=fieldDay
// Proves: TC-085-008-P
#[test]
fn a_field_day_record_has_both_exchanges_his_class_and_section_and_the_contest() {
    let his = field_day(OWN, HIS, false, "3A EMA");
    let record = under(Activity::FieldDay, Some("1D DX"), his);
    let expected = [
        ("stx_string", "1D DX"),
        ("srx_string", "3A EMA"),
        ("contest_id", "ARRL-FIELD-DAY"),
        ("class", "3A"),
        ("arrl_sect", "EMA"),
    ];
    assert_eq!(contest_fields(&record), expected);
}

// Factor: activity=rttyState
// Proves: TC-085-008-P
#[test]
fn an_rtty_record_has_the_rst_and_his_state() {
    let his = rtty(OWN, HIS, false, 579, "MA");
    let record = under(Activity::Rtty, Some("CT"), his);
    let expected = [
        ("rst_sent", "549"),
        ("rst_rcvd", "579"),
        ("stx_string", "549 CT"),
        ("srx_string", "579 MA"),
        ("state", "MA"),
    ];
    assert_eq!(contest_fields(&record), expected);
}

// Factor: activity=rttySerial
// Proves: TC-085-008-P
#[test]
fn an_rtty_record_with_serials_has_both() {
    let his = rtty(OWN, HIS, false, 579, "0013");
    let record = under(Activity::Rtty, Some("#"), his);
    let expected = [
        ("rst_sent", "549"),
        ("rst_rcvd", "579"),
        ("stx", "0001"),
        ("stx_string", "549 0001"),
        ("srx", "0013"),
        ("srx_string", "579 0013"),
    ];
    assert_eq!(contest_fields(&record), expected);
}

// Factor: activity=euVHF
// Proves: TC-085-008-P
#[test]
fn an_eu_vhf_record_has_the_rs_the_serials_and_the_locators() {
    let his = eu_vhf(OWN, HIS, false, 57, 13, "FN42AX");
    let record = under(Activity::EuVhf, None, his);
    let expected = [
        ("rst_sent", "54"),
        ("rst_rcvd", "57"),
        ("stx", "0001"),
        ("stx_string", "540001 JN47PN"),
        ("srx", "0013"),
        ("srx_string", "570013 FN42AX"),
    ];
    assert_eq!(contest_fields(&record), expected);
}

// Factor: activity=gridQSOExchange
// Proves: TC-085-008-P
#[test]
fn a_record_whose_exchange_is_the_grid_locator_has_no_signal_reports() {
    for activity in [Activity::NaVhf, Activity::WwDigi, Activity::ArrlDigi] {
        let mut b = Bench::under(activity);
        b.call(his_cq());
        b.transmit();
        b.hear(to_me("FN42"));
        b.transmit();
        b.hear(to_me("RR73"));
        b.transmit();
        let record = the_record(&mut b);
        let expected = [("stx_string", "JN47"), ("srx_string", "FN42")];
        assert_eq!(contest_fields(&record), expected, "{activity:?}");
        assert_eq!(record.gridsquare.as_deref(), Some("FN42"));
    }
}

// Factor: logStart=firstTx2
// Proves: TC-085-008-P
#[test]
fn the_start_is_the_period_of_the_first_tx2() {
    let mut b = Bench::with(log_fields);
    b.call(his_cq());
    b.transmit();
    b.hear(to_me("FN42"));
    let tx2 = b.transmit();
    assert_eq!(tx2, 45_000);
    // Tx2 a second time.
    b.transmit();
    b.hear(to_me("-12"));
    b.transmit();
    b.hear(to_me("RR73"));
    b.transmit();
    let record = the_record(&mut b);
    assert_eq!(record.time_on, "120045");
    assert_eq!(record.rst_sent.as_deref(), Some("-07"));
}

// Factor: logStart=tx2AfterTx3
// Proves: TC-085-008-P
#[test]
fn the_start_is_taken_at_the_first_tx3_and_a_later_tx2_does_not_move_it() {
    let mut b = Bench::with(log_fields);
    b.call(to_me("-12"));
    assert_eq!(b.step(), State::RogerSignalReport.step());
    let tx3 = b.transmit();
    assert_eq!(tx3, 15_000);
    // He repeats his grid locator: the QSO steps back to Tx2, which goes out after the Tx3.
    b.hear(to_me("FN42"));
    assert_eq!(b.step(), State::SignalReport.step());
    assert_eq!(b.transmit(), 45_000);
    b.hear(to_me("RR73"));
    b.transmit();
    let record = the_record(&mut b);
    assert_eq!(record.time_on, "120000", "one period before the Tx3");
}

// Factor: logStart=otherFirst
// Proves: TC-085-008-P
#[test]
fn the_start_without_tx2_and_tx3_is_the_first_transmission_or_the_start_of_the_qso() {
    let mut b = Bench::with(log_fields);
    b.call(to_me("R-12"));
    b.to(30_000);
    assert_eq!(b.transmit(), 45_000);
    b.hear(to_me("73"));
    let record = the_record(&mut b);
    assert_eq!(record.time_on, "120045");
    assert_eq!(record.rst_sent, None, "no report was sent");
    assert_eq!(record.rst_rcvd.as_deref(), Some("-12"));

    // A Hound's QSO, which the Fox's RR73 completes before it has transmitted anything.
    let mut b = Bench::with(|s| {
        log_fields(s);
        s.values.activity = Activity::Hound;
    });
    b.call(to_me("-12"));
    b.to(30_000);
    b.hear(to_me("RR73"));
    let record = the_record(&mut b);
    assert_eq!(record.time_on, "120015", "nothing was transmitted");
}

// Factor: dialGiven=false
// Proves: TC-085-008-P
#[test]
fn a_record_without_a_dial_frequency_has_no_frequency_and_no_band() {
    let mut b = Bench::with(|s| {
        log_fields(s);
        s.values.dial_hz = None;
    });
    let record = from_cq_over_tx3(&mut b);
    let without = CompletedQSO {
        band: None,
        freq: None,
        ..expected(record.app_wsjtrust_contact_id.clone())
    };
    assert_eq!(record, without);
}

// Factor: logFieldsSet=false
// Proves: TC-085-008-P
#[test]
fn a_record_has_no_field_for_a_value_that_is_not_set() {
    let record = from_cq_over_tx3(&mut Bench::new());
    let without = CompletedQSO {
        tx_pwr: None,
        comment: None,
        operator: None,
        prop_mode: None,
        ..expected(record.app_wsjtrust_contact_id.clone())
    };
    assert_eq!(record, without);
}

/// The contest_id of a QSO without an exchange under this contest.
fn contest_id(contest: &'static str) -> Option<String> {
    let mut b = Bench::with(|s| s.contest = Some(contest));
    from_cq_over_tx3(&mut b).contest_id
}

// Factor: contestSelected=true
// Proves: TC-085-008-P
#[test]
fn a_record_under_a_contest_names_it_by_its_adif_id_or_else_its_id() {
    assert_eq!(contest_id("ft8_activity").as_deref(), Some("ft8_activity"));
    assert_eq!(contest_id("ww_digi").as_deref(), Some("WW-DIGI"));
}

// Factor: logStart=firstTx2; an FT4 QSO, from the requirement
// Proves: TC-085-008-P
#[test]
fn an_ft4_record_has_mode_mfsk_and_submode_ft4_and_whole_seconds() {
    let mut b = Bench::ft4();
    b.call(to_me("FN42"));
    assert_eq!(b.transmit(), 7_500);
    b.hear(to_me("R-12"));
    assert_eq!(b.transmit(), 22_500, "Tx4 RR73 completes it");
    let record = the_record(&mut b);
    assert_eq!(record.mode, "MFSK");
    assert_eq!(record.submode.as_deref(), Some("FT4"));
    assert_eq!(
        (record.time_on.as_str(), record.time_off.as_str()),
        ("120007", "120023")
    );
}

// Factor: logStart=otherFirst; two QSOs one after the other, from the requirement
// Proves: TC-085-008-P
#[test]
fn each_qso_has_an_identity_of_its_own() {
    let mut b = Bench::new();
    let mut ids = Vec::new();
    for callsign in [HIS, OTHER] {
        b.call(standard(OWN, callsign, "R-12"));
        b.transmit();
        b.hear(standard(OWN, callsign, "73"));
        let record = the_record(&mut b);
        assert_eq!(record.call, callsign);
        assert_uuid_v4(&record.app_wsjtrust_contact_id);
        ids.push(record.app_wsjtrust_contact_id);
    }
    assert_ne!(ids[0], ids[1]);
}

// Factor: logStart=firstTx3; a QSO halted and a CQ, from the requirement
// Proves: TC-085-008-N
#[test]
fn a_halted_qso_and_a_cq_are_never_given() {
    let mut b = Bench::new();
    b.call(to_me("-12"));
    b.transmit();
    b.halt();
    b.start_cq();
    b.transmit();
    b.halt();
    assert_eq!(completed(&b.take()), []);
}
