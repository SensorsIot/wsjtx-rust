//! TC-112-005 'A logged QSO sent as QSO Logged and Logged ADIF' ('CL-112-05').
//!
//! Base run: qsoExchange noExchange, recordMode modeOnly, fields complete, trigger completed: a
//! complete CompletedQSO of station A without a contest's QSO exchange, kept, to a UDPTarget that
//! selects every message.

mod support;

use support::adif::*;
use support::wire::{DateTime, Message, QsoLogged};
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;

/// A shack in service with one UDPTarget of every message; what went out at the opening is
/// forgotten.
fn bench() -> Bench {
    let mut b = Bench::started();
    b.in_service(vec![target("192.0.2.1", &ALL_MESSAGES)]);
    b.udp.clear();
    b
}

fn kept(b: &mut Bench, letter: &str, q: &CompletedQSO) {
    b.complete(letter, q.clone());
    b.run();
}

/// The kinds and messages of what went out that are no Heartbeat.
fn logged(b: &Bench) -> Vec<support::wire::Datagram> {
    b.udp
        .on_link(0)
        .into_iter()
        .filter(|d| {
            matches!(
                d.message,
                Message::QsoLogged(_) | Message::LoggedAdif { .. }
            )
        })
        .collect()
}

fn moment(date: &str, time: &str) -> DateTime {
    let n = |s: &str| s.parse::<i64>().expect("digits");
    let ms = utc_ms(
        n(&date[0..4]),
        n(&date[4..6]),
        n(&date[6..8]),
        n(&time[0..2]),
        n(&time[2..4]),
        n(&time[4..6]),
    );
    DateTime {
        julian_day: julian_day(ms),
        ms_of_day: ms.rem_euclid(DAY_MS) as u32,
        time_spec: 1,
    }
}

/// QSO Logged of a record (LoggedFields).
fn qso_logged(r: &ShackLogRecord, mode: &str, tx_frequency_hz: u64) -> QsoLogged {
    let text = |v: &Option<String>| v.clone().unwrap_or_default();
    QsoLogged {
        time_off: moment(
            r.qso_date_off.as_deref().unwrap_or(&r.qso_date),
            r.time_off.as_deref().unwrap_or(&r.time_on),
        ),
        dx_call: r.call.clone(),
        dx_grid: text(&r.gridsquare),
        tx_frequency_hz,
        mode: mode.into(),
        report_sent: text(&r.rst_sent),
        report_received: text(&r.rst_rcvd),
        tx_power: text(&r.tx_pwr),
        comments: text(&r.comment),
        name: text(&r.name),
        time_on: moment(&r.qso_date, &r.time_on),
        operator_call: text(&r.operator),
        my_call: text(&r.station_callsign),
        my_grid: text(&r.my_gridsquare),
        exchange_sent: text(&r.stx_string),
        exchange_received: text(&r.srx_string),
        propagation_mode: text(&r.prop_mode),
        satellite: text(&r.sat_name),
        satellite_mode: text(&r.sat_mode),
        rx_frequency: text(&r.freq_rx),
    }
}

/// The two datagrams of a record: QSO Logged, then Logged ADIF, under the station's Id.
#[track_caller]
fn assert_sent(
    sent: &[support::wire::Datagram],
    letter: &str,
    r: &ShackLogRecord,
    mode: &str,
    hz: u64,
) {
    assert_eq!(sent.len(), 2, "{sent:?}");
    for d in sent {
        assert_eq!(d.id, station_id(letter));
        assert_eq!(d.schema, protocol_values::FIRST_SCHEMA);
    }
    assert_eq!(sent[0].message, Message::QsoLogged(qso_logged(r, mode, hz)));
    assert_eq!(
        sent[1].message,
        Message::LoggedAdif {
            text: logged_adif(r)
        }
    );
}

// Proves: TC-112-005-P
#[test]
fn record_kept_goes_out_once_as_qso_logged_then_logged_adif() {
    let mut b = bench();
    let q = qso(1);
    kept(&mut b, "A", &q);
    b.wait(RUN_MS);
    assert_sent(&logged(&b), "A", &record_of(&q), "FT8", 14_075_500);
}

// Factor: qsoExchange=both
// Proves: TC-112-005-P
#[test]
fn contest_exchanges_go_as_exchange_sent_and_received() {
    let mut b = bench();
    let q = contest_qso(1, "ARRL-DIGI", "7", "12");
    kept(&mut b, "A", &q);
    let sent = logged(&b);
    assert_sent(&sent, "A", &record_of(&q), "FT8", 14_075_500);
    match &sent[0].message {
        Message::QsoLogged(l) => {
            assert_eq!(
                (l.exchange_sent.as_str(), l.exchange_received.as_str()),
                ("7 JN47", "12 JO62")
            );
        }
        other => panic!("{other:?}"),
    }
}

// Factor: qsoExchange=sentOnly
// Proves: TC-112-005-P
#[test]
fn exchange_sent_alone_leaves_exchange_received_empty() {
    let mut b = bench();
    let q = CompletedQSO {
        stx_string: Some("7 JN47".into()),
        stx: Some("7".into()),
        contest_id: Some("ARRL-DIGI".into()),
        ..qso(1)
    };
    kept(&mut b, "A", &q);
    assert_sent(&logged(&b), "A", &record_of(&q), "FT8", 14_075_500);
}

// Factor: recordMode=mfskWithSubmode
// Proves: TC-112-005-P
#[test]
fn mfsk_record_goes_with_its_submode_as_mode() {
    let mut b = bench();
    let q = CompletedQSO {
        mode: "MFSK".into(),
        submode: Some("FT4".into()),
        freq: Some("14.080000".into()),
        ..qso(1)
    };
    kept(&mut b, "A", &q);
    let sent = logged(&b);
    assert_sent(&sent, "A", &record_of(&q), "FT4", 14_080_000);
    match &sent[1].message {
        Message::LoggedAdif { text } => {
            assert!(text.contains("<mode:4>MFSK <submode:3>FT4"), "{text}");
        }
        other => panic!("{other:?}"),
    }
}

