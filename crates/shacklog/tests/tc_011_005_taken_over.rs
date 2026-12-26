//! TC-011-005 'The shack log kept whole, read and exported': the log file without a callsign taken
//! into the logs of the callsigns its records name ('CL-010-38').

mod support;

use std::fs;

use support::adif::*;
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

/// The callsign of the other callsign log.
const OTHER: &str = "DL1XYZ";
const WITHOUT: ShackLogFile = ShackLogFile::WithoutCallsign;

/// The record of the nth QSO, worked under this callsign.
fn worked(callsign: &str, n: u32) -> ShackLogRecord {
    record_of(&qso_as(callsign, n))
}

/// The record of the nth QSO that names no callsign.
fn unnamed(n: u32) -> ShackLogRecord {
    ShackLogRecord {
        station_callsign: None,
        ..record_of(&qso(n))
    }
}

/// A bench, not started, whose folder holds the file without a callsign in form 2 with this header
/// and these records.
fn with_file(header: &str, records: &[ShackLogRecord]) -> (Bench, String) {
    let b = Bench::unstarted();
    let text = kept_text(Some(2), header, records);
    fs::write(b.file_without_callsign(), &text).expect("a file of the test");
    (b, text)
}

/// Records of the present callsign, of OTHER and of none, in turn.
fn mixed() -> [ShackLogRecord; 5] {
    [
        worked(SHACK_CALL, 1),
        worked(OTHER, 2),
        unnamed(3),
        worked(SHACK_CALL, 4),
        worked(OTHER, 5),
    ]
}

/// What the logs of SHACK_CALL and OTHER hold of `mixed`.
fn divided() -> ([ShackLogRecord; 3], [ShackLogRecord; 2]) {
    (
        [1, 3, 4].map(|n| worked(SHACK_CALL, n)),
        [2, 5].map(|n| worked(OTHER, n)),
    )
}

/// The contents of the files kept aside, by their number.
fn aside(b: &Bench) -> Vec<String> {
    let files = b.folder.files().into_iter();
    files
        .filter(|(name, _)| name.starts_with("wsjt-rust-shacklog.aside-"))
        .map(|(_, content)| String::from_utf8(content).expect("a log file in UTF-8"))
        .collect()
}

/// The records of the log of this callsign, by a start with it; then the shack runs as SHACK_CALL
/// again.
fn records_as(b: &mut Bench, callsign: &str) -> Vec<ShackLogRecord> {
    b.restart_as(callsign);
    let records = b.records();
    b.restart_as(SHACK_CALL);
    records
}

// Factor: keptAtStart=noLogFile, otherFilesAtStart=withoutCallsign
// Proves: TC-011-005-P
#[test]
fn records_of_the_file_without_a_callsign_go_into_the_logs_they_name_and_it_is_kept_aside() {
    let (mut b, text) = with_file("", &mixed());
    b.start();

    let (own, others) = divided();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), own);
    assert!(!b.file_without_callsign().exists());
    assert!(b.folder.join("wsjt-rust-shacklog.aside-1.adi").is_file());
    assert_eq!(aside(&b), std::slice::from_ref(&text), "kept aside whole");

    b.restart();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), own, "read again, the one that named none too");
    assert_eq!(records_as(&mut b, OTHER), others);
    assert_eq!(aside(&b), [text], "kept aside once");
}

// Factor: otherFilesAtStart=withoutCallsign
// Proves: TC-011-005-E
#[test]
fn records_taken_over_stand_behind_those_of_a_log_and_one_it_has_adds_nothing() {
    let changed = |record: ShackLogRecord| ShackLogRecord {
        comment: Some("of the file without a callsign".into()),
        ..record
    };
    let records = [
        changed(worked(SHACK_CALL, 1)),
        worked("hb9bla", 2),
        changed(worked(OTHER, 9)),
        worked("dl1xyz", 3),
    ];
    let (mut b, _) = with_file("", &records);
    b.put_log(SHACK_CALL, &[worked(SHACK_CALL, 7), worked(SHACK_CALL, 1)]);
    b.put_log(OTHER, &[worked(OTHER, 9)]);
    b.start();

    let own = [
        worked(SHACK_CALL, 7),
        worked(SHACK_CALL, 1),
        worked("hb9bla", 2),
    ];
    assert_eq!(b.records(), own);
    let others = [worked(OTHER, 9), worked("dl1xyz", 3)];
    assert_eq!(records_as(&mut b, OTHER), others);
}

// Factor: keptAtStart=noLogFile, otherFilesAtStart=withoutCallsign
// Proves: TC-011-005-E
#[test]
fn file_that_gives_the_present_log_nothing_leaves_it_to_be_created() {
    let (mut b, _) = with_file("", &[worked(OTHER, 2)]);
    b.start();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::NoLogFile));
    assert!(b.records().is_empty());
    assert!(b.log_file().is_file(), "created at the start");
    assert_eq!(records_as(&mut b, OTHER), [worked(OTHER, 2)]);
}

