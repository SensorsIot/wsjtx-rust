//! TC-011-002 'An ADIF file taken into the shack log' ('CL-010-18'): the callsign log each record of
//! the file goes to, by its 'station_callsign'. The base run stands in tc_011_002_log_import.rs.

mod support;

use std::fs;

use support::adif::*;
use support::import::{entry, expected, file, four_where, record, result_of};
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

/// The callsign of another callsign log, before SHACK_CALL in the order of the callsigns as text.
const OTHER: &str = "DL1XYZ";

/// The nth QSO of a file, which names this callsign.
fn named(n: usize, callsign: &str) -> String {
    record(n, &field("station_callsign", callsign))
}

/// The record of the nth QSO in the log of this callsign, its id emptied.
fn in_log(n: usize, callsign: &str) -> ShackLogRecord {
    expected(n, &[("station_callsign", callsign)])
}

/// A record of a log kept before the import: that of the nth QSO of the files, with an id.
fn before(n: usize, callsign: &str) -> ShackLogRecord {
    ShackLogRecord {
        app_wsjtrust_contact_id: uuid(n as u32),
        ..in_log(n, callsign)
    }
}

/// A shack log started with these logs.
fn started_with(logs: &[(&str, &[ShackLogRecord])]) -> Bench {
    let mut b = Bench::unstarted();
    for (callsign, records) in logs {
        b.put_log(callsign, records);
    }
    b.start();
    b
}

fn count(callsign: &str, added: usize, present: usize) -> CallsignLogCount {
    CallsignLogCount {
        callsign: callsign.into(),
        added,
        present,
    }
}

/// The records of the log of this callsign after a start with it, each id emptied that the test
/// did not give.
#[track_caller]
fn records_as(b: &mut Bench, callsign: &str) -> Vec<ShackLogRecord> {
    b.restart_as(callsign);
    let mut records = b.records();
    let given: Vec<String> = (0..10).map(uuid).collect();
    for r in &mut records {
        assert!(is_lower_case_uuid(&r.app_wsjtrust_contact_id));
        if !given.contains(&r.app_wsjtrust_contact_id) {
            r.app_wsjtrust_contact_id.clear();
        }
    }
    records
}

/// The reason and the counts of the one ImportRefused.
#[track_caller]
fn refused(answer: &[UiItem]) -> (ImportRefusalReason, Vec<CallsignLogCount>) {
    match answer {
        [UiItem::Refused(r)] => (r.reason.clone(), r.callsign_log_counts.clone()),
        other => panic!("one ImportRefused: {other:?}"),
    }
}

// Factor: callsignNamed=anotherCallsign
// Proves: TC-011-002-P
#[test]
fn record_of_another_callsign_is_added_to_its_log_though_the_present_one_has_the_qso() {
    let mut b = started_with(&[
        (SHACK_CALL, &[before(1, SHACK_CALL)]),
        (OTHER, &[before(2, OTHER)]),
    ]);
    let answer = b.import(file(&[named(1, OTHER), named(2, OTHER)]).as_bytes());

    let result = result_of(&answer, 2);
    assert_eq!(result.callsign_log_counts, [count(OTHER, 1, 1)]);
    assert_eq!(b.records(), [before(1, SHACK_CALL)]);
    let others = [before(2, OTHER), in_log(1, OTHER)];
    assert_eq!(records_as(&mut b, OTHER), others);
}

// Factor: callsignNamed=noneNamed
// Proves: TC-011-002-P
#[test]
fn record_that_names_no_callsign_goes_into_the_present_log_with_its_callsign() {
    let mut b = started_with(&[(SHACK_CALL, &[before(1, SHACK_CALL)])]);
    let answer = b.import(file(&[record(1, ""), record(2, "")]).as_bytes());

    let result = result_of(&answer, 2);
    assert_eq!(result.callsign_log_counts, [count(SHACK_CALL, 1, 1)]);
    let own = [before(1, SHACK_CALL), in_log(2, SHACK_CALL)];
    assert_eq!(records_as(&mut b, SHACK_CALL), own);
    let read = b.log().log_file_read();
    assert_eq!(read, Some(LogFileRead::RecordsRead), "read by a new start");
}

// Factor: callsignNamed=noneNamed, faultyField=valueLeftOut, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn record_whose_own_callsign_is_left_out_as_faulty_names_none() {
    let mut b = started_with(&[]);
    let answer = b.import(file(&[named(1, "HB9 BLA")]).as_bytes());

    let result = result_of(&answer, 1);
    let fault = entry(1, ADIFaultKind::InvalidValue, "station_callsign", None);
    assert_eq!(result.faults, [fault]);
    assert_eq!(result.callsign_log_counts, [count(SHACK_CALL, 1, 0)]);
    assert_eq!(records_as(&mut b, SHACK_CALL), [in_log(1, SHACK_CALL)]);
}

