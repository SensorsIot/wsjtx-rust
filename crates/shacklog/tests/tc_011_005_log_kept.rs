//! TC-011-005 'The shack log kept whole, read and exported' ('CL-010-23'); the runs with another
//! callsign or with a log file without one stand in tc_011_005_callsign_logs.rs and
//! tc_011_005_taken_over.rs.
//!
//! Base run: logUse readByRanking, keptAtStart present, fileLocked never, gridKnown true,
//! callsignAtNextStart same, otherFilesAtStart otherCallsignLog: two records kept in one run are,
//! after a restart, read whole and in their order, with the log of another callsign beside them.

mod support;

use std::fs;

use support::adif::*;
use support::folder::TestFolder;
use support::import::{result_of, windows_1252, OTHER_FIELDS};
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

/// The contest of the tests, its QSOs logged with its id ('CL-085-02').
const TEST_CONTEST: &str = "WSJT-RUST-TEST";

/// At the next start the shack has no contest selected, so that only what the shack log kept
/// tells the contests' selections ('CL-010-21').
fn no_selection_at_the_next_start(b: &Bench) {
    let mut settings = b.settings.0.borrow_mut();
    settings.selected_contest = None;
    settings.contest_selected_at = None;
}

/// The answer to an ExportCabrillo of the contest of the tests, in its call: the text of its
/// file, none when it is refused since the contest was never selected.
#[track_caller]
fn cabrillo(b: &mut Bench) -> Option<String> {
    b.ui.take();
    b.log().export_cabrillo(ExportCabrillo {
        contest_id: TEST_CONTEST.into(),
    });
    match b.ui.take().as_slice() {
        [UiItem::Cabrillo(file)] => Some(file.text.clone()),
        [UiItem::CabrilloRefused(_)] => None,
        other => panic!("one answer to ExportCabrillo: {other:?}"),
    }
}

/// The QSO line of a contest QSO of `contest_qso` on 20m ('CL-010-21': freq 14.075500 MHz in
/// whole kHz, cut off).
fn contest_line(q: &CompletedQSO) -> String {
    assert_eq!(
        q.freq.as_deref(),
        Some("14.075500"),
        "a QSO of the tests on 20m"
    );
    cabrillo_line(
        "14075",
        &q.qso_date,
        &q.time_on,
        SHACK_CALL,
        q.stx_string.as_deref().unwrap_or(""),
        &q.call,
        q.srx_string.as_deref().unwrap_or(""),
    )
}

/// The callsign of the other callsign log that stands beside the present one.
const OTHER: &str = "DL1XYZ";

/// The shack log started without a file of the present callsign, the log of OTHER beside it.
fn started() -> Bench {
    let mut b = Bench::unstarted();
    b.put_log(OTHER, &[record_of(&qso_as(OTHER, 9))]);
    b.start();
    b
}

/// The same with these QSOs of station A kept in this run.
#[track_caller]
fn keeping(qsos: &[CompletedQSO]) -> Bench {
    let mut b = started();
    for q in qsos {
        b.complete("A", q.clone());
    }
    assert_eq!(b.kept().len(), qsos.len(), "each QSO of the test is kept");
    b.controls.kept.borrow_mut().clear();
    b.readers.0.borrow_mut().clear();
    b
}

/// The file of the present callsign log.
fn present() -> ShackLogFile {
    of_callsign(SHACK_CALL)
}

/// A shack log that has kept these QSOs and whose next start finds the file of the present
/// callsign log locked.
fn starting_locked(qsos: &[CompletedQSO]) -> Bench {
    let mut b = keeping(qsos);
    b.stop();
    b.store.answers_at(&present(), StoreAnswer::Locked);
    b.start();
    b
}

// Proves: TC-011-005-P
#[test]
fn records_kept_in_one_run_are_read_whole_and_in_order_in_the_next() {
    let (first, second) = (qso(1), qso(2));
    let mut b = keeping(&[first.clone(), second.clone()]);
    assert!(b.folder.join("wsjt-rust-shacklog-HB9BLA.adi").is_file());
    b.restart();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert!(b.told(ShackLogValue::LogFileRead));
    assert_eq!(b.log().unusable_log_file(), None);
    assert!(b.log().unreadable_callsign_logs().is_empty());
    assert_eq!(b.records(), [record_of(&first), record_of(&second)]);
}

