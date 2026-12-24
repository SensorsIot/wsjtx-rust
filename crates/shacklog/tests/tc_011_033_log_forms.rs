//! TC-011-033 'The shack log read in each form' ('CL-010-39').
//!
//! Base run: keptForm present, changeAfter none, conversion converted: a log file of the present
//! form gives every record and what is kept with them.
//!
//! forms/form-N/ holds one invented log file of each form number, as the version that wrote this
//! form left it: with every value a log file can hold. A file there is never changed. A new form
//! gets a new number and a new file, which `newest_file_written_again…` compares.

mod support;

use std::fs;
use std::path::PathBuf;

use support::adif::*;
use support::import::{result_of, OTHER_FIELDS};
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::Contest;
use wsjt_rust_shacklog::*;

const LOG_FILE: &str = "wsjt-rust-shacklog.adi";
const FIRST_COPY: &str = "wsjt-rust-shacklog.form-1-1.adi";
const SECOND_COPY: &str = "wsjt-rust-shacklog.form-1-2.adi";
/// The field of the form number in the header, as form 2 writes it.
const FORM_FIELD: &str = "<app_wsjtrust_form_number:1>2\n";

/// The callsign of the station of the files.
const OWN_CALL: &str = "Q0SHK";
const NEXT_SERIAL: i64 = 42;

/// The two contests selected, the second logged with a contest id of its own.
fn contests() -> [(Contest, i64); 2] {
    [
        (contest("WSJT-RUST-ONE", None), T0 + 2 * MINUTE_MS),
        (
            contest("WSJT-RUST-TWO", Some("RUST-DIGI")),
            T0 + 4 * MINUTE_MS,
        ),
    ]
}

/// The two records of another log program: the first with every field of a record, the second with
/// letters beyond ASCII and an end tag in its values.
fn imported() -> [ShackLogRecord; 2] {
    let mut whole = bare_record("Q1ABC", "20261213", "101500", "");
    for (name, value) in OTHER_FIELDS {
        set_field(&mut whole, name, value);
    }
    whole.station_callsign = Some(OWN_CALL.into());
    whole.operator = Some("Q0OPR".into());
    let mut letters = bare_record("Q2ABC", "20261213", "102000", &uuid(2));
    letters.name = Some("Zoë Müßli".into());
    letters.comment = Some("日本 <eor> <call:5>Q9ABC, 5 €".into());
    [whole, letters]
}

fn own(call: &str, qso: CompletedQSO) -> CompletedQSO {
    CompletedQSO {
        call: call.into(),
        station_callsign: OWN_CALL.into(),
        operator: Some(OWN_CALL.into()),
        ..qso
    }
}

/// The QSOs of a station: of the first contest one before and one after its selection, one of the
/// second, one without a contest and without a grid.
fn completed() -> [CompletedQSO; 4] {
    [
        own("Q3ABC", contest_qso(1, "WSJT-RUST-ONE", "7", "8")),
        own("Q4ABC", contest_qso(3, "WSJT-RUST-ONE", "1", "2")),
        own("Q5ABC", contest_qso(5, "RUST-DIGI", "41", "3")),
        CompletedQSO {
            gridsquare: None,
            ..own("Q6ABC", qso(6))
        },
    ]
}

/// The records of the files, in their order.
fn records() -> Vec<ShackLogRecord> {
    let completed = completed();
    imported()
        .into_iter()
        .chain(completed.iter().map(record_of))
        .collect()
}

/// The failed upload of the files: no record is sent to LoTW.
fn failure() -> Option<LoTWUploadFailure> {
    Some(LoTWUploadFailure {
        cause: LoTWUploadCause::TqslFailed { exit_code: 1 },
        not_sent: records().len(),
    })
}

