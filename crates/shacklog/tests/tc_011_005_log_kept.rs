//! TC-011-005 'The shack log kept whole, read and exported' ('CL-010-23').
//!
//! Base run: logUse readByRanking, keptAtStart present, fileLocked never, gridKnown true: two
//! records kept in one run are, after a restart, read whole and in their order.

mod support;

use std::fs;

use support::adif::*;
use support::folder::TestFolder;
use support::*;
use wstx_shacklog::*;

/// The contest of the tests, its QSOs logged with its id ('CL-085-02').
const TEST_CONTEST: &str = "WSTX-TEST";

/// At the next start no station has a contest selected, so that only what the shack log kept
/// tells the contests' selections ('CL-010-21').
fn no_selection_at_the_next_start(b: &Bench) {
    let mut binds = b.shack.0.borrow_mut();
    binds.selected_contests.clear();
    binds.contest_selected_at.clear();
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

/// A shack log that has kept these QSOs and whose next start finds the file locked.
fn starting_locked(qsos: &[CompletedQSO]) -> Bench {
    let mut b = Bench::keeping(qsos);
    b.stop();
    b.store.answers(StoreAnswer::Locked);
    b.start();
    b
}

// Proves: TC-011-005-P
#[test]
fn records_kept_in_one_run_are_read_whole_and_in_order_in_the_next() {
    let (first, second) = (qso(1), qso(2));
    let mut b = Bench::keeping(&[first.clone(), second.clone()]);
    b.restart();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert!(b.told(ShackLogValue::LogFileRead));
    assert_eq!(b.records(), [record_of(&first), record_of(&second)]);
}

// Factor: logUse=exported
// Proves: TC-011-005-P
#[test]
fn export_gives_the_records_as_the_text_of_an_adif_file() {
    let (first, second) = (qso(1), qso(2));
    let mut b = Bench::keeping(&[first.clone(), second.clone()]);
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
    let mut b = Bench::keeping(&[first.clone(), second.clone()]);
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
    let mut b = Bench::keeping(std::slice::from_ref(&kept));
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

// Factor: logUse=selectionChanged
// Proves: TC-011-005-P
#[test]
fn selection_changed_is_kept_with_the_records() {
    let q = contest_qso(2, TEST_CONTEST, "1", "2");
    let mut b = Bench::keeping(std::slice::from_ref(&q));
    b.select(vec![(contest(TEST_CONTEST, None), T0)]);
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
        let mut b = Bench::keeping(&[qso(1)]);
        b.store.answers(StoreAnswer::Failed);
        b.ui.take();
        b.select(vec![(contest(TEST_CONTEST, None), T0)]);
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
fn start_without_a_log_file_begins_an_empty_shack_log() {
    let mut b = Bench::started();

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::NoLogFile));
    assert!(b.told(ShackLogValue::LogFileRead));
    assert!(b.records().is_empty());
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
    let mut b = Bench::keeping(&[qso(1), qso(2)]);
    b.stop();
    let kept = fs::read(b.log_file()).expect("the log file");
    let id = uuid(2);
    let last_id = kept
        .windows(id.len())
        .rposition(|w| w == id.as_bytes())
        .expect("the file holds the record's id");
    for (what, content) in [
        ("each id twice", [kept.as_slice(), &kept].concat()),
        ("cut in a record", kept[..last_id + 10].to_vec()),
        ("not UTF-8", [kept.as_slice(), &[0xff, 0xfe]].concat()),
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
        b.stop();
        assert_eq!(fs::read(b.log_file()).unwrap(), content, "{what}: left");
    }
}

// Factor: keptAtStart=readError
// Proves: TC-011-005-E
#[test]
fn read_that_fails_is_a_read_error_at_once_and_not_a_missing_file() {
    let mut b = Bench::keeping(&[qso(1)]);
    b.stop();
    let calls = b.store.calls();
    b.store.answers(StoreAnswer::Failed);
    b.start();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::ReadError));
    assert_eq!(b.store.calls(), calls + 1, "nothing is tried again");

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
    b.store.answers(StoreAnswer::Product);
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
    assert_eq!(fs::read(b.log_file()).unwrap(), kept, "left as it is");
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
    b.store.answers(StoreAnswer::Product);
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
    b.store.answers(StoreAnswer::Product);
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
    let mut b = Bench::keeping(std::slice::from_ref(&read));
    b.select(vec![(contest(TEST_CONTEST, None), T0)]);
    b.stop();
    b.store.answers(StoreAnswer::Locked);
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
    b.store.answers(StoreAnswer::Product);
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
    let mut b = Bench::keeping(std::slice::from_ref(&q));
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
    let mut b = Bench::keeping(std::slice::from_ref(&q));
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
    let mut b = Bench::started();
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
    let mut b = Bench::keeping(std::slice::from_ref(&q));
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

    assert!(matches!(store.read(), Ok(None)));
    assert!(matches!(store.create(b"x"), Err(StoreError::Failed(_))));
    assert!(matches!(store.replace(b"x"), Err(StoreError::Failed(_))));
    assert!(!missing.exists(), "it creates no directory");
}