// Factor: logUse=exported
// Proves: TC-011-005-P
#[test]
fn export_gives_the_records_as_the_text_of_an_adif_file() {
    let (first, second) = (qso(1), qso(2));
    let mut b = keeping(&[first.clone(), second.clone()]);
    b.restart();
    let at = b.clock.0.get();

    assert_eq!(
        b.export_text(),
        export_text(&created(at), &[record_of(&first), record_of(&second)])
    );
}

// Factor: logUse=recordAdded
// Proves: TC-011-005-P
#[test]
fn record_added_stands_at_the_end_and_the_kept_ones_keep_their_place() {
    let (first, second, third) = (qso(1), qso(2), qso(3));
    let mut b = keeping(&[first.clone(), second.clone()]);
    b.restart();
    b.complete("B", third.clone());
    b.restart();

    assert_eq!(
        b.records(),
        [record_of(&first), record_of(&second), record_of(&third)]
    );
}

// Factor: logUse=logImport
// Proves: TC-011-005-P
#[test]
fn log_import_adds_its_records_and_confirmations_and_both_are_kept() {
    let kept = qso(1);
    let mut b = keeping(std::slice::from_ref(&kept));
    let mut confirmed = record_of(&kept);
    confirmed.lotw_qsl_rcvd = Some("Y".into());
    confirmed.lotw_qslrdate = Some("20261215".into());
    let new = record_of(&qso(7));
    let answer = b.import(&file_of_records(&[confirmed.clone(), new.clone()]));
    assert!(
        matches!(answer.as_slice(), [UiItem::Result(_)]),
        "{answer:?}"
    );
    b.restart();

    assert_eq!(b.records(), [confirmed, new]);
}

/// The shack log started with these records of the present callsign, those at `marked` with the
/// mark not signed, and with a station location, without which no mark is given.
fn with_marks(records: &[ShackLogRecord], marked: &[usize]) -> Bench {
    let mut b = Bench::unstarted();
    b.station_locations(&[(SHACK_CALL, "Home")]);
    let id = |n: &usize| records[*n].app_wsjtrust_contact_id.clone();
    let marks = kept_not_signed(&marked.iter().map(id).collect::<Vec<_>>());
    let text = kept_text(Some(PRESENT_FORM), &marks, records);
    fs::write(b.log_file(), text).expect("a file of the test");
    b.start();
    b
}

/// The calls of the records with the mark not signed, the latest first.
fn marked_calls(b: &mut Bench) -> Vec<String> {
    let marked = b.log().lotw_not_signed_qsos();
    marked.into_iter().map(|q| q.call).collect()
}

/// They stand in the file, through each change of another kind and each start, and in no export.
// Factor: logUse=recordAdded
// Proves: TC-011-005-E
#[test]
fn marks_not_signed_are_kept_through_later_changes_and_starts_and_no_export_has_them() {
    let kept = [1, 2, 3].map(|n| record_of(&contest_qso(n, TEST_CONTEST, "1", "2")));
    let mut b = with_marks(&kept, &[0, 2]);
    let calls = [&kept[2], &kept[0]].map(|r| r.call.clone());
    assert_eq!(marked_calls(&mut b), calls);
    let new = qso(4);
    b.complete("A", new.clone());
    b.select(Some((contest(TEST_CONTEST, None), T0)));
    for run in ["this run", "the next"] {
        assert_eq!(marked_calls(&mut b), calls, "{run}");
        let records = [kept.as_slice(), &[record_of(&new)]].concat();
        assert_eq!(b.records(), records, "{run}: they are no field of a record");
        let at = b.clock.0.get();
        assert_eq!(b.export_text(), export_text(&created(at), &records));
        let file = cabrillo(&mut b).expect("a file of the contest");
        assert!(!file.contains(&kept[0].app_wsjtrust_contact_id), "{file}");
        b.restart();
    }
}