/// The first failure ends the start; the next start begins again.
// Factor: keptAtStart=readError, otherFilesAtStart=withoutCallsign
// Proves: TC-011-005-N
#[test]
fn failure_while_taking_over_is_a_read_error_at_its_file_and_the_next_start_takes_each_once() {
    let own = of_callsign(SHACK_CALL);
    let others = of_callsign(OTHER);
    for (what, file, answer) in [
        ("the read", &WITHOUT, StoreAnswer::Failed),
        ("the read, locked", &WITHOUT, StoreAnswer::Locked),
        (
            "the write of the present log",
            &own,
            StoreAnswer::NotWritten,
        ),
        (
            "the write of the other log",
            &others,
            StoreAnswer::NotWritten,
        ),
        ("the keeping aside", &WITHOUT, StoreAnswer::NotWritten),
    ] {
        let (mut b, text) = with_file("", &mixed());
        b.store.answers_at(file, answer);
        b.start();
        b.wait(2 * FILE_WAIT_MS);

        let read = b.log().log_file_read();
        assert_eq!(read, Some(LogFileRead::ReadError), "{what}");
        let failed_at = b.log_folder().path(file);
        let unusable = b.log().unusable_log_file();
        assert_eq!(unusable, Some(failed_at.as_path()), "{what}");
        let kept = fs::read_to_string(b.file_without_callsign());
        assert_eq!(kept.expect("it stays"), text, "{what}");
        assert!(aside(&b).is_empty(), "{what}");

        b.store.answers_at(file, StoreAnswer::Product);
        b.restart();
        let read = b.log().log_file_read();
        assert_eq!(read, Some(LogFileRead::RecordsRead), "{what}");
        let (own, others) = divided();
        assert_eq!(b.records(), own, "{what}: nothing twice");
        assert_eq!(records_as(&mut b, OTHER), others, "{what}: nothing twice");
        assert_eq!(aside(&b), [text], "{what}");
    }
}

// Factor: keptAtStart=readError, otherFilesAtStart=withoutCallsign
// Proves: TC-011-005-N
#[test]
fn file_without_a_callsign_not_as_kept_ends_the_start_and_every_file_stays() {
    let (mut b, text) = with_file("", &mixed());
    b.put_log(SHACK_CALL, &[worked(SHACK_CALL, 7)]);
    let cut = &text[..text.len() - 20];
    fs::write(b.file_without_callsign(), cut).expect("a file of the test");
    let files = b.folder.files();
    b.start();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::ReadError));
    let file = b.file_without_callsign();
    assert_eq!(b.log().unusable_log_file(), Some(file.as_path()));
    b.stop();
    assert_eq!(b.folder.files(), files, "left as they are");
}

// Factor: keptAtStart=noLogFile, otherFilesAtStart=withoutCallsign
// Proves: TC-011-005-E
#[test]
fn file_without_a_callsign_is_not_read_while_the_settings_hold_none() {
    let (mut b, text) = with_file("", &mixed());
    b.set_callsign("");
    b.start();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::NoLogFile));
    assert!(b.records().is_empty());
    assert_eq!(b.store.calls_at(&WITHOUT), 0, "not read");
    assert_eq!(
        b.folder.files(),
        [("wsjt-rust-shacklog.adi".to_string(), text.into_bytes())],
        "left as it is"
    );
    b.restart_as(SHACK_CALL);
    assert_eq!(b.records(), divided().0, "taken over with a callsign");
}

/// The contest whose QSO lines an ExportCabrillo gives, by their number; none when refused.
#[track_caller]
fn cabrillo_qsos(b: &mut Bench, contest_id: &str) -> Option<usize> {
    b.ui.take();
    b.log().export_cabrillo(ExportCabrillo {
        contest_id: contest_id.into(),
    });
    match b.ui.take().as_slice() {
        [UiItem::Cabrillo(file)] => Some(file.text.matches("QSO: ").count()),
        [UiItem::CabrilloRefused(_)] => None,
        other => panic!("one answer to ExportCabrillo: {other:?}"),
    }
}

/// The header of the file without a callsign: the contests ONE, selected at T0, and TWO, the
/// serial 42 and the failure of the last upload.
fn contest_header() -> String {
    kept_selection("ONE", "ONE", T0)
        + &kept_selection("TWO", "TWO", T0)
        + &kept_serial(42)
        + &kept_failure(3)
}

/// A bench whose settings hold the contest ONE, selected at this moment.
fn with_contest_one(at: i64) -> (Bench, String) {
    let records = [
        record_of(&contest_qso(1, "ONE", "1", "2")),
        record_of(&contest_qso(2, "TWO", "2", "3")),
    ];
    let (b, text) = with_file(&contest_header(), &records);
    {
        let mut settings = b.settings.0.borrow_mut();
        settings.selected_contest = Some(contest("ONE", None));
        settings.contest_selected_at = Some(selected_at(at));
    }
    (b, text)
}

