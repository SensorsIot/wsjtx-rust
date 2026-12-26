//! TC-011-033 'A kept log file of another version read and changed' ('CL-010-39').
//!
//! Base run: keptForm present, changeAfter none, conversion converted: a file of the present
//! callsign log in the present form gives every record and what is kept with them.
//!
//! forms/form-N/ holds one invented log file of each form number, as the version that wrote this
//! form left it: with every value a log file can hold. Those of forms 1 and 2 are files without a
//! callsign; a callsign log never had these forms in use, so the tests make its file from that of
//! form 3 ('callsign_file'). A file there is never changed. A new form gets a new number and a new
//! file, which `newest_file_written_again…` compares.

mod support;

use std::fs;
use std::path::PathBuf;

use support::adif::*;
use support::import::{result_of, OTHER_FIELDS};
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::Contest;
use wsjt_rust_shacklog::*;

/// The callsign of the station of the files.
const OWN_CALL: &str = "Q0SHK";
/// The callsign of another callsign log.
const OTHER: &str = "Q1XYZ";
const LOG_FILE: &str = "wsjt-rust-shacklog-Q0SHK.adi";
const WITHOUT_CALLSIGN: &str = "wsjt-rust-shacklog.adi";
const ASIDE: &str = "wsjt-rust-shacklog.aside-1.adi";
/// The first form a callsign log was in use with.
const FIRST_OF_CALLSIGN_LOGS: i64 = 3;
const NEXT_SERIAL: i64 = 42;

/// The nth copy of the file of the present callsign log in this form.
fn copy(form: i64, n: i64) -> String {
    format!("wsjt-rust-shacklog-Q0SHK.form-{form}-{n}.adi")
}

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
/// letters beyond ASCII and an end tag in its values and without a callsign of the station.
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

/// The records of the files in the log of OWN_CALL, in their order: the one that named no callsign
/// names it there.
fn records() -> Vec<ShackLogRecord> {
    let completed = completed();
    let mut records: Vec<_> = imported()
        .into_iter()
        .chain(completed.iter().map(record_of))
        .collect();
    records[1].station_callsign = Some(OWN_CALL.into());
    records
}

/// The failed upload of the files: no record is sent to LoTW.
fn failure() -> Vec<LoTWUploadFailure> {
    vec![LoTWUploadFailure {
        callsign: OWN_CALL.into(),
        cause: LoTWUploadCause::TqslFailed { exit_code: 1 },
        not_sent: records().len(),
    }]
}

/// The log file of forms/ of this form number.
fn text_of_form(form: i64) -> String {
    let name = match form {
        1 | 2 => WITHOUT_CALLSIGN,
        _ => LOG_FILE,
    };
    let forms = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/forms");
    let path = forms.join(format!("form-{form}")).join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The field of the form number in the header.
fn form_field(number: &str) -> String {
    field("app_wsjtrust_form_number", number) + "\n"
}

/// The file of this form with this text as its form number, or without the field.
fn renumbered(form: i64, number: Option<&str>) -> String {
    let (text, own) = (text_of_form(form), form_field(&form.to_string()));
    assert!(text.contains(&own), "{text}");
    text.replace(&own, &number.map(form_field).unwrap_or_default())
}

/// The file of the present form with this text as its form number.
fn with_form_number(number: &str) -> String {
    renumbered(PRESENT_FORM, Some(number))
}

/// The number of the form after the present one.
fn newer_form() -> String {
    (PRESENT_FORM + 1).to_string()
}

/// A made-up file of the present callsign log in form 1 or 2.
fn callsign_file(form: i64) -> String {
    let number = (form != 1).then(|| form.to_string());
    renumbered(FIRST_OF_CALLSIGN_LOGS, number.as_deref())
}

/// The shack log started as OWN_CALL with these files, the second contest still selected.
fn started_with(files: &[(&str, &str)]) -> Bench {
    let mut b = Bench::unstarted();
    b.set_callsign(OWN_CALL);
    {
        let [_, (contest, at)] = contests();
        let mut settings = b.settings.0.borrow_mut();
        settings.selected_contest = Some(contest);
        settings.contest_selected_at = Some(selected_at(at));
    }
    for (name, text) in files {
        fs::write(b.folder.join(name), text).expect("a file of the test");
    }
    b.start();
    b
}

/// The files of the folder are these, by name.
#[track_caller]
fn assert_files(b: &Bench, expected: &[(&str, &str)]) {
    let files = b.folder.files();
    let mut files: Vec<(&str, &str)> = files
        .iter()
        .map(|(name, content)| (name.as_str(), std::str::from_utf8(content).expect("UTF-8")))
        .collect();
    files.sort_unstable();
    let mut expected = expected.to_vec();
    expected.sort_unstable();
    assert_eq!(files, expected);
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
        OWN_CALL,
        q.stx_string.as_deref().unwrap(),
        &q.call,
        q.srx_string.as_deref().unwrap(),
    )
}