/// Neither a file that names the marks as the log file does nor one with the records marked.
// Factor: logUse=logImport
// Proves: TC-011-005-N
#[test]
fn log_import_neither_reads_nor_changes_the_marks_not_signed() {
    let kept = [1, 2].map(|n| record_of(&qso(n)));
    let new = record_of(&qso(7));
    let mut b = with_marks(&kept, &[1]);
    let ids = [&kept[0], &new].map(|r| r.app_wsjtrust_contact_id.clone());
    let marks = kept_not_signed(&ids);
    let export = export_text(&created(T0), &[kept.as_slice(), &[new]].concat());
    let file = export.replacen("<eoh>", &format!("{marks}<eoh>"), 1);
    let result = result_of(&b.import(file.as_bytes()), 3);
    assert_eq!((result.added, result.present), (1, 2));
    for run in ["this run", "the next"] {
        assert_eq!(marked_calls(&mut b), [kept[1].call.clone()], "{run}");
        b.restart();
    }
}

/// The import that adds the missing record is the next change of the file.
// Factor: keptAtStart=markWithoutRecord, logUse=logImport
// Proves: TC-011-005-E
#[test]
fn mark_without_its_record_counts_for_nothing_and_the_next_change_leaves_it_out() {
    let [kept, missing] = [1, 2].map(|n| record_of(&qso(n)));
    let ids = [&missing, &kept].map(|r| r.app_wsjtrust_contact_id.clone());
    let mut b = Bench::unstarted();
    b.station_locations(&[(SHACK_CALL, "Home")]);
    b.put_log(OTHER, &[record_of(&qso_as(OTHER, 9))]);
    let own = std::slice::from_ref(&kept);
    let text = kept_text(Some(PRESENT_FORM), &kept_not_signed(&ids), own);
    fs::write(b.log_file(), text).expect("a file of the test");
    b.start();

    let one = LoTWNotSigned {
        callsign: SHACK_CALL.into(),
        count: 1,
    };
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), own);
    assert_eq!(b.log().lotw_not_signed(), std::slice::from_ref(&one));
    assert_eq!(marked_calls(&mut b), std::slice::from_ref(&kept.call));

    let answer = b.import(&file_of_records(std::slice::from_ref(&missing)));
    assert_eq!(result_of(&answer, 1).added, 1);
    let file = fs::read_to_string(b.log_file()).expect("the log file");
    let (header, _) = file.split_once("<eoh>").expect("its header");
    assert!(header.contains(&ids[1]), "the other mark stays: {header}");
    assert!(!header.contains(&ids[0]), "left out: {header}");
    for run in ["this run", "the next"] {
        assert_eq!(b.records(), [kept.clone(), missing.clone()], "{run}");
        let count = b.log().lotw_not_signed();
        assert_eq!(count, std::slice::from_ref(&one), "{run}");
        let calls = marked_calls(&mut b);
        assert_eq!(calls, std::slice::from_ref(&kept.call), "{run}");
        b.restart();
    }
}

/// Two records of another log program under the present callsign: the first with every field of a record, each confirmation
/// among them, the second with letters beyond ASCII and an end tag in its values.
fn imported_records() -> [ShackLogRecord; 2] {
    let mut whole = record_of(&qso(5));
    for (name, value) in OTHER_FIELDS {
        set_field(&mut whole, name, value);
    }
    let mut letters = record_of(&qso(6));
    letters.name = Some("Zoë Müßli".into());
    letters.comment = Some(" 日本 <eor> <call:5>K1ABC, 5 € ".into());
    letters.eqsl_qsl_rcvd = Some("Y".into());
    [whole, letters]
}

/// A shack log that has taken these records from a file of its own export's form, after a QSO of
/// a station.
fn with_imported(records: &[ShackLogRecord]) -> Bench {
    let mut b = keeping(&[qso(1)]);
    b.import(&own_export(records));
    assert_eq!(b.records().len(), records.len() + 1);
    b
}

fn own_export(records: &[ShackLogRecord]) -> Vec<u8> {
    export_text(&created(T0), records).into_bytes()
}

