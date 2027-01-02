//! TC-011-002 'An ADIF file taken into the shack log' ('CL-010-18'): what the file has, and what the
//! shack log holds after its LogImport. Each file stands here as its text, so that a test shows its
//! tags and its lengths.

mod support;

use std::fs;

use support::adif::*;
use support::import::*;
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

/// The import of a file that is taken.
#[track_caller]
fn taken(b: &mut Bench, file: &(impl AsRef<[u8]> + ?Sized)) -> ImportResult {
    match b.import(file.as_ref()).as_slice() {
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

/// The record as a line of another log program's file, only with the fields that have a value.
fn line_of(r: &ShackLogRecord) -> String {
    let fields = fields_of(r).into_iter();
    let fields = fields.filter_map(|(n, v)| Some(field(n, &v.filter(|v| !v.is_empty())?)));
    fields.collect::<Vec<_>>().join(" ") + " <eor>\n"
}

/// A QSO that another program logged with a slightly different start does not get into the log
/// twice, and a second QSO with the same OtherStation a little later is not lost.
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
    let result = taken(&mut b, &file(&[&same, &other].map(line_of)));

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

/// An OtherStation worked again within two minutes on another band or in another mode is another
/// QSO, which the operator must not lose when he takes in the log of another program.
// Proves: TC-011-002
#[test]
fn qso_with_the_same_station_a_minute_later_on_another_band_or_in_another_mode_is_added() {
    let kept = record_of(&qso(1));
    let mut b = Bench::keeping(&[qso(1)]);
    let (qso_date, time_on) = adif_date_time(T0 + 2 * MINUTE_MS);
    let a_minute_later = ShackLogRecord {
        qso_date,
        time_on,
        app_wsjtrust_contact_id: String::new(),
        ..kept.clone()
    };
    let on_another_band = ShackLogRecord {
        band: Some("40m".into()),
        freq: Some("7.075500".into()),
        ..a_minute_later.clone()
    };
    let in_another_mode = ShackLogRecord {
        mode: "MFSK".into(),
        submode: Some("FT4".into()),
        ..a_minute_later
    };
    let mut new = [on_another_band, in_another_mode];
    let result = taken(&mut b, &file(&new.each_ref().map(line_of)));

    assert_eq!(
        counts(&result),
        (2, 0, 0),
        "each is a QSO of its own: {result:?}"
    );
    for (at, record) in (1..).zip(&mut new) {
        record.app_wsjtrust_contact_id = id_at(&mut b, at);
    }
    let [on_another_band, in_another_mode] = new;
    assert_kept(&mut b, &[kept, on_another_band, in_another_mode]);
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

/// The operator sees which QSOs LoTW has confirmed, and no file he takes in later makes him lose a
/// confirmation.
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

/// One wrong length in another program's file costs the operator no QSO, and he is told which value
/// was put right.
// Proves: TC-011-002
#[test]
fn value_with_a_faulty_length_is_named_and_swallows_neither_its_qso_nor_the_next() {
    let mut b = Bench::started();
    // The length of the first comment reaches beyond the end tag of its QSO.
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

/// Two QSOs that a damaged file runs together never become one false QSO in the log: the file is
/// refused, and the log stays as it was.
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

/// When the import of a file with QSOs of two of his callsigns stops at the second log, which another
/// program has open, the operator is told what was taken in, and asking again brings in the rest: he
/// neither loses a QSO nor gets one twice.
// Proves: TC-011-002
#[test]
#[cfg(windows)]
fn import_that_failed_at_the_second_callsign_log_is_completed_when_it_is_asked_again() {
    /// The callsign of the second log, behind SHACK_CALL as text.
    const OTHER: &str = "K1XYZ";
    let worked = |callsign: &str, n: u32| record_of(&qso_as(callsign, n));
    let count = |callsign: &str, added: usize, present: usize| CallsignLogCount {
        callsign: callsign.into(),
        added,
        present,
    };
    let mut b = Bench::unstarted();
    b.put_log(SHACK_CALL, &[worked(SHACK_CALL, 1)]);
    b.put_log(OTHER, &[worked(OTHER, 2)]);
    b.start();
    // As another program's file has them, without the id of the shack log.
    let new = [
        worked(OTHER, 3),
        worked(SHACK_CALL, 4),
        worked(SHACK_CALL, 5),
    ]
    .map(|r| ShackLogRecord {
        app_wsjtrust_contact_id: String::new(),
        ..r
    });
    let file = file(&new.each_ref().map(line_of));
    let [of_other, own @ ..] = new;
    let with_id = |record: ShackLogRecord, app_wsjtrust_contact_id: String| ShackLogRecord {
        app_wsjtrust_contact_id,
        ..record
    };

    let second = fs::read(b.file_of(OTHER)).expect("the second log");
    let held = open_in_another_program(&b.file_of(OTHER));
    let mut answer = b.import(file.as_bytes());
    b.wait(FILE_WAIT_MS);
    answer.extend(b.ui.take());
    let [UiItem::Refused(refused)] = answer.as_slice() else {
        panic!("one ImportRefused: {answer:?}");
    };
    assert_eq!(refused.reason, ImportRefusalReason::WriteError);
    assert_eq!(
        refused.callsign_log_counts,
        [count(SHACK_CALL, 2, 0)],
        "what went into the first log is named"
    );
    let [four, five] = own;
    let first = [
        worked(SHACK_CALL, 1),
        with_id(four, id_at(&mut b, 1)),
        with_id(five, id_at(&mut b, 2)),
    ];
    assert_eq!(b.records(), first, "the first log keeps its new QSOs");
    let left = fs::read(b.file_of(OTHER)).expect("the second log");
    assert_eq!(left, second, "the second log is unchanged");

    drop(held);
    let result = taken(&mut b, &file);
    assert_eq!(
        result.callsign_log_counts,
        [count(SHACK_CALL, 0, 2), count(OTHER, 1, 0)],
        "asked again, it adds what is missing and nothing twice"
    );
    assert_eq!(counts(&result), (1, 2, 0));
    assert_kept(&mut b, &first);
    b.restart_as(OTHER);
    let id = id_at(&mut b, 1);
    assert_kept(&mut b, &[worked(OTHER, 2), with_id(of_other, id)]);
}

/// Names and comments with letters such as "ü" come whole out of a file of a program that counts
/// lengths in bytes, since one cut or altered at the import stays so for good.
// Proves: TC-011-002
#[test]
fn file_that_counts_its_lengths_in_bytes_is_taken_with_its_letters() {
    let mut b = Bench::started();
    // Text that is no value stands behind the first comment.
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

/// Names and comments keep letters and signs such as "ü" and "€" out of the file of an older
/// Windows log program, since those altered at the import stay so for good.
// Proves: TC-011-002
#[test]
fn file_in_windows_1252_is_taken_with_its_letters() {
    let mut b = Bench::started();
    // In Windows-1252 the byte 80 is "€", 8A "Š" and 96 "–"; ISO 8859-1 has no character there.
    let values = b"<name:10>J\xFCrg M\xFC\xDFli <comment:11>5 \x80 \x96 \x8Akoda <eor>\n";
    let mut content = file(&[open_record(1, "")]).into_bytes();
    content.extend_from_slice(values);
    let result = taken(&mut b, &content);

    assert_eq!(counts(&result), (1, 0, 0));
    assert_eq!(result.faults, [], "no value is corrected or left out");
    let id = id_at(&mut b, 0);
    let expected = [("name", "Jürg Müßli"), ("comment", "5 € – Škoda")];
    assert_kept(&mut b, &[added(1, &expected, &id)]);
}
