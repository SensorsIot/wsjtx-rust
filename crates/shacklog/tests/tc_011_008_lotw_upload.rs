//! TC-011-008 'The records uploaded to LoTW or kept not yet sent' ('CL-010-33').
//!
//! Base run: uploadEnd taken, signed all, parts one, markedBefore none, confirmedByLoTW false,
//! logsNotSent oneLog: two records not yet sent in the present callsign log, a station location and
//! a tqslPath set; at the shack's end TQSL signs both in its first run and takes both in its second.

mod support;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use support::adif::*;
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const LIMIT_MS: i64 = log_limits::LOTW_UPLOAD_MAX_SECONDS * 1000;
const FIRST_PART: usize = log_limits::LOTW_FIRST_PART_QSOS_MAX;
const FURTHER_PART: usize = log_limits::LOTW_PART_QSOS_MAX;
const SHOWN: usize = log_limits::LOTW_NOT_SIGNED_SHOWN_MAX;
const LOCATION: &str = "Home QTH";
const TQSL_PATH: &str = "C:\\Programs\\TrustedQSL\\tqsl.exe";

/// The callsign of the other callsign log, whose upload comes before that of SHACK_CALL in the
/// order of the callsigns as text.
const OTHER: &str = "DL1XYZ";
const OTHER_LOCATION: &str = "Portable";

/// A shack log started with these callsign logs, the records of each that have the mark not signed
/// by their place in it, and a station location for each.
fn bench_of(logs: &[(&str, &[ShackLogRecord], &[usize])]) -> Bench {
    let mut b = Bench::unstarted();
    for (callsign, records, marked) in logs {
        let ids: Vec<String> = marked
            .iter()
            .map(|n| records[*n].app_wsjtrust_contact_id.clone())
            .collect();
        let text = kept_text(Some(PRESENT_FORM), &kept_not_signed(&ids), records);
        std::fs::write(b.file_of(callsign), text).expect("a file of the test");
    }
    b.station_locations(&[(SHACK_CALL, LOCATION), (OTHER, OTHER_LOCATION)]);
    b.settings.0.borrow_mut().tqsl_path = Some(TQSL_PATH.into());
    b.start();
    b
}

/// The same with the present callsign log alone.
fn bench(records: &[ShackLogRecord], marked: &[usize]) -> Bench {
    bench_of(&[(SHACK_CALL, records, marked)])
}

/// The records of the QSOs with these numbers, each a minute after the one before.
fn records(numbers: impl IntoIterator<Item = u32>) -> Vec<ShackLogRecord> {
    numbers.into_iter().map(|n| record_of(&qso(n))).collect()
}

/// As many records, the latest one last.
fn many(count: usize) -> Vec<ShackLogRecord> {
    records(0..count as u32)
}

/// The same records, the latest one first.
fn latest_first(records: &[ShackLogRecord]) -> Vec<ShackLogRecord> {
    records.iter().rev().cloned().collect()
}

fn exit(code: i32) -> TqslEnd {
    TqslEnd::Exit {
        after_ms: 2000,
        code,
    }
}

/// Every run of TQSL that signs ends as `end`.
fn sign_ends(b: &Bench, end: TqslEnd) {
    b.tqsl.state.borrow_mut().sign.end = end;
}

/// Every run of TQSL that uploads ends as `end`.
fn upload_ends(b: &Bench, end: TqslEnd) {
    b.tqsl.state.borrow_mut().upload.end = end;
}

/// TQSL cannot sign the QSOs with these calls.
fn leaves_out(b: &Bench, records: &[&ShackLogRecord]) {
    let calls = records.iter().map(|r| r.call.clone()).collect();
    b.tqsl.state.borrow_mut().left_out = calls;
}

/// ShackEnds, then `run` until lotwUploadDone; no file of an upload stands then.
#[track_caller]
fn end_shack(b: &mut Bench) {
    b.log().shack_ends();
    b.until(|log| log.lotw_upload_done());
    assert_eq!(b.upload.standing(), [] as [PathBuf; 0], "each is removed");
}

/// One run of TQSL.
#[derive(Debug)]
struct Run {
    uploads: bool,
    callsign: String,
    command: TqslCommand,
    /// The file it was given.
    file: PathBuf,
    text: String,
}

impl Run {
    /// The lines of the records it was given.
    fn lines(&self) -> &str {
        self.text.split_once("<eoh>\n").expect("a header").1
    }
}

/// The runs of TQSL, in their order.
fn runs(b: &Bench) -> Vec<Run> {
    let commands = b.tqsl.state.borrow().commands.clone();
    let written = b.upload.0.borrow().written.clone();
    let run = |command: TqslCommand| {
        let file = PathBuf::from(command.arguments.last().expect("the file"));
        let (_, text) = written.iter().find(|(p, _)| *p == file).expect("its file");
        Run {
            uploads: uploads(&command),
            callsign: argument_of(&command, "-c").expect("a callsign"),
            text: text.clone(),
            command,
            file,
        }
    };
    commands.into_iter().map(run).collect()
}

/// TQSL ran for these callsigns with these records in this order, each time to sign or to upload.
#[track_caller]
fn assert_runs_of(b: &Bench, expected: &[(&str, bool, &[ShackLogRecord])]) {
    let runs = runs(b);
    let given: Vec<_> = runs
        .iter()
        .map(|r| (r.callsign.as_str(), r.uploads, records_for_tqsl(&r.text)))
        .map(|(callsign, uploads, records)| (callsign, uploads, records.len()))
        .collect();
    let named: Vec<_> = expected.iter().map(|(c, u, r)| (*c, *u, r.len())).collect();
    assert_eq!(given, named, "callsign, uploads, number of records");
    for (run, (_, _, records)) in runs.iter().zip(expected) {
        let lines: String = records.iter().map(upload_line).collect();
        assert_eq!(run.lines(), lines);
    }
}

/// The same for the present callsign log alone.
#[track_caller]
fn assert_runs(b: &Bench, expected: &[(bool, &[ShackLogRecord])]) {
    let of_own: Vec<_> = expected.iter().map(|(u, r)| (SHACK_CALL, *u, *r)).collect();
    assert_runs_of(b, &of_own);
}

const SIGNS: bool = false;
const UPLOADS: bool = true;

fn sent(r: &ShackLogRecord, day: &str) -> ShackLogRecord {
    ShackLogRecord {
        lotw_qsl_sent: "Y".into(),
        lotw_qslsdate: Some(day.into()),
        ..r.clone()
    }
}

/// The UTC day of the shack time.
fn today(b: &Bench) -> String {
    adif_date_time(b.clock.0.get()).0
}

/// These records, those at `places` marked sent today.
fn with_sent(b: &Bench, records: &[ShackLogRecord], places: &[usize]) -> Vec<ShackLogRecord> {
    let day = today(b);
    let one = |(n, r): (usize, &ShackLogRecord)| match places.contains(&n) {
        true => sent(r, &day),
        false => r.clone(),
    };
    records.iter().enumerate().map(one).collect()
}

fn failure_of(callsign: &str, cause: LoTWUploadCause, not_sent: usize) -> LoTWUploadFailure {
    LoTWUploadFailure {
        callsign: callsign.into(),
        cause,
        not_sent,
    }
}

fn failed(exit_code: i32) -> LoTWUploadCause {
    LoTWUploadCause::TqslFailed { exit_code }
}

fn not_signed(callsign: &str, count: usize) -> LoTWNotSigned {
    LoTWNotSigned {
        callsign: callsign.into(),
        count,
    }
}

/// A record as lotwNotSignedQSOs names it, on this band.
fn listed(callsign: &str, r: &ShackLogRecord, band: Option<&str>) -> LoTWNotSignedQSO {
    LoTWNotSignedQSO {
        callsign: callsign.into(),
        call: r.call.clone(),
        qso_date: r.qso_date.clone(),
        time_on: r.time_on.clone(),
        band: band.map(String::from),
        mode: r.mode.clone(),
    }
}