/// Exported, imported into an empty shack log, and again: each gives the same records, also after
/// a restart.
// Factor: logUse=exportImported
// Proves: TC-011-005-P
#[test]
fn export_taken_by_an_empty_shack_log_gives_the_same_records() {
    let imported = imported_records();
    let mut b = with_imported(&imported);
    let [whole, letters] = imported;
    let records = [record_of(&qso(1)), whole, letters];
    for time in ["first", "second"] {
        let text = b.export_text();
        b = started();
        let result = result_of(&b.import(text.as_bytes()), records.len());
        assert_eq!((result.added, result.faults), (records.len(), Vec::new()));
        assert_eq!(b.records(), records, "the {time} time");
        b.restart();
        assert_eq!(b.records(), records, "the {time} time, after a restart");
    }
}

/// Without the leniency of an import: what an import would take is not as the shack log keeps it.
// Factor: keptAtStart=readError
// Proves: TC-011-005-N
#[test]
fn log_file_with_lengths_in_bytes_or_in_windows_1252_is_a_read_error_and_is_left() {
    let mut record = record_of(&qso(5));
    record.name = Some("Zürich".into());
    let mut b = with_imported(std::slice::from_ref(&record));
    b.stop();
    let kept = fs::read_to_string(b.log_file()).expect("the log file in UTF-8");
    let (characters, bytes) = ("<name:6>Zürich", "<name:7>Zürich");
    assert!(kept.contains(characters), "{kept}");
    for (what, content) in [
        (
            "a length in bytes",
            kept.replace(characters, bytes).into_bytes(),
        ),
        ("Windows-1252", windows_1252(&kept)),
    ] {
        fs::write(b.log_file(), &content).expect("a file of the test");
        b.start();
        assert_eq!(
            b.log().log_file_read(),
            Some(LogFileRead::ReadError),
            "{what}"
        );
        b.stop();
        assert_eq!(fs::read(b.log_file()).unwrap(), content, "{what}: left");
    }
    fs::write(b.log_file(), &kept).expect("a file of the test");
    b.start();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), [record_of(&qso(1)), record]);
}

// Factor: logUse=selectionChanged
// Proves: TC-011-005-P
#[test]
fn selection_changed_is_kept_with_the_records() {
    let q = contest_qso(2, TEST_CONTEST, "1", "2");
    let mut b = keeping(std::slice::from_ref(&q));
    b.select(Some((contest(TEST_CONTEST, None), T0)));
    no_selection_at_the_next_start(&b);
    b.restart();

    assert_eq!(b.records(), [record_of(&q)]);
    assert_eq!(
        cabrillo(&mut b),
        Some(cabrillo_text(&full_header(), &[contest_line(&q)])),
        "the selection is kept"
    );
}

// Factor: logUse=selectionChanged
// Proves: TC-011-005-N
#[test]
fn selection_whose_write_fails_holds_for_the_run_and_is_kept_with_the_next_write_that_succeeds() {
    let no_qso = cabrillo_text(&full_header(), &[]);
    for written_later in [true, false] {
        let mut b = keeping(&[qso(1)]);
        b.store.answers(StoreAnswer::Failed);
        b.ui.take();
        b.select(Some((contest(TEST_CONTEST, None), T0)));
        b.store.answers(StoreAnswer::Product);
        let writes = b.store.writes();
        b.wait(2 * FILE_WAIT_MS);
        assert_eq!(b.store.writes(), writes, "nothing is tried again");
        assert!(b.ui.take().is_empty(), "shown nowhere");
        assert!(b.log().not_logged_qsos().is_empty(), "shown nowhere");
        assert_eq!(cabrillo(&mut b), Some(no_qso.clone()), "held for the run");

        if written_later {
            b.complete("A", qso(2));
        }
        no_selection_at_the_next_start(&b);
        b.restart();
        assert_eq!(
            cabrillo(&mut b),
            written_later.then(|| no_qso.clone()),
            "the next start has it as the file holds it, written later: {written_later}"
        );
    }
}