/// The present log has the records of the files, `more` taken since, the contest selections and
/// the contest serial.
#[track_caller]
fn assert_records_and_contests(b: &mut Bench, more: &[ShackLogRecord]) {
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), [records().as_slice(), more].concat());
    assert_eq!(b.log().next_contest_serial(), NEXT_SERIAL);
    let [_, one, two, _] = completed();
    for ((contest, _), qso) in contests().iter().zip([one, two]) {
        let expected = cabrillo_text(&full_header(), &[contest_line(&qso)]);
        assert_eq!(cabrillo(b, contest), expected, "since its selection");
    }
}

/// The same, and the failure of the last upload.
#[track_caller]
fn assert_values_taken(b: &mut Bench, more: &[ShackLogRecord]) {
    assert_records_and_contests(b, more);
    assert_eq!(b.log().lotw_upload_failures(), failure());
}

/// The start ends at the file of this name; every file is left as it is.
#[track_caller]
fn assert_read_error(what: &str, name: &str, text: &str) {
    let mut b = started_with(&[(name, text)]);
    let read = b.log().log_file_read();
    assert_eq!(read, Some(LogFileRead::ReadError), "{what}");
    let path = b.folder.join(name);
    assert_eq!(b.log().unusable_log_file(), Some(path.as_path()), "{what}");
    b.complete("A", own("Q7ABC", qso(9)));
    b.stop();
    assert_files(&b, &[(name, text)]);
}

/// The file in the present form that stands after these QSOs were added to the values of the
/// files.
fn present_with(qsos: &[CompletedQSO]) -> String {
    let added = qsos.iter().map(|q| record_line(&record_of(q)));
    text_of_form(PRESENT_FORM) + &added.collect::<String>()
}

// Proves: TC-011-033-P
#[test]
fn log_file_of_the_present_form_is_taken_with_each_value_it_holds() {
    let file = text_of_form(PRESENT_FORM);
    let mut b = started_with(&[(LOG_FILE, &file)]);
    assert_values_taken(&mut b, &[]);
    b.stop();
    assert_files(&b, &[(LOG_FILE, &file)]);
}

// Factor: keptForm=earlier
// Proves: TC-011-033-P
#[test]
fn log_file_of_an_earlier_form_is_taken_with_each_value_it_holds_and_stays_as_it_is() {
    for form in [1, 2] {
        let file = callsign_file(form);
        let mut b = started_with(&[(LOG_FILE, &file)]);
        assert_values_taken(&mut b, &[]);
        b.stop();
        assert_files(&b, &[(LOG_FILE, &file)]);
    }
}

// Factor: keptForm=newer
// Proves: TC-011-033-N
#[test]
fn log_file_of_a_newer_form_is_a_read_error_and_is_left() {
    let newer = newer_form();
    assert_read_error(&newer, LOG_FILE, &with_form_number(&newer));
}

/// Kept aside byte for byte, it is its own copy: no other is made.
// Factor: keptForm=withoutCallsign
// Proves: TC-011-033-P
#[test]
fn file_without_a_callsign_of_each_earlier_version_is_taken_over_and_kept_aside() {
    for form in [1, 2] {
        let file = text_of_form(form);
        let mut b = started_with(&[(WITHOUT_CALLSIGN, &file)]);
        for run in ["the first", "the next"] {
            assert_records_and_contests(&mut b, &[]);
            let failures = b.log().lotw_upload_failures();
            assert!(failures.is_empty(), "form {form}, {run}: {failures:?}");
            b.restart();
        }
        let names: Vec<String> = b.folder.files().into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, [LOG_FILE, ASIDE], "form {form}");
        assert_eq!(fs::read_to_string(b.folder.join(ASIDE)).unwrap(), file);
    }
}

// Factor: keptForm=newerOfOther
// Proves: TC-011-033-N
#[test]
fn log_file_of_another_callsign_in_a_newer_form_is_named_and_left() {
    let own_file = text_of_form(PRESENT_FORM);
    let newer = kept_text(Some(PRESENT_FORM + 1), "", &[]);
    let name = "wsjt-rust-shacklog-Q1XYZ.adi";
    let mut b = started_with(&[(LOG_FILE, &own_file), (name, &newer)]);
    assert_values_taken(&mut b, &[]);
    let file = b.file_of(OTHER);
    assert_eq!(b.log().unreadable_callsign_logs(), [file]);
    b.stop();
    assert_files(&b, &[(LOG_FILE, &own_file), (name, &newer)]);
}