/// The present callsign log, now and from the next start on: its records, its failure, and the
/// records with the mark not signed, the latest first.
#[track_caller]
fn assert_kept(
    b: &mut Bench,
    records: &[ShackLogRecord],
    failure: Option<(LoTWUploadCause, usize)>,
    marked: &[&ShackLogRecord],
) {
    let failures: Vec<_> = failure
        .map(|(cause, not_sent)| failure_of(SHACK_CALL, cause, not_sent))
        .into_iter()
        .collect();
    let count = (!marked.is_empty()).then(|| not_signed(SHACK_CALL, marked.len()));
    let list: Vec<_> = marked
        .iter()
        .map(|r| listed(SHACK_CALL, r, Some("20m")))
        .collect();
    for when in ["now", "from the next start"] {
        assert_eq!(b.records(), records, "{when}");
        assert_eq!(b.log().lotw_upload_failures(), failures, "{when}");
        assert_eq!(b.log().lotw_not_signed(), Vec::from_iter(count.clone()));
        assert_eq!(b.log().lotw_not_signed_qsos(), list, "{when}");
        b.restart();
    }
}

/// TQSL's arguments but those that differ between its two runs (LoTWUploadLink).
fn arguments(first: &[&str], location: &str, callsign: &str, last: &[&Path]) -> Vec<OsString> {
    let options = ["-a", "all", "-x", "-l", location, "-c", callsign];
    let options = first.iter().chain(&options).map(OsString::from);
    options.chain(last.iter().map(|p| (*p).into())).collect()
}

/// These are the two runs of one part, by the commands of LoTWUploadLink.
#[track_caller]
fn assert_commands(sign: &Run, upload: &Run, location: &str, callsign: &str) {
    let program = TqslProgram::Path(PathBuf::from(TQSL_PATH));
    assert_eq!(sign.command.program, program);
    assert_eq!(upload.command.program, program);
    let signed = sign.file.with_extension("tq8");
    let last = [Path::new("-o"), &signed, &sign.file];
    let expected = arguments(&["-d"], location, callsign, &last);
    assert_eq!(sign.command.arguments, expected);
    let expected = arguments(&["-d", "-u"], location, callsign, &[&upload.file]);
    assert_eq!(upload.command.arguments, expected);
}

// ---------------------------------------------------------------------------------------------
// The two runs of TQSL and their ends.

// Proves: TC-011-008-P
#[test]
fn records_not_yet_sent_are_signed_then_uploaded_and_marked_sent() {
    let kept = many(2);
    let mut b = bench(&kept, &[]);
    assert!(!b.log().lotw_upload_done(), "false from the shack's start");
    let at = created(b.clock.0.get());
    end_shack(&mut b);

    let latest_first = latest_first(&kept);
    assert_runs(&b, &[(SIGNS, &latest_first), (UPLOADS, &latest_first)]);
    let runs = runs(&b);
    assert_commands(&runs[0], &runs[1], LOCATION, SHACK_CALL);
    let until = created(b.clock.0.get());
    for run in &runs {
        let (_, stamp) = run.text.split_once("<created_timestamp:15>").expect("one");
        let stamp = &stamp[..15];
        assert!(at.as_str() <= stamp && stamp <= until.as_str(), "{stamp}");
        assert_eq!(run.text, upload_text(stamp, &latest_first));
    }
    let kept = with_sent(&b, &kept, &[0, 1]);
    assert_kept(&mut b, &kept, None, &[]);
}

/// A record left out gets the mark; one signed stays not yet sent and has none.
// Factor: uploadEnd=otherExitCode, signed=some
// Proves: TC-011-008-P
#[test]
fn upload_run_with_another_exit_code_marks_none_sent_and_those_left_out_not_signed() {
    let kept = many(3);
    let mut b = bench(&kept, &[]);
    leaves_out(&b, &[&kept[1]]);
    upload_ends(&b, exit(1));
    end_shack(&mut b);

    let signed = [kept[2].clone(), kept[0].clone()];
    assert_runs(&b, &[(SIGNS, &latest_first(&kept)), (UPLOADS, &signed)]);
    assert_kept(&mut b, &kept, Some((failed(1), 3)), &[&kept[1]]);
}

// Factor: uploadEnd=otherExitCode
// Proves: TC-011-008-E
#[test]
fn exit_codes_8_and_9_end_the_upload_run_with_a_failure() {
    for code in [8, 9] {
        println!("exit code {code}");
        let kept = many(1);
        let mut b = bench(&kept, &[]);
        upload_ends(&b, exit(code));
        end_shack(&mut b);
        assert_kept(&mut b, &kept, Some((failed(code), 1)), &[]);
    }
}

/// No code beside 0, 8 and 9 ends it well: no second run, and no mark changes.
// Factor: uploadEnd=otherExitCode, markedBefore=stillNotSigned
// Proves: TC-011-008-E
#[test]
fn exit_codes_beside_0_8_and_9_end_the_signing_run_with_a_failure() {
    for code in [1, 7, 10, -1] {
        println!("exit code {code}");
        let kept = many(2);
        let mut b = bench(&kept, &[0]);
        sign_ends(&b, exit(code));
        end_shack(&mut b);
        assert_runs(&b, &[(SIGNS, &kept[1..])]);
        assert_eq!(b.upload.0.borrow().read, [] as [PathBuf; 0]);
        assert_kept(&mut b, &kept, Some((failed(code), 2)), &[&kept[0]]);
    }
}

// Factor: uploadEnd=noTQSL
// Proves: TC-011-008-P
#[test]
fn tqsl_not_started_fails_the_upload_as_not_found() {
    let kept = many(1);
    let mut b = bench(&kept, &[]);
    sign_ends(&b, TqslEnd::NotFound);
    end_shack(&mut b);
    assert_runs(&b, &[(SIGNS, &kept)]);
    assert_kept(&mut b, &kept, Some((LoTWUploadCause::TqslNotFound, 1)), &[]);
}

// Factor: uploadEnd=noTQSL, signed=some
// Proves: TC-011-008-E
#[test]
fn tqsl_not_started_for_the_upload_run_fails_as_not_found_and_marks_those_left_out() {
    let kept = many(2);
    let mut b = bench(&kept, &[]);
    leaves_out(&b, &[&kept[0]]);
    upload_ends(&b, TqslEnd::NotFound);
    end_shack(&mut b);
    let cause = LoTWUploadCause::TqslNotFound;
    assert_kept(&mut b, &kept, Some((cause, 2)), &[&kept[0]]);
}

/// The upload has ended at the limit from the first start of TQSL, one process ended by the shack
/// log.
#[track_caller]
fn assert_ended_at_the_limit(b: &Bench) {
    let s = b.tqsl.state.borrow();
    assert_eq!(s.ended, 1, "the shack log ends TQSL's process");
    let after = b.passed.0.get() - s.started_at[0];
    assert!(
        (LIMIT_MS..=LIMIT_MS + 2 * RUN_MS).contains(&after),
        "{after}"
    );
}

/// Neither run lasts longer than the limit alone.
// Factor: uploadEnd=timeLimit
// Proves: TC-011-008-P
#[test]
fn runs_that_last_longer_than_the_limit_together_are_ended_at_it() {
    let kept = many(1);
    let mut b = bench(&kept, &[]);
    let two_thirds = TqslEnd::Done {
        after_ms: LIMIT_MS * 2 / 3,
    };
    sign_ends(&b, two_thirds);
    upload_ends(&b, two_thirds);
    end_shack(&mut b);

    assert_ended_at_the_limit(&b);
    assert_runs(&b, &[(SIGNS, &kept), (UPLOADS, &kept)]);
    assert_kept(&mut b, &kept, Some((LoTWUploadCause::TimeLimit, 1)), &[]);
}

// Factor: uploadEnd=timeLimit
// Proves: TC-011-008-E
#[test]
fn signing_run_that_does_not_end_is_ended_at_the_limit_and_no_other_starts() {
    let kept = many(FIRST_PART + 1);
    let mut b = bench(&kept, &[]);
    sign_ends(&b, TqslEnd::NoEnd);
    end_shack(&mut b);
    assert_ended_at_the_limit(&b);
    assert_eq!(runs(&b).len(), 1);
    let failure = Some((LoTWUploadCause::TimeLimit, kept.len()));
    assert_kept(&mut b, &kept, failure, &[]);
}