/// The log file of forms/ of this form number.
fn file_of_form(form: i64) -> Vec<u8> {
    let forms = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/forms");
    let path = forms.join(format!("form-{form}")).join(LOG_FILE);
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn text_of_form(form: i64) -> String {
    String::from_utf8(file_of_form(form)).expect("UTF-8")
}

/// The shack log started with this log file, the second contest still selected.
fn started_with(log_file: &[u8]) -> Bench {
    let mut b = Bench::unstarted();
    {
        let [_, (contest, at)] = contests();
        let mut settings = b.settings.0.borrow_mut();
        settings.selected_contest = Some(contest);
        settings.contest_selected_at = Some(selected_at(at));
    }
    fs::write(b.log_file(), log_file).expect("a file of the test");
    b.start();
    b
}

/// The Cabrillo file of a contest the files hold as selected.
#[track_caller]
fn cabrillo(b: &mut Bench, contest: &Contest) -> String {
    b.ui.take();
    b.log().export_cabrillo(ExportCabrillo {
        contest_id: contest.id.clone(),
    });
    match b.ui.take().as_slice() {
        [UiItem::Cabrillo(file)] => file.text.clone(),
        other => panic!("one CabrilloFile of {}: {other:?}", contest.id),
    }
}

fn contest_line(q: &CompletedQSO) -> String {
    cabrillo_line(
        "14075",
        &q.qso_date,
        &q.time_on,
        SHACK_CALL,
        q.stx_string.as_deref().unwrap(),
        &q.call,
        q.srx_string.as_deref().unwrap(),
    )
}

/// The shack log has the records of the files and what they keep with them, beside `more` records
/// taken since.
#[track_caller]
fn assert_values_taken(b: &mut Bench, more: &[ShackLogRecord]) {
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), [records().as_slice(), more].concat());
    assert_eq!(b.log().next_contest_serial(), NEXT_SERIAL);
    assert_eq!(b.log().lotw_upload_failure(), failure());
    let [_, one, two, _] = completed();
    for ((contest, _), qso) in contests().iter().zip([one, two]) {
        let expected = cabrillo_text(&full_header(), &[contest_line(&qso)]);
        assert_eq!(cabrillo(b, contest), expected, "since its selection");
    }
}

/// The file is a read error, it is left as it is, and nothing stands beside it.
#[track_caller]
fn assert_read_error(what: &str, log_file: &[u8]) {
    let mut b = started_with(log_file);
    assert_eq!(
        b.log().log_file_read(),
        Some(LogFileRead::ReadError),
        "{what}"
    );
    b.complete("A", qso(9));
    b.stop();
    assert_eq!(
        b.folder.files(),
        [(LOG_FILE.into(), log_file.to_vec())],
        "{what}"
    );
}

/// The file in the present form that stands after this QSO was added to the values of the files.
fn present_with(qsos: &[CompletedQSO]) -> Vec<u8> {
    let mut text = text_of_form(2);
    for qso in qsos {
        text.push_str(&record_line(&record_of(qso)));
    }
    text.into_bytes()
}

/// The log file of form 2 with this text as its form number.
fn with_form_number(number: &str) -> Vec<u8> {
    let text = text_of_form(2);
    assert!(text.contains(FORM_FIELD), "{text}");
    let field = format!("{}\n", field("app_wsjtrust_form_number", number));
    text.replace(FORM_FIELD, &field).into_bytes()
}

// Proves: TC-011-033-P
#[test]
fn log_file_of_the_present_form_is_taken_with_each_value_it_holds() {
    let file = file_of_form(2);
    let mut b = started_with(&file);
    assert_values_taken(&mut b, &[]);
    b.stop();
    assert_eq!(b.folder.files(), [(LOG_FILE.into(), file)]);
}

// Factor: keptForm=earlier
// Proves: TC-011-033-P
#[test]
fn log_file_of_form_1_is_taken_with_each_value_it_holds_and_stays_as_it_is() {
    let file = file_of_form(1);
    let mut b = started_with(&file);
    assert_values_taken(&mut b, &[]);
    b.stop();
    assert_eq!(b.folder.files(), [(LOG_FILE.into(), file)]);
}

// Factor: keptForm=newer
// Proves: TC-011-033-N
#[test]
fn log_file_of_a_newer_form_is_a_read_error_and_is_left() {
    assert_read_error("form 3", &with_form_number("3"));
}

