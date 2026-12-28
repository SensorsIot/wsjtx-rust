//! TC-011-002 'An ADIF file taken into the shack log' ('CL-010-18'): what the file has, and what the
//! shack log holds after its log import. Each file stands here as its text, so that a test shows its
//! tags and its lengths.

mod support;

use std::fs;

use support::adif::*;
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

/// The day of the QSOs of the files.
const DATE: &str = "20261214";

/// The callsign of the nth QSO of a file.
fn call(n: usize) -> String {
    format!("DL{n}XYZ")
}

/// The start of the nth QSO: ten minutes after the one before, so that no two are one QSO.
fn time(n: usize) -> String {
    format!("12{}000", n)
}

/// What defines the nth QSO, as fields, and this text after them, without the end tag.
fn open_record(n: usize, text: &str) -> String {
    let four = [
        field("call", &call(n)),
        field("qso_date", DATE),
        field("time_on", &time(n)),
        field("mode", "FT8"),
    ];
    format!("{} {text}", four.join(" "))
}

/// The same with its end tag.
fn record(n: usize, text: &str) -> String {
    open_record(n, text) + " <eor>\n"
}

/// The file of another log program with these records.
fn file(records: &[String]) -> String {
    "A log\n<adif_ver:5>3.1.4\n<programid:9>OTHER LOG\n<eoh>\n".to_string() + &records.concat()
}

/// The record the present callsign log gets of the nth QSO with these fields, under this id.
fn added(n: usize, fields: &[(&str, &str)], id: &str) -> ShackLogRecord {
    let mut record = bare_record(&call(n), DATE, &time(n), id);
    record.station_callsign = Some(SHACK_CALL.into());
    for (name, value) in fields {
        set_field(&mut record, name, value);
    }
    record
}

/// The import of a file that is taken.
#[track_caller]
fn taken(b: &mut Bench, file: &str) -> ImportResult {
    match b.import(file.as_bytes()).as_slice() {
        [UiItem::Result(result)] => result.clone(),
        other => panic!("one ImportResult: {other:?}"),
    }
}

/// How many of the file's records were added, were present, and confirmed one.
fn counts(result: &ImportResult) -> (usize, usize, usize) {
    (result.added, result.present, result.confirmed)
}

/// The id the shack log gave the record at this place: a UUID.
#[track_caller]
fn id_at(b: &mut Bench, at: usize) -> String {
    let records = b.records();
    let record = records.get(at);
    let record = record.unwrap_or_else(|| panic!("a record at {at}: {records:?}"));
    let id = &record.app_wsjtrust_contact_id;
    assert!(is_lower_case_uuid(id), "{id}");
    id.clone()
}

/// These are the records of the shack log, in this run and in the next.
#[track_caller]
fn assert_kept(b: &mut Bench, expected: &[ShackLogRecord]) {
    assert_eq!(b.records(), expected);
    b.restart();
    assert_eq!(b.records(), expected, "in the next run");
}

// Proves: TC-011-002
#[test]
fn start_consolidation_seconds_away_is_the_same_qso_and_one_second_more_is_another() {
    let kept = record_of(&qso(1));
    let mut b = Bench::keeping(&[qso(1)]);
    let starting = |seconds: i64| {
        let (qso_date, time_on) = adif_date_time(T0 + MINUTE_MS + seconds * 1000);
        ShackLogRecord {
            qso_date,
            time_on,
            app_wsjtrust_contact_id: String::new(),
            ..kept.clone()
        }
    };
    let same = starting(log_limits::CONSOLIDATION_SECONDS);
    let other = starting(log_limits::CONSOLIDATION_SECONDS + 1);
    let lines = [&same, &other].map(|r| {
        let fields = fields_of(r).into_iter();
        let fields = fields.filter_map(|(n, v)| Some(field(n, &v.filter(|v| !v.is_empty())?)));
        fields.collect::<Vec<_>>().join(" ") + " <eor>\n"
    });
    let result = taken(&mut b, &file(&lines));

    assert_eq!(counts(&result), (1, 1, 0));
    assert_eq!(result.faults, []);
    let app_wsjtrust_contact_id = id_at(&mut b, 1);
    assert_ne!(app_wsjtrust_contact_id, kept.app_wsjtrust_contact_id);
    let other = ShackLogRecord {
        app_wsjtrust_contact_id,
        ..other
    };
    assert_kept(&mut b, &[kept, other]);
}