/// The limit is of all parts: that of the first is taken, and the second does not end in time.
// Factor: uploadEnd=timeLimit, parts=secondFails
// Proves: TC-011-008-E
#[test]
fn limit_counts_the_runs_of_every_part_of_the_upload() {
    let kept = many(FIRST_PART + 1);
    let mut b = bench(&kept, &[]);
    let a_third = TqslEnd::Done {
        after_ms: LIMIT_MS / 3 - RUN_MS,
    };
    sign_ends(&b, a_third);
    upload_ends(&b, a_third);
    end_shack(&mut b);

    assert_ended_at_the_limit(&b);
    let with_first: Vec<usize> = (1..kept.len()).collect();
    let kept = with_sent(&b, &kept, &with_first);
    assert_kept(&mut b, &kept, Some((LoTWUploadCause::TimeLimit, 1)), &[]);
}

// Factor: uploadEnd=timeLimit
// Proves: TC-011-008-E
#[test]
fn runs_that_end_together_just_before_the_limit_take_the_upload() {
    let kept = many(1);
    let mut b = bench(&kept, &[]);
    let half = TqslEnd::Done {
        after_ms: LIMIT_MS / 2 - 2 * RUN_MS,
    };
    sign_ends(&b, half);
    upload_ends(&b, half);
    end_shack(&mut b);
    assert_eq!(b.tqsl.state.borrow().ended, 0);
    let kept = with_sent(&b, &kept, &[0]);
    assert_kept(&mut b, &kept, None, &[]);
}

/// The content of the signed file of these records.
fn signed_content(records: &[ShackLogRecord]) -> String {
    let contacts = records.iter().map(|r| signed_contact(r, "20m", false));
    signed_head(SHACK_CALL) + &contacts.collect::<String>()
}

/// The end of the signing run is 0 or 9; the QSO keeps the mark it has.
// Factor: uploadEnd=signedFileUnreadable
// Proves: TC-011-008-P
#[test]
fn signed_file_not_readable_uploads_nothing_and_changes_no_mark() {
    let kept = many(1);
    let content = signed_content(&kept);
    let whole = gzip(&[content.as_bytes()]);
    let of = |text: &str| SignedFile::Of(gzip(&[text.as_bytes()]));
    let without_end = content.strip_suffix("<eor>\n").expect("its end");
    let longer = content.clone() + "<Rec_Type:9>tCONTACT";
    let two_members = [whole.clone(), whole[..whole.len() / 2].to_vec()].concat();
    let two_and_rest = [whole.clone(), b"no gzip".to_vec()].concat();
    for (what, file) in [
        ("missing", SignedFile::Missing),
        ("cannot be read", SignedFile::CannotBeRead),
        ("empty", SignedFile::Of(Vec::new())),
        ("no gzip", SignedFile::Of(content.clone().into_bytes())),
        ("a gzip cut", SignedFile::Of(whole[..20].to_vec())),
        (
            "a gzip without its last bytes",
            SignedFile::Of(whole[..whole.len() - 1].to_vec()),
        ),
        ("its second member cut", SignedFile::Of(two_members)),
        ("no second member", SignedFile::Of(two_and_rest)),
        ("a value shorter than its length", of(&longer)),
        ("without its last <eor>", of(without_end)),
        (
            "a record behind the last <eor>",
            of(&(content + "<CALL:1>X")),
        ),
        ("no QSO", of(&signed_head(SHACK_CALL))),
        ("nothing in it", of("")),
    ] {
        for (code, marked) in [(0, false), (9, true)] {
            println!("{what}, exit code {code}");
            let places = if marked { vec![0] } else { vec![] };
            let mut b = bench(&kept, &places);
            sign_ends(&b, exit(code));
            b.tqsl.state.borrow_mut().signed_file = file.clone();
            end_shack(&mut b);
            assert_runs(&b, &[(SIGNS, &kept)]);
            let failure = Some((LoTWUploadCause::SignedFileUnreadable, 1));
            let marked: Vec<_> = places.iter().map(|n| &kept[*n]).collect();
            assert_kept(&mut b, &kept, failure, &marked);
        }
    }
}

// Proves: TC-011-008-E
#[test]
fn signed_file_of_several_members_with_line_breaks_types_or_other_bytes_is_read() {
    let kept = many(1);
    let content = signed_content(&kept);
    let (one, two) = content.split_at(content.len() / 2);
    let certificate = b"<Rec_Type:5>tCERT\n<CERTIFICATE:4>\xff\xfe<\xe9\n<eor>\n";
    let with_type = content.replace("<CALL:6>", "<CALL:6:C>");
    for (what, file) in [
        ("two members", gzip(&[one.as_bytes(), two.as_bytes()])),
        (
            "line breaks behind it",
            gzip(&[content.as_bytes(), b"\r\n\n"]),
        ),
        ("bytes not UTF-8", gzip(&[certificate, content.as_bytes()])),
        ("a type in a tag", gzip(&[with_type.as_bytes()])),
    ] {
        println!("{what}");
        let mut b = bench(&kept, &[]);
        b.tqsl.state.borrow_mut().signed_file = SignedFile::Of(file);
        end_shack(&mut b);
        assert_runs(&b, &[(SIGNS, &kept), (UPLOADS, &kept)]);
        let kept = with_sent(&b, &kept, &[0]);
        assert_kept(&mut b, &kept, None, &[]);
    }
}

// Factor: uploadEnd=noStationLocation
// Proves: TC-011-008-P
#[test]
fn without_a_station_location_there_is_no_upload() {
    let kept = many(1);
    let mut b = bench(&kept, &[]);
    b.station_locations(&[]);
    b.log().shack_ends();
    b.run();

    assert!(
        b.log().lotw_upload_done(),
        "done when the upload would begin"
    );
    assert!(b.upload.0.borrow().written.is_empty());
    assert_runs(&b, &[]);
    assert_kept(&mut b, &kept, None, &[]);
}

/// The marks and the failure of a log without a station location stay, and it stands in
/// logsWithoutStationLocation alone until its callsign has one again.
// Factor: uploadEnd=noStationLocation, markedBefore=stillNotSigned
// Proves: TC-011-008-E
#[test]
fn log_that_loses_its_station_location_keeps_its_marks_and_its_failure() {
    let kept = many(2);
    let mut b = bench(&kept, &[0]);
    sign_ends(&b, exit(1));
    end_shack(&mut b);
    b.station_locations(&[]);
    b.restart();
    let failures = [failure_of(SHACK_CALL, failed(1), 2)];
    for when in ["before", "after"] {
        let without = [LogWithoutStationLocation {
            callsign: SHACK_CALL.into(),
            not_sent: 2,
        }];
        assert_eq!(b.log().logs_without_station_location(), without, "{when}");
        assert_eq!(b.log().lotw_not_signed(), [], "{when}");
        assert_eq!(b.log().lotw_not_signed_qsos(), [], "{when}");
        assert_eq!(b.log().lotw_upload_failures(), failures, "{when}");
        end_shack(&mut b);
        assert_eq!(runs(&b).len(), 1, "no second upload");
    }
    b.station_locations(&[(SHACK_CALL, LOCATION)]);
    b.restart();
    assert_eq!(b.log().logs_without_station_location(), []);
    assert_kept(&mut b, &kept, Some((failed(1), 2)), &[&kept[0]]);
}

// ---------------------------------------------------------------------------------------------
// What TQSL signs.

// Factor: signed=some
// Proves: TC-011-008-P
#[test]
fn records_tqsl_leaves_out_get_the_mark_and_hold_the_others_not_back() {
    let kept = many(3);
    let mut b = bench(&kept, &[]);
    leaves_out(&b, &[&kept[1]]);
    end_shack(&mut b);

    let signed = [kept[2].clone(), kept[0].clone()];
    assert_runs(&b, &[(SIGNS, &latest_first(&kept)), (UPLOADS, &signed)]);
    for value in [
        ShackLogValue::LotwNotSigned,
        ShackLogValue::LotwNotSignedQSOs,
    ] {
        assert!(b.told(value));
    }
    let records = with_sent(&b, &kept, &[0, 2]);
    assert_kept(&mut b, &records, None, &[&kept[1]]);
}

