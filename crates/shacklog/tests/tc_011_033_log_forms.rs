//! TC-011-033 'A kept log file of another version read and changed' ('CL-010-39', 'CL-010-21').
//!
//! forms/form-N/ holds the invented log files of each FormNumber, as the version that wrote this
//! form left them. Those of forms 1 and 2 are files without a callsign; form 3 has one of a callsign
//! log and one without a callsign, of records that waited for a log that could not be read. A file
//! there is never changed. A new form gets a new number and a new file.

mod support;

use std::fs;
use std::path::PathBuf;

use support::adif::*;
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::Contest;
use wsjt_rust_shacklog::*;

/// The callsign of the shack of the files.
const OWN_CALL: &str = "Q0SHK";
/// The callsign of another callsign log.
const OTHER: &str = "Q1XYZ";
const LOG_FILE: &str = "wsjt-rust-shacklog-Q0SHK.adi";
const COPY_OF_FORM_3: &str = "wsjt-rust-shacklog-Q0SHK.form-3-1.adi";
const WITHOUT_CALLSIGN: &str = "wsjt-rust-shacklog.adi";
const ASIDE: &str = "wsjt-rust-shacklog.aside-1.adi";
/// The ContestSerial of the files.
const NEXT_SERIAL: i64 = 42;

/// The two contests selected in the files, the second logged with a contest id of its own.
fn contests() -> [Contest; 2] {
    [
        contest("WSJT-RUST-ONE", None),
        contest("WSJT-RUST-TWO", Some("RUST-DIGI")),
    ]
}

/// When the files hold the second contest as selected.
const SECOND_SELECTED_AT: i64 = T0 + 4 * MINUTE_MS;

fn own(call: &str, qso: CompletedQSO) -> CompletedQSO {
    CompletedQSO {
        call: call.into(),
        station_callsign: OWN_CALL.into(),
        operator: Some(OWN_CALL.into()),
        ..qso
    }
}

/// The QSOs of an OwnStation in the files: of the first contest one before and one after its
/// selection, one of the second, one without a contest and without a grid.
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

/// The records of the files in the log of OWN_CALL, in their order: two of another log program, the
/// first with every field of a record, the second with letters beyond ASCII and an end tag in its
/// values, then those of the OwnStation.
fn records() -> Vec<ShackLogRecord> {
    let mut whole = bare_record("Q1ABC", "20261213", "101500", "");
    for (name, value) in OTHER_FIELDS {
        set_field(&mut whole, name, value);
    }
    whole.station_callsign = Some(OWN_CALL.into());
    whole.operator = Some("Q0OPR".into());
    let mut letters = bare_record("Q2ABC", "20261213", "102000", &uuid(2));
    letters.station_callsign = Some(OWN_CALL.into());
    letters.name = Some("Zoë Müßli".into());
    letters.comment = Some("日本 <eor> <call:5>Q9ABC, 5 €".into());
    let mut records = vec![whole, letters];
    records.extend(completed().iter().map(record_of));
    records
}

