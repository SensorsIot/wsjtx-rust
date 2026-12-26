//! TC-011-002 'An ADIF file taken into the shack log' ('CL-010-18'): its runs, which record is
//! present, the confirmations and the refusals. How a file is read stands in
//! tc_011_002_file_read.rs, its faults in tc_011_002_file_faults.rs.
//!
//! Base run: importContent presentRecords, fileForm charactersInUTF8, faultyField none, idGiven
//! idAbsent, autoOnAtAStation false: the export of another log program with letters beyond ASCII,
//! comments after values and fields ShackLogRecord does not name, whose records, without an id,
//! are present in the shack log by call, band, mode and start; one gives a LoTW confirmation.

mod support;

use support::adif::*;
use support::import::{call, entry, expected, record, refusal, result_of, taken, time, DATE};
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

const CONSOLIDATION_MS: i64 = log_limits::CONSOLIDATION_SECONDS * 1000;

type Fields = Vec<(&'static str, String)>;

/// The fields a file of another log program gives of a QSO: no id, no confirmation.
fn fields(q: &CompletedQSO) -> Fields {
    let mut f: Fields = vec![
        ("call", q.call.clone()),
        ("qso_date", q.qso_date.clone()),
        ("time_on", q.time_on.clone()),
        ("mode", q.mode.clone()),
    ];
    if let Some(band) = &q.band {
        f.push(("band", band.clone()));
    }
    if let Some(submode) = &q.submode {
        f.push(("submode", submode.clone()));
    }
    f
}

fn with(mut f: Fields, name: &'static str, value: &str) -> Fields {
    match f.iter_mut().find(|(n, _)| *n == name) {
        Some(field) => field.1 = value.into(),
        None => f.push((name, value.into())),
    }
    f
}

fn without(f: Fields, name: &str) -> Fields {
    f.into_iter().filter(|(n, _)| *n != name).collect()
}

fn file(records: &[Fields]) -> Vec<u8> {
    let borrowed: Vec<Vec<(&str, &str)>> = records
        .iter()
        .map(|r| r.iter().map(|(n, v)| (*n, v.as_str())).collect())
        .collect();
    file_of(&borrowed)
}

/// added, present and confirmed of the one ImportResult, which has no entry.
#[track_caller]
fn counts(answer: &[UiItem]) -> (usize, usize, usize) {
    match answer {
        [UiItem::Result(r)] => {
            assert_eq!(r.faults, [], "no value is faulty");
            assert_eq!((r.values_corrected, r.values_left_out), (0, 0));
            (r.added, r.present, r.confirmed)
        }
        other => panic!("one ImportResult: {other:?}"),
    }
}

fn lotw_confirmed(q: &CompletedQSO) -> ShackLogRecord {
    let mut r = record_of(q);
    r.lotw_qsl_rcvd = Some("Y".into());
    r.lotw_qslrdate = Some("20261215".into());
    r
}

fn refused(file: &[u8], reason: ImportRefusalReason) -> Vec<UiItem> {
    vec![UiItem::Refused(ImportRefused {
        log_import: LogImport {
            file: file.to_vec(),
        },
        reason,
        callsign_log_counts: Vec::new(),
    })]
}

/// The record an import adds to the present callsign log of these fields, which name no callsign,
/// with the id it was given.
fn added_record(f: &Fields, id: &str) -> ShackLogRecord {
    let mut r = bare_record("", "", "", id);
    r.station_callsign = Some(SHACK_CALL.into());
    for (name, value) in f.iter().filter(|(n, _)| *n != "app_wsjtrust_contact_id") {
        set_field(&mut r, name, value);
    }
    r
}

// ---------------------------------------------------------------------------------------------
// The runs.

// Proves: TC-011-002-P
#[test]
fn file_of_present_records_gives_their_confirmation_and_adds_nothing() {
    let (first, second) = (qso(1), qso(2));
    let mut b = Bench::keeping(&[first.clone(), second.clone()]);
    let f = "\u{feff}Export of the log of Jürg\nmade on 2026-12-20\n\n\
         <ADIF_VER:5>3.1.4\n<PROGRAMID:7>LOGPROG\n<EOH>\n\n\
         <CALL:5>K1ABC // Zoë, new\n<QSO_DATE:8>20261214 <TIME_ON:6>120100 <MODE:3>FT8 \
         <BAND:3>20M // 14 MHz\n<QTH:6>Zürich <COUNTRY:13>United States\n\
         <LOTW_QSL_RCVD:1>Y // by LoTW\n<LOTW_QSLRDATE:8>20261215\n<EOR>\n\
         <CALL:6>JA3DEF <QSO_DATE:8>20261214 <TIME_ON:6>120200 <MODE:3>FT8 \
         <BAND:3>20M <NOTES:9>tnx, Jürg <EOR>\n";
    assert_eq!(
        (first.call.as_str(), second.call.as_str()),
        ("K1ABC", "JA3DEF")
    );
    let answer = b.import(f.as_bytes());

    assert_eq!(counts(&answer), (0, 2, 1));
    assert_eq!(b.records(), [lotw_confirmed(&first), record_of(&second)]);
    b.restart();
    assert_eq!(b.records(), [lotw_confirmed(&first), record_of(&second)]);
}

// Factor: importContent=newRecords
// Proves: TC-011-002-P
#[test]
fn new_records_are_added_at_the_end_in_file_order_each_with_a_new_id() {
    let kept = qso(1);
    let mut b = Bench::keeping(std::slice::from_ref(&kept));
    let one = with(fields(&qso(6)), "call", "dl9xyz");
    let two = with(fields(&qso(5)), "comment", "As Written");
    let answer = b.import(&file(&[one.clone(), two.clone()]));

    assert_eq!(counts(&answer), (2, 0, 0));
    let records = b.records();
    assert_eq!(records.len(), 3);
    assert_eq!(records[0], record_of(&kept));
    let (id_one, id_two) = (
        records[1].app_wsjtrust_contact_id.clone(),
        records[2].app_wsjtrust_contact_id.clone(),
    );
    assert!(is_lower_case_uuid(&id_one) && is_lower_case_uuid(&id_two));
    assert!(id_one != id_two && id_one != kept.app_wsjtrust_contact_id);
    assert_eq!(
        records[1],
        added_record(&one, &id_one),
        "values as written, 'lotw_qsl_sent' N"
    );
    assert_eq!(records[2], added_record(&two, &id_two));
    b.restart();
    assert_eq!(b.records(), records);
}

// Factor: importContent=presentInFile
// Proves: TC-011-002-P
#[test]
fn record_present_by_one_added_before_it_from_the_file_is_not_added_again() {
    let mut b = Bench::keeping(&[qso(1)]);
    let new = fields(&qso(5));
    let later = adif_date_time(T0 + 5 * MINUTE_MS + 60_000).1;
    let again = with(
        with(new.clone(), "call", &qso(5).call.to_lowercase()),
        "time_on",
        &later,
    );
    let answer = b.import(&file(&[new.clone(), again]));

    assert_eq!(counts(&answer), (1, 1, 0));
    let records = b.records();
    assert_eq!(records.len(), 2);
    assert_eq!(
        records[1],
        added_record(&new, &records[1].app_wsjtrust_contact_id)
    );
}

// Factor: importContent=severalPresent
// Proves: TC-011-002-P
#[test]
fn of_several_present_the_first_in_the_shack_log_takes_the_confirmation() {
    let first = qso(1);
    let second = CompletedQSO {
        app_wsjtrust_contact_id: uuid(101),
        time_on: adif_date_time(T0 + MINUTE_MS + 60_000).1,
        ..qso(1)
    };
    let mut b = Bench::keeping(&[first.clone(), second.clone()]);
    let between = adif_date_time(T0 + MINUTE_MS + 30_000).1;
    let f = file(&[with(
        with(fields(&first), "time_on", &between),
        "lotw_qsl_rcvd",
        "Y",
    )]);
    let answer = b.import(&f);

    assert_eq!(counts(&answer), (0, 1, 1));
    let mut taken = record_of(&first);
    taken.lotw_qsl_rcvd = Some("Y".into());
    assert_eq!(b.records(), [taken, record_of(&second)]);
}

// Factor: importContent=severalPresent
// Proves: TC-011-002-E
#[test]
fn of_several_present_the_one_with_its_id_takes_the_confirmation() {
    let first = qso(1);
    let second = CompletedQSO {
        app_wsjtrust_contact_id: uuid(101),
        time_on: adif_date_time(T0 + MINUTE_MS + 60_000).1,
        ..qso(1)
    };
    let mut b = Bench::keeping(&[first.clone(), second.clone()]);
    let f = file(&[with(
        with(fields(&first), "app_wsjtrust_contact_id", &uuid(101)),
        "lotw_qsl_rcvd",
        "Y",
    )]);
    let answer = b.import(&f);

    assert_eq!(counts(&answer), (0, 1, 1));
    let mut taken = record_of(&second);
    taken.lotw_qsl_rcvd = Some("Y".into());
    assert_eq!(b.records(), [record_of(&first), taken]);
}

/// The file's first record starts beyond consolidationSeconds from the kept one and is added; its
/// second starts within them of both.
// Factor: importContent=severalPresent
// Proves: TC-011-002-E
#[test]
fn a_record_added_from_the_file_comes_after_those_of_the_shack_log() {
    let kept = qso(1);
    let at = |ms: i64| adif_date_time(T0 + MINUTE_MS + ms).1;
    let new = with(fields(&kept), "time_on", &at(CONSOLIDATION_MS + 1000));
    let confirming = with(
        with(fields(&kept), "time_on", &at(CONSOLIDATION_MS - 1000)),
        "qsl_rcvd",
        "Y",
    );
    let mut b = Bench::keeping(std::slice::from_ref(&kept));
    assert_eq!(
        counts(&b.import(&file(&[new.clone(), confirming]))),
        (1, 1, 1)
    );
    let records = b.records();
    let mut confirmed = record_of(&kept);
    confirmed.qsl_rcvd = Some("Y".into());
    let id = &records[1].app_wsjtrust_contact_id;
    assert_eq!(records, [confirmed, added_record(&new, id)]);
}

/// Lengths in bytes, with and without a comment after the value.
// Factor: fileForm=lengthsInBytes, importContent=newRecords
// Proves: TC-011-002-P
#[test]
fn file_that_counts_bytes_is_taken_with_its_letters() {
    let f = format!(
        "Exporté\n<adif_ver:5>3.1.4 <eoh>\n{}{}",
        record(1, "<name:13>Jürg Müßli <comment:7>Zürich // QTH"),
        record(2, "<qth:7>Zürich <name:4>Zoë <comment:6>日本"),
    );
    let taken = taken(f, 2);
    assert_eq!(
        taken.records,
        [
            expected(1, &[("name", "Jürg Müßli"), ("comment", "Zürich")]),
            expected(2, &[("name", "Zoë"), ("comment", "日本")]),
        ]
    );
    assert_eq!(taken.faults, []);
}

// Factor: fileForm=windows1252, importContent=newRecords
// Proves: TC-011-002-P
#[test]
fn file_in_windows_1252_is_taken_with_its_letters() {
    let f = format!(
        "Exporté\n<adif_ver:5>3.1.4 <eoh>\n{}{}",
        record(1, "<name:10>Jürg Müßli <comment:6>Zürich // né à"),
        record(2, "<qth:6>Zürich <name:6>Sœur’s <comment:3>5 €"),
    );
    let taken = taken(support::import::windows_1252(&f), 2);
    assert_eq!(
        taken.records,
        [
            expected(1, &[("name", "Jürg Müßli"), ("comment", "Zürich")]),
            expected(2, &[("name", "Sœur’s"), ("comment", "5 €")]),
        ]
    );
    assert_eq!(taken.faults, []);
}

/// LoTW's report of these records, in the form LoTW writes it.
fn lotw_report(records: &str) -> String {
    format!(
        "ARRL Logbook of the World Status Report\nGenerated at 2026-12-20 09:12:51\n\
         for hb9bla\n\n<PROGRAMID:4>LoTW\n<APP_LoTW_LASTQSL:19>2026-12-19 21:14:03\n\n\
         <APP_LoTW_NUMREC:1>2\n\n<eoh>\n\n{records}<APP_LoTW_EOF>\n"
    )
}

// Factor: fileForm=lotwReport
// Proves: TC-011-002-P
#[test]
fn report_of_lotw_gives_present_records_the_confirmation_of_lotw_and_none_of_a_card() {
    let (first, second) = (qso(1), qso(2));
    let mut b = Bench::keeping(&[first.clone(), second.clone()]);
    let f = lotw_report(
        "<APP_LoTW_OWNCALL:6>HB9BLA\n<STATION_CALLSIGN:6>HB9BLA\n<CALL:5>K1ABC\n<BAND:3>20M\n\
         <FREQ:8>14.07550\n<MODE:3>FT8\n<APP_LoTW_MODEGROUP:4>DATA\n<QSO_DATE:8>20261214\n\
         <TIME_ON:6>120100\n<QSL_RCVD:1>Y\n<QSLRDATE:8>20261215\n\
         <COUNTRY:24>UNITED STATES OF AMERICA\n<STATE:2>MA // Massachusetts\n<eor>\n\n\
         <CALL:6>JA3DEF\n<BAND:3>20M\n<MODE:3>FT8\n<QSO_DATE:8>20261214\n<TIME_ON:6>120200\n\
         <QSL_RCVD:1>N\n<eor>\n\n",
    );
    let answer = b.import(f.as_bytes());

    assert_eq!(counts(&answer), (0, 2, 1));
    assert_eq!(b.records(), [lotw_confirmed(&first), record_of(&second)]);
}

// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-P
#[test]
fn value_that_can_be_corrected_is_taken_with_its_entry() {
    let f = [
        record(1, "<comment:3>tnx"),
        record(2, "<freq:10>14,074 MHz <band:4>20 m"),
    ];
    let taken = taken(support::import::file(&f), 2);
    let invalid = |field: &str, value: &str| entry(2, ADIFaultKind::InvalidValue, field, value);
    fn entry(n: usize, code: ADIFaultKind, field: &str, value: &str) -> ADIFault {
        support::import::entry(n, code, field, Some(value))
    }
    assert_eq!(
        taken.records,
        [
            expected(1, &[("comment", "tnx")]),
            expected(2, &[("freq", "14.074"), ("band", "20m")]),
        ]
    );
    assert_eq!(
        taken.faults,
        [invalid("freq", "14.074"), invalid("band", "20m")]
    );
}

// Factor: faultyField=valueLeftOut, importContent=newRecords
// Proves: TC-011-002-P
#[test]
fn value_without_a_reading_is_left_out_and_its_qso_taken() {
    let f = [
        record(1, "<band:3>21m <gridsquare:4>JN47"),
        record(2, "<comment:3>tnx"),
    ];
    let taken = taken(support::import::file(&f), 2);
    assert_eq!(
        taken.records,
        [
            expected(1, &[("gridsquare", "JN47")]),
            expected(2, &[("comment", "tnx")]),
        ]
    );
    assert_eq!(
        taken.faults,
        [entry(1, ADIFaultKind::InvalidValue, "band", None)]
    );
}

// Factor: faultyField=qsoUnreadable, importContent=newRecords
// Proves: TC-011-002-P
#[test]
fn qso_whose_time_cannot_be_read_refuses_the_whole_file_and_is_named() {
    let unreadable = support::import::four_where(2, "time_on", "<time_on:4>2561");
    let f = support::import::file(&[record(1, "<band:3>21m"), format!("{unreadable} <eor>\n")]);
    assert_eq!(
        refusal(f),
        ImportRefusalReason::QsoUnreadable(entry(2, ADIFaultKind::InvalidValue, "time_on", None))
    );
}

// Factor: idGiven=upperCaseUUID
// Proves: TC-011-002-P
#[test]
fn id_in_upper_case_finds_its_record() {
    let (first, second) = (qso(1), qso(2));
    let mut b = Bench::keeping(&[first.clone(), second.clone()]);
    // Another call and start: present by its id alone.
    let f = file(&[
        with(
            with(
                with(
                    fields(&qso(7)),
                    "app_wsjtrust_contact_id",
                    &uuid(1).to_uppercase(),
                ),
                "lotw_qsl_rcvd",
                "Y",
            ),
            "lotw_qslrdate",
            "20261215",
        ),
        fields(&second),
    ]);
    let answer = b.import(&f);

    assert_eq!(counts(&answer), (0, 2, 1));
    assert_eq!(b.records(), [lotw_confirmed(&first), record_of(&second)]);
}

// Factor: idGiven=upperCaseUUID
// Proves: TC-011-002-E
#[test]
fn new_record_with_an_id_in_upper_case_is_added_with_it_in_lower_case() {
    let mut b = Bench::keeping(&[qso(1)]);
    let id = "ABCDEF01-2345-4678-89AB-CDEF01234567";
    let new = with(fields(&qso(5)), "app_wsjtrust_contact_id", id);
    let answer = b.import(&file(std::slice::from_ref(&new)));

    assert_eq!(counts(&answer), (1, 0, 0));
    assert_eq!(b.records()[1], added_record(&new, &id.to_lowercase()));
}

// ---------------------------------------------------------------------------------------------
// The refusals that do not come from the file, and their order.

// Factor: autoOnAtAStation=true
// Proves: TC-011-002-P
#[test]
fn log_import_while_auto_is_on_at_a_station_is_refused() {
    let mut b = Bench::keeping(&[qso(1)]);
    b.shack.0.borrow_mut().auto_on = vec![false, true];
    let writes = b.store.writes();
    let f = file(&[fields(&qso(5))]);
    let answer = b.import(&f);

    assert_eq!(answer, refused(&f, ImportRefusalReason::AutoOn));
    assert_eq!(b.records(), [record_of(&qso(1))]);
    assert_eq!(b.store.writes(), writes, "nothing is written");
}

// Factor: autoOnAtAStation=true
// Proves: TC-011-002-E
#[test]
fn log_import_behind_a_change_that_waits_for_the_file_is_judged_by_auto_at_its_turn() {
    for on_at_its_turn in [true, false] {
        let mut b = Bench::keeping(&[qso(1)]);
        b.store.answers(StoreAnswer::Locked);
        b.complete("A", qso(2));
        b.shack.0.borrow_mut().auto_on = vec![!on_at_its_turn];
        let f = file(&[fields(&qso(5))]);
        let early = b.import(&f);
        assert!(early.is_empty(), "no answer before its turn: {early:?}");
        b.shack.0.borrow_mut().auto_on = vec![on_at_its_turn];
        b.store.answers(StoreAnswer::Product);
        b.run();
        let answer = b.ui.take();

        if on_at_its_turn {
            assert_eq!(answer, refused(&f, ImportRefusalReason::AutoOn));
        } else {
            assert_eq!(counts(&answer), (1, 0, 0));
        }
        assert_eq!(b.records().len(), if on_at_its_turn { 2 } else { 3 });
    }
}

// Proves: TC-011-002-E
#[test]
fn auto_that_turns_on_while_the_import_waits_to_be_written_does_not_refuse_it() {
    let mut b = Bench::keeping(&[qso(1)]);
    b.store.answers(StoreAnswer::Locked);
    let answer = b.import(&file(&[fields(&qso(5))]));
    assert!(answer.is_empty(), "no answer while it waits: {answer:?}");
    b.shack.0.borrow_mut().auto_on = vec![true];
    b.run();
    b.store.answers(StoreAnswer::Product);
    b.run();

    assert_eq!(counts(&b.ui.take()), (1, 0, 0));
    assert_eq!(b.records().len(), 2);
}

/// Files each of which is refused by its content: notADIF, cutOff and qsoUnreadable.
fn files_refused_by_their_content() -> [(ImportRefusalReason, Vec<u8>); 3] {
    let four = support::import::four(1);
    let without_mode = support::import::four_where(1, "mode", "");
    let missing = entry(1, ADIFaultKind::MissingRequiredField, "mode", None);
    [
        (ImportRefusalReason::NotADIF, b"no log".to_vec()),
        (
            ImportRefusalReason::CutOff,
            format!("<eoh>{four}").into_bytes(),
        ),
        (
            ImportRefusalReason::QsoUnreadable(missing),
            format!("<eoh>{without_mode} <eor>").into_bytes(),
        ),
    ]
}

// Proves: TC-011-002-N
#[test]
fn log_import_after_shack_ends_is_refused_at_once_whatever_else_applies() {
    for (_, f) in files_refused_by_their_content() {
        let mut b = Bench::keeping(&[qso(1)]);
        b.log().shack_ends();
        b.shack.0.borrow_mut().auto_on = vec![true];
        b.ui.take();
        b.log().log_import(LogImport { file: f.clone() });
        assert_eq!(
            b.ui.take(),
            refused(&f, ImportRefusalReason::ShackClosing),
            "at once, in the call"
        );
        assert_eq!(b.records(), [record_of(&qso(1))]);
    }
}

// Proves: TC-011-002-N
#[test]
fn auto_on_is_named_before_each_fault_of_the_file() {
    for (alone, f) in files_refused_by_their_content() {
        assert_eq!(refusal(&f), alone, "without Auto");
        let mut b = Bench::keeping(&[qso(1)]);
        b.shack.0.borrow_mut().auto_on = vec![true];
        assert_eq!(b.import(&f), refused(&f, ImportRefusalReason::AutoOn));
    }
}

/// The first QSO lacks its mode, and the file ends in the middle of the second.
// Proves: TC-011-002-N
#[test]
fn a_file_cut_off_is_named_before_a_qso_of_it_that_cannot_be_read() {
    let without_mode = support::import::four_where(1, "mode", "");
    let f = format!(
        "<eoh>{without_mode} <eor>\n{}",
        support::import::four_where(2, "mode", "")
    );
    assert_eq!(refusal(f), ImportRefusalReason::CutOff);
}

// Proves: TC-011-002-N
#[test]
fn log_import_whose_write_fails_is_refused_whole_and_keeps_neither_record_nor_confirmation() {
    let mut b = Bench::keeping(&[qso(1)]);
    b.store.answers(StoreAnswer::Failed);
    let f = file(&[with(fields(&qso(1)), "lotw_qsl_rcvd", "Y"), fields(&qso(5))]);

    assert_eq!(b.import(&f), refused(&f, ImportRefusalReason::WriteError));
    assert_eq!(b.records(), [record_of(&qso(1))]);
    b.store.answers(StoreAnswer::Product);
    b.restart();
    assert_eq!(b.records(), [record_of(&qso(1))]);
}

// Proves: TC-011-002-E
#[test]
fn completed_qso_taken_while_the_import_waits_for_the_file_is_kept_after_it() {
    let mut b = Bench::keeping(&[qso(1)]);
    let new = fields(&qso(5));
    b.store.answers(StoreAnswer::Locked);
    let answer = b.import(&file(std::slice::from_ref(&new)));
    assert!(answer.is_empty(), "no answer while it waits: {answer:?}");
    let q = qso(2);
    b.complete("B", q.clone());
    b.store.answers(StoreAnswer::Product);
    b.run();

    assert_eq!(counts(&b.ui.take()), (1, 0, 0));
    let records = b.records();
    assert_eq!(records.len(), 3);
    assert_eq!(
        records[1],
        added_record(&new, &records[1].app_wsjtrust_contact_id)
    );
    assert_eq!(records[2], record_of(&q), "kept after the import");
    assert_eq!(b.kept(), [log_qso("B", &q)]);
}

// ---------------------------------------------------------------------------------------------
// Presence.

/// The counts of a file of one record against a shack log of `kept`.
fn presence(kept: &CompletedQSO, in_file: Fields) -> (usize, usize, usize) {
    let mut b = Bench::keeping(std::slice::from_ref(kept));
    counts(&b.import(&file(&[in_file])))
}

// Proves: TC-011-002-E
#[test]
fn start_at_most_consolidation_seconds_apart_is_present_one_second_more_is_not() {
    let kept = qso(1);
    let start = T0 + MINUTE_MS;
    let at = |ms: i64| adif_date_time(ms);
    let at_limit = with(
        with(fields(&kept), "qso_date", &at(start + CONSOLIDATION_MS).0),
        "time_on",
        &at(start + CONSOLIDATION_MS).1,
    );
    assert_eq!(presence(&kept, at_limit), (0, 1, 0));
    let before_limit = with(
        with(fields(&kept), "qso_date", &at(start - CONSOLIDATION_MS).0),
        "time_on",
        &at(start - CONSOLIDATION_MS).1,
    );
    assert_eq!(presence(&kept, before_limit), (0, 1, 0));
    let beyond = with(
        with(
            fields(&kept),
            "qso_date",
            &at(start + CONSOLIDATION_MS + 1000).0,
        ),
        "time_on",
        &at(start + CONSOLIDATION_MS + 1000).1,
    );
    assert_eq!(presence(&kept, beyond), (1, 0, 0));
}

/// One start a minute before midnight, the other a minute after it.
// Proves: TC-011-002-E
#[test]
fn starts_on_both_sides_of_midnight_are_as_near_as_their_moments() {
    let midnight = T0 + 12 * 60 * MINUTE_MS;
    let (date, time) = adif_date_time(midnight - MINUTE_MS);
    let kept = CompletedQSO {
        qso_date: date.clone(),
        time_on: time,
        ..qso(1)
    };
    let (next_date, next_time) = adif_date_time(midnight + MINUTE_MS);
    assert_ne!(date, next_date);
    let after = with(
        with(fields(&kept), "qso_date", &next_date),
        "time_on",
        &next_time,
    );
    assert_eq!(presence(&kept, after), (0, 1, 0));
}

// Proves: TC-011-002-E
#[test]
fn time_without_seconds_starts_at_second_0() {
    // The kept start is 'time_on' HHMMSS; the file's HHMM lies consolidationSeconds before it,
    // then one second more.
    let start = T0 + 10 * MINUTE_MS;
    let hhmm = |ms: i64| adif_date_time(ms).1[0..4].to_string();
    let at_limit = CompletedQSO {
        time_on: adif_date_time(start + CONSOLIDATION_MS).1,
        ..qso(1)
    };
    let in_file = with(fields(&at_limit), "time_on", &hhmm(start));
    assert_eq!(presence(&at_limit, in_file.clone()), (0, 1, 0));
    let beyond = CompletedQSO {
        time_on: adif_date_time(start + CONSOLIDATION_MS + 1000).1,
        ..qso(1)
    };
    assert_eq!(
        presence(&beyond, with(fields(&beyond), "time_on", &hhmm(start))),
        (1, 0, 0)
    );
}

// Proves: TC-011-002-E
#[test]
fn presence_counts_the_call_in_either_case_and_the_band_that_holds_freq() {
    let kept = qso(1);
    assert_eq!(
        presence(
            &kept,
            with(fields(&kept), "call", &kept.call.to_lowercase())
        ),
        (0, 1, 0)
    );
    assert_eq!(
        presence(&kept, with(fields(&kept), "band", "20M")),
        (0, 1, 0)
    );
    let by_freq = with(without(fields(&kept), "band"), "freq", "14.074");
    assert_eq!(presence(&kept, by_freq), (0, 1, 0));
    assert_eq!(
        presence(&kept, with(fields(&kept), "band", "40m")),
        (1, 0, 0)
    );
}

// Proves: TC-011-002-E
#[test]
fn unknown_band_equals_only_an_unknown_band() {
    let unknown = CompletedQSO {
        band: None,
        freq: None,
        ..qso(1)
    };
    assert_eq!(presence(&unknown, fields(&unknown)), (0, 1, 0));
    assert_eq!(
        presence(&unknown, with(fields(&unknown), "band", "20m")),
        (1, 0, 0)
    );
    let kept = qso(1);
    assert_eq!(presence(&kept, without(fields(&kept), "band")), (1, 0, 0));
}

// Proves: TC-011-002-E
#[test]
fn presence_compares_the_adif_mode() {
    let ft4 = CompletedQSO {
        mode: "MFSK".into(),
        submode: Some("FT4".into()),
        ..qso(1)
    };
    let as_ft4 = with(without(fields(&ft4), "submode"), "mode", "FT4");
    assert_eq!(presence(&ft4, as_ft4), (0, 1, 0));
    let kept = qso(1);
    assert_eq!(
        presence(&kept, with(fields(&kept), "mode", "ft8")),
        (0, 1, 0)
    );
    assert_eq!(
        presence(&kept, with(fields(&kept), "mode", "FT4")),
        (1, 0, 0)
    );
}

/// The band of the file's record is corrected, and its record is present by it; the entry stands.
// Factor: faultyField=corrected
// Proves: TC-011-002-E
#[test]
fn the_entries_of_a_present_record_stand_and_leave_the_record_as_it_is() {
    let kept = qso(1);
    let mut b = Bench::keeping(std::slice::from_ref(&kept));
    let f = file(&[with(
        with(fields(&kept), "band", "20 m"),
        "prop_mode",
        "XYZ",
    )]);
    let result = result_of(&b.import(&f), 1);
    assert_eq!((result.added, result.present, result.confirmed), (0, 1, 0));
    let of_kept = |code, field: &str, taken: Option<&str>| ADIFault {
        call: Some(kept.call.clone()),
        ..entry(1, code, field, taken)
    };
    assert_eq!(
        result.faults,
        [
            of_kept(ADIFaultKind::InvalidValue, "band", Some("20m")),
            of_kept(ADIFaultKind::InvalidValue, "prop_mode", None),
        ]
    );
    assert_eq!(b.records(), [record_of(&kept)]);
}

// ---------------------------------------------------------------------------------------------
// Confirmations.

/// Each confirmation: its status, its date, and its via where it has one.
const CONFIRMATIONS: [(&str, &str, Option<&str>); 3] = [
    ("lotw_qsl_rcvd", "lotw_qslrdate", None),
    ("qsl_rcvd", "qslrdate", Some("qsl_rcvd_via")),
    ("eqsl_qsl_rcvd", "eqsl_qslrdate", None),
];

/// A record of the file that gives this confirmation with this status, date and via B.
fn confirming(
    kept: &CompletedQSO,
    (status_name, date_name, via): (&'static str, &'static str, Option<&'static str>),
    status: &str,
    date: &str,
) -> Fields {
    let f = with(with(fields(kept), status_name, status), date_name, date);
    via.into_iter().fold(f, |f, via| with(f, via, "B"))
}

// Proves: TC-011-002-E
#[test]
fn each_confirmation_is_taken_alone_with_its_date_and_via() {
    for kind in CONFIRMATIONS {
        for status in ["Y", "V", "y"] {
            let kept = qso(1);
            let mut b = Bench::keeping(std::slice::from_ref(&kept));
            let in_file = confirming(&kept, kind, status, "20261215");
            assert_eq!(counts(&b.import(&file(&[in_file]))), (0, 1, 1), "{kind:?}");
            let mut expected = record_of(&kept);
            set_field(&mut expected, kind.0, status);
            set_field(&mut expected, kind.1, "20261215");
            if let Some(via) = kind.2 {
                set_field(&mut expected, via, "B");
            }
            assert_eq!(b.records(), [expected], "{kind:?} {status}");
        }
    }
}

// Proves: TC-011-002-E
#[test]
fn a_record_that_confirms_in_three_ways_counts_once() {
    let kept = qso(1);
    let mut b = Bench::keeping(std::slice::from_ref(&kept));
    let in_file = [
        ("lotw_qsl_rcvd", "V"),
        ("lotw_qslrdate", "20261215"),
        ("qsl_rcvd", "Y"),
        ("qslrdate", "20261216"),
        ("qsl_rcvd_via", "B"),
        ("eqsl_qsl_rcvd", "Y"),
    ];
    let of_file = in_file
        .iter()
        .fold(fields(&kept), |f, (n, v)| with(f, n, v));
    let answer = b.import(&file(&[of_file]));

    assert_eq!(counts(&answer), (0, 1, 1));
    let mut expected = record_of(&kept);
    for (name, value) in in_file {
        set_field(&mut expected, name, value);
    }
    assert_eq!(b.records(), [expected]);
}

// Proves: TC-011-002-N
#[test]
fn no_confirmation_is_taken_away_or_lowered() {
    for kind in CONFIRMATIONS {
        let kept = qso(1);
        let mut b = Bench::keeping(std::slice::from_ref(&kept));
        b.import(&file(&[confirming(&kept, kind, "Y", "20261215")]));
        let confirmed = b.records();
        assert_ne!(confirmed, [record_of(&kept)]);

        for status in ["N", "R", "I", "V", "Y"] {
            let later = confirming(&kept, kind, status, "20261220");
            assert_eq!(
                counts(&b.import(&file(&[later]))),
                (0, 1, 0),
                "{kind:?} {status}"
            );
            assert_eq!(b.records(), confirmed, "{kind:?} {status}");
        }
    }
}

// Proves: TC-011-002-N
#[test]
fn a_status_that_confirms_nothing_changes_nothing_of_a_present_record() {
    for kind in CONFIRMATIONS {
        for status in ["N", "R", "I"] {
            let kept = qso(1);
            let mut b = Bench::keeping(std::slice::from_ref(&kept));
            let unconfirmed = confirming(&kept, kind, status, "20261215");
            assert_eq!(counts(&b.import(&file(&[unconfirmed]))), (0, 1, 0));
            assert_eq!(b.records(), [record_of(&kept)], "{kind:?} {status}");
        }
    }
}

// Proves: TC-011-002-E
#[test]
fn two_file_records_that_confirm_one_record_count_two() {
    let kept = qso(1);
    let mut b = Bench::keeping(std::slice::from_ref(&kept));
    let lotw = with(fields(&kept), "lotw_qsl_rcvd", "Y");
    let card = with(fields(&kept), "qsl_rcvd", "Y");
    let answer = b.import(&file(&[lotw, card]));

    assert_eq!(counts(&answer), (0, 2, 2));
    let mut expected = record_of(&kept);
    expected.lotw_qsl_rcvd = Some("Y".into());
    expected.qsl_rcvd = Some("Y".into());
    assert_eq!(b.records(), [expected]);
}

/// The fixtures give each QSO of a file a start of its own, so that none is present by another.
#[test]
fn the_qsos_of_the_files_are_further_apart_than_one_qso() {
    assert_eq!(
        (call(1), time(1), DATE.len()),
        ("DL1XYZ".into(), "121000".into(), 8)
    );
    assert_eq!((call(7), time(7)), ("DL7XYZ".into(), "131000".into()));
}