// Factor: signed=none
// Proves: TC-011-008-P
#[test]
fn part_of_which_tqsl_signs_none_ends_without_an_upload_and_without_a_failure() {
    let kept = many(2);
    let mut b = bench(&kept, &[]);
    leaves_out(&b, &[&kept[0], &kept[1]]);
    end_shack(&mut b);
    assert_runs(&b, &[(SIGNS, &latest_first(&kept))]);
    let read = b.upload.0.borrow().read.clone();
    assert_eq!(read, [] as [PathBuf; 0], "no signed file is read");
    assert_kept(&mut b, &kept, None, &[&kept[1], &kept[0]]);
}

/// With exit code 0 or 9 the signed file alone says what is signed: here a QSO of no record.
// Factor: signed=none
// Proves: TC-011-008-E
#[test]
fn signed_file_without_a_qso_of_the_part_signs_none_of_it() {
    let kept = many(1);
    for code in [0, 9] {
        println!("exit code {code}");
        let mut b = bench(&kept, &[]);
        sign_ends(&b, exit(code));
        let content = signed_content(&records([7]));
        b.tqsl.state.borrow_mut().signed_file = SignedFile::Of(gzip(&[content.as_bytes()]));
        end_shack(&mut b);
        assert_runs(&b, &[(SIGNS, &kept)]);
        assert_kept(&mut b, &kept, None, &[&kept[0]]);
    }
}

/// The record `kept` is signed, or not, by a signed file with this content behind the head.
#[track_caller]
fn assert_signed_by(what: &str, kept: &ShackLogRecord, contact: &str, signed: bool) {
    let mut b = bench(std::slice::from_ref(kept), &[]);
    let content = signed_head(SHACK_CALL) + contact;
    let file = SignedFile::Of(gzip(&[content.as_bytes()]));
    b.tqsl.state.borrow_mut().signed_file = file;
    sign_ends(&b, exit(9));
    end_shack(&mut b);
    assert_eq!(b.records()[0].lotw_qsl_sent == "Y", signed, "{what}");
    assert_eq!(b.log().lotw_not_signed().is_empty(), signed, "{what}");
}

/// A record of 12:07:15 UTC.
fn at_12_07_15() -> ShackLogRecord {
    ShackLogRecord {
        time_on: "120715".into(),
        ..record_of(&qso(1))
    }
}

// Factor: signed=some
// Proves: TC-011-008-E
#[test]
fn signed_qso_is_that_of_a_record_by_call_date_band_and_minute_alone() {
    let kept = at_12_07_15();
    let change = |name: &str, value: &str| {
        let mut other = kept.clone();
        set_field(&mut other, name, value);
        signed_contact(&other, "20m", false)
    };
    let contact = signed_contact(&kept, "20m", false);
    for (what, contact, signed) in [
        ("the same", contact.clone(), true),
        ("other seconds", change("time_on", "120759"), true),
        ("no seconds", signed_contact(&kept, "20m", true), true),
        ("another mode", change("mode", "DATA"), true),
        ("twice", contact.repeat(2), true),
        ("small letters", contact.to_lowercase(), true),
        ("the next minute", change("time_on", "120800"), false),
        ("the minute before", change("time_on", "120659"), false),
        ("the next day", change("qso_date", "20261215"), false),
        ("another call", change("call", "K1ABC/P"), false),
        ("another band", signed_contact(&kept, "40m", false), false),
    ] {
        // Another QSO beside it, since a file without one is not readable.
        let contact = contact + &signed_contact(&record_of(&qso(9)), "20m", false);
        assert_signed_by(what, &kept, &contact, signed);
    }
}

/// The CALL of the station's own record, and one of any other kind, is no QSO.
// Factor: signed=some
// Proves: TC-011-008-E
#[test]
fn record_of_another_kind_in_the_signed_file_signs_no_qso() {
    let kept = at_12_07_15();
    let other = signed_contact(&record_of(&qso(9)), "20m", false);
    let station = signed_contact(&kept, "20m", false).replace("tCONTACT", "tSTATION");
    assert_signed_by("tSTATION", &kept, &(station + &other), false);
}

// Factor: signed=some
// Proves: TC-011-008-E
#[test]
fn record_in_small_letters_or_without_seconds_or_band_is_found_in_the_signed_file() {
    let with = |change: &dyn Fn(&mut ShackLogRecord)| {
        let mut r = at_12_07_15();
        change(&mut r);
        r
    };
    let contact = signed_contact(&at_12_07_15(), "20m", false);
    for (what, kept, signed) in [
        (
            "a call in small letters",
            with(&|r| r.call = r.call.to_lowercase()),
            true,
        ),
        ("BAND 20M", with(&|r| r.band = Some("20M".into())), true),
        ("HHMM", with(&|r| r.time_on = "1207".into()), true),
        ("only a freq", with(&|r| r.band = None), true),
        (
            "neither band nor freq",
            with(&|r| (r.band, r.freq) = (None, None)),
            false,
        ),
    ] {
        assert_signed_by(what, &kept, &contact, signed);
    }
}

/// TQSL signs one of them; the shack log cannot tell them apart in the signed file.
// Factor: signed=some
// Proves: TC-011-008-E
#[test]
fn records_alike_in_what_is_compared_are_all_signed_with_one_of_them() {
    let alike = ShackLogRecord {
        time_on: "120759".into(),
        mode: "MFSK".into(),
        submode: Some("FT4".into()),
        app_wsjtrust_contact_id: uuid(50),
        ..at_12_07_15()
    };
    let kept = [at_12_07_15(), alike];
    let mut b = bench(&kept, &[]);
    let content = signed_content(&kept[..1]);
    b.tqsl.state.borrow_mut().signed_file = SignedFile::Of(gzip(&[content.as_bytes()]));
    end_shack(&mut b);
    let kept = with_sent(&b, &kept, &[0, 1]);
    assert_kept(&mut b, &kept, None, &[]);
}

/// A whole upload with a TQSL set to leave the seconds out and one that signed each QSO before.
// Proves: TC-011-008-E
#[test]
fn qsos_signed_without_seconds_and_twice_are_uploaded_once_and_marked_sent() {
    let kept = [at_12_07_15(), record_of(&qso(2))];
    let mut b = bench(&kept, &[]);
    {
        let mut tqsl = b.tqsl.state.borrow_mut();
        (tqsl.no_seconds, tqsl.twice) = (true, true);
    }
    end_shack(&mut b);
    assert_runs(&b, &[(SIGNS, &kept), (UPLOADS, &kept)]);
    let kept = with_sent(&b, &kept, &[0, 1]);
    assert_kept(&mut b, &kept, None, &[]);
}

/// The seconds of a record go to TQSL as they are kept, and the fields it takes alone.
// Proves: TC-011-008-E
#[test]
fn file_for_tqsl_has_its_twelve_fields_with_their_lengths_in_bytes() {
    let mut whole = at_12_07_15();
    for (name, value) in import::OTHER_FIELDS {
        set_field(&mut whole, name, value);
    }
    whole.name = Some("Müller".into());
    whole.comment = Some("Grüße".into());
    whole.sat_name = Some("Zürich-1".into());
    whole.lotw_qsl_rcvd = None;
    let mut b = bench(std::slice::from_ref(&whole), &[]);
    end_shack(&mut b);
    let expected = "<call:5>K1ABC <mode:3>FT8 <submode:3>FT4 <qso_date:8>20261214 \
                    <time_on:6>120715 <band:3>20m <freq:7>14.0755 <station_callsign:6>HB9BLA \
                    <my_gridsquare:6>JN47PN <prop_mode:2>ES <sat_name:9>Zürich-1 \
                    <freq_rx:7>14.0765 <eor>\n";
    let runs = runs(&b);
    assert_eq!(runs.len(), 2);
    for run in runs {
        assert_eq!(run.lines(), expected);
    }
}