/// LoTW's report, as LoTW writes it, of `qso(1)` with these fields on its confirmation.
fn lotw_report(confirmation: &str) -> String {
    format!(
        "ARRL Logbook of the World Status Report\nGenerated at 2026-12-20 09:12:51\n\
         for hb9bla\n\n<PROGRAMID:4>LoTW\n<APP_LoTW_LASTQSL:19>2026-12-19 21:14:03\n\n\
         <APP_LoTW_NUMREC:1>1\n\n<eoh>\n\n\
         <APP_LoTW_OWNCALL:6>HB9BLA\n<STATION_CALLSIGN:6>HB9BLA\n<CALL:5>K1ABC\n<BAND:3>20M\n\
         <FREQ:8>14.07550\n<MODE:3>FT8\n<APP_LoTW_MODEGROUP:4>DATA\n<QSO_DATE:8>20261214\n\
         <TIME_ON:6>120100\n{confirmation}<eor>\n\n<APP_LoTW_EOF>\n"
    )
}

// Proves: TC-011-002
#[test]
fn lotws_report_confirms_a_kept_record_and_a_later_file_takes_that_not_away() {
    let mut b = Bench::keeping(&[qso(1), qso(2)]);
    let confirmed = ShackLogRecord {
        lotw_qsl_rcvd: Some("Y".into()),
        lotw_qslrdate: Some("20261215".into()),
        ..record_of(&qso(1))
    };
    let expected = [confirmed, record_of(&qso(2))];
    let report = lotw_report("<QSL_RCVD:1>Y\n<QSLRDATE:8>20261215\n");
    assert_eq!(counts(&taken(&mut b, &report)), (0, 1, 1));
    assert_kept(&mut b, &expected);

    let later = lotw_report("<QSL_RCVD:1>N\n");
    assert_eq!(counts(&taken(&mut b, &later)), (0, 1, 0));
    assert_kept(&mut b, &expected);
}

/// The length of the comment reaches beyond the end tag of its QSO.
// Proves: TC-011-002
#[test]
fn value_with_a_faulty_length_is_named_and_swallows_neither_its_qso_nor_the_next() {
    let mut b = Bench::started();
    let records = [
        record(1, "<band:3>20m <comment:60>tnx"),
        record(2, "<comment:3>tnx"),
    ];
    let result = taken(&mut b, &file(&records));

    assert_eq!(counts(&result), (2, 0, 0));
    let fault = ADIFault {
        code: ADIFaultKind::LengthMismatch,
        record_index: 1,
        field: "comment".into(),
        call: Some(call(1)),
        qso_date: Some(DATE.into()),
        taken_value: Some("tnx".into()),
    };
    assert_eq!(result.faults, [fault]);
    let ids = [0, 1].map(|at| id_at(&mut b, at));
    assert_ne!(ids[0], ids[1]);
    let first = added(1, &[("band", "20m"), ("comment", "tnx")], &ids[0]);
    let second = added(2, &[("comment", "tnx")], &ids[1]);
    assert_kept(&mut b, &[first, second]);
}

// Proves: TC-011-002
#[test]
fn file_that_lost_an_end_tag_between_two_qsos_is_refused_and_changes_nothing() {
    let mut b = Bench::keeping(&[qso(1)]);
    let content = fs::read(b.log_file()).expect("the log file");
    let file = file(&[open_record(1, "\n"), record(2, ""), record(3, "")]);
    let answer = b.import(file.as_bytes());

    let [UiItem::Refused(refused)] = answer.as_slice() else {
        panic!("one ImportRefused: {answer:?}");
    };
    let fault = ADIFault {
        code: ADIFaultKind::RepeatedField,
        record_index: 1,
        field: "call".into(),
        call: Some(call(1)),
        qso_date: Some(DATE.into()),
        taken_value: None,
    };
    assert_eq!(refused.reason, ImportRefusalReason::QsoUnreadable(fault));
    assert_eq!(fs::read(b.log_file()).unwrap(), content);
    assert_kept(&mut b, &[record_of(&qso(1))]);
}

/// A comment stands behind one of the values.
// Proves: TC-011-002
#[test]
fn file_that_counts_its_lengths_in_bytes_is_taken_with_its_letters() {
    let mut b = Bench::started();
    let records = [
        record(1, "<name:13>Jürg Müßli <comment:7>Zürich // QTH"),
        record(2, "<qth:7>Zürich <name:4>Zoë <comment:6>日本"),
    ];
    let result = taken(&mut b, &file(&records));

    assert_eq!(counts(&result), (2, 0, 0));
    assert_eq!(result.faults, []);
    let ids = [0, 1].map(|at| id_at(&mut b, at));
    let first = [("name", "Jürg Müßli"), ("comment", "Zürich")];
    let second = [("name", "Zoë"), ("comment", "日本")];
    let expected = [added(1, &first, &ids[0]), added(2, &second, &ids[1])];
    assert_kept(&mut b, &expected);
}
