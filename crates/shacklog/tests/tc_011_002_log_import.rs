//! TC-011-002 'An ADIF file taken into the shack log' ('CL-010-18').
//!
//! Base run: importContent presentRecords, idGiven idAbsent, queuedAtImport noneQueued,
//! autoOnAtAStation false: a file whose records, without an id, are present in the shack log by
//! call, band, mode and start; one gives a LoTW confirmation.

mod support;

use support::adif::*;
use support::*;
use wstx_ranking::shack_log::ShackLogRecord;
use wstx_shacklog::*;

const RETRY_MS: i64 = log_limits::RETRY_SECONDS * 1000;
const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const CONSOLIDATION_MS: i64 = log_limits::CONSOLIDATION_SECONDS * 1000;
const FIELD_MAX: usize = log_limits::FIELD_CHARACTERS_MAX;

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

/// A started shack log that has kept these QSOs of station A.
fn bench_with(qsos: &[CompletedQSO]) -> Bench {
    let mut b = Bench::started();
    for q in qsos {
        b.complete("A", q.clone());
    }
    b.until(|log| !log.saving());
    assert_eq!(b.records().len(), qsos.len(), "kept before the test");
    b
}

/// added, present and confirmed of the one ImportResult.
#[track_caller]
fn counts(answer: &[UiItem]) -> (usize, usize, usize) {
    match answer {
        [UiItem::Result(r)] => (r.added, r.present, r.confirmed),
        other => panic!("one ImportResult: {other:?}"),
    }
}

/// The fault of a file refused for a fault; nothing of it is kept and the store changes
/// nothing.
#[track_caller]
fn fault(bytes: &[u8]) -> ADIFault {
    let mut b = bench_with(&[qso(1)]);
    let before = b.records();
    b.store.forget_calls();
    let answer = b.import(bytes);
    assert_eq!(b.records(), before, "nothing of it is kept");
    assert!(
        b.store.calls().iter().all(|c| !c.is_change()),
        "no change of the store"
    );
    match answer.as_slice() {
        [UiItem::Refused(ImportRefused {
            reason: ImportRefusalReason::FileFault(fault),
            log_import,
        })] => {
            assert_eq!(log_import.file, bytes, "the answer holds its request");
            fault.clone()
        }
        other => panic!("refused for a fault of the file: {other:?}"),
    }
}

fn fault_in(record: usize, code: ADIFaultKind, field: Option<&str>) -> ADIFault {
    ADIFault {
        code,
        record_index: Some(record),
        field: field.map(String::from),
    }
}

/// Whether a file is taken: one ImportResult.
#[track_caller]
fn taken(bytes: &[u8]) -> Vec<ShackLogRecord> {
    let mut b = bench_with(&[qso(1)]);
    let answer = b.import(bytes);
    assert!(
        matches!(answer.as_slice(), [UiItem::Result(_)]),
        "taken: {answer:?}"
    );
    b.records()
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
    })]
}

/// The record an import adds of these fields, with the id it was given.
fn added_record(f: &Fields, id: &str) -> ShackLogRecord {
    let value = |name: &str| f.iter().find(|(n, _)| *n == name).map(|(_, v)| v.clone());
    let mut r = bare_record(
        &value("call").unwrap_or_default(),
        &value("qso_date").unwrap_or_default(),
        &value("time_on").unwrap_or_default(),
        id,
    );
    r.mode = value("mode").unwrap_or_default();
    r.submode = value("submode");
    r.band = value("band");
    r.freq = value("freq");
    r.gridsquare = value("gridsquare");
    r.comment = value("comment");
    r
}

// Proves: TC-011-002-P
#[test]
fn file_of_present_records_gives_their_confirmation_and_adds_nothing() {
    let (first, second) = (qso(1), qso(2));
    let mut b = bench_with(&[first.clone(), second.clone()]);
    let f = file(&[
        with(
            with(fields(&first), "lotw_qsl_rcvd", "Y"),
            "lotw_qslrdate",
            "20261215",
        ),
        fields(&second),
    ]);
    let answer = b.import(&f);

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
    let mut b = bench_with(std::slice::from_ref(&kept));
    let one = with(fields(&qso(5)), "call", "dl9xyz");
    let two = with(fields(&qso(6)), "comment", "As Written");
    let answer = b.import(&file(&[one.clone(), two.clone()]));

    assert_eq!(counts(&answer), (2, 0, 0));
    let records = b.records();
    assert_eq!(records.len(), 3);
    assert_eq!(records[0], record_of(&kept));
    let (id_one, id_two) = (
        records[1].app_wstxrust_contact_id.clone(),
        records[2].app_wstxrust_contact_id.clone(),
    );
    assert!(is_lower_case_uuid(&id_one) && is_lower_case_uuid(&id_two));
    assert!(id_one != id_two && id_one != kept.app_wstxrust_contact_id);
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
    let mut b = bench_with(&[qso(1)]);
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
        added_record(&new, &records[1].app_wstxrust_contact_id)
    );
}