// ---------------------------------------------------------------------------------------------
// The parts and their order.

// Factor: parts=two
// Proves: TC-011-008-P
#[test]
fn more_records_than_the_first_part_holds_go_in_two_the_latest_first() {
    let kept = many(FIRST_PART + 1);
    let mut b = bench(&kept, &[]);
    end_shack(&mut b);

    let order = latest_first(&kept);
    let (first, second) = order.split_at(FIRST_PART);
    assert_runs(
        &b,
        &[
            (SIGNS, first),
            (UPLOADS, first),
            (SIGNS, second),
            (UPLOADS, second),
        ],
    );
    let all: Vec<usize> = (0..kept.len()).collect();
    let kept = with_sent(&b, &kept, &all);
    assert_kept(&mut b, &kept, None, &[]);
}

// Proves: TC-011-008-E
#[test]
fn as_many_records_as_the_first_part_holds_go_in_one() {
    let kept = many(FIRST_PART);
    let mut b = bench(&kept, &[]);
    end_shack(&mut b);
    let order = latest_first(&kept);
    assert_runs(&b, &[(SIGNS, &order), (UPLOADS, &order)]);
}

// Factor: parts=two
// Proves: TC-011-008-E
#[test]
fn further_part_holds_at_most_its_own_limit() {
    for (count, sizes) in [
        (FIRST_PART + FURTHER_PART, vec![FIRST_PART, FURTHER_PART]),
        (
            FIRST_PART + FURTHER_PART + 1,
            vec![FIRST_PART, FURTHER_PART, 1],
        ),
    ] {
        let mut b = bench(&many(count), &[]);
        end_shack(&mut b);
        let given = runs(&b).into_iter().filter(|r| r.uploads);
        let given: Vec<usize> = given.map(|r| r.lines().lines().count()).collect();
        assert_eq!(given, sizes);
        assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "Y"));
    }
}

// Factor: parts=secondFails, uploadEnd=otherExitCode
// Proves: TC-011-008-P
#[test]
fn second_part_that_fails_leaves_the_first_marked_sent_and_ends_the_upload() {
    let kept = many(FIRST_PART + FURTHER_PART + 1);
    let mut b = bench(&kept, &[]);
    {
        let upload = &mut b.tqsl.state.borrow_mut().upload;
        upload.next.push_back(upload.end);
        upload.end = exit(1);
    }
    end_shack(&mut b);

    assert_eq!(runs(&b).len(), 4, "no third part");
    let left = kept.len() - FIRST_PART;
    let first: Vec<usize> = (left..kept.len()).collect();
    let kept = with_sent(&b, &kept, &first);
    assert_kept(&mut b, &kept, Some((failed(1), left)), &[]);
}

/// The start counts, not the place in the log; of the same start the place counts.
// Proves: TC-011-008-E
#[test]
fn records_of_a_part_stand_by_their_start_and_of_the_same_in_the_order_of_the_log() {
    let at = |n: u32, date: &str, time: &str| ShackLogRecord {
        qso_date: date.into(),
        time_on: time.into(),
        ..record_of(&qso(n))
    };
    let kept = [
        at(1, "20261213", "235959"),
        at(2, "20261214", "080000"),
        at(3, "20261214", "080001"),
        at(4, "20261214", "080000"),
        at(5, "20251231", "120000"),
        at(6, "20261214", "080000"),
    ];
    let mut b = bench(&kept, &[]);
    end_shack(&mut b);
    let order = [2, 1, 3, 5, 0, 4].map(|n: usize| kept[n].clone());
    assert_runs(&b, &[(SIGNS, &order), (UPLOADS, &order)]);
}

// Factor: confirmedByLoTW=true
// Proves: TC-011-008-P
#[test]
fn record_lotw_has_confirmed_is_not_uploaded_and_its_status_sent_stays() {
    let mut kept = many(2);
    kept[1].lotw_qsl_rcvd = Some("Y".into());
    let mut b = bench(&kept, &[]);
    end_shack(&mut b);
    assert_runs(&b, &[(SIGNS, &kept[..1]), (UPLOADS, &kept[..1])]);
    let kept = with_sent(&b, &kept, &[0]);
    assert_eq!(kept[1].lotw_qsl_sent, "N");
    assert_kept(&mut b, &kept, None, &[]);
}

// Factor: confirmedByLoTW=true
// Proves: TC-011-008-E
#[test]
fn only_y_sent_and_y_or_v_received_in_either_case_count_as_sent() {
    let statuses = [
        ("N", None, false),
        ("Y", None, true),
        ("y", None, true),
        ("R", None, false),
        ("N", Some("V"), true),
        ("R", Some("v"), true),
        ("N", Some("y"), true),
        ("N", Some("N"), false),
        ("N", Some("R"), false),
        ("N", Some("I"), false),
    ];
    let kept: Vec<ShackLogRecord> = (0..)
        .zip(&statuses)
        .map(|(n, (sent, received, _))| ShackLogRecord {
            lotw_qsl_sent: sent.to_string(),
            lotw_qsl_rcvd: received.map(String::from),
            ..record_of(&qso(n))
        })
        .collect();
    let mut b = bench(&kept, &[]);
    upload_ends(&b, exit(1));
    end_shack(&mut b);
    let not_sent = kept.iter().zip(&statuses).filter(|(_, s)| !s.2);
    let not_sent: Vec<_> = not_sent.rev().map(|(r, _)| r.clone()).collect();
    assert_runs(&b, &[(SIGNS, &not_sent), (UPLOADS, &not_sent)]);
    assert_kept(&mut b, &kept, Some((failed(1), not_sent.len())), &[]);
}

// Factor: confirmedByLoTW=true
// Proves: TC-011-008-N
#[test]
fn without_a_record_not_yet_sent_there_is_no_upload() {
    let mut kept = many(2);
    kept[0].lotw_qsl_rcvd = Some("Y".into());
    kept[1].lotw_qsl_sent = "Y".into();
    let mut b = bench(&kept, &[]);
    end_shack(&mut b);
    assert_runs(&b, &[]);
    assert_kept(&mut b, &kept, None, &[]);
}

// ---------------------------------------------------------------------------------------------
// The mark not signed.

/// The record marked is the latest one, and still goes last.
// Factor: markedBefore=stillNotSigned
// Proves: TC-011-008-P
#[test]
fn marked_record_goes_behind_all_others_and_holds_none_back() {
    let kept = many(2);
    let mut b = bench(&kept, &[1]);
    leaves_out(&b, &[&kept[1]]);
    end_shack(&mut b);
    assert_runs(
        &b,
        &[
            (SIGNS, &kept[..1]),
            (UPLOADS, &kept[..1]),
            (SIGNS, &kept[1..]),
        ],
    );
    let records = with_sent(&b, &kept, &[0]);
    assert_kept(&mut b, &records, None, &[&kept[1]]);
}

// Factor: markedBefore=nowSigned
// Proves: TC-011-008-P
#[test]
fn marked_record_tqsl_signs_is_sent_and_has_the_mark_no_more() {
    let kept = many(2);
    let mut b = bench(&kept, &[1]);
    end_shack(&mut b);
    let (first, second) = kept.split_at(1);
    assert_runs(
        &b,
        &[
            (SIGNS, first),
            (UPLOADS, first),
            (SIGNS, second),
            (UPLOADS, second),
        ],
    );
    let kept = with_sent(&b, &kept, &[0, 1]);
    assert_kept(&mut b, &kept, None, &[]);
}

/// The next upload takes it among the first again.
// Factor: markedBefore=nowSigned, uploadEnd=otherExitCode
// Proves: TC-011-008-E
#[test]
fn marked_record_signed_loses_the_mark_also_when_the_upload_run_fails() {
    let kept = many(2);
    let mut b = bench(&kept, &[0, 1]);
    leaves_out(&b, &[&kept[1]]);
    upload_ends(&b, exit(1));
    end_shack(&mut b);
    assert_runs(&b, &[(SIGNS, &latest_first(&kept)), (UPLOADS, &kept[..1])]);
    assert_kept(&mut b, &kept, Some((failed(1), 2)), &[&kept[1]]);
}