// Factor: keptForm=earlier, changeAfter=firstChange
// Proves: TC-011-033-P
#[test]
fn first_change_leaves_a_copy_beside_the_log_file_and_writes_the_present_form() {
    for form in [1, 2] {
        let original = callsign_file(form);
        let mut b = started_with(&[(LOG_FILE, &original)]);
        let new = own("Q7ABC", qso(7));
        b.complete("A", new.clone());

        assert_eq!(b.kept(), [log_qso("A", &new)]);
        assert!(b.log().not_logged_qsos().is_empty());
        let present = present_with(std::slice::from_ref(&new));
        assert_files(&b, &[(LOG_FILE, &present), (&copy(form, 1), &original)]);
        b.restart();
        assert_values_taken(&mut b, &[record_of(&new)]);
    }
}

// Factor: keptForm=earlier, changeAfter=secondChange
// Proves: TC-011-033-P
#[test]
fn second_change_makes_no_further_copy_in_the_run_and_after_it() {
    let original = callsign_file(2);
    let mut b = started_with(&[(LOG_FILE, &original)]);
    let new = [7, 8, 9].map(|n| own("Q7ABC", qso(n)));
    b.complete("A", new[0].clone());
    b.complete("A", new[1].clone());
    let present = present_with(&new[..2]);
    assert_files(&b, &[(LOG_FILE, &present), (&copy(2, 1), &original)]);

    b.restart();
    b.complete("A", new[2].clone());
    let present = present_with(&new);
    assert_files(&b, &[(LOG_FILE, &present), (&copy(2, 1), &original)]);
}

/// The QSO of the change that failed is held as not logged; the next change that can keep the copy
/// makes it.
// Factor: keptForm=earlier, changeAfter=copyNotKept
// Proves: TC-011-033-N
#[test]
fn change_whose_copy_cannot_be_kept_is_a_write_error_and_leaves_the_log_file() {
    let original = callsign_file(2);
    let mut b = started_with(&[(LOG_FILE, &original)]);
    let (lost, new) = (own("Q7ABC", qso(7)), own("Q8ABC", qso(8)));
    b.store.answers(StoreAnswer::CopyNotKept);
    b.complete("A", lost.clone());

    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    assert!(b.kept().is_empty());
    assert_eq!(b.records(), records());
    assert_files(&b, &[(LOG_FILE, &original)]);

    b.store.answers(StoreAnswer::Product);
    b.complete("A", new.clone());
    assert_eq!(b.kept(), [log_qso("A", &new)]);
    let present = present_with(&[new]);
    assert_files(&b, &[(LOG_FILE, &present), (&copy(2, 1), &original)]);
}