// Factor: keptAtStart=noLogFile, otherFilesAtStart=withoutCallsign
// Proves: TC-011-005-E
#[test]
fn contest_values_go_to_a_present_log_that_has_none_and_the_upload_failure_goes_nowhere() {
    let (mut b, _) = with_contest_one(T0);
    b.start();
    for run in ["the first", "the next"] {
        assert_eq!(b.log().next_contest_serial(), 42, "{run}");
        assert_eq!(cabrillo_qsos(&mut b, "ONE"), Some(1), "{run}");
        assert_eq!(cabrillo_qsos(&mut b, "TWO"), Some(1), "{run}");
        assert!(b.log().lotw_upload_failures().is_empty(), "{run}");
        b.restart();
    }
}

/// The mark the present log has stays.
// Factor: otherFilesAtStart=withoutCallsign
// Proves: TC-011-005-E
#[test]
fn file_without_a_callsign_gives_no_mark_not_signed_and_takes_none() {
    let records = [worked(SHACK_CALL, 1), worked(SHACK_CALL, 2)];
    let ids: Vec<String> = [1, 2].map(uuid).to_vec();
    let mut b = Bench::unstarted();
    let marks = kept_not_signed(&ids);
    let text = kept_text(Some(PRESENT_FORM), &marks, &records);
    fs::write(b.file_without_callsign(), text).expect("a file of the test");
    let own = kept_text(
        Some(PRESENT_FORM),
        &kept_not_signed(&ids[..1]),
        &records[..1],
    );
    fs::write(b.log_file(), own).expect("a file of the test");
    b.station_locations(&[(SHACK_CALL, "Home")]);
    b.start();

    assert_eq!(b.records(), records);
    for run in ["the first", "the next"] {
        let marked = b.log().lotw_not_signed_qsos();
        let marked: Vec<_> = marked.iter().map(|q| q.call.clone()).collect();
        assert_eq!(marked, [records[0].call.clone()], "{run}");
        b.restart();
    }
}

// Factor: otherFilesAtStart=withoutCallsign
// Proves: TC-011-005-E
#[test]
fn contest_values_the_present_log_has_stay() {
    let later = T0 + 5 * MINUTE_MS;
    let (mut b, _) = with_contest_one(later);
    let header = kept_selection("ONE", "ONE", later) + &kept_serial(7);
    let text = kept_text(Some(PRESENT_FORM), &header, &[]);
    fs::write(b.log_file(), text).expect("a file of the test");
    b.start();

    assert_eq!(b.log().next_contest_serial(), 7);
    assert_eq!(cabrillo_qsos(&mut b, "ONE"), Some(0), "from its own moment");
    assert_eq!(cabrillo_qsos(&mut b, "TWO"), Some(1), "it had no entry");
}

// Factor: otherFilesAtStart=withoutCallsign
// Proves: TC-011-005-E
#[test]
fn records_for_a_damaged_log_wait_in_a_file_of_their_own_until_it_can_be_read() {
    let (mut b, text) = with_file(&contest_header(), &mixed());
    b.put_log(SHACK_CALL, &[worked(SHACK_CALL, 7)]);
    fs::write(b.file_of(OTHER), "no log file").expect("a file of the test");
    b.start();

    let own = [7, 1, 3, 4].map(|n| worked(SHACK_CALL, n));
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), own);
    let damaged = b.file_of(OTHER);
    assert_eq!(b.log().unreadable_callsign_logs(), [damaged]);
    assert_eq!(aside(&b), std::slice::from_ref(&text), "kept aside whole");
    let waiting = fs::read_to_string(b.file_without_callsign()).expect("the waiting records");
    let (header, records) = waiting.split_once("<eoh>\n").expect("its header");
    assert_eq!(records, divided().1.map(|r| record_line(&r)).concat());
    let form = field("app_wsjtrust_form_number", &PRESENT_FORM.to_string());
    assert!(header.contains(&form), "{header}");
    for name in ["selection", "next_contest_serial", "lotw_failure"] {
        assert!(!header.contains(&format!("app_wsjtrust_{name}")), "{name}");
    }
    assert!(!header.contains(NOT_SIGNED_FIELD), "{header}");

    b.restart();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    let still = fs::read_to_string(b.file_without_callsign()).expect("they wait");
    assert_eq!(still, waiting, "it stays as it is");
    assert_eq!(
        aside(&b),
        std::slice::from_ref(&text),
        "nothing more is kept aside"
    );

    b.stop();
    b.put_log(OTHER, &[worked(OTHER, 9)]);
    b.start();
    assert!(!b.file_without_callsign().exists());
    assert_eq!(aside(&b), [text, waiting]);
    assert_eq!(b.records(), own);
    let others = [9, 2, 5].map(|n| worked(OTHER, n));
    assert_eq!(records_as(&mut b, OTHER), others);
}