// Factor: markedBefore=nowSigned, parts=two
// Proves: TC-011-008-E
#[test]
fn marked_records_alone_begin_with_a_first_part_of_the_latest() {
    let kept = many(FIRST_PART + 1);
    let all: Vec<usize> = (0..kept.len()).collect();
    let mut b = bench(&kept, &all);
    end_shack(&mut b);
    let order = latest_first(&kept);
    let (first, second) = order.split_at(FIRST_PART);
    assert_runs(
        &b,
        &[
            (SIGNS, first),
            (UPLOADS, first),
            (SIGNS, second),
            (UPLOADS, second),
        ],
    );
}

/// A record that got the mark in this upload is not tried again in it, and one behind the first
/// part is tried whatever the first part gave.
// Factor: signed=none, parts=two
// Proves: TC-011-008-E
#[test]
fn part_of_which_none_is_signed_holds_the_next_one_not_back() {
    let mut kept = many(FIRST_PART + 1);
    for r in &mut kept[1..] {
        r.call = "Q1ABC".into();
    }
    kept[0].call = "Q2ABC".into();
    let mut b = bench(&kept, &[]);
    leaves_out(&b, &[&kept[1]]);
    end_shack(&mut b);
    let order = latest_first(&kept);
    let (first, second) = order.split_at(FIRST_PART);
    assert_runs(&b, &[(SIGNS, first), (SIGNS, second), (UPLOADS, second)]);
    let records = with_sent(&b, &kept, &[0]);
    let marked: Vec<_> = first.iter().collect();
    assert_kept(&mut b, &records, None, &marked);
}

/// From the read at the start on, before any upload.
// Factor: markedBefore=stillNotSigned
// Proves: TC-011-008-E
#[test]
fn of_more_marked_records_than_are_shown_the_latest_stand_with_the_full_number() {
    for count in [SHOWN, SHOWN + 1] {
        let kept = many(count);
        let all: Vec<usize> = (0..count).collect();
        let mut b = bench(&kept, &all);
        let shown = latest_first(&kept);
        let shown = shown[..SHOWN].iter();
        let shown: Vec<_> = shown.map(|r| listed(SHACK_CALL, r, Some("20m"))).collect();
        assert_eq!(b.log().lotw_not_signed(), [not_signed(SHACK_CALL, count)]);
        assert_eq!(b.log().lotw_not_signed_qsos(), shown);
    }
}

// Factor: markedBefore=stillNotSigned, logsNotSent=twoLogs
// Proves: TC-011-008-E
#[test]
fn marked_records_of_two_logs_stand_each_with_its_own_number_and_its_own_list() {
    let own = many(SHOWN + 1);
    let others: Vec<_> = (1..=2).map(|n| record_of(&qso_as(OTHER, n))).collect();
    let all: Vec<usize> = (0..own.len()).collect();
    let mut b = bench_of(&[(SHACK_CALL, &own, &all), (OTHER, &others, &[0, 1])]);
    let expected = [not_signed(OTHER, 2), not_signed(SHACK_CALL, own.len())];
    assert_eq!(b.log().lotw_not_signed(), expected);
    let of = |callsign, records: &[ShackLogRecord]| {
        let latest = latest_first(records).into_iter().take(SHOWN);
        let list = latest.map(|r| listed(callsign, &r, Some("20m")));
        list.collect::<Vec<_>>()
    };
    let list = [of(OTHER, &others), of(SHACK_CALL, &own)].concat();
    assert_eq!(b.log().lotw_not_signed_qsos(), list);
}

/// The band of the record, or that of its frequency, or none; the submode of MFSK is its mode.
// Factor: markedBefore=stillNotSigned
// Proves: TC-011-008-E
#[test]
fn listed_record_has_its_effective_band_and_its_adif_mode() {
    let mut kept = many(3);
    kept[0].band = Some("20M".into());
    kept[0].mode = "mfsk".into();
    kept[0].submode = Some("ft4".into());
    kept[1].band = None;
    kept[1].freq = Some("7.047500".into());
    (kept[2].band, kept[2].freq) = (None, None);
    let mut b = bench(&kept, &[0, 1, 2]);
    let own = |r, band| listed(SHACK_CALL, r, band);
    let of_mfsk = LoTWNotSignedQSO {
        mode: "FT4".into(),
        ..own(&kept[0], Some("20m"))
    };
    let list = [own(&kept[2], None), own(&kept[1], Some("40m")), of_mfsk];
    assert_eq!(b.log().lotw_not_signed_qsos(), list);
}

/// The import of a file with this record, confirmed by LoTW.
#[track_caller]
fn confirm(b: &mut Bench, record: &ShackLogRecord) {
    let mut confirmed = record.clone();
    confirmed.lotw_qsl_rcvd = Some("Y".into());
    let answer = b.import(&file_of_records(&[confirmed]));
    assert!(
        matches!(answer.as_slice(), [UiItem::Result(r)] if r.present == 1),
        "{answer:?}"
    );
}

// Factor: markedBefore=stillNotSigned, confirmedByLoTW=true
// Proves: TC-011-008-E
#[test]
fn marked_record_an_import_confirms_is_not_named_any_more() {
    let kept = many(2);
    let mut b = bench(&kept, &[0, 1]);
    b.readers.0.borrow_mut().clear();
    confirm(&mut b, &kept[1]);
    for value in [
        ShackLogValue::LotwNotSigned,
        ShackLogValue::LotwNotSignedQSOs,
    ] {
        assert!(b.told(value));
    }
    let mut records = kept.clone();
    records[1].lotw_qsl_rcvd = Some("Y".into());
    assert_kept(&mut b, &records, None, &[&kept[0]]);
}

// ---------------------------------------------------------------------------------------------
// The failure of an earlier upload.

/// Also where TQSL left records out.
// Factor: signed=some
// Proves: TC-011-008-E
#[test]
fn upload_whose_parts_all_end_without_a_failure_removes_the_earlier_one() {
    for left_out in 0..=2 {
        println!("{left_out} records left out");
        let kept = many(2);
        let mut b = bench(&kept, &[]);
        sign_ends(&b, exit(1));
        end_shack(&mut b);
        b.restart();
        let earlier = [failure_of(SHACK_CALL, failed(1), 2)];
        assert_eq!(b.log().lotw_upload_failures(), earlier);

        sign_ends(&b, TqslEnd::Done { after_ms: 2000 });
        let left: Vec<_> = kept[..left_out].iter().collect();
        leaves_out(&b, &left);
        end_shack(&mut b);
        assert_eq!(b.log().lotw_upload_failures(), []);
        b.restart();
        assert_eq!(b.log().lotw_upload_failures(), [], "it is gone for good");
        assert_eq!(b.log().lotw_not_signed_qsos().len(), left_out);
    }
}

/// With the last part, not with the first; and a new failure takes its place.
// Factor: parts=secondFails, uploadEnd=otherExitCode
// Proves: TC-011-008-E
#[test]
fn earlier_failure_stands_until_the_last_part_and_a_new_one_takes_its_place() {
    let kept = many(FIRST_PART + 1);
    let mut b = bench(&kept, &[]);
    sign_ends(&b, exit(1));
    end_shack(&mut b);
    b.restart();
    let sign = TqslEnd::Done { after_ms: 2000 };
    b.tqsl.state.borrow_mut().sign.next.push_back(sign);
    sign_ends(&b, exit(3));
    b.log().shack_ends();
    let tqsl = b.tqsl.state.clone();
    b.until(|_| tqsl.borrow().commands.len() == 4);
    let earlier = [failure_of(SHACK_CALL, failed(1), kept.len())];
    assert_eq!(b.log().lotw_upload_failures(), earlier, "after one part");
    b.until(|log| log.lotw_upload_done());
    let new = [failure_of(SHACK_CALL, failed(3), 1)];
    assert_eq!(b.log().lotw_upload_failures(), new);
}