// Proves: TC-011-005-E
#[test]
fn log_folder_keeps_one_file_creates_it_only_where_none_stands_and_replaces_it_whole() {
    let base = TestFolder::new();
    let mut store = LogFolder::new(base.path().to_path_buf());
    let file = store.log_file();

    assert!(matches!(store.read(), Ok(None)), "no file");
    store.create(b"one").expect("created");
    assert!(
        matches!(store.create(b"two"), Err(StoreError::Failed(_))),
        "a file stands there"
    );
    assert_eq!(fs::read(&file).unwrap(), b"one", "left as it is");
    store.replace(b"three").expect("replaced");
    assert_eq!(
        store.read().expect("readable").as_deref(),
        Some(b"three".as_slice())
    );
    fs::remove_file(&file).expect("a file of the test");
    store.replace(b"four").expect("made again");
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
    store.create(b"one").expect("created");
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(store.log_file())
        .expect("the file locked by the test");
    assert!(matches!(store.read(), Err(StoreError::Locked)));
    assert!(matches!(store.replace(b"two"), Err(StoreError::Locked)));
    assert!(
        matches!(store.create(b"two"), Err(StoreError::Failed(_))),
        "a file stands there, locked or not"
    );
    drop(lock);
    assert_eq!(
        store.read().expect("readable").as_deref(),
        Some(b"one".as_slice()),
        "as before the writes"
    );
    store.replace(b"two").expect("free again");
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
    store.create(b"one").expect("created");
    let open = fs::OpenOptions::new()
        .read(true)
        .share_mode(READ_AND_WRITTEN_NOT_REPLACED)
        .open(store.log_file())
        .expect("the file opened by the test");
    assert_eq!(store.read().unwrap().as_deref(), Some(b"one".as_slice()));
    assert!(matches!(store.replace(b"two"), Err(StoreError::Locked)));
    assert_eq!(store.read().unwrap().as_deref(), Some(b"one".as_slice()));
    drop(open);
    store.replace(b"two").expect("free again");
}

// Factor: fileLocked=withinWait
// Proves: TC-011-005-E
#[cfg(windows)]
#[test]
fn lock_of_the_content_counts_only_when_it_keeps_others_from_reading() {
    let base = TestFolder::new();
    let mut store = LogFolder::new(base.path().to_path_buf());
    store.create(b"one").expect("created");

    let other = fs::File::open(store.log_file()).expect("the log file");
    other.lock().expect("the content locked by the test");
    assert!(matches!(store.read(), Err(StoreError::Locked)));
    assert!(matches!(store.replace(b"two"), Err(StoreError::Locked)));
    other.unlock().expect("the test's own lock");

    other.lock_shared().expect("others may read the content");
    assert_eq!(store.read().unwrap().as_deref(), Some(b"one".as_slice()));
    store.replace(b"two").expect("the lock counts as none");
    assert_eq!(fs::read(store.log_file()).unwrap(), b"two");
}

/// The path of the new file that takes the log file's place in a write: it stands beside the log
/// file only while a write runs, so writes run until it is seen.
#[cfg(windows)]
fn new_file_of_a_write() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    let base = TestFolder::new();
    let mut store = LogFolder::new(base.path().to_path_buf());
    let log_file = store.log_file();
    let ended = AtomicBool::new(false);
    let name = std::thread::scope(|scope| {
        let watch = scope.spawn(|| {
            while !ended.load(Ordering::Relaxed) {
                let names = fs::read_dir(base.path()).expect("the folder of the test");
                let seen = names
                    .filter_map(|e| e.ok())
                    .find(|e| e.path() != log_file)
                    .map(|e| e.file_name());
                if seen.is_some() {
                    return seen;
                }
            }
            None
        });
        // A protection against hanging, far above the time one write needs.
        let limit = Instant::now() + Duration::from_secs(60);
        let content = vec![b'x'; 1 << 20];
        while !watch.is_finished() && Instant::now() < limit {
            store.replace(&content).expect("written");
        }
        ended.store(true, Ordering::Relaxed);
        watch.join().expect("the watch ends")
    });
    name.expect("inconclusive: no new file was seen during the writes")
        .into()
}

// Factor: fileLocked=withinWait
// Proves: TC-011-005-E
#[cfg(windows)]
#[test]
fn new_file_of_a_write_that_another_program_holds_counts_as_locked() {
    use std::os::windows::fs::OpenOptionsExt;

    let name = new_file_of_a_write();
    let base = TestFolder::new();
    let mut store = LogFolder::new(base.path().to_path_buf());
    let hold = || {
        fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(base.path().join(&name))
            .expect("the new file held by the test")
    };

    let held = hold();
    assert!(matches!(store.create(b"one"), Err(StoreError::Locked)));
    assert!(!store.log_file().exists());
    drop(held);
    store.create(b"one").expect("free again");

    let held = hold();
    assert!(matches!(store.replace(b"two"), Err(StoreError::Locked)));
    assert_eq!(fs::read(store.log_file()).unwrap(), b"one", "left");
    drop(held);
    store.replace(b"two").expect("free again");
    assert_eq!(base.files().len(), 1, "nothing but the log file stands");
}