// Factor: keptAtStart=noLogFile
// Proves: TC-011-005-P
#[test]
fn start_without_a_log_file_begins_empty_and_creates_the_file_without_a_record() {
    let mut b = started();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::NoLogFile));
    assert!(b.told(ShackLogValue::LogFileRead));
    assert_eq!(b.log().unusable_log_file(), None);
    assert!(b.records().is_empty());
    let created = fs::read_to_string(b.log_file()).expect("created at the start");
    let form = field("app_wsjtrust_form_number", &PRESENT_FORM.to_string());
    assert!(created.contains(&form), "{created}");
    assert!(!created.contains("<eor>"), "without a record: {created}");
    b.restart();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert!(b.records().is_empty());
}

// Factor: keptAtStart=noLogFile
// Proves: TC-011-005-N
#[test]
fn creation_that_fails_ends_nothing_and_the_next_write_creates_the_file() {
    let mut b = Bench::unstarted();
    b.store.answers_at(&present(), StoreAnswer::NotWritten);
    b.start();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::NoLogFile));
    assert_eq!(b.log().unusable_log_file(), None);
    assert!(!b.log_file().exists());
    b.store.answers_at(&present(), StoreAnswer::Product);
    let writes = b.store.writes();
    b.wait(2 * FILE_WAIT_MS);
    assert_eq!(b.store.writes(), writes, "nothing is tried again");
    b.complete("A", qso(1));
    b.restart();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), [record_of(&qso(1))]);
}

// Factor: keptAtStart=noLogFile
// Proves: TC-011-005-E
#[test]
fn start_without_its_directory_begins_empty_and_creates_no_directory() {
    let mut b = Bench::unstarted();
    let missing = b.folder.join("gone");
    b.run_in_missing(&missing);
    b.start();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::NoLogFile));
    assert!(b.records().is_empty());
    assert!(!missing.exists(), "no directory is created");
}

// Factor: keptAtStart=readError
// Proves: TC-011-005-P
#[test]
fn file_not_as_the_shack_log_keeps_it_is_a_read_error_and_is_left() {
    let mut b = keeping(&[qso(1), qso(2)]);
    b.stop();
    let kept = fs::read(b.log_file()).expect("the log file");
    let of_another = kept_text(Some(PRESENT_FORM), "", &[record_of(&qso_as(OTHER, 1))]);
    let unnamed = bare_record("K1ABC", "20261214", "120000", &uuid(1));
    let of_none = kept_text(Some(PRESENT_FORM), "", &[unnamed]);
    let id = uuid(2);
    let last_id = kept
        .windows(id.len())
        .rposition(|w| w == id.as_bytes())
        .expect("the file holds the record's id");
    for (what, content) in [
        ("each id twice", [kept.as_slice(), &kept].concat()),
        ("cut in a record", kept[..last_id + 10].to_vec()),
        ("not UTF-8", [kept.as_slice(), &[0xff, 0xfe]].concat()),
        (
            "a record of another callsign than the file's",
            of_another.into_bytes(),
        ),
        ("a record that names no callsign", of_none.into_bytes()),
    ] {
        fs::write(b.log_file(), &content).expect("a file of the test");
        b.readers.0.borrow_mut().clear();
        b.start();
        assert_eq!(
            b.log().log_file_read(),
            Some(LogFileRead::ReadError),
            "{what}"
        );
        assert!(b.told(ShackLogValue::LogFileRead), "{what}");
        let file = b.log_file();
        assert_eq!(b.log().unusable_log_file(), Some(file.as_path()), "{what}");
        b.stop();
        assert_eq!(fs::read(b.log_file()).unwrap(), content, "{what}: left");
    }
}

// Factor: keptAtStart=readError
// Proves: TC-011-005-E
#[test]
fn read_that_fails_is_a_read_error_at_once_and_not_a_missing_file() {
    let mut b = keeping(&[qso(1)]);
    b.stop();
    let calls = b.store.calls_at(&present());
    b.store.answers_at(&present(), StoreAnswer::Failed);
    b.start();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::ReadError));
    b.wait(2 * FILE_WAIT_MS);
    let after = b.store.calls_at(&present());
    assert_eq!(after, calls + 1, "nothing is tried again");

    // Something stands at the log file's path that the PC does not read as a file.
    let mut b = Bench::unstarted();
    fs::create_dir(b.log_file()).expect("a folder of the test");
    b.start();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::ReadError));
}