// Factor: uploadEnd=otherExitCode, confirmedByLoTW=true
// Proves: TC-011-008-E
#[test]
fn import_that_leaves_no_record_not_yet_sent_removes_the_failure() {
    let kept = many(2);
    let mut b = bench(&kept, &[]);
    sign_ends(&b, exit(1));
    end_shack(&mut b);
    b.restart();
    b.readers.0.borrow_mut().clear();
    confirm(&mut b, &kept[0]);
    let failure = [failure_of(SHACK_CALL, failed(1), 2)];
    assert_eq!(b.log().lotw_upload_failures(), failure, "one is left");
    confirm(&mut b, &kept[1]);
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert!(b.told(ShackLogValue::LotwUploadFailures));
    b.restart();
    assert_eq!(b.log().lotw_upload_failures(), [], "it is gone for good");
}

// ---------------------------------------------------------------------------------------------
// The files and the writes.

// Proves: TC-011-008-N
#[test]
fn file_of_the_signing_run_not_written_fails_without_running_tqsl() {
    for part in [true, false] {
        let kept = many(1);
        let mut b = bench(&kept, &[]);
        b.upload.0.borrow_mut().write = UploadWrite::NotWritten { part };
        end_shack(&mut b);
        assert_runs(&b, &[]);
        let failure = Some((LoTWUploadCause::FileNotWritten, 1));
        assert_kept(&mut b, &kept, failure, &[]);
    }
}

// Factor: signed=some
// Proves: TC-011-008-N
#[test]
fn file_of_the_upload_run_not_written_fails_and_marks_those_left_out() {
    let kept = many(2);
    let mut b = bench(&kept, &[]);
    leaves_out(&b, &[&kept[0]]);
    {
        let mut files = b.upload.0.borrow_mut();
        files.next_writes.push_back(UploadWrite::Written);
        files.write = UploadWrite::NotWritten { part: true };
    }
    end_shack(&mut b);
    assert_runs(&b, &[(SIGNS, &latest_first(&kept))]);
    let failure = Some((LoTWUploadCause::FileNotWritten, 2));
    assert_kept(&mut b, &kept, failure, &[&kept[0]]);
}

/// The other callsign log holds more than one part, the write of its first change fails.
// Factor: logsNotSent=twoLogs, parts=two, signed=some
// Proves: TC-011-008-N
#[test]
fn change_of_a_part_that_meets_a_write_error_ends_the_upload_of_its_log_alone() {
    let others = (0..=FIRST_PART as u32).map(|n| record_of(&qso_as(OTHER, n)));
    let others: Vec<_> = others.collect();
    let own = many(1);
    let mut b = bench_of(&[(SHACK_CALL, &own, &[]), (OTHER, &others, &[])]);
    leaves_out(&b, &[&others[1]]);
    let other = of_callsign(OTHER);
    b.store.answers_at(&other, StoreAnswer::NotWritten);
    end_shack(&mut b);

    let uploaded: Vec<_> = runs(&b).into_iter().map(|r| r.callsign).collect();
    assert_eq!(uploaded, [OTHER, OTHER, SHACK_CALL, SHACK_CALL]);
    assert_eq!(b.log().lotw_not_signed(), [], "no mark is kept");
    assert_eq!(b.log().lotw_upload_failures(), [], "it stays as kept");
    b.store.answers_at(&other, StoreAnswer::Product);
    assert_eq!(b.records(), with_sent(&b, &own, &[0]));
    b.restart_as(OTHER);
    assert_eq!(b.records(), others, "as they were kept");
}

/// A failure kept from an earlier run stays, whether the upload is taken or fails.
// Factor: uploadEnd=otherExitCode
// Proves: TC-011-008-N
#[test]
fn change_that_meets_a_write_error_leaves_the_records_the_marks_and_the_failure() {
    for end in [exit(0), exit(3)] {
        println!("{end:?}");
        let kept = many(2);
        let mut b = bench(&kept, &[0]);
        sign_ends(&b, exit(1));
        end_shack(&mut b);
        b.restart();
        sign_ends(&b, TqslEnd::Done { after_ms: 2000 });
        upload_ends(&b, end);
        let writes = b.store.writes();
        b.store.answers(StoreAnswer::Failed);
        end_shack(&mut b);

        assert_eq!(runs(&b).len(), 3, "TQSL ran, and no further part began");
        assert!(b.store.writes() > writes, "the write error was met");
        b.store.answers(StoreAnswer::Product);
        assert_kept(&mut b, &kept, Some((failed(1), 2)), &[&kept[0]]);
    }
}

// Proves: TC-011-008-E
#[test]
fn upload_begins_after_everything_handed_over_before_shack_ends_and_holds_it() {
    let (first, completed) = (qso(1), qso(2));
    let mut b = bench(&[record_of(&first)], &[]);
    b.store.answers(StoreAnswer::Locked);
    b.complete("A", completed.clone());
    let imported = record_of(&qso(5));
    let answer = b.import(&file_of_records(std::slice::from_ref(&imported)));
    assert!(answer.is_empty(), "it waits for the file: {answer:?}");
    b.log().shack_ends();
    b.wait(FILE_WAIT_MS - 1);
    assert_runs(&b, &[]);
    assert!(!b.log().lotw_upload_done());

    b.store.answers(StoreAnswer::Product);
    b.until(|log| log.lotw_upload_done());
    assert!(matches!(b.ui.take().as_slice(), [UiItem::Result(_)]));
    let kept = [record_of(&first), record_of(&completed), imported];
    let order = latest_first(&kept);
    assert_runs(&b, &[(SIGNS, &order), (UPLOADS, &order)]);
    let kept = with_sent(&b, &kept, &[0, 1, 2]);
    assert_eq!(b.records(), kept);
}

// Proves: TC-011-008-E
#[test]
fn without_a_tqsl_path_tqsl_is_found_by_the_search_path() {
    let mut b = bench(&many(1), &[]);
    b.settings.0.borrow_mut().tqsl_path = None;
    end_shack(&mut b);
    let programs = runs(&b).into_iter().map(|r| r.command.program);
    let programs: Vec<_> = programs.collect();
    assert_eq!(programs, [TqslProgram::SearchPath, TqslProgram::SearchPath]);
}

/// The change of a part is written before the next part begins, and that of the last before the
/// upload is done.
// Factor: parts=two
// Proves: TC-011-008-E
#[test]
fn next_part_and_the_end_of_the_upload_wait_for_the_change_of_a_part() {
    let mut b = bench(&many(FIRST_PART + 1), &[]);
    let store = b.store.clone();
    b.log().shack_ends();
    for runs_before in [2, 4] {
        let writes = store.writes();
        store.answers(StoreAnswer::Locked);
        b.until(|_| store.writes() > writes);
        b.wait(FILE_WAIT_MS / 2);
        assert_eq!(runs(&b).len(), runs_before);
        assert!(!b.log().lotw_upload_done(), "not while the change waits");
        store.answers(StoreAnswer::Product);
        let tqsl = b.tqsl.state.clone();
        b.until(|log| log.lotw_upload_done() || tqsl.borrow().commands.len() > runs_before);
    }
    assert!(b.log().lotw_upload_done());
    b.restart();
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "Y"));
}

// ---------------------------------------------------------------------------------------------
// The callsign logs.

/// The records of the other callsign log.
fn others() -> [ShackLogRecord; 2] {
    [8, 9].map(|n| record_of(&qso_as(OTHER, n)))
}

/// A started shack log with one record not yet sent in the present callsign log and two in that of
/// OTHER, each with a station location.
fn two_logs() -> Bench {
    bench_of(&[(SHACK_CALL, &many(1), &[]), (OTHER, &others(), &[])])
}

/// The callsign of each upload, in their order: that of each run of TQSL that signs.
fn uploaded(b: &Bench) -> Vec<String> {
    let runs = runs(b).into_iter().filter(|r| !r.uploads);
    runs.map(|r| r.callsign).collect()
}