/// The file of forms/ of this FormNumber and this name.
fn text_of(form: i64, name: &str) -> String {
    let forms = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/forms");
    let path = forms.join(format!("form-{form}")).join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The shack log started as OWN_CALL with this file.
fn started_with(name: &str, text: &str, selected: Option<Contest>) -> Bench {
    let mut b = Bench::unstarted();
    b.set_callsign(OWN_CALL);
    {
        let mut settings = b.settings.0.borrow_mut();
        settings.contest_selected_at = selected.as_ref().map(|_| selected_at(SECOND_SELECTED_AT));
        settings.selected_contest = selected;
    }
    fs::write(b.folder.join(name), text).expect("a file of the test");
    b.start();
    b
}

/// The files of the folder but the present log file, by name.
fn beside_the_log(b: &Bench) -> Vec<(String, String)> {
    let files = b.folder.files().into_iter();
    let text = |content| String::from_utf8(content).expect("a log file in UTF-8");
    files
        .filter(|(name, _)| name != LOG_FILE)
        .map(|(name, content)| (name, text(content)))
        .collect()
}

/// The text of the Cabrillo file of a contest; none when it is refused.
#[track_caller]
fn cabrillo(b: &mut Bench, contest: &Contest) -> Option<String> {
    b.ui.take();
    b.log().export_cabrillo(ExportCabrillo {
        contest_id: contest.id.clone(),
    });
    match b.ui.take().as_slice() {
        [UiItem::Cabrillo(file)] => Some(file.text.clone()),
        [UiItem::CabrilloRefused(_)] => None,
        other => panic!("one answer for {}: {other:?}", contest.id),
    }
}

/// The QSO line of a QSO on 14.075500 MHz.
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

/// The present log has the records of the files, `more` taken since, the ContestSerial and the
/// contest selections.
#[track_caller]
fn assert_values(what: &str, b: &mut Bench, more: &[ShackLogRecord]) {
    let read = b.log().log_file_read();
    assert_eq!(read, Some(LogFileRead::RecordsRead), "{what}");
    assert_eq!(b.records(), [records().as_slice(), more].concat(), "{what}");
    assert_eq!(b.log().next_contest_serial(), NEXT_SERIAL, "{what}");
    let [_, one, two, _] = completed();
    for (contest, qso) in contests().iter().zip([one, two]) {
        let expected = cabrillo_text(&full_header(), &[contest_line(&qso)]);
        assert_eq!(cabrillo(b, contest), Some(expected), "{what}");
    }
}

/// After an update of the program the operator finds every QSO of his log again, and the old file
/// stays beside the new one, so that he can go back.
// Proves: TC-011-033
#[test]
fn log_file_of_each_version_is_read_whole_and_kept_as_it_was_beside_the_first_change() {
    // The file of the present form, read here too, is the one the installed version writes: a
    // change of the form without a new number shows here.
    for (form, name, beside) in [
        (1, WITHOUT_CALLSIGN, Some(ASIDE)),
        (2, WITHOUT_CALLSIGN, Some(ASIDE)),
        (3, LOG_FILE, Some(COPY_OF_FORM_3)),
        (PRESENT_FORM, LOG_FILE, None),
    ] {
        let what = format!("form {form}");
        let original = text_of(form, name);
        let [_, second] = contests();
        let mut b = started_with(name, &original, Some(second));
        assert_values(&what, &mut b, &[]);
        if name == LOG_FILE {
            let files = [(LOG_FILE.to_string(), original.clone().into_bytes())];
            assert_eq!(b.folder.files(), files, "{what}: as it was until a change");
        }

        let new = own("Q7ABC", qso(7));
        b.complete("A", new.clone());
        assert_eq!(b.kept(), [log_qso("A", &new)], "{what}");
        for run in ["this run", "the next"] {
            assert_values(&format!("{what}, {run}"), &mut b, &[record_of(&new)]);
            let expected = beside.map(|name| (name.to_string(), original.clone()));
            assert_eq!(beside_the_log(&b), Vec::from_iter(expected), "{what}");
            b.restart();
        }
    }

    // The records that waited, one of each callsign, without a contest selection and a serial.
    let original = text_of(3, WITHOUT_CALLSIGN);
    let mut b = started_with(WITHOUT_CALLSIGN, &original, None);
    let [first, ..] = completed();
    let of_other = CompletedQSO {
        station_callsign: OTHER.into(),
        operator: Some(OTHER.into()),
        ..own("Q7ABC", qso(7))
    };
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records(), [record_of(&first)]);
    assert_eq!(b.log().next_contest_serial(), 1);
    for contest in contests() {
        assert_eq!(cabrillo(&mut b, &contest), None);
    }
    b.restart_as(OTHER);
    assert_eq!(b.records(), [record_of(&of_other)]);
    let aside = fs::read_to_string(b.folder.join(ASIDE));
    assert_eq!(aside.expect("kept aside"), original);
    assert!(!b.folder.join(WITHOUT_CALLSIGN).exists());
}

/// The log of an older version is not touched while no copy of it can be kept, since it is the only
/// original the operator has; he is told of the QSO that was not logged for it.
// Proves: TC-011-033
#[test]
fn log_file_of_an_earlier_version_is_left_while_its_copy_cannot_be_kept() {
    let original = text_of(3, LOG_FILE);
    let [_, second] = contests();
    let mut b = started_with(LOG_FILE, &original, Some(second));
    // The copy is first written under this name, which a folder now has.
    let blocking = b.folder.join(&format!("{COPY_OF_FORM_3}.new"));
    fs::create_dir(&blocking).expect("a folder of the test");
    // The log itself can be written: a new file beside it takes its place.
    let beside = b.folder.join("beside.txt");
    fs::write(&beside, &original)
        .and_then(|()| fs::rename(&beside, b.folder.join(LOG_FILE)))
        .unwrap_or_else(|e| panic!("inconclusive: more than the copy is blocked: {e}"));

    let (lost, next) = (own("Q7ABC", qso(7)), own("Q8ABC", qso(8)));
    b.complete("A", lost.clone());
    b.wait(FILE_WAIT_MS);
    let untouched = [(LOG_FILE.to_string(), original.clone().into_bytes())];
    assert_eq!(
        b.folder.files(),
        untouched,
        "the only original of the log is left byte for byte without a copy"
    );
    assert!(blocking.is_dir(), "inconclusive: the copy was not blocked");
    assert_eq!(b.kept(), [], "no QSOKept");
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    assert_values("without a copy", &mut b, &[]);

    fs::remove_dir(&blocking).expect("the folder of the test");
    b.complete("A", next.clone());
    assert_eq!(b.kept(), [log_qso("A", &next)]);
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    for run in ["this run", "the next"] {
        assert_values(run, &mut b, &[record_of(&next)]);
        let copy = (COPY_OF_FORM_3.to_string(), original.clone());
        assert_eq!(beside_the_log(&b), [copy], "the original, {run}");
        b.restart();
    }
}

/// An older version of the program does not start with the log of a newer one, so that it cannot
/// write away what it does not know in the operator's QSOs.
// Proves: TC-011-033
#[test]
fn log_file_of_a_newer_version_ends_the_start_and_is_left() {
    let form = |number: i64| field("app_wsjtrust_form_number", &number.to_string());
    let present = text_of(PRESENT_FORM, LOG_FILE);
    let newer = present.replace(&form(PRESENT_FORM), &form(PRESENT_FORM + 1));
    assert_ne!(newer, present);
    let mut b = started_with(LOG_FILE, &newer, None);

    assert_eq!(b.log().log_file_read(), Some(LogFileRead::ReadError));
    let file = b.folder.join(LOG_FILE);
    assert_eq!(b.log().unusable_log_file(), Some(file.as_path()));
    b.stop();
    let files = [(LOG_FILE.to_string(), newer.into_bytes())];
    assert_eq!(b.folder.files(), files, "left byte for byte");
}