// Factor: fileLocked=withinWait
// Proves: TC-011-005-P
#[test]
fn read_waits_for_a_locked_file_and_gives_the_records_once_it_is_free() {
    let q = qso(1);
    let mut b = starting_locked(std::slice::from_ref(&q));
    b.wait(FILE_WAIT_MS - 1);
    assert_eq!(b.log().log_file_read(), None, "it waits");
    b.store.answers_at(&present(), StoreAnswer::Product);
    b.run();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), [record_of(&q)]);
}

// Factor: fileLocked=outlastsWait
// Proves: TC-011-005-P
#[test]
fn lock_that_outlasts_the_wait_makes_the_read_a_read_error_at_its_end() {
    let mut b = starting_locked(&[qso(1)]);
    let kept = fs::read(b.log_file()).expect("the log file");
    b.wait(FILE_WAIT_MS - 1);
    assert_eq!(b.log().log_file_read(), None, "it waits");
    b.wait(1);

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::ReadError));
    assert!(b.told(ShackLogValue::LogFileRead));
    let file = b.log_file();
    assert_eq!(b.log().unusable_log_file(), Some(file.as_path()));
    assert_eq!(fs::read(file).unwrap(), kept, "left as it is");
}

// Factor: fileLocked=withinWait, logUse=recordAdded
// Proves: TC-011-005-E
#[test]
fn what_comes_during_the_read_is_taken_after_it_in_its_order() {
    let (kept, completed, imported) = (qso(1), qso(2), qso(3));
    let mut b = starting_locked(std::slice::from_ref(&kept));
    b.complete("A", completed.clone());
    let answer = b.import(&file_of_records(&[record_of(&imported)]));
    assert!(answer.is_empty(), "not taken before the read: {answer:?}");
    assert!(b.kept().is_empty() && b.log().not_logged_qsos().is_empty());
    b.store.answers_at(&present(), StoreAnswer::Product);
    b.run();

    assert_eq!(b.kept(), [log_qso("A", &completed)]);
    assert!(matches!(b.ui.take().as_slice(), [UiItem::Result(_)]));
    let expected = [kept, completed, imported].map(|q| record_of(&q));
    assert_eq!(b.records(), expected);
    b.restart();
    assert_eq!(b.records(), expected);
}

// Factor: fileLocked=withinWait, logUse=exported
// Proves: TC-011-005-E
#[test]
fn export_asked_during_the_read_is_answered_after_it_with_the_records_read() {
    let q = qso(1);
    let mut b = starting_locked(std::slice::from_ref(&q));
    assert!(b.export().is_empty(), "no answer before the read has ended");
    b.store.answers_at(&present(), StoreAnswer::Product);
    b.run();
    let at = b.clock.0.get();

    match b.ui.take().as_slice() {
        [UiItem::Adif(file)] => {
            assert_eq!(file.text, export_text(&created(at), &[record_of(&q)]))
        }
        other => panic!("one ADIFFile: {other:?}"),
    }
}

// Factor: fileLocked=withinWait, logUse=exported
// Proves: TC-011-005-E
#[test]
fn what_is_asked_during_the_read_is_answered_without_a_qso_that_came_before_it() {
    let read = contest_qso(1, TEST_CONTEST, "1", "5");
    let completed = contest_qso(2, TEST_CONTEST, "2", "6");
    let mut b = keeping(std::slice::from_ref(&read));
    b.select(Some((contest(TEST_CONTEST, None), T0)));
    b.stop();
    b.store.answers_at(&present(), StoreAnswer::Locked);
    b.start();
    b.ui.take();
    b.complete("A", completed.clone());
    let cabrillo_request = ExportCabrillo {
        contest_id: TEST_CONTEST.into(),
    };
    let again = LogAgain {
        station_letter: "A".into(),
    };
    b.log().export_log(ExportLog);
    b.log().export_cabrillo(cabrillo_request.clone());
    b.log().log_again(again.clone());
    assert!(b.ui.0.borrow().is_empty() && b.controls.answers.borrow().is_empty());
    b.store.answers_at(&present(), StoreAnswer::Product);
    b.run();

    let at = b.clock.0.get();
    assert_eq!(
        b.ui.take(),
        [
            UiItem::Adif(ADIFFile {
                export_log: ExportLog,
                text: export_text(&created(at), &[record_of(&read)]),
            }),
            UiItem::Cabrillo(CabrilloFile {
                export_cabrillo: cabrillo_request,
                text: cabrillo_text(&full_header(), &[contest_line(&read)]),
            }),
        ],
        "in the order asked, without the QSO handed over before"
    );
    assert_eq!(
        *b.controls.answers.borrow(),
        [LogAgainAnswer {
            log_again: again,
            given: false,
        }],
        "no record of the station is kept in this run yet"
    );
    assert_eq!(b.kept(), [log_qso("A", &completed)], "kept after them");
    assert_eq!(b.records(), [record_of(&read), record_of(&completed)]);
}