// Factor: callsignNamed=anotherCallsign, faultyField=valueLeftOut, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn of_two_own_callsigns_the_first_with_a_reading_names_the_log() {
    let repeated = ADIFaultKind::RepeatedField;
    for (first, second, log, fault) in [
        (SHACK_CALL, OTHER, SHACK_CALL, Some(repeated)),
        (OTHER, SHACK_CALL, OTHER, Some(repeated)),
        ("DL1 XYZ", OTHER, OTHER, Some(ADIFaultKind::InvalidValue)),
        (OTHER, OTHER, OTHER, None),
    ] {
        let mut b = started_with(&[]);
        let two = [first, second].map(|c| field("station_callsign", c));
        let answer = b.import(file(&[record(1, &two.join(" "))]).as_bytes());

        let result = result_of(&answer, 1);
        let fault = fault.map(|f| entry(1, f, "station_callsign", None));
        assert_eq!(result.faults, Vec::from_iter(fault), "{first}, {second}");
        assert_eq!(result.callsign_log_counts, [count(log, 1, 0)]);
        assert_eq!(records_as(&mut b, log), [in_log(1, log)]);
    }
}

// Factor: callsignNamed=anotherCallsign, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn callsign_in_small_letters_names_the_same_log() {
    let mut b = started_with(&[(OTHER, &[before(1, OTHER)])]);
    let answer = b.import(file(&[named(1, "dl1xyz"), named(2, "dl1xyz")]).as_bytes());

    let result = result_of(&answer, 2);
    assert_eq!(result.callsign_log_counts, [count(OTHER, 1, 1)]);
    let others = [before(1, OTHER), in_log(2, "dl1xyz")];
    assert_eq!(records_as(&mut b, OTHER), others);
}

// Factor: callsignNamed=anotherCallsign, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn callsign_without_a_log_file_gets_one_and_the_counts_stand_in_the_order_of_the_callsigns() {
    let mut b = started_with(&[]);
    let addition = "HB9BLA/P";
    let records = [named(1, addition), named(2, SHACK_CALL), named(3, OTHER)];
    let answer = b.import(file(&records).as_bytes());

    let counts = [OTHER, SHACK_CALL, addition].map(|c| count(c, 1, 0));
    assert_eq!(result_of(&answer, 3).callsign_log_counts, counts);
    assert!(b.folder.join("wsjt-rust-shacklog-DL1XYZ.adi").is_file());
    for (n, callsign) in [(1, addition), (2, SHACK_CALL), (3, OTHER)] {
        assert_eq!(records_as(&mut b, callsign), [in_log(n, callsign)]);
    }
}

// Factor: callsignNamed=anotherCallsign, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn id_of_a_record_of_the_present_log_makes_none_of_another_log_present() {
    let mut b = started_with(&[(SHACK_CALL, &[before(1, SHACK_CALL)])]);
    let own = field("station_callsign", OTHER);
    let id = field("app_wsjtrust_contact_id", &uuid(1));
    let answer = b.import(file(&[record(1, &format!("{own} {id}"))]).as_bytes());

    let result = result_of(&answer, 1);
    assert_eq!(result.callsign_log_counts, [count(OTHER, 1, 0)]);
    assert_eq!(records_as(&mut b, OTHER), [before(1, OTHER)]);
}

/// Both logs have the QSO: the confirmation is that of the callsign the record names.
// Factor: callsignNamed=anotherCallsign
// Proves: TC-011-002-E
#[test]
fn confirmation_goes_to_the_record_in_the_log_of_the_callsign_it_names_alone() {
    let mut b = started_with(&[
        (SHACK_CALL, &[before(1, SHACK_CALL)]),
        (OTHER, &[before(1, OTHER)]),
    ]);
    let confirmation = [
        field("station_callsign", OTHER),
        field("lotw_qsl_rcvd", "Y"),
        field("lotw_qslrdate", "20261217"),
    ];
    let answer = b.import(file(&[record(1, &confirmation.join(" "))]).as_bytes());

    let result = result_of(&answer, 1);
    assert_eq!(result.callsign_log_counts, [count(OTHER, 0, 1)]);
    assert_eq!(result.confirmed, 1);
    let confirmed = ShackLogRecord {
        lotw_qsl_rcvd: Some("Y".into()),
        lotw_qslrdate: Some("20261217".into()),
        ..before(1, OTHER)
    };
    assert_eq!(records_as(&mut b, OTHER), [confirmed]);
    assert_eq!(records_as(&mut b, SHACK_CALL), [before(1, SHACK_CALL)]);
}