// Factor: fields=sparse
// Proves: TC-112-005-P
#[test]
fn absent_fields_go_empty_and_tx_frequency_0() {
    let mut b = bench();
    let q = CompletedQSO {
        gridsquare: None,
        rst_sent: None,
        rst_rcvd: None,
        band: None,
        freq: None,
        my_gridsquare: None,
        tx_pwr: None,
        comment: None,
        operator: None,
        ..qso(1)
    };
    kept(&mut b, "A", &q);
    let sent = logged(&b);
    assert_sent(&sent, "A", &record_of(&q), "FT8", 0);
    match &sent[1].message {
        Message::LoggedAdif { text } => {
            assert!(
                text.contains("<gridsquare:0> <mode:3>FT8 <rst_sent:0> <rst_rcvd:0>"),
                "{text}"
            );
        }
        other => panic!("{other:?}"),
    }
}

// Factor: trigger=logAgain
// Proves: TC-112-005-P
#[test]
fn log_again_gives_the_station_last_record_again_and_adds_nothing() {
    let mut b = bench();
    b.stations(&["A", "B"]);
    let (older, last, other) = (qso(1), qso(2), qso(3));
    kept(&mut b, "A", &older);
    kept(&mut b, "A", &last);
    kept(&mut b, "B", &other);
    b.udp.clear();
    b.log().log_again(LogAgain {
        station_letter: "A".into(),
    });
    b.wait(RUN_MS);

    assert_eq!(
        *b.controls.answers.borrow(),
        [LogAgainAnswer {
            log_again: LogAgain {
                station_letter: "A".into()
            },
            given: true,
        }]
    );
    assert_sent(&logged(&b), "A", &record_of(&last), "FT8", 14_075_500);
    assert_eq!(b.records().len(), 3, "adds nothing to the shack log");
}

// Factor: trigger=logAgainWithoutQSO
// Proves: TC-112-005-P
#[test]
fn log_again_without_a_record_of_the_station_in_this_run_is_answered_false() {
    let mut b = bench();
    b.stations(&["A", "B"]);
    kept(&mut b, "B", &qso(1));
    b.udp.clear();
    b.log().log_again(LogAgain {
        station_letter: "A".into(),
    });
    b.wait(RUN_MS);
    assert_eq!(
        *b.controls.answers.borrow(),
        [LogAgainAnswer {
            log_again: LogAgain {
                station_letter: "A".into()
            },
            given: false,
        }]
    );
    assert!(logged(&b).is_empty());
}

// Factor: trigger=logAgainWithoutQSO
// Proves: TC-112-005-E
#[test]
fn log_again_after_a_restart_has_no_record_of_this_run() {
    let mut b = bench();
    kept(&mut b, "A", &qso(1));
    b.restart();
    b.in_service(vec![target("192.0.2.1", &ALL_MESSAGES)]);
    b.udp.clear();
    b.log().log_again(LogAgain {
        station_letter: "A".into(),
    });
    b.wait(RUN_MS);
    assert!(!b.controls.answers.borrow().last().expect("answered").given);
    assert!(logged(&b).is_empty());
}

// Proves: TC-112-005-N
#[test]
fn qso_not_logged_and_a_record_imported_are_not_given() {
    let mut b = bench();
    b.store.answers(StoreAnswer::Failed);
    b.complete("A", qso(1));
    assert_eq!(b.log().not_logged_qsos().len(), 1);
    b.store.answers(StoreAnswer::Product);
    let answer = b.import(&file_of_records(&[record_of(&qso(5))]));
    assert!(
        matches!(answer.as_slice(), [UiItem::Result(_)]),
        "{answer:?}"
    );
    b.wait(RUN_MS);
    assert!(logged(&b).is_empty());
}

// Proves: TC-112-005-E
#[test]
fn qso_handed_again_after_its_write_error_is_given_once_when_it_is_kept() {
    let mut b = bench();
    let q = qso(1);
    b.store.answers(StoreAnswer::Failed);
    kept(&mut b, "A", &q);
    assert!(logged(&b).is_empty(), "not while it is not logged");
    b.store.answers(StoreAnswer::Product);
    kept(&mut b, "A", &q);
    b.wait(RUN_MS);
    assert_sent(&logged(&b), "A", &record_of(&q), "FT8", 14_075_500);
}

// Proves: TC-112-005-E
#[test]
fn tx_frequency_is_freq_in_hz() {
    let mut b = bench();
    let q = CompletedQSO {
        band: Some("40m".into()),
        freq: Some("7.074123".into()),
        ..qso(1)
    };
    kept(&mut b, "A", &q);
    assert_sent(&logged(&b), "A", &record_of(&q), "FT8", 7_074_123);
}

// Proves: TC-112-005-E
#[test]
fn record_goes_out_when_it_is_kept_not_before_and_also_after_shack_ends() {
    let mut b = bench();
    // A log file stands, so that another program can have it locked.
    kept(&mut b, "A", &qso(9));
    b.udp.clear();
    b.store.answers(StoreAnswer::Locked);
    let q = qso(1);
    kept(&mut b, "A", &q);
    b.log().shack_ends();
    b.wait(RUN_MS);
    assert!(logged(&b).is_empty(), "not while it waits for the file");
    b.store.answers(StoreAnswer::Product);
    b.run();
    assert_sent(&logged(&b), "A", &record_of(&q), "FT8", 14_075_500);
}
