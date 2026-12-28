//! TC-011-005 'The shack log kept whole, read and exported' ('CL-010-23', 'CL-010-38'): what the
//! shack log finds at its start or takes in, and what its files hold then.

#![cfg(windows)]

mod support;

use std::fs;

use support::adif::*;
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

/// The callsign of the other callsign log, behind SHACK_CALL as text.
const OTHER: &str = "K1XYZ";
const ASIDE: &str = "wsjt-rust-shacklog.aside-1.adi";

/// The record of the nth QSO, worked under this callsign.
fn worked(callsign: &str, n: u32) -> ShackLogRecord {
    record_of(&qso_as(callsign, n))
}

/// The file of this callsign, with two records, ends within the second one.
fn put_damaged(b: &Bench, callsign: &str) {
    b.put_log(callsign, &[worked(callsign, 1), worked(callsign, 2)]);
    let mut content = fs::read(b.file_of(callsign)).expect("a file of the test");
    content.truncate(content.len() - 20);
    fs::write(b.file_of(callsign), content).expect("a file of the test");
}

/// A damaged log is never overwritten by an empty one: the program does not start with it and names
/// the file, so that the operator can still save his QSOs out of it.
// Proves: TC-011-005
#[test]
fn damaged_file_of_the_present_callsign_log_ends_the_start_and_is_left() {
    let mut b = Bench::unstarted();
    put_damaged(&b, SHACK_CALL);
    let files = b.folder.files();
    b.start();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::ReadError));
    let file = b.log_file();
    assert_eq!(b.log().unusable_log_file(), Some(file.as_path()));
    b.stop();
    assert_eq!(b.folder.files(), files, "left byte for byte");
}

/// A damaged log of another of his callsigns keeps the operator from no QSO, and nothing writes over
/// it, so that its QSOs can still be saved.
// Proves: TC-011-005
#[test]
fn damaged_file_of_another_callsign_log_is_named_and_left_also_by_an_import() {
    let mut b = Bench::unstarted();
    put_damaged(&b, OTHER);
    b.put_log(SHACK_CALL, &[worked(SHACK_CALL, 3)]);
    let files = b.folder.files();
    b.start();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), [worked(SHACK_CALL, 3)]);
    let file = b.file_of(OTHER);
    assert_eq!(b.log().unreadable_callsign_logs(), [file]);

    let import = format!("<eoh>\n{}", record_line(&worked(OTHER, 4)));
    let answer = b.import(import.as_bytes());
    let [UiItem::Refused(refused)] = answer.as_slice() else {
        panic!("one ImportRefused: {answer:?}");
    };
    assert_eq!(refused.reason, ImportRefusalReason::WriteError);
    b.stop();
    assert_eq!(b.folder.files(), files, "left byte for byte");
}

/// The operator can move his log to another PC by its export and get every QSO back, with every
/// value and confirmation it had.
// Proves: TC-011-005
#[test]
fn export_taken_by_an_empty_log_gives_the_same_records_in_the_same_order() {
    // One record has every field, each confirmation among them, one has letters beyond ASCII and an
    // end tag in its values.
    let mut whole = worked(SHACK_CALL, 5);
    for (name, value) in OTHER_FIELDS {
        set_field(&mut whole, name, value);
    }
    let mut letters = worked(SHACK_CALL, 2);
    letters.name = Some("Zoë Müßli".into());
    letters.comment = Some(" 日本 <eor> <call:5>K1ABC, 5 € ".into());
    letters.eqsl_qsl_rcvd = Some("Y".into());
    let records = [whole, letters, worked(SHACK_CALL, 9)];
    let mut b = Bench::unstarted();
    b.put_log(SHACK_CALL, &records);
    b.start();
    let export = b.export_text();

    let mut b = Bench::started();
    let answer = b.import(export.as_bytes());
    let [UiItem::Result(result)] = answer.as_slice() else {
        panic!("one ImportResult: {answer:?}");
    };
    assert_eq!((result.added, result.present), (records.len(), 0));
    assert_eq!(result.faults, []);
    for run in ["this run", "the next"] {
        assert_eq!(b.records(), records, "{run}");
        b.restart();
    }
}