// Factor: logUse=exported
// Proves: TC-011-005-E
#[test]
fn export_neither_waits_for_the_file_nor_fails_with_it() {
    let q = qso(1);
    let mut b = keeping(std::slice::from_ref(&q));
    let expected = export_text(&created(b.clock.0.get()), &[record_of(&q)]);
    b.store.answers(StoreAnswer::Failed);
    let calls = b.store.calls();
    assert_eq!(b.export_text(), expected);
    assert_eq!(b.store.calls(), calls, "it reads no file");

    b.store.answers(StoreAnswer::Locked);
    b.complete("A", qso(2));
    assert_eq!(b.export_text(), expected, "while a QSO waits for the file");
}

// Factor: gridKnown=false
// Proves: TC-011-005-P
#[test]
fn record_without_grid_is_kept_and_exported_with_an_empty_gridsquare() {
    let q = CompletedQSO {
        gridsquare: None,
        ..qso(1)
    };
    let mut b = keeping(std::slice::from_ref(&q));
    b.restart();
    assert_eq!(b.records(), [record_of(&q)]);
    let at = b.clock.0.get();
    let text = b.export_text();
    assert!(text.contains("<gridsquare:0>"), "{text}");
    assert_eq!(text, export_text(&created(at), &[record_of(&q)]));
}

// Factor: keptAtStart=noLogFile, logUse=exported
// Proves: TC-011-005-E
#[test]
fn export_of_an_empty_shack_log_is_the_header_alone() {
    let mut b = started();
    let at = b.clock.0.get();
    assert_eq!(b.export_text(), export_text(&created(at), &[]));
}

// Factor: logUse=exported
// Proves: TC-011-005-E
#[test]
fn export_writes_every_field_of_a_full_record_in_the_order_of_the_record() {
    let q = CompletedQSO {
        submode: Some("FT4".into()),
        mode: "MFSK".into(),
        prop_mode: Some("ES".into()),
        class: Some("2A".into()),
        arrl_sect: Some("EMA".into()),
        state: Some("MA".into()),
        ..contest_qso(1, "ARRL-DIGI", "12", "34")
    };
    let mut b = keeping(std::slice::from_ref(&q));
    b.restart();
    let at = b.clock.0.get();
    assert_eq!(b.export_text(), export_text(&created(at), &[record_of(&q)]));
}

// Proves: TC-011-005-N
#[test]
fn log_folder_creates_no_directory_and_a_write_into_a_missing_one_fails() {
    let base = TestFolder::new();
    let missing = base.join("not-there");
    let mut store = LogFolder::new(missing.clone());

    let own = &present();
    assert!(matches!(store.callsigns(), Ok(none) if none.is_empty()));
    assert!(matches!(store.read(own), Ok(None)));
    assert!(matches!(
        store.create(own, b"x"),
        Err(StoreError::Failed(_))
    ));
    assert!(matches!(
        store.replace(own, b"x"),
        Err(StoreError::Failed(_))
    ));
    assert!(!missing.exists(), "it creates no directory");
}