/// Whether every record of the log of this callsign is marked sent, or none, after a start with
/// it.
#[track_caller]
fn sent_as(b: &mut Bench, callsign: &str) -> bool {
    b.restart_as(callsign);
    let marks: Vec<String> = b.records().into_iter().map(|r| r.lotw_qsl_sent).collect();
    assert!(!marks.is_empty(), "the log has records");
    let all = marks.iter().all(|m| m == "Y");
    assert!(all || marks.iter().all(|m| m == "N"), "{marks:?}");
    all
}

// Factor: logsNotSent=twoLogs
// Proves: TC-011-008-P
#[test]
fn each_log_is_an_upload_of_its_own_one_after_the_other() {
    let mut b = two_logs();
    b.log().shack_ends();
    let tqsl = b.tqsl.state.clone();
    b.until(|_| tqsl.borrow().commands.len() == 3);
    let upload = b.upload.standing();
    assert_eq!(upload.len(), 1, "the files of the first are removed");
    assert!(!b.log().lotw_upload_done(), "not after the first");
    b.until(|log| log.lotw_upload_done());

    let (own, others) = (many(1), latest_first(&others()));
    assert_runs_of(
        &b,
        &[
            (OTHER, SIGNS, &others),
            (OTHER, UPLOADS, &others),
            (SHACK_CALL, SIGNS, &own),
            (SHACK_CALL, UPLOADS, &own),
        ],
    );
    let runs = runs(&b);
    assert_commands(&runs[0], &runs[1], OTHER_LOCATION, OTHER);
    assert_commands(&runs[2], &runs[3], LOCATION, SHACK_CALL);
    assert_eq!(b.upload.standing(), [] as [PathBuf; 0], "each is removed");
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert_eq!(b.log().logs_without_station_location(), []);
    assert!(sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
}

// Factor: logsNotSent=twoOneWithoutStationLocation
// Proves: TC-011-008-P
#[test]
fn log_without_a_station_location_is_named_before_and_after_and_not_uploaded() {
    let mut b = two_logs();
    b.station_locations(&[(SHACK_CALL, LOCATION)]);
    let without = [LogWithoutStationLocation {
        callsign: OTHER.into(),
        not_sent: 2,
    }];
    assert_eq!(b.log().logs_without_station_location(), without);
    end_shack(&mut b);

    assert_eq!(uploaded(&b), [SHACK_CALL]);
    assert_eq!(b.log().logs_without_station_location(), without);
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert!(!sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
}

/// The number of a log without a station location leaves out what LoTW has confirmed.
// Factor: logsNotSent=twoOneWithoutStationLocation, confirmedByLoTW=true
// Proves: TC-011-008-E
#[test]
fn log_whose_records_are_all_sent_or_confirmed_is_not_named_without_a_station_location() {
    let mut others = others();
    others[0].lotw_qsl_rcvd = Some("Y".into());
    let mut b = bench_of(&[(OTHER, &others, &[])]);
    b.station_locations(&[]);
    let without = LogWithoutStationLocation {
        callsign: OTHER.into(),
        not_sent: 1,
    };
    assert_eq!(b.log().logs_without_station_location(), [without]);
    confirm(&mut b, &others[1]);
    assert_eq!(b.log().logs_without_station_location(), []);
}

// Factor: logsNotSent=twoFirstFails, uploadEnd=otherExitCode
// Proves: TC-011-008-P
#[test]
fn upload_after_a_failed_one_is_taken_and_marked_all_the_same() {
    let mut b = two_logs();
    b.tqsl.state.borrow_mut().upload.next.push_back(exit(1));
    end_shack(&mut b);

    assert_eq!(uploaded(&b), [OTHER, SHACK_CALL]);
    let failure = [failure_of(OTHER, failed(1), 2)];
    assert_eq!(b.log().lotw_upload_failures(), failure);
    assert!(!sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
    let stands = b.log().lotw_upload_failures();
    assert_eq!(stands, failure, "it stands at the next start");
}

/// The present callsign stands between two others, and the settings hold them in another order.
// Factor: uploadEnd=otherExitCode, logsNotSent=twoLogs
// Proves: TC-011-008-E
#[test]
fn logs_without_a_location_and_failures_stand_in_the_order_of_the_callsigns() {
    let last = "W1AW";
    let ordered = [OTHER, SHACK_CALL, last];
    let of_last = [record_of(&qso_as(last, 7))];
    let mut b = bench_of(&[
        (last, &of_last, &[]),
        (OTHER, &others(), &[]),
        (SHACK_CALL, &many(1), &[]),
    ]);
    b.station_locations(&[]);
    let without = b.log().logs_without_station_location();
    let without: Vec<_> = without.iter().map(|l| l.callsign.clone()).collect();
    assert_eq!(without, ordered);

    b.station_locations(&[(last, LOCATION), (SHACK_CALL, LOCATION), (OTHER, LOCATION)]);
    sign_ends(&b, exit(1));
    end_shack(&mut b);
    assert_eq!(uploaded(&b), ordered);
    let failures = b.log().lotw_upload_failures();
    let failed: Vec<_> = failures.iter().map(|f| f.callsign.clone()).collect();
    assert_eq!(failed, ordered);
}

/// The first log uses up its own limit; the second needs nearly all of its.
// Factor: logsNotSent=twoFirstFails, uploadEnd=timeLimit
// Proves: TC-011-008-E
#[test]
fn upload_of_each_log_has_the_whole_limit() {
    let mut b = two_logs();
    let half = TqslEnd::Done {
        after_ms: LIMIT_MS / 2 - 2 * RUN_MS,
    };
    b.tqsl
        .state
        .borrow_mut()
        .sign
        .next
        .push_back(TqslEnd::NoEnd);
    sign_ends(&b, half);
    upload_ends(&b, half);
    end_shack(&mut b);

    assert_eq!(b.tqsl.state.borrow().ended, 1, "the first alone");
    let failure = [failure_of(OTHER, LoTWUploadCause::TimeLimit, 2)];
    assert_eq!(b.log().lotw_upload_failures(), failure);
    assert!(!sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
}

// Factor: logsNotSent=twoLogs
// Proves: TC-011-008-E
#[test]
fn imported_qso_not_yet_sent_goes_with_the_log_it_was_added_to() {
    let mut b = bench(&many(1), &[]);
    b.station_locations(&[(SHACK_CALL, LOCATION)]);
    b.readers.0.borrow_mut().clear();
    let imported = record_of(&qso_as(OTHER, 9));
    b.import(&file_of_records(std::slice::from_ref(&imported)));
    assert!(b.told(ShackLogValue::LogsWithoutStationLocation));
    let without = LogWithoutStationLocation {
        callsign: OTHER.into(),
        not_sent: 1,
    };
    assert_eq!(b.log().logs_without_station_location(), [without]);

    b.station_locations(&[(OTHER, OTHER_LOCATION), (SHACK_CALL, LOCATION)]);
    end_shack(&mut b);
    assert_eq!(uploaded(&b), [OTHER, SHACK_CALL]);
    assert_eq!(runs(&b)[0].lines(), upload_line(&imported));
    assert!(sent_as(&mut b, OTHER));
}

// Factor: logsNotSent=twoLogs
// Proves: TC-011-008-N
#[test]
fn damaged_log_is_neither_uploaded_nor_named_as_without_a_station_location() {
    let mut b = two_logs();
    b.stop();
    std::fs::write(b.file_of(OTHER), "no log file").expect("a file of the test");
    b.start();
    b.station_locations(&[(SHACK_CALL, LOCATION)]);
    assert_eq!(b.log().logs_without_station_location(), []);
    b.station_locations(&[(SHACK_CALL, LOCATION), (OTHER, OTHER_LOCATION)]);
    end_shack(&mut b);

    assert_eq!(uploaded(&b), [SHACK_CALL]);
    let left = std::fs::read(b.file_of(OTHER)).expect("it stays");
    assert_eq!(left, b"no log file");
}

// Factor: logsNotSent=twoLogs
// Proves: TC-011-008-E
#[test]
fn logs_are_uploaded_in_a_run_without_a_present_one() {
    let mut b = two_logs();
    b.restart_as("");
    end_shack(&mut b);
    assert_eq!(uploaded(&b), [OTHER, SHACK_CALL]);
    assert!(sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
}