// Factor: keptForm=earlier, changeAfter=firstChange
// Proves: TC-011-033-P
#[test]
fn first_change_leaves_a_copy_beside_the_log_file_and_writes_the_present_form() {
    let original = file_of_form(1);
    let mut b = started_with(&original);
    let new = own("Q7ABC", qso(7));
    b.complete("A", new.clone());

    assert_eq!(b.kept(), [log_qso("A", &new)]);
    assert!(b.log().not_logged_qsos().is_empty());
    assert_eq!(
        b.folder.files(),
        [
            (LOG_FILE.into(), present_with(std::slice::from_ref(&new))),
            (FIRST_COPY.into(), original),
        ]
    );
    b.restart();
    assert_values_taken(&mut b, &[record_of(&new)]);
}

// Factor: keptForm=earlier, changeAfter=secondChange
// Proves: TC-011-033-P
#[test]
fn second_change_makes_no_further_copy_in_the_run_and_after_it() {
    let original = file_of_form(1);
    let mut b = started_with(&original);
    let new = [7, 8, 9].map(|n| own("Q7ABC", qso(n)));
    b.complete("A", new[0].clone());
    b.complete("A", new[1].clone());
    let expected = |qsos| {
        [
            (LOG_FILE.to_string(), present_with(qsos)),
            (FIRST_COPY.to_string(), original.clone()),
        ]
    };
    assert_eq!(b.folder.files(), expected(&new[..2]));

    b.restart();
    b.complete("A", new[2].clone());
    assert_eq!(b.folder.files(), expected(&new));
}

/// The QSO of the change that failed is held as not logged; the next change that can keep the copy
/// makes it.
// Factor: keptForm=earlier, changeAfter=copyNotKept
// Proves: TC-011-033-N
#[test]
fn change_whose_copy_cannot_be_kept_is_a_write_error_and_leaves_the_log_file() {
    let original = file_of_form(1);
    let mut b = started_with(&original);
    let (lost, new) = (own("Q7ABC", qso(7)), own("Q8ABC", qso(8)));
    b.store.answers(StoreAnswer::CopyNotKept);
    b.complete("A", lost.clone());

    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    assert!(b.kept().is_empty());
    assert_eq!(b.records(), records());
    assert_eq!(b.folder.files(), [(LOG_FILE.into(), original.clone())]);

    b.store.answers(StoreAnswer::Product);
    b.complete("A", new.clone());
    assert_eq!(b.kept(), [log_qso("A", &new)]);
    assert_eq!(
        b.folder.files(),
        [
            (LOG_FILE.into(), present_with(&[new])),
            (FIRST_COPY.into(), original),
        ]
    );
}

// Factor: keptForm=earlier, conversion=notConverted
// Proves: TC-011-033-N
#[test]
fn log_file_of_form_1_that_cannot_be_converted_is_a_read_error_and_is_left() {
    let text = text_of_form(1);
    let last = record_line(records().last().unwrap());
    assert!(text.ends_with(&last), "{text}");
    for (what, content) in [
        ("a record twice", format!("{text}{last}")),
        ("cut in a record", text[..text.len() - 8].to_string()),
    ] {
        assert_read_error(what, content.as_bytes());
    }
}

// Factor: keptForm=newer
// Proves: TC-011-033-N
#[test]
fn form_number_that_is_no_integer_from_1_on_is_a_read_error() {
    for number in ["0", "-1", "", "x", "2.0"] {
        assert_read_error(number, &with_form_number(number));
    }
}

// Factor: keptForm=earlier, changeAfter=firstChange
// Proves: TC-011-033-E
#[test]
fn form_number_1_is_an_earlier_form_and_the_present_one_leaves_no_copy() {
    let new = own("Q7ABC", qso(7));
    for (number, copies) in [("1", 1), ("2", 0)] {
        let original = with_form_number(number);
        let mut b = started_with(&original);
        assert_values_taken(&mut b, &[]);
        b.complete("A", new.clone());
        let mut files = b.folder.files();
        assert_eq!(files.len(), 1 + copies, "form number {number}");
        let log_file = files.remove(0);
        let expected = present_with(std::slice::from_ref(&new));
        assert_eq!(log_file, (LOG_FILE.into(), expected));
        assert!(files
            .iter()
            .all(|f| *f == (FIRST_COPY.into(), original.clone())));
    }
}