// Proves: TC-011-005-E
#[test]
fn log_folder_keeps_one_file_creates_it_only_where_none_stands_and_replaces_it_whole() {
    let base = TestFolder::new();
    let mut store = LogFolder::new(base.path().to_path_buf());
    let own = &present();
    let file = store.path(own);

    assert!(matches!(store.read(own), Ok(None)), "no file");
    store.create(own, b"one").expect("created");
    assert!(
        matches!(store.create(own, b"two"), Err(StoreError::Failed(_))),
        "a file stands there"
    );
    assert_eq!(fs::read(&file).unwrap(), b"one", "left as it is");
    store.replace(own, b"three").expect("replaced");
    assert_eq!(
        store.read(own).expect("readable").as_deref(),
        Some(b"three".as_slice())
    );
    fs::remove_file(&file).expect("a file of the test");
    store.replace(own, b"four").expect("made again");
    assert_eq!(fs::read(&file).unwrap(), b"four");
    assert_eq!(base.files().len(), 1, "nothing but the log file stands");
}

// Factor: fileLocked=withinWait
// Proves: TC-011-005-E
#[cfg(windows)]
#[test]
fn log_folder_answers_locked_while_another_program_holds_the_file_and_leaves_it() {
    use std::os::windows::fs::OpenOptionsExt;

    let base = TestFolder::new();
    let mut store = LogFolder::new(base.path().to_path_buf());
    let own = &present();
    store.create(own, b"one").expect("created");
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(store.path(own))
        .expect("the file locked by the test");
    assert!(matches!(store.read(own), Err(StoreError::Locked)));
    assert!(matches!(
        store.replace(own, b"two"),
        Err(StoreError::Locked)
    ));
    assert!(
        matches!(store.create(own, b"two"), Err(StoreError::Failed(_))),
        "a file stands there, locked or not"
    );
    drop(lock);
    assert_eq!(
        store.read(own).expect("readable").as_deref(),
        Some(b"one".as_slice()),
        "as before the writes"
    );
    store.replace(own, b"two").expect("free again");
    assert_eq!(base.files().len(), 1, "nothing but the log file stands");
}

// Factor: fileLocked=withinWait
// Proves: TC-011-005-E
#[cfg(windows)]
#[test]
fn log_file_another_program_only_has_open_is_read_and_is_locked_for_a_write() {
    use std::os::windows::fs::OpenOptionsExt;
    /// FILE_SHARE_READ and FILE_SHARE_WRITE of CreateFileW, without FILE_SHARE_DELETE.
    const READ_AND_WRITTEN_NOT_REPLACED: u32 = 1 | 2;

    let base = TestFolder::new();
    let mut store = LogFolder::new(base.path().to_path_buf());
    let own = &present();
    let one = Some(b"one".as_slice());
    store.create(own, b"one").expect("created");
    let open = fs::OpenOptions::new()
        .read(true)
        .share_mode(READ_AND_WRITTEN_NOT_REPLACED)
        .open(store.path(own))
        .expect("the file opened by the test");
    assert_eq!(store.read(own).unwrap().as_deref(), one);
    assert!(matches!(
        store.replace(own, b"two"),
        Err(StoreError::Locked)
    ));
    assert_eq!(store.read(own).unwrap().as_deref(), one);
    drop(open);
    store.replace(own, b"two").expect("free again");
}

// Factor: fileLocked=withinWait
// Proves: TC-011-005-E
#[cfg(windows)]
#[test]
fn lock_of_the_content_counts_only_when_it_keeps_others_from_reading() {
    let base = TestFolder::new();
    let mut store = LogFolder::new(base.path().to_path_buf());
    let own = &present();
    store.create(own, b"one").expect("created");

    let other = fs::File::open(store.path(own)).expect("the log file");
    other.lock().expect("the content locked by the test");
    assert!(matches!(store.read(own), Err(StoreError::Locked)));
    assert!(matches!(
        store.replace(own, b"two"),
        Err(StoreError::Locked)
    ));
    other.unlock().expect("the test's own lock");

    other.lock_shared().expect("others may read the content");
    let one = Some(b"one".as_slice());
    assert_eq!(store.read(own).unwrap().as_deref(), one);
    store.replace(own, b"two").expect("the lock counts as none");
    assert_eq!(fs::read(store.path(own)).unwrap(), b"two");
}