/// This file with its last record twice, and cut in that record.
fn not_convertible(text: &str) -> [(&'static str, String); 2] {
    let last = record_line(records().last().unwrap());
    assert!(text.ends_with(&last), "{text}");
    [
        ("a record twice", format!("{text}{last}")),
        ("cut in a record", text[..text.len() - 8].to_string()),
    ]
}

// Factor: keptForm=earlier, conversion=notConverted
// Proves: TC-011-033-N
#[test]
fn log_file_of_an_earlier_form_that_cannot_be_converted_is_a_read_error_and_is_left() {
    for form in [1, 2] {
        for (what, text) in not_convertible(&callsign_file(form)) {
            assert_read_error(what, LOG_FILE, &text);
        }
    }
}

// Factor: keptForm=withoutCallsign, conversion=notConverted
// Proves: TC-011-033-N
#[test]
fn file_without_a_callsign_that_cannot_be_converted_is_a_read_error_and_is_left() {
    for form in [1, 2] {
        for (what, text) in not_convertible(&text_of_form(form)) {
            assert_read_error(what, WITHOUT_CALLSIGN, &text);
        }
    }
}

// Factor: keptForm=newer
// Proves: TC-011-033-N
#[test]
fn form_number_that_is_no_integer_from_1_on_is_a_read_error() {
    for number in ["0", "-1", "", "x", "2.0"] {
        assert_read_error(number, LOG_FILE, &with_form_number(number));
    }
}

// Factor: keptForm=withoutCallsign
// Proves: TC-011-033-N
#[test]
fn file_without_a_callsign_newer_or_without_a_valid_form_number_is_a_read_error() {
    for number in [newer_form().as_str(), "0", "-1", "", "x", "2.0"] {
        let text = with_form_number(number);
        assert_read_error(number, WITHOUT_CALLSIGN, &text);
    }
}

// Factor: keptForm=earlier, changeAfter=firstChange
// Proves: TC-011-033-E
#[test]
fn form_number_1_is_an_earlier_form_and_the_present_one_leaves_no_copy() {
    let new = own("Q7ABC", qso(7));
    let present = present_with(std::slice::from_ref(&new));
    let form_1 = renumbered(FIRST_OF_CALLSIGN_LOGS, Some("1"));
    let mut b = started_with(&[(LOG_FILE, &form_1)]);
    assert_values_taken(&mut b, &[]);
    b.complete("A", new.clone());
    assert_files(&b, &[(LOG_FILE, &present), (&copy(1, 1), &form_1)]);

    let mut b = started_with(&[(LOG_FILE, &text_of_form(PRESENT_FORM))]);
    b.complete("A", new);
    assert_files(&b, &[(LOG_FILE, &present)]);
}

/// A copy an interrupted change left stays; the next change makes its own beside it.
// Factor: keptForm=earlier, changeAfter=firstChange
// Proves: TC-011-033-E
#[test]
fn copy_left_by_an_interrupted_change_stays_and_the_next_takes_the_next_free_number() {
    let original = callsign_file(2);
    let left = "left by a change that was interrupted";
    let mut b = started_with(&[(LOG_FILE, &original), (&copy(2, 1), left)]);
    let new = own("Q7ABC", qso(7));
    b.complete("A", new.clone());
    let present = present_with(&[new]);
    assert_files(
        &b,
        &[
            (LOG_FILE, &present),
            (&copy(2, 1), left),
            (&copy(2, 2), &original),
        ],
    );
}

/// The change that fails after its copy was made leaves none, so that the next one is the first.
// Factor: keptForm=earlier, changeAfter=firstChange
// Proves: TC-011-033-N
#[test]
fn first_change_that_cannot_be_written_leaves_no_copy() {
    let original = callsign_file(2);
    let mut b = started_with(&[(LOG_FILE, &original)]);
    // A folder stands where the new log file is made.
    let in_the_way = b.folder.join(&format!("{LOG_FILE}.new"));
    fs::create_dir(&in_the_way).expect("a folder of the test");
    let lost = own("Q7ABC", qso(7));
    b.complete("A", lost.clone());
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    assert_files(&b, &[(LOG_FILE, &original)]);

    fs::remove_dir(&in_the_way).expect("a folder of the test");
    let new = own("Q8ABC", qso(8));
    b.complete("A", new.clone());
    let present = present_with(&[new]);
    assert_files(&b, &[(LOG_FILE, &present), (&copy(2, 1), &original)]);
}

// Factor: keptForm=earlier, changeAfter=firstChange
// Proves: TC-011-033-E
#[cfg(windows)]
#[test]
fn first_change_that_waits_for_the_log_file_leaves_one_copy() {
    use std::os::windows::fs::OpenOptionsExt;

    let original = callsign_file(2);
    let mut b = started_with(&[(LOG_FILE, &original)]);
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(b.folder.join(LOG_FILE))
        .expect("the log file held by the test");
    let new = own("Q7ABC", qso(7));
    b.complete("A", new.clone());
    b.wait(FILE_WAIT_MS - 1);
    assert!(b.kept().is_empty() && b.log().not_logged_qsos().is_empty());
    assert_eq!(b.folder.files().len(), 1, "no copy while it waits");
    drop(held);
    b.run();
    let present = present_with(&[new]);
    assert_files(&b, &[(LOG_FILE, &present), (&copy(2, 1), &original)]);
}

// Proves: TC-011-033-E
#[test]
fn export_carries_no_form_number() {
    let mut b = started_with(&[(LOG_FILE, &text_of_form(PRESENT_FORM))]);
    let at = b.clock.0.get();
    let text = b.export_text();
    assert_eq!(text, export_text(&created(at), &records()));
    assert!(!text.contains("form_number"), "{text}");
}

/// A changed form without a new number and a new file in forms/ shows here.
// Proves: TC-011-033-E
#[test]
fn newest_file_written_again_is_the_same_byte_for_byte() {
    let mut b = Bench::unstarted();
    b.set_callsign(OWN_CALL);
    b.start();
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
    b.station_locations(&[(OWN_CALL, "Home")]);
    b.tqsl.state.borrow_mut().end = TqslEnd::Exit {
        after_ms: 0,
        code: 1,
    };
    b.log().shack_ends();
    b.until(|log| log.lotw_upload_done());
    assert_eq!(b.records(), records());

    let written = fs::read_to_string(b.file_of(OWN_CALL)).expect("the log file");
    assert_eq!(written, text_of_form(PRESENT_FORM));
}
