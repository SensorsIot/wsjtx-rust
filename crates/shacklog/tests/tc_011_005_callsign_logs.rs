//! TC-011-005 'The shack log kept whole, read and exported': a log for each callsign of the shack
//! ('CL-010-37') and the files of the other callsigns at the start ('CL-010-23').

mod support;

use std::fs;

use support::adif::*;
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

/// The callsign of the other callsign log.
const OTHER: &str = "DL1XYZ";

/// The record of the nth QSO, worked under this callsign.
fn worked(callsign: &str, n: u32) -> ShackLogRecord {
    record_of(&qso_as(callsign, n))
}

/// The first run under SHACK_CALL, which keeps `qso(1)`; the log of OTHER with its QSO 9 beside it.
fn first_run() -> Bench {
    let mut b = Bench::unstarted();
    b.put_log(OTHER, &[worked(OTHER, 9)]);
    b.start();
    b.complete("A", qso(1));
    b
}

/// The records given and the export are these.
#[track_caller]
fn assert_present(b: &mut Bench, records: &[ShackLogRecord]) {
    assert_eq!(b.records(), records);
    let at = b.clock.0.get();
    assert_eq!(b.export_text(), export_text(&created(at), records));
}

// Factor: callsignAtNextStart=another
// Proves: TC-011-005-P
#[test]
fn another_callsign_gives_its_own_log_and_leaves_that_of_the_first() {
    let mut b = first_run();
    let first = fs::read(b.log_file()).expect("the log of the first callsign");
    b.restart_as(OTHER);

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_present(&mut b, &[worked(OTHER, 9)]);
    b.complete("A", qso_as(OTHER, 2));
    assert_present(&mut b, &[worked(OTHER, 9), worked(OTHER, 2)]);
    assert_eq!(fs::read(b.log_file()).unwrap(), first, "as it was");
}

// Factor: callsignAtNextStart=withAddition
// Proves: TC-011-005-P
#[test]
fn callsign_with_an_addition_is_another_one_without_a_file() {
    let mut b = first_run();
    let first = fs::read(b.log_file()).expect("the log of the first callsign");
    b.restart_as("HB9BLA/P");

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::NoLogFile));
    assert_present(&mut b, &[]);
    assert!(b.folder.join("wsjt-rust-shacklog-HB9BLA_P.adi").is_file());
    b.complete("A", qso_as("HB9BLA/P", 2));
    b.restart();
    assert_present(&mut b, &[worked("HB9BLA/P", 2)]);
    assert_eq!(fs::read(b.log_file()).unwrap(), first, "as it was");
}

// Factor: callsignAtNextStart=backToFirst
// Proves: TC-011-005-P
#[test]
fn first_callsign_again_goes_on_with_its_log() {
    let mut b = first_run();
    b.restart_as(OTHER);
    b.complete("A", qso_as(OTHER, 2));
    b.restart_as(SHACK_CALL);

    assert_present(&mut b, &[record_of(&qso(1))]);
    b.complete("A", qso(3));
    assert_present(&mut b, &[record_of(&qso(1)), record_of(&qso(3))]);
}

// Factor: callsignAtNextStart=withAddition
// Proves: TC-011-005-E
#[test]
fn addition_before_and_behind_the_callsign_make_three_logs() {
    let callsigns = [SHACK_CALL, "HB9BLA/P", "DL/HB9BLA"];
    let mut b = Bench::unstarted();
    for (n, callsign) in (1..).zip(callsigns) {
        b.restart_as(callsign);
        assert!(b.records().is_empty(), "{callsign}");
        b.complete("A", qso_as(callsign, n));
    }
    for (n, callsign) in (1..).zip(callsigns) {
        b.restart_as(callsign);
        assert_eq!(b.records(), [worked(callsign, n)], "{callsign}");
    }
}

/// Letter case makes no other callsign, neither in the file's name nor in its records.
// Proves: TC-011-005-E
#[test]
fn name_and_records_in_small_letters_are_of_the_same_callsign() {
    let mut b = Bench::unstarted();
    b.put_log(OTHER, &[worked(OTHER, 9)]);
    let record = worked("hb9bla", 1);
    let text = kept_text(Some(PRESENT_FORM), "", std::slice::from_ref(&record));
    fs::write(b.folder.join("WSJT-RUST-Shacklog-hb9bla.ADI"), text).expect("a file of the test");
    b.start();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), [record]);
}

