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

/// One record has every field, each confirmation among them, one has letters beyond ASCII and an
/// end tag in its values.
// Proves: TC-011-005
#[test]
fn export_taken_by_an_empty_log_gives_the_same_records_in_the_same_order() {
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

/// Another program has the file of the second callsign log open during the first start, so that its
/// write fails once the first callsign log is written.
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
    let text = kept_text(Some(PRESENT_FORM), "", &mixed);
    fs::write(b.file_without_callsign(), &text).expect("a file of the test");
    b.put_log(OTHER, &[worked(OTHER, 9)]);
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