/// The settings hold another callsign, or none, before the shack has ended for it ('CL-010-37').
// Factor: callsignNamed=noneNamed, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn record_that_names_no_callsign_goes_into_the_log_of_the_run_once_the_settings_hold_another() {
    for now in [OTHER, ""] {
        let mut b = started_with(&[]);
        b.set_callsign(now);
        let answer = b.import(file(&[record(1, "")]).as_bytes());

        let result = result_of(&answer, 1);
        assert_eq!(result.callsign_log_counts, [count(SHACK_CALL, 1, 0)]);
        assert_eq!(records_as(&mut b, SHACK_CALL), [in_log(1, SHACK_CALL)]);
    }
}

// Factor: callsignNamed=noneNamed, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn without_a_present_log_a_record_that_names_no_callsign_refuses_the_file() {
    let unnamed = [record(2, ""), named(2, "HB9 BLA")];
    for second in unnamed {
        let mut b = Bench::unstarted();
        b.set_callsign("");
        b.start();
        // It would be a write error, too.
        b.store.answers(StoreAnswer::Failed);
        let writes = b.store.writes();
        let answer = b.import(file(&[named(1, OTHER), second]).as_bytes());
        let refusal = (ImportRefusalReason::NoCallsign, Vec::new());
        assert_eq!(refused(&answer), refusal);
        assert_eq!(b.store.writes(), writes, "nothing is written");

        b.store.answers(StoreAnswer::Product);
        let result = result_of(&b.import(file(&[named(1, OTHER)]).as_bytes()), 1);
        assert_eq!(result.callsign_log_counts, [count(OTHER, 1, 0)]);
        assert_eq!(records_as(&mut b, OTHER), [in_log(1, OTHER)]);
    }
}

// Factor: callsignNamed=noneNamed, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn auto_on_a_file_cut_off_and_a_qso_unreadable_are_named_before_no_callsign() {
    let without_mode = format!("{} <eor>\n", four_where(2, "mode", ""));
    let fault = entry(2, ADIFaultKind::MissingRequiredField, "mode", None);
    let unnamed = file(&[record(1, "")]);
    for (text, auto_on, reason) in [
        (unnamed.clone(), true, ImportRefusalReason::AutoOn),
        (
            unnamed.clone() + &four_where(2, "", ""),
            false,
            ImportRefusalReason::CutOff,
        ),
        (
            unnamed + &without_mode,
            false,
            ImportRefusalReason::QsoUnreadable(fault),
        ),
    ] {
        let mut b = Bench::unstarted();
        b.set_callsign("");
        b.start();
        b.shack.0.borrow_mut().auto_on = vec![auto_on];
        let answer = b.import(text.as_bytes());
        assert_eq!(refused(&answer), (reason, Vec::new()));
    }
}

// Factor: callsignNamed=anotherCallsign, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn write_error_at_the_second_log_keeps_the_first_and_the_same_import_adds_nothing_twice() {
    let mut b = started_with(&[]);
    let own = of_callsign(SHACK_CALL);
    let f = file(&[named(1, SHACK_CALL), named(2, OTHER), record(3, "")]);
    b.store.answers_at(&own, StoreAnswer::NotWritten);
    let answer = b.import(f.as_bytes());
    let refusal = (ImportRefusalReason::WriteError, vec![count(OTHER, 1, 0)]);
    assert_eq!(refused(&answer), refusal);
    assert!(b.records().is_empty(), "nothing of it in the second log");

    b.store.answers_at(&own, StoreAnswer::Product);
    let result = result_of(&b.import(f.as_bytes()), 3);
    let counts = [count(OTHER, 0, 1), count(SHACK_CALL, 2, 0)];
    assert_eq!(result.callsign_log_counts, counts);
    assert_eq!(records_as(&mut b, OTHER), [in_log(2, OTHER)]);
    let own = [in_log(1, SHACK_CALL), in_log(3, SHACK_CALL)];
    assert_eq!(records_as(&mut b, SHACK_CALL), own);
}

// Factor: callsignNamed=anotherCallsign, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn record_for_a_damaged_log_meets_a_write_error_there_and_leaves_its_file() {
    let mut b = Bench::unstarted();
    fs::write(b.file_of(OTHER), "no log file").expect("a file of the test");
    b.start();
    let before_it = "AA1A";
    let records = [named(1, SHACK_CALL), named(2, OTHER), named(3, before_it)];
    let answer = b.import(file(&records).as_bytes());

    let counts = vec![count(before_it, 1, 0)];
    assert_eq!(refused(&answer), (ImportRefusalReason::WriteError, counts));
    assert!(b.records().is_empty(), "the log after it is not written");
    assert_eq!(fs::read(b.file_of(OTHER)).unwrap(), b"no log file");
    assert_eq!(records_as(&mut b, before_it), [in_log(3, before_it)]);
}
