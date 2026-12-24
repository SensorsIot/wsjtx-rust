use super::*;

fn own(callsign: &str) -> Own {
    Own {
        callsign: callsign.to_string(),
        grid_locator: "JN47PM".to_string(),
    }
}

fn basis(activity: Activity) -> Basis {
    Basis {
        activity,
        qso_exchange: None,
        contest_serial: 7,
        report_db: -5,
        tx4_form: Tx4Form::Rrr,
        with_thanks: false,
    }
}

fn texts(own: &Own, other: &str, basis: &Basis) -> Vec<String> {
    with_station(own, other, basis)
        .expect("the messages can be made")
        .into_iter()
        .map(|text| text.to_send)
        .collect()
}

#[test]
fn a_nonstandard_callsign_is_written_in_full_where_one_word_follows() {
    let none = basis(Activity::None);
    assert_eq!(
        texts(&own("HB9BLA"), "PJ4/K1ABC", &none),
        [
            "<PJ4/K1ABC> HB9BLA JN47",
            "<PJ4/K1ABC> HB9BLA -05",
            "<PJ4/K1ABC> HB9BLA R-05",
            "PJ4/K1ABC <HB9BLA> RRR",
            "PJ4/K1ABC <HB9BLA> 73"
        ]
    );
    assert_eq!(
        texts(&own("PJ4/HB9BLA"), "K1ABC", &none),
        [
            "<K1ABC> PJ4/HB9BLA",
            "K1ABC <PJ4/HB9BLA> -05",
            "K1ABC <PJ4/HB9BLA> R-05",
            "<K1ABC> PJ4/HB9BLA RRR",
            "<K1ABC> PJ4/HB9BLA 73"
        ]
    );
    assert!(with_station(&own("PJ4/HB9BLA"), "PJ4/K1ABC", &none).is_none());
}

#[test]
fn a_contest_exchange_goes_out_in_the_packers_form() {
    let mut field_day = basis(Activity::FieldDay);
    assert!(with_station(&own("HB9BLA"), "K1ABC", &field_day).is_none());
    assert!(cq(&own("HB9BLA"), &field_day).is_none());
    field_day.qso_exchange = Some(" 1a  ema ".to_string());
    let made = with_station(&own("HB9BLA"), "PJ4/K1ABC", &field_day).unwrap();
    assert_eq!(made[2].to_send, "PJ4/K1ABC HB9BLA R 1A EMA");
    assert_eq!(made[2].on_air, "<PJ4/K1ABC> HB9BLA R 1A EMA");
    field_day.qso_exchange = Some("1A XXX".to_string());
    assert!(with_station(&own("HB9BLA"), "K1ABC", &field_day).is_none());
}

#[test]
fn rtty_sends_the_contest_serial_for_dx_and_a_written_serial_as_it_is() {
    let mut rtty = basis(Activity::Rtty);
    rtty.qso_exchange = Some("#".to_string());
    rtty.with_thanks = true;
    let made = with_station(&own("HB9BLA"), "K1ABC", &rtty).unwrap();
    assert_eq!(made[1].to_send, "K1ABC HB9BLA 559 0007");
    assert_eq!(made[2].to_send, "TU; K1ABC HB9BLA R 559 0007");
    assert!(made[2].carries_contest_serial);
    rtty.qso_exchange = Some("0123".to_string());
    let made = with_station(&own("HB9BLA"), "K1ABC", &rtty).unwrap();
    assert_eq!(made[1].to_send, "K1ABC HB9BLA 559 0123");
    assert!(!made[1].carries_contest_serial);
    rtty.qso_exchange = Some("8000".to_string());
    assert!(with_station(&own("HB9BLA"), "K1ABC", &rtty).is_none());
}

#[test]
fn the_strength_of_a_contest_report_is_cut_and_bounded() {
    let mut rtty = basis(Activity::Rtty);
    rtty.qso_exchange = Some("MA".to_string());
    for (report_db, rst) in [
        (-50, "529"),
        (-19, "529"),
        (-18, "539"),
        (17, "589"),
        (49, "599"),
    ] {
        rtty.report_db = report_db;
        let made = with_station(&own("HB9BLA"), "K1ABC", &rtty).unwrap();
        assert_eq!(made[1].to_send, format!("K1ABC HB9BLA {rst} MA"));
    }
}

#[test]
fn eu_vhf_has_its_limits() {
    let mut eu_vhf = basis(Activity::EuVhf);
    let made = with_station(&own("HB9BLA"), "PJ4/K1ABCD", &eu_vhf).unwrap();
    assert_eq!(made[2].to_send, "<PJ4/K1ABCD> <HB9BLA> R 550007 JN47PM");
    assert!(with_station(&own("HB9BLA"), "PJ4/K1ABCDE", &eu_vhf).is_none());
    let mut short = own("HB9BLA");
    short.grid_locator.truncate(4);
    assert!(with_station(&short, "K1ABC", &eu_vhf).is_none());
    eu_vhf.contest_serial = EU_VHF_HIGHEST_SERIAL + 1;
    assert!(with_station(&own("HB9BLA"), "K1ABC", &eu_vhf).is_none());
}

#[test]
fn why_messages_are_not_made_names_the_first_cause() {
    use StartRefusal::{CallsignsNotSendable, ContestSerialTooHigh, NoQsoExchange};
    for (activity, qso_exchange, contest_serial, why) in [
        (Activity::Rtty, None, RTTY_HIGHEST_SERIAL + 1, NoQsoExchange),
        (Activity::Rtty, Some("8000"), 7, NoQsoExchange),
        (
            Activity::Rtty,
            Some(" dx "),
            RTTY_HIGHEST_SERIAL,
            CallsignsNotSendable,
        ),
        (
            Activity::Rtty,
            Some(" dx "),
            RTTY_HIGHEST_SERIAL + 1,
            ContestSerialTooHigh,
        ),
        // The message carries no contest serial.
        (
            Activity::Rtty,
            Some("MA"),
            RTTY_HIGHEST_SERIAL + 1,
            CallsignsNotSendable,
        ),
        (Activity::FieldDay, Some("1A XXX"), 7, NoQsoExchange),
        (
            Activity::EuVhf,
            None,
            EU_VHF_HIGHEST_SERIAL,
            CallsignsNotSendable,
        ),
        (
            Activity::EuVhf,
            None,
            EU_VHF_HIGHEST_SERIAL + 1,
            ContestSerialTooHigh,
        ),
        (
            Activity::None,
            None,
            RTTY_HIGHEST_SERIAL + 1,
            CallsignsNotSendable,
        ),
    ] {
        let basis = Basis {
            qso_exchange: qso_exchange.map(str::to_string),
            contest_serial,
            ..basis(activity)
        };
        assert_eq!(why_not_made(&basis), why, "{basis:?}");
    }
}

#[test]
fn the_cq_names_the_activity_unless_the_callsign_is_nonstandard() {
    let mut basis = basis(Activity::WwDigi);
    let sent = |own: &Own, basis: &Basis| cq(own, basis).map(|text| text.to_send);
    assert_eq!(
        sent(&own("HB9BLA/P"), &basis).as_deref(),
        Some("CQ WW HB9BLA/P JN47")
    );
    assert_eq!(
        sent(&own("PJ4/HB9BLA"), &basis).as_deref(),
        Some("CQ PJ4/HB9BLA")
    );
    basis.activity = Activity::Hound;
    assert_eq!(sent(&own("HB9BLA"), &basis), None);
}