/// The run without a present callsign log: no value of another log shows in it.
// Factor: keptAtStart=noLogFile
// Proves: TC-011-005-E
#[test]
fn start_without_a_callsign_has_no_log_and_refuses_the_cabrillo_file() {
    let selected = contest("WSJT-RUST-TEST", None);
    let mut b = first_run();
    b.select(Some((selected.clone(), T0)));
    b.serial_sent(6);
    let files = b.folder.files();
    b.restart_as("");

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::NoLogFile));
    assert_eq!(b.log().unusable_log_file(), None);
    assert_eq!(b.log().next_contest_serial(), 1);
    assert_present(&mut b, &[]);
    let request = ExportCabrillo {
        contest_id: selected.id,
    };
    b.log().export_cabrillo(request);
    assert!(matches!(
        b.ui.take().as_slice(),
        [UiItem::CabrilloRefused(_)]
    ));
    assert_eq!(b.folder.files(), files, "no file is written");
}

// Factor: otherFilesAtStart=otherDamaged
// Proves: TC-011-005-P
#[test]
fn damaged_log_of_another_callsign_ends_nothing_and_is_named_and_left() {
    let good = kept_text(Some(PRESENT_FORM), "", &[worked(OTHER, 9)]);
    for (what, content) in [
        ("cut in a record", good[..good.len() - 20].to_string()),
        (
            "a record of another callsign than the file's",
            kept_text(Some(PRESENT_FORM), "", &[worked("K1ABC", 9)]),
        ),
        (
            "a record of the present callsign",
            kept_text(Some(PRESENT_FORM), "", &[worked(SHACK_CALL, 9)]),
        ),
    ] {
        let mut b = first_run();
        b.stop();
        fs::write(b.file_of(OTHER), &content).expect("a file of the test");
        b.start();

        let read = b.log().log_file_read();
        assert_eq!(read, Some(LogFileRead::RecordsRead), "{what}");
        assert_eq!(b.log().unusable_log_file(), None, "{what}");
        let file = b.file_of(OTHER);
        let unreadable = b.log().unreadable_callsign_logs();
        assert_eq!(unreadable, std::slice::from_ref(&file), "{what}");
        assert_present(&mut b, &[record_of(&qso(1))]);
        b.complete("A", qso(2));
        assert_eq!(b.records().len(), 2, "{what}: the shack logs on");
        assert_eq!(fs::read(file).unwrap(), content.as_bytes(), "{what}: left");
    }
}

// Factor: otherFilesAtStart=otherDamaged
// Proves: TC-011-005-E
#[test]
fn log_of_another_callsign_locked_longer_than_the_wait_is_named_at_its_end() {
    for (locked_ms, unreadable) in [(FILE_WAIT_MS - 1, false), (FILE_WAIT_MS, true)] {
        let mut b = first_run();
        b.stop();
        b.store.answers_at(&of_callsign(OTHER), StoreAnswer::Locked);
        b.start();
        b.wait(FILE_WAIT_MS - 1);
        assert_eq!(b.log().log_file_read(), None, "it waits");
        b.wait(locked_ms - (FILE_WAIT_MS - 1));
        b.store
            .answers_at(&of_callsign(OTHER), StoreAnswer::Product);
        b.run();

        assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
        assert_eq!(b.records(), [record_of(&qso(1))]);
        let expected = Vec::from_iter(unreadable.then(|| b.file_of(OTHER)));
        assert_eq!(b.log().unreadable_callsign_logs(), expected);
    }
}

// Factor: otherFilesAtStart=otherDamaged
// Proves: TC-011-005-E
#[test]
fn several_damaged_logs_are_named_in_the_order_of_their_paths() {
    let mut b = first_run();
    b.stop();
    for callsign in ["W1AW", OTHER, "K1ABC"] {
        fs::write(b.file_of(callsign), "no log file").expect("a file of the test");
    }
    b.start();
    let expected = [OTHER, "K1ABC", "W1AW"].map(|c| b.file_of(c));
    assert_eq!(b.log().unreadable_callsign_logs(), expected);
}

/// A copy, a file kept aside and a file of any other name are none of the shack log's, whatever
/// they hold.
// Proves: TC-011-005-N
#[test]
fn files_of_other_names_are_not_read_and_left() {
    let mut b = first_run();
    b.stop();
    let names = [
        "wsjt-rust-shacklog-HB9BLA.form-2-1.adi",
        "wsjt-rust-shacklog-K1ABC.form-1-2.adi",
        "wsjt-rust-shacklog.aside-1.adi",
        "wsjt-rust-shacklog-K1ABC.adi.bak",
        "wsjt-rust-shacklog-K1 ABC.adi",
        "wsjt-rust-shacklog-.adi",
        "my-wsjt-rust-shacklog-K1ABC.adi",
    ];
    for name in names {
        fs::write(b.folder.join(name), "no log file").expect("a file of the test");
    }
    b.start();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert!(b.log().unreadable_callsign_logs().is_empty());
    assert_present(&mut b, &[record_of(&qso(1))]);
    b.complete("A", qso(2));
    for name in names {
        assert_eq!(fs::read(b.folder.join(name)).unwrap(), b"no log file");
    }
}