// Factor: importContent=severalPresent
// Proves: TC-011-002-P
#[test]
fn of_several_present_the_first_in_the_shack_log_takes_the_confirmation() {
    let first = qso(1);
    let second = CompletedQSO {
        app_wstxrust_contact_id: uuid(101),
        time_on: adif_date_time(T0 + MINUTE_MS + 60_000).1,
        ..qso(1)
    };
    let mut b = bench_with(&[first.clone(), second.clone()]);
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
        app_wstxrust_contact_id: uuid(101),
        time_on: adif_date_time(T0 + MINUTE_MS + 60_000).1,
        ..qso(1)
    };
    let mut b = bench_with(&[first.clone(), second.clone()]);
    let f = file(&[with(
        with(fields(&first), "app_wstxrust_contact_id", &uuid(101)),
        "lotw_qsl_rcvd",
        "Y",
    )]);
    let answer = b.import(&f);

    assert_eq!(counts(&answer), (0, 1, 1));
    let mut taken = record_of(&second);
    taken.lotw_qsl_rcvd = Some("Y".into());
    assert_eq!(b.records(), [record_of(&first), taken]);
}

// Factor: idGiven=upperCaseUUID
// Proves: TC-011-002-P
#[test]
fn id_in_upper_case_finds_its_record() {
    let (first, second) = (qso(1), qso(2));
    let mut b = bench_with(&[first.clone(), second.clone()]);
    // Another call and start: present by its id alone.
    let f = file(&[
        with(
            with(
                with(
                    fields(&qso(7)),
                    "app_wstxrust_contact_id",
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
    let mut b = bench_with(&[qso(1)]);
    let id = "ABCDEF01-2345-4678-89AB-CDEF01234567";
    let new = with(fields(&qso(5)), "app_wstxrust_contact_id", id);
    let answer = b.import(&file(std::slice::from_ref(&new)));

    assert_eq!(counts(&answer), (1, 0, 0));
    assert_eq!(b.records()[1], added_record(&new, &id.to_lowercase()));
}

// Factor: queuedAtImport=queuedThenKept
// Proves: TC-011-002-P
#[test]
fn log_import_waits_for_a_delayed_record_then_finds_it_kept() {
    let mut b = bench_with(&[]);
    b.store.refuse_changes(true);
    let q = qso(1);
    b.complete("A", q.clone());
    b.wait(RUN_MS);
    assert!(b.log().saving());
    let f = file(&[with(
        with(
            with(
                fields(&q),
                "app_wstxrust_contact_id",
                &q.app_wstxrust_contact_id,
            ),
            "lotw_qsl_rcvd",
            "Y",
        ),
        "lotw_qslrdate",
        "20261215",
    )]);
    b.ui.take();
    b.log().log_import(LogImport { file: f.clone() });
    b.wait(RUN_MS);
    assert!(
        b.ui.take().is_empty(),
        "it waits while the shack log is saving"
    );

    b.store.refuse_changes(false);
    b.until_answer();
    let answer = b.ui.take();
    assert_eq!(counts(&answer), (0, 1, 1));
    assert_eq!(b.kept(), [log_qso("A", &q)]);
    assert_eq!(b.records(), [lotw_confirmed(&q)]);
}

// Factor: queuedAtImport=queuedThenGivenUp
// Proves: TC-011-002-P
#[test]
fn log_import_waits_for_a_record_given_up_then_adds_the_file_record() {
    let mut b = bench_with(&[]);
    // Refused beyond the tries of the record, then taken again.
    b.store
        .refuse_changes_for(&b.passed.clone(), RETRY_MS + 20 * RUN_MS);
    let q = qso(1);
    b.complete("A", q.clone());
    b.wait(RUN_MS);
    let in_file = with(
        fields(&q),
        "app_wstxrust_contact_id",
        &q.app_wstxrust_contact_id,
    );
    let f = file(std::slice::from_ref(&in_file));
    let answer = b.import(&f);

    assert_eq!(b.log().given_up_qsos(), [log_qso("A", &q)]);
    assert!(b.kept().is_empty());
    assert_eq!(
        counts(&answer),
        (1, 0, 0),
        "judged against the records kept"
    );
    assert_eq!(
        b.records(),
        [added_record(&in_file, &q.app_wstxrust_contact_id)]
    );
}

// Factor: queuedAtImport=autoOnWhileWaiting
// Proves: TC-011-002-P
#[test]
fn auto_coming_on_while_the_import_waits_refuses_it() {
    let mut b = bench_with(&[]);
    b.store.refuse_changes(true);
    let q = qso(1);
    b.complete("A", q.clone());
    b.wait(RUN_MS);
    let f = file(&[fields(&qso(5))]);
    b.ui.take();
    b.log().log_import(LogImport { file: f.clone() });
    b.wait(RUN_MS);
    b.shack.0.borrow_mut().auto_on = vec![true];
    b.store.refuse_changes(false);
    b.until_answer();

    assert_eq!(b.ui.take(), refused(&f, ImportRefusalReason::AutoOn));
    assert_eq!(b.records(), [record_of(&q)], "nothing of the file kept");
}

// Factor: autoOnAtAStation=true
// Proves: TC-011-002-P
#[test]
fn log_import_while_auto_is_on_at_a_station_is_refused() {
    let mut b = bench_with(&[qso(1)]);
    b.shack.0.borrow_mut().auto_on = vec![false, true];
    b.store.forget_calls();
    let f = file(&[fields(&qso(5))]);
    let answer = b.import(&f);

    assert_eq!(answer, refused(&f, ImportRefusalReason::AutoOn));
    assert_eq!(b.records(), [record_of(&qso(1))]);
    assert!(b.store.calls().iter().all(|c| !c.is_change()));
}

// Proves: TC-011-002-N
#[test]
fn log_import_after_shack_ends_is_refused_at_once_whatever_else_applies() {
    let mut b = bench_with(&[qso(1)]);
    b.log().shack_ends();
    b.shack.0.borrow_mut().auto_on = vec![true];
    b.ui.take();
    let faulty = b"<call:6>DL1ABC <eor>".to_vec();
    b.log().log_import(LogImport {
        file: faulty.clone(),
    });
    assert_eq!(
        b.ui.take(),
        refused(&faulty, ImportRefusalReason::ShackClosing),
        "at once, in the call"
    );
    assert_eq!(b.records(), [record_of(&qso(1))]);
}

// Proves: TC-011-002-N
#[test]
fn log_import_after_shack_ends_is_refused_also_while_the_shack_log_saves() {
    let mut b = bench_with(&[]);
    b.store.refuse_changes(true);
    b.complete("A", qso(1));
    b.wait(RUN_MS);
    b.log().shack_ends();
    let f = file(&[fields(&qso(5))]);
    b.ui.take();
    b.log().log_import(LogImport { file: f.clone() });
    assert_eq!(b.ui.take(), refused(&f, ImportRefusalReason::ShackClosing));
}

// Proves: TC-011-002-E
#[test]
fn log_import_that_waits_when_shack_ends_comes_is_still_carried_out() {
    let mut b = bench_with(&[]);
    b.store.refuse_changes(true);
    b.complete("A", qso(1));
    b.wait(RUN_MS);
    let f = file(&[fields(&qso(5))]);
    b.ui.take();
    b.log().log_import(LogImport { file: f.clone() });
    b.wait(RUN_MS);
    b.log().shack_ends();
    b.store.refuse_changes(false);
    b.until_answer();
    assert_eq!(counts(&b.ui.take()), (1, 0, 0));
}

// Proves: TC-011-002-N
#[test]
fn auto_on_is_named_before_a_fault_of_the_file() {
    let mut b = bench_with(&[qso(1)]);
    b.shack.0.borrow_mut().auto_on = vec![true];
    let faulty = b"<call:6>DL1ABC <eor>".to_vec();
    assert_eq!(
        b.import(&faulty),
        refused(&faulty, ImportRefusalReason::AutoOn)
    );
}

// Proves: TC-011-002-N
#[test]
fn log_import_whose_change_the_store_refuses_beyond_the_tries_fails() {
    let mut b = bench_with(&[qso(1)]);
    b.store.refuse_changes(true);
    b.store.forget_refusals();
    let f = file(&[fields(&qso(5))]);
    b.ui.take();
    b.log().log_import(LogImport { file: f.clone() });
    b.until_tries_spent(|b| !b.ui.0.borrow().is_empty());

    assert_eq!(
        b.ui.take(),
        [UiItem::Failed(LogFailed {
            request: LogFileRequest::LogImport(LogImport { file: f }),
        })]
    );
    b.store.refuse_changes(false);
    b.restart();
    assert_eq!(b.records(), [record_of(&qso(1))]);
}

// Proves: TC-011-002-E
#[test]
fn log_import_is_kept_in_one_change_however_the_run_ends() {
    let first = qso(1);
    let confirmation = with(fields(&first), "lotw_qsl_rcvd", "Y");
    let f = file(&[confirmation, fields(&qso(5)), fields(&qso(6))]);
    // The ids of the added records are the shack log's own: they are compared without them.
    let without_new_ids = |rs: Vec<ShackLogRecord>| -> Vec<ShackLogRecord> {
        rs.into_iter()
            .enumerate()
            .map(|(i, r)| match i {
                0 => r,
                _ => ShackLogRecord {
                    app_wstxrust_contact_id: String::new(),
                    ..r
                },
            })
            .collect()
    };
    let whole = {
        let mut b = bench_with(std::slice::from_ref(&first));
        counts(&b.import(&f));
        without_new_ids(b.records())
    };
    for ending in [Ending::RunEnded, Ending::PowerLost] {
        let mut ended = 0;
        for k in 0.. {
            let mut b = bench_with(std::slice::from_ref(&first));
            let before = b.records();
            b.store.end_at_change(k, ending);
            let crashed = b.ending_during(|b| {
                b.import(&f);
            });
            if !crashed {
                break;
            }
            ended += 1;
            b.start();
            assert!(b.log().log_ready(), "{ending:?} in change {k}");
            let records = b.records();
            assert!(
                records == before || without_new_ids(records.clone()) == whole,
                "{ending:?} in change {k}: {records:?}"
            );
        }
        assert!(ended > 0, "the import is kept by a change of the store");
    }
}

// Proves: TC-011-002-E
#[test]
fn completed_qso_taken_while_the_import_is_made_is_kept_after_it() {
    let mut b = bench_with(&[qso(1)]);
    let new = fields(&qso(5));
    // Refused for passed time, which a `run` does not move: the change is still being made
    // after it, however often the shack log tries.
    b.store.refuse_changes_for(&b.passed.clone(), 5 * RUN_MS);
    b.ui.take();
    b.log().log_import(LogImport {
        file: file(std::slice::from_ref(&new)),
    });
    b.run();
    assert!(b.ui.0.borrow().is_empty(), "no answer while it is refused");
    if b.store.refusals() == 0 {
        panic!("inconclusive: the import's change was not tried by the first run");
    }
    let q = qso(2);
    b.complete("B", q.clone());
    b.until_answer();
    b.until(|log| !log.saving());

    assert_eq!(counts(&b.ui.take()), (1, 0, 0));
    let records = b.records();
    assert_eq!(records.len(), 3);
    assert_eq!(
        records[1],
        added_record(&new, &records[1].app_wstxrust_contact_id)
    );
    assert_eq!(records[2], record_of(&q), "kept after the import");
    assert_eq!(b.kept().last(), Some(&log_qso("B", &q)));
}

// ---------------------------------------------------------------------------------------------
// Presence.

/// The counts of a file of one record against a shack log of `kept`.
fn presence(kept: &CompletedQSO, in_file: Fields) -> (usize, usize, usize) {
    let mut b = bench_with(std::slice::from_ref(kept));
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

// ---------------------------------------------------------------------------------------------
// Confirmations.

// Proves: TC-011-002-E
#[test]
fn each_confirmation_is_taken_with_its_date_and_via() {
    let kept = qso(1);
    let mut b = bench_with(std::slice::from_ref(&kept));
    let in_file = [
        ("lotw_qsl_rcvd", "V"),
        ("lotw_qslrdate", "20261215"),
        ("qsl_rcvd", "Y"),
        ("qslrdate", "20261216"),
        ("qsl_rcvd_via", "B"),
        ("eqsl_qsl_rcvd", "Y"),
    ]
    .iter()
    .fold(fields(&kept), |f, (n, v)| with(f, n, v));
    let answer = b.import(&file(&[in_file]));

    assert_eq!(counts(&answer), (0, 1, 1));
    let mut expected = record_of(&kept);
    expected.lotw_qsl_rcvd = Some("V".into());
    expected.lotw_qslrdate = Some("20261215".into());
    expected.qsl_rcvd = Some("Y".into());
    expected.qslrdate = Some("20261216".into());
    expected.qsl_rcvd_via = Some("B".into());
    expected.eqsl_qsl_rcvd = Some("Y".into());
    assert_eq!(b.records(), [expected]);
}

// Proves: TC-011-002-N
#[test]
fn confirmation_is_never_taken_away_or_lowered() {
    let kept = qso(1);
    let mut b = bench_with(std::slice::from_ref(&kept));
    b.import(&file(&[with(
        with(fields(&kept), "lotw_qsl_rcvd", "Y"),
        "lotw_qslrdate",
        "20261215",
    )]));
    let confirmed = b.records();

    for (status, date) in [("N", "20261220"), ("R", "20261220"), ("V", "20261220")] {
        let lower = with(
            with(fields(&kept), "lotw_qsl_rcvd", status),
            "lotw_qslrdate",
            date,
        );
        let answer = b.import(&file(&[lower]));
        assert_eq!(counts(&answer), (0, 1, 0), "{status}");
        assert_eq!(b.records(), confirmed, "{status}");
    }
    let unconfirmed = with(fields(&kept), "qsl_rcvd", "N");
    assert_eq!(counts(&b.import(&file(&[unconfirmed]))), (0, 1, 0));
    assert_eq!(b.records(), confirmed);
}

// Proves: TC-011-002-E
#[test]
fn two_file_records_that_confirm_one_record_count_two() {
    let kept = qso(1);
    let mut b = bench_with(std::slice::from_ref(&kept));
    let lotw = with(fields(&kept), "lotw_qsl_rcvd", "Y");
    let card = with(fields(&kept), "qsl_rcvd", "Y");
    let answer = b.import(&file(&[lotw, card]));

    assert_eq!(counts(&answer), (0, 2, 2));
    let mut expected = record_of(&kept);
    expected.lotw_qsl_rcvd = Some("Y".into());
    expected.qsl_rcvd = Some("Y".into());
    assert_eq!(b.records(), [expected]);
}

// ---------------------------------------------------------------------------------------------
// The faults of a file.

fn good() -> Fields {
    fields(&qso(5))
}

fn text_file(records: &[&str]) -> Vec<u8> {
    let mut t = String::from("header\n<eoh>\n");
    for r in records {
        t.push_str(r);
        t.push('\n');
    }
    t.into_bytes()
}

fn record_text(f: &[(&'static str, String)]) -> String {
    let parts: Vec<String> = f.iter().map(|(n, v)| field(n, v)).collect();
    format!("{} <eor>", parts.join(" "))
}

// Proves: TC-011-002-N
#[test]
fn bytes_that_are_not_utf8_are_named_first_without_a_record() {
    let missing = record_text(&without(good(), "mode"));
    let mut bytes = text_file(&[&missing]);
    bytes.extend_from_slice(b"<call:6>DL1AB\xff <qso_date:8>20261214 <eor>\n");
    assert_eq!(
        fault(&bytes),
        ADIFault {
            code: ADIFaultKind::UnsupportedCharacter,
            record_index: None,
            field: None,
        }
    );
}

// Proves: TC-011-002-N
#[test]
fn file_that_cannot_be_read_as_adif_is_refused_whole() {
    let g = record_text(&good());
    let control = format!(
        "{} \u{1} <eor>",
        record_text(&good()).trim_end_matches(" <eor>")
    );
    assert_eq!(
        fault(&text_file(&[&g, &control])),
        fault_in(2, ADIFaultKind::UnsupportedCharacter, None),
        "a control character outside a value, in the second record"
    );

    let malformed: [(&str, Vec<u8>, usize, Option<&str>); 6] = [
        (
            "a broken tag",
            text_file(&[&g, &g.replacen("<call:", "<call", 1)]),
            2,
            None,
        ),
        (
            "the last record without <eor>",
            {
                let mut t = text_file(&[&g]);
                t.extend_from_slice(g.trim_end_matches("<eor>").as_bytes());
                t
            },
            2,
            None,
        ),
        (
            "no <eoh> in a file that has a header",
            format!("header\n{g}\n").into_bytes(),
            0,
            None,
        ),
        (
            "an <eoh> after the header",
            text_file(&[&g, "<eoh>", &g]),
            2,
            None,
        ),
        (
            "an <eor> without a field before it",
            text_file(&[&g, "<eor>"]),
            2,
            None,
        ),
        (
            "a field of ShackLogRecord twice",
            text_file(&[&record_text(
                &[good(), vec![("band", "20m".into())]].concat(),
            )]),
            1,
            Some("band"),
        ),
    ];
    for (what, bytes, record, field) in malformed {
        assert_eq!(
            fault(&bytes),
            fault_in(record, ADIFaultKind::Malformed, field),
            "{what}"
        );
    }

    let beyond = text_file(&[&g, "<call:6>DL1ABC <comment:50>short <eor>"]);
    assert_eq!(
        fault(&beyond),
        fault_in(2, ADIFaultKind::LengthMismatch, Some("comment")),
        "a length beyond the end of the file"
    );
}

// Proves: TC-011-002-E
#[test]
fn last_record_without_eor_that_also_lacks_a_required_field_is_malformed() {
    let g = record_text(&good());
    let lacking = record_text(&without(good(), "mode"));
    let last = lacking.trim_end_matches("<eor>");
    assert!(
        !last.contains("<mode:") && !last.contains("<eor>"),
        "the last record lacks mode and <eor>"
    );
    let mut bytes = text_file(&[&g]);
    bytes.extend_from_slice(last.as_bytes());
    assert_eq!(
        fault(&bytes),
        fault_in(2, ADIFaultKind::Malformed, None),
        "malformed, not missingRequiredField"
    );
}

/// A file of these records' texts after a header, with `between` standing in place of the line
/// break after `<eoh>` and after each `<eor>`.
fn file_with_between(records: &[&str], between: &[&str]) -> Vec<u8> {
    let mut t = format!("header\n<eoh>{}", between[0]);
    for (i, r) in records.iter().enumerate() {
        t.push_str(r);
        t.push_str(between[i + 1]);
    }
    t.into_bytes()
}

// Proves: TC-011-002-N
#[test]
fn text_other_than_white_space_after_an_end_tag_is_malformed_at_the_next_record() {
    let g = record_text(&good());
    let rows: [(&str, Vec<u8>, usize); 3] = [
        (
            "plain text right after <eoh>",
            file_with_between(&[&g, &g], &["\nstray\n", "\n", "\n"]),
            1,
        ),
        (
            "plain text after the last <eor> of two records",
            file_with_between(&[&g, &g], &["\n", "\n", "\nstray\n"]),
            3,
        ),
        (
            "a no-break space between two records",
            file_with_between(&[&g, &g], &["\n", "\n\u{a0}\n", "\n"]),
            2,
        ),
    ];
    for (what, bytes, record) in rows {
        assert_eq!(
            fault(&bytes),
            fault_in(record, ADIFaultKind::Malformed, None),
            "{what}"
        );
    }
}

// Proves: TC-011-002-N
#[test]
fn control_character_outside_a_value_is_unsupported_wherever_it_stands() {
    let g = record_text(&good());
    let unnamed_then = |rest: &str| format!("<app_other:1>x \u{1} {rest}");
    let rows: [(&str, Vec<u8>, usize); 4] = [
        (
            "right after <eoh>",
            file_with_between(&[&g, &g], &["\n\u{1}\n", "\n", "\n"]),
            1,
        ),
        (
            "after the last <eor> of two records",
            file_with_between(&[&g, &g], &["\n", "\n", "\n\u{1}\n"]),
            3,
        ),
        (
            "after the value of a field ShackLogRecord does not name",
            text_file(&[&g, &unnamed_then(&g)]),
            2,
        ),
        (
            "after other text that follows a value",
            text_file(&[&g, &g.replacen(" <", " x\u{1} <", 1)]),
            2,
        ),
    ];
    for (what, bytes, record) in rows {
        assert_eq!(
            fault(&bytes),
            fault_in(record, ADIFaultKind::UnsupportedCharacter, None),
            "{what}"
        );
    }
}

// Proves: TC-011-002-E
#[test]
fn text_after_a_field_the_record_does_not_name_is_left_out_with_it() {
    let g = good();
    for (what, after) in [("plain text", " stray "), ("a no-break space", "\u{a0} ")] {
        let bytes = text_file(&[&format!("<app_other:1>x{after}{}", record_text(&g))]);
        let records = taken(&bytes);
        assert_eq!(records.len(), 2, "{what}");
        assert_eq!(
            records[1],
            added_record(&g, &records[1].app_wstxrust_contact_id),
            "{what}"
        );
    }
}

// Proves: TC-011-002-N
#[test]
fn value_faults_are_named_with_their_record_and_field() {
    let long = "a".repeat(FIELD_MAX + 1);
    let rows: Vec<(&str, String, ADIFaultKind)> = vec![
        (
            "call",
            "<call:5>DL1ABC".into(),
            ADIFaultKind::LengthMismatch,
        ),
        (
            "comment",
            format!("{}\u{a0}", field("comment", "tnx")),
            ADIFaultKind::LengthMismatch,
        ),
        (
            "comment",
            field("comment", &long),
            ADIFaultKind::FieldTooLong,
        ),
        (
            "comment",
            field("comment", "Zürich"),
            ADIFaultKind::UnsupportedCharacter,
        ),
        (
            "comment",
            field("comment", "a\tb"),
            ADIFaultKind::UnsupportedCharacter,
        ),
        (
            "gridsquare",
            field("gridsquare", "JN4"),
            ADIFaultKind::InvalidValue,
        ),
    ];
    for (name, text, code) in rows {
        let r = format!(
            "{} {text} <eor>",
            record_text(&without(good(), name)).trim_end_matches(" <eor>")
        );
        let g = record_text(&good());
        assert_eq!(
            fault(&text_file(&[&g, &r])),
            fault_in(2, code, Some(name)),
            "{text:.40}"
        );
    }
}

// Proves: TC-011-002-N
#[test]
fn of_two_faults_of_one_value_the_first_in_the_order_is_named() {
    let long = "a".repeat(FIELD_MAX + 1);
    let long_with_e = format!("{}é", "a".repeat(FIELD_MAX));
    let rows: Vec<(&str, String, ADIFaultKind)> = vec![
        (
            "comment",
            format!("{}x", field("comment", &long)),
            ADIFaultKind::LengthMismatch,
        ),
        (
            "comment",
            field("comment", &long_with_e),
            ADIFaultKind::FieldTooLong,
        ),
        (
            "call",
            field("call", "DLé1ABC"),
            ADIFaultKind::UnsupportedCharacter,
        ),
    ];
    for (name, text, code) in rows {
        let r = format!(
            "{} {text} <eor>",
            record_text(&without(good(), name)).trim_end_matches(" <eor>")
        );
        assert_eq!(
            fault(&text_file(&[&r])),
            fault_in(1, code, Some(name)),
            "{text:.40}"
        );
    }
}

// Proves: TC-011-002-E
#[test]
fn value_of_exactly_field_characters_max_is_taken() {
    let r = with(good(), "comment", &"a".repeat(FIELD_MAX));
    let records = taken(&file(&[r]));
    assert_eq!(records[1].comment.as_deref().map(str::len), Some(FIELD_MAX));
}

// Proves: TC-011-002-N
#[test]
fn values_outside_the_limits_for_a_file_are_invalid() {
    let rows: [(&'static str, &str); 15] = [
        ("call", "DL1_ABC"),
        ("call", &"A".repeat(33)),
        ("gridsquare", "JN4"),
        ("gridsquare", "JN47A"),
        ("mode", "FT_8"),
        ("rst_sent", "-10 -10 -10 -10 -"),
        ("qso_date", "19291231"),
        ("qso_date", "20260230"),
        ("time_on", "2400"),
        ("time_on", "12301"),
        ("band", "21m"),
        ("freq", "0"),
        ("tx_pwr", "-5"),
        ("app_wstxrust_contact_id", "not-a-uuid"),
        ("prop_mode", "XYZ"),
    ];
    for (name, value) in rows {
        let r = with(good(), name, value);
        assert_eq!(
            fault(&file(&[r])),
            fault_in(1, ADIFaultKind::InvalidValue, Some(name)),
            "{name} {value}"
        );
    }
}

// Proves: TC-011-002-E
#[test]
fn values_at_the_limits_for_a_file_are_taken() {
    let rows: [(&'static str, &str); 10] = [
        ("call", &"A1/".repeat(10)),
        ("gridsquare", "JN"),
        ("gridsquare", "JN47ab12"),
        ("qso_date", "19300101"),
        ("time_on", "1201"),
        ("band", "20M"),
        ("prop_mode", "es"),
        ("freq", "14.074"),
        ("rst_sent", "-10 -10 -10 -10 "),
        ("mode", "ft-8"),
    ];
    for (name, value) in rows {
        let r = with(good(), name, value);
        let records = taken(&file(&[r]));
        assert_eq!(records.len(), 2, "{name} {value}");
    }
}

// Proves: TC-011-002-N
#[test]
fn first_missing_field_is_named_in_its_order() {
    let rows: [(&[&str], &str); 4] = [
        (&["call", "qso_date"], "call"),
        (&["qso_date", "time_on"], "qso_date"),
        (&["time_on", "mode"], "time_on"),
        (&["mode"], "mode"),
    ];
    for (missing, named) in rows {
        let r = missing.iter().fold(good(), |f, n| without(f, n));
        assert_eq!(
            fault(&file(&[r])),
            fault_in(1, ADIFaultKind::MissingRequiredField, Some(named)),
            "{missing:?}"
        );
    }
    let empty = with(good(), "call", "");
    assert_eq!(
        fault(&file(&[empty])),
        fault_in(1, ADIFaultKind::MissingRequiredField, Some("call")),
        "an empty value is an absent field"
    );
}

// Proves: TC-011-002-N
#[test]
fn faulty_field_is_named_before_a_missing_one_and_the_earlier_record_first() {
    let faulty_and_missing = with(without(good(), "mode"), "band", "21m");
    assert_eq!(
        fault(&file(&[faulty_and_missing])),
        fault_in(1, ADIFaultKind::InvalidValue, Some("band"))
    );
    let two_faulty = with(with(good(), "band", "21m"), "freq", "0");
    assert_eq!(
        fault(&file(&[two_faulty])),
        fault_in(1, ADIFaultKind::InvalidValue, Some("band")),
        "the first in the order of the file"
    );
    let earlier = without(good(), "mode");
    let later = with(good(), "call", "DL1_ABC");
    assert_eq!(
        fault(&file(&[earlier, later])),
        fault_in(1, ADIFaultKind::MissingRequiredField, Some("mode"))
    );
}

// Proves: TC-011-002-E
#[test]
fn file_is_read_in_its_forms() {
    let g = good();
    let expected_call = g[0].1.clone();
    let rest = record_text(&g[1..]);
    let forms: [(&str, Vec<u8>); 6] = [
        ("no header", format!("{}\n", record_text(&g)).into_bytes()),
        ("a byte order mark", {
            let mut t = vec![0xEF, 0xBB, 0xBF];
            t.extend(text_file(&[&record_text(&g)]));
            t
        }),
        (
            "tags in upper case with a type indicator",
            text_file(&[
                &format!("<CALL:{}:S>{expected_call} {rest}", expected_call.len())
                    .replace("<eor>", "<EOR>"),
            ]),
        ),
        (
            "fields the shack log does not name, the length in characters",
            text_file(&[&format!(
                "<my_city:6>Zürich <app_other:1>é <app_other:1>x {}",
                record_text(&g)
            )]),
        ),
        (
            "an empty value",
            text_file(&[&record_text(&with(g.clone(), "gridsquare", ""))]),
        ),
        (
            "white space and line breaks between fields",
            text_file(&[&record_text(&g).replace(' ', "\r\n\t ")]),
        ),
    ];
    for (what, bytes) in forms {
        let records = taken(&bytes);
        assert_eq!(records.len(), 2, "{what}");
        assert_eq!(
            records[1],
            added_record(&g, &records[1].app_wstxrust_contact_id),
            "{what}"
        );
    }
}