/// When the log of an older version is split up by callsign and that fails halfway, the next start
/// ends it, and the operator neither loses a QSO nor gets one twice.
// Proves: TC-011-005
#[test]
fn taking_over_that_failed_at_the_second_log_takes_each_record_once_at_the_next_start() {
    let mut b = Bench::unstarted();
    let unnamed = ShackLogRecord {
        station_callsign: None,
        ..worked(SHACK_CALL, 3)
    };
    let mixed = [
        worked(SHACK_CALL, 1),
        worked(OTHER, 2),
        unnamed,
        worked(SHACK_CALL, 4),
        worked(OTHER, 5),
    ];
    let text = kept_text(&mixed);
    fs::write(b.file_without_callsign(), &text).expect("a file of the test");
    b.put_log(OTHER, &[worked(OTHER, 9)]);
    // The write of the second callsign log fails once the first one is written.
    let held = open_in_another_program(&b.file_of(OTHER));
    b.start();
    b.wait(FILE_WAIT_MS);

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::ReadError));
    let failed_at = b.file_of(OTHER);
    assert_eq!(b.log().unusable_log_file(), Some(failed_at.as_path()));
    let first = fs::read_to_string(b.log_file()).unwrap_or_default();
    assert_eq!(
        first.matches("<eor>").count(),
        3,
        "inconclusive: the first log is not written before the second fails: {first}"
    );
    let stays = fs::read_to_string(b.file_without_callsign());
    assert_eq!(stays.expect("the file stays"), text);
    assert!(!b.folder.join(ASIDE).exists());

    drop(held);
    b.restart();
    let own = [1, 3, 4].map(|n| worked(SHACK_CALL, n));
    let others = [9, 2, 5].map(|n| worked(OTHER, n));
    for start in ["the next start", "the one after it"] {
        assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
        assert_eq!(b.records(), own, "{start}");
        b.restart_as(OTHER);
        assert_eq!(b.records(), others, "{start}");
        b.restart_as(SHACK_CALL);
    }
    let aside = fs::read_to_string(b.folder.join(ASIDE));
    assert_eq!(aside.expect("kept aside"), text, "whole");
    assert_eq!(b.folder.files().len(), 3, "both logs and the file aside");
}

/// When the log of an older version is split up by callsign and the log of one callsign is damaged,
/// the QSOs of that callsign wait until it is repaired, so that none is lost and none comes twice.
// Proves: TC-011-005
#[test]
fn records_of_a_log_that_cannot_be_read_wait_and_are_taken_once_when_it_can_be() {
    const THIRD: &str = "DL1XYZ";
    let mut b = Bench::unstarted();
    let unnamed = ShackLogRecord {
        station_callsign: None,
        ..worked(SHACK_CALL, 6)
    };
    let mixed = [
        worked(SHACK_CALL, 3),
        worked(OTHER, 4),
        worked(THIRD, 5),
        unnamed,
        worked(OTHER, 7),
    ];
    let text = kept_text(&mixed);
    fs::write(b.file_without_callsign(), &text).expect("a file of the test");
    put_damaged(&b, OTHER);
    let damaged = fs::read(b.file_of(OTHER)).expect("a file of the test");
    let own = [3, 6].map(|n| worked(SHACK_CALL, n));
    b.start();

    // The second start finds the file of the waiting records and still cannot read their log.
    for start in ["the first start", "the second"] {
        assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
        assert_eq!(b.records(), own, "the other QSOs, once, {start}");
        let aside = fs::read_to_string(b.folder.join(ASIDE));
        assert_eq!(aside.expect("kept aside"), text, "unchanged, {start}");
        let waiting = fs::read_to_string(b.file_without_callsign());
        let waiting = waiting.expect("the file of the QSOs that wait");
        let (_, waiting) = waiting.split_once("<eoh>\n").expect("a header");
        let expected = [4, 7].map(|n| record_line(&worked(OTHER, n))).concat();
        assert_eq!(waiting, expected, "the QSOs that wait, {start}");
        let left = fs::read(b.file_of(OTHER)).expect("the damaged file");
        assert_eq!(left, damaged, "left as it is, {start}");
        b.restart();
    }

    b.put_log(OTHER, &[worked(OTHER, 9)]);
    b.restart();
    let others = [9, 4, 7].map(|n| worked(OTHER, n));
    for start in ["the start that can read it", "the one after it"] {
        assert!(b.log().unreadable_callsign_logs().is_empty(), "{start}");
        assert_eq!(b.records(), own, "{start}");
        assert!(!b.file_without_callsign().exists(), "none waits, {start}");
        b.restart_as(OTHER);
        assert_eq!(b.records(), others, "each that waited once, {start}");
        b.restart_as(THIRD);
        assert_eq!(b.records(), [worked(THIRD, 5)], "{start}");
        b.restart_as(SHACK_CALL);
    }
}

/// A power cut while a QSO is being logged cannot destroy the log, since the new log is written
/// beside the old one, which stays whole until the new one takes its place.
// Proves: TC-011-005
#[test]
fn log_file_from_before_a_qso_keeps_its_whole_content_when_the_qso_is_kept() {
    let mut b = Bench::keeping(&[qso(1)]);
    let before = fs::read(b.log_file()).expect("the log file");
    // A second name of the same file on the disk: what is written into that file shows here.
    let same_file = b.folder.join("before.txt");
    fs::hard_link(b.log_file(), &same_file)
        .unwrap_or_else(|e| panic!("inconclusive: the disk gives no second name of a file: {e}"));
    b.complete("A", qso(2));

    let after = fs::read(&same_file).expect("the file from before");
    assert_eq!(
        String::from_utf8_lossy(&after),
        String::from_utf8_lossy(&before),
        "nothing is written into the existing log file"
    );
    b.restart();
    let expected = [1, 2].map(|n| record_of(&qso(n)));
    assert_eq!(b.records(), expected, "the QSO is kept");
}