/// A copy an interrupted change left stays; the next change makes its own beside it.
// Factor: keptForm=earlier, changeAfter=firstChange
// Proves: TC-011-033-E
#[test]
fn copy_left_by_an_interrupted_change_stays_and_the_next_takes_the_next_free_number() {
    let original = file_of_form(1);
    let mut b = started_with(&original);
    let left = b"left by a change that was interrupted".to_vec();
    fs::write(b.folder.join(FIRST_COPY), &left).expect("a file of the test");
    let new = own("Q7ABC", qso(7));
    b.complete("A", new.clone());
    assert_eq!(
        b.folder.files(),
        [
            (LOG_FILE.into(), present_with(&[new])),
            (FIRST_COPY.into(), left),
            (SECOND_COPY.into(), original),
        ]
    );
}

/// The change that fails after its copy was made leaves none, so that the next one is the first.
// Factor: keptForm=earlier, changeAfter=firstChange
// Proves: TC-011-033-N
#[test]
fn first_change_that_cannot_be_written_leaves_no_copy() {
    let original = file_of_form(1);
    let mut b = started_with(&original);
    // A folder stands where the new log file is made.
    let in_the_way = b.folder.join("wsjt-rust-shacklog.adi.new");
    fs::create_dir(&in_the_way).expect("a folder of the test");
    let lost = own("Q7ABC", qso(7));
    b.complete("A", lost.clone());
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    assert_eq!(b.folder.files(), [(LOG_FILE.into(), original.clone())]);

    fs::remove_dir(&in_the_way).expect("a folder of the test");
    let new = own("Q8ABC", qso(8));
    b.complete("A", new.clone());
    assert_eq!(
        b.folder.files(),
        [
            (LOG_FILE.into(), present_with(&[new])),
            (FIRST_COPY.into(), original),
        ]
    );
}

// Factor: keptForm=earlier, changeAfter=firstChange
// Proves: TC-011-033-E
#[cfg(windows)]
#[test]
fn first_change_that_waits_for_the_log_file_leaves_one_copy() {
    use std::os::windows::fs::OpenOptionsExt;

    let original = file_of_form(1);
    let mut b = started_with(&original);
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(b.log_file())
        .expect("the log file held by the test");
    let new = own("Q7ABC", qso(7));
    b.complete("A", new.clone());
    b.wait(FILE_WAIT_MS - 1);
    assert!(b.kept().is_empty() && b.log().not_logged_qsos().is_empty());
    assert_eq!(b.folder.files().len(), 1, "no copy while it waits");
    drop(held);
    b.run();
    assert_eq!(
        b.folder.files(),
        [
            (LOG_FILE.into(), present_with(&[new])),
            (FIRST_COPY.into(), original),
        ]
    );
}

// Proves: TC-011-033-E
#[test]
fn export_carries_no_form_number() {
    let mut b = started_with(&file_of_form(2));
    let at = b.clock.0.get();
    let text = b.export_text();
    assert_eq!(text, export_text(&created(at), &records()));
    assert!(!text.contains("form_number"), "{text}");
}

/// A changed form without a new number and a new file in forms/ shows here.
// Proves: TC-011-033-E
#[test]
fn newest_file_written_again_is_the_same_byte_for_byte() {
    let mut b = Bench::started();
    let imported = imported();
    let export = export_text(&created(T0), &imported);
    let result = result_of(&b.import(export.as_bytes()), imported.len());
    assert_eq!(result.faults, []);
    for qso in completed() {
        b.complete("A", qso);
    }
    for (contest, at) in contests() {
        b.select(Some((contest, at)));
    }
    b.serial_sent(NEXT_SERIAL - 1);
    b.settings.0.borrow_mut().lotw_station_location = Some("Home".into());
    b.tqsl.state.borrow_mut().end = TqslEnd::Exit {
        after_ms: 0,
        code: 1,
    };
    b.log().shack_ends();
    b.until(|log| log.lotw_upload_done());
    assert_eq!(b.records(), records());

    let written = fs::read_to_string(b.log_file()).expect("the log file");
    assert_eq!(written, text_of_form(2));
}
