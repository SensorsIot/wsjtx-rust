//! TC-003-005: a log file uploaded in parts, handed whole once to the ShackUI, and the checks of
//! a reservation and of a part ('CL-003-13').

use std::sync::mpsc::channel;
use std::thread;

use wsjt_rust_shack::link_limits::{UPLOAD_BYTES_MAX, UPLOAD_CHUNK_BYTES};
use wsjt_rust_shack::upload_limits::IDLE_SECONDS;
use wsjt_rust_shack::UiAct;
use wsjt_rust_shacklog::{
    ADIFault, ADIFaultKind, CallsignLogCount, ImportRefusalReason, ImportRefused, ImportResult,
    LogImport,
};
use wsjt_rust_ui::{ActAnswer, AnswerItem, ShackAct};

use crate::common::base64;
use crate::common::json::Json;
use crate::common::link::{assert_answer_headers, assert_refused, TestLink};
use crate::common::web::Answer;
use crate::common::{wait_until, HANGS};

const ID: &str = "3f2b8c1e-9a4d-4f6b-8c2d-1e5f7a9b0c3d";
const OTHER_ID: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
const PATH: &str = "/shack/log_import";

fn reservation(id: &str, total_bytes: u64) -> String {
    format!(r#"{{"v":1,"id":"{id}","total_bytes":{total_bytes}}}"#)
}

fn part(id: &str, total_bytes: u64, start: u64, bytes: &[u8]) -> String {
    let bytes = base64(bytes);
    format!(
        r#"{{"v":1,"id":"{id}","total_bytes":{total_bytes},"start":{start},"bytes":"{bytes}"}}"#
    )
}

/// A file of this size, each byte another.
fn file(size: usize) -> Vec<u8> {
    (0..size).map(|i| (i * 7 % 251) as u8).collect()
}

fn number(n: u64) -> Json {
    Json::Number(n.to_string())
}

/// An answer that tells how far the upload is.
#[track_caller]
fn assert_taken(answer: &Answer, status: u16, id: &str, total_bytes: u64, taken: u64) {
    assert_eq!(answer.status, status, "{answer:?}");
    assert_answer_headers(answer);
    let mut json = answer.json();
    assert_eq!(json.at(&["v"]).clone(), number(1));
    assert_eq!(json.at(&["id"]).clone(), Json::text(id));
    assert_eq!(json.at(&["total_bytes"]).clone(), number(total_bytes));
    assert_eq!(json.at(&["taken"]).clone(), number(taken));
}

fn imported(file: &[u8]) -> ActAnswer {
    ActAnswer::Item(Box::new(AnswerItem::ImportResult(ImportResult {
        log_import: LogImport {
            file: file.to_vec(),
        },
        added: 2,
        present: 1,
        confirmed: 0,
        values_corrected: 1,
        values_left_out: 1,
        faults: vec![
            fault(ADIFaultKind::InvalidValue, "band", Some("20m")),
            fault(ADIFaultKind::RepeatedField, "comment", None),
        ],
        callsign_log_counts: vec![log_count("K1ABC", 2, 0), log_count("DL1ABC", 0, 1)],
    })))
}

/// What an import did to the shack log of one callsign.
fn log_count(callsign: &str, added: usize, present: usize) -> CallsignLogCount {
    CallsignLogCount {
        callsign: callsign.into(),
        added,
        present,
    }
}

/// A fault of the second record of a file.
fn fault(code: ADIFaultKind, field: &str, taken_value: Option<&str>) -> ADIFault {
    ADIFault {
        code,
        record_index: 2,
        field: field.into(),
        call: Some("DL2XYZ".into()),
        qso_date: Some("20261214".into()),
        taken_value: taken_value.map(String::from),
    }
}

/// `fault` as the link writes it: its features in snake case; an absent takenValue has no value.
#[track_caller]
fn assert_fault(mut json: Json, field: &str, taken_value: Option<&str>) {
    assert_eq!(json.at(&["record_index"]).clone(), number(2));
    assert_eq!(json.at(&["field"]).clone(), Json::text(field));
    assert_eq!(json.at(&["call"]).clone(), Json::text("DL2XYZ"));
    assert_eq!(json.at(&["qso_date"]).clone(), Json::text("20261214"));
    let taken = match json.members().get("taken_value") {
        Some(Json::Text(value)) => Some(value.clone()),
        _ => None,
    };
    assert_eq!(taken.as_deref(), taken_value, "{json:?}");
}

#[track_caller]
fn assert_import_result(answer: &Answer) {
    assert_eq!(answer.status, 201, "{answer:?}");
    let mut json = answer.json();
    assert_eq!(json.at(&["v"]).clone(), number(1));
    assert_eq!(json.at(&["added"]).clone(), number(2));
    assert_eq!(json.at(&["present"]).clone(), number(1));
    assert_eq!(json.at(&["confirmed"]).clone(), number(0));
    assert_eq!(json.at(&["values_corrected"]).clone(), number(1));
    assert_eq!(json.at(&["values_left_out"]).clone(), number(1));
    let Json::Array(faults) = json.at(&["faults"]).clone() else {
        panic!("a list: {json:?}");
    };
    assert_eq!(faults.len(), 2, "{faults:?}");
    assert_fault(faults[0].clone(), "band", Some("20m"));
    assert_fault(faults[1].clone(), "comment", None);
    let Json::Array(counts) = json.at(&["callsign_log_counts"]).clone() else {
        panic!("a list: {json:?}");
    };
    let counts = counts.into_iter().map(|mut count| {
        ["callsign", "added", "present"].map(|member| count.at(&[member]).clone())
    });
    assert_eq!(
        counts.collect::<Vec<_>>(),
        [
            [Json::text("K1ABC"), number(2), number(0)],
            [Json::text("DL1ABC"), number(0), number(1)]
        ]
    );
    assert!(!json.members().contains_key("log_import"), "{json:?}");
}

/// The file in two parts: 201, 202, 201 with the result.
fn upload_whole(link: &TestLink, file: &[u8]) -> Answer {
    let total = file.len() as u64;
    assert_taken(&link.post(PATH, &reservation(ID, total)), 201, ID, total, 0);
    let half = file.len() / 2;
    let first = link.post(PATH, &part(ID, total, 0, &file[..half]));
    assert_taken(&first, 202, ID, total, half as u64);
    link.post(PATH, &part(ID, total, half as u64, &file[half..]))
}

// Proves: TC-003-005-P
#[test]
fn a_file_in_parts_goes_whole_once_to_the_shack_log() {
    let link = TestLink::start();
    let file = file(1000);
    link.uis.answer_next(imported(&file));
    assert_import_result(&upload_whole(&link, &file));
    assert_eq!(
        link.uis.requests(),
        [UiAct::Shack(ShackAct::LogImport(LogImport { file }))]
    );
}

/// Parts of the largest size are taken; the file goes whole.
// Proves: TC-003-005-P
#[test]
fn parts_of_the_largest_size_are_taken() {
    let link = TestLink::start();
    let file = file(2 * UPLOAD_CHUNK_BYTES + 1);
    let total = file.len() as u64;
    link.uis.answer_next(imported(&file));
    link.post(PATH, &reservation(ID, total));
    let chunk = UPLOAD_CHUNK_BYTES;
    let first = link.post(PATH, &part(ID, total, 0, &file[..chunk]));
    assert_taken(&first, 202, ID, total, chunk as u64);
    let second = link.post(
        PATH,
        &part(ID, total, chunk as u64, &file[chunk..2 * chunk]),
    );
    assert_taken(&second, 202, ID, total, 2 * chunk as u64);
    let last = link.post(PATH, &part(ID, total, 2 * chunk as u64, &file[2 * chunk..]));
    assert_import_result(&last);
    assert_eq!(
        link.uis.request(),
        UiAct::Shack(ShackAct::LogImport(LogImport { file }))
    );
}

// Proves: TC-003-005-P
// Factor: again=true
#[test]
fn the_uploads_own_id_with_its_size_reserved_again_is_200() {
    let link = TestLink::start();
    let file = file(10);
    link.post(PATH, &reservation(ID, 10));
    assert_taken(&link.post(PATH, &reservation(ID, 10)), 200, ID, 10, 0);
    link.post(PATH, &part(ID, 10, 0, &file[..4]));
    assert_taken(&link.post(PATH, &reservation(ID, 10)), 200, ID, 10, 4);
    link.uis.assert_no_request();
}

// Proves: TC-003-005-P
// Factor: progressAt=afterEnd
#[test]
fn a_reservation_again_after_the_end_gives_the_same_result() {
    let link = TestLink::start();
    let file = file(10);
    link.uis.answer_next(imported(&file));
    assert_import_result(&upload_whole(&link, &file));
    assert_import_result(&link.post(PATH, &reservation(ID, 10)));
    assert_eq!(link.uis.requests().len(), 1, "the file goes once");
}

/// While the shack log takes the file every request of the upload waits for its answer.
// Proves: TC-003-005-P
// Factor: progressAt=whileImporting
#[test]
fn while_the_shack_log_takes_the_file_the_requests_wait() {
    let link = TestLink::start();
    let file = file(10);
    link.post(PATH, &reservation(ID, 10));
    link.post(PATH, &part(ID, 10, 0, &file[..5]));
    link.uis.hold();
    let (give, answers) = channel();
    let ask = |body: String| {
        let (address, request, give) = (link.address(), link.post_of(PATH, &body), give.clone());
        thread::spawn(move || {
            let answer = crate::common::web::ask(&address, &request);
            give.send(answer).expect("the test waits");
        });
    };
    // The last part first: the shack log has the file.
    ask(part(ID, 10, 5, &file[5..]));
    assert!(matches!(
        link.uis.request(),
        UiAct::Shack(ShackAct::LogImport(_))
    ));
    // Then the reservation: the upload looks at the clock as it takes a request, each on the
    // thread of its connection.
    let before = link.clock.readers();
    ask(reservation(ID, 10));
    wait_until("the reservation at the upload", || {
        link.clock.readers().len() > before.len()
    });
    assert!(
        answers.try_recv().is_err(),
        "an answer before the shack log has taken the file"
    );
    // An answer given too early is no ImportResult, which only the shack log gives.
    link.uis.answer_next(imported(&file));
    link.uis.release();
    for _ in 0..2 {
        assert_import_result(&answers.recv_timeout(HANGS).expect("an answer"));
    }
}

/// The shack log refuses the file: the last part is answered with its refusal.
// Proves: TC-003-005-N
#[test]
fn a_file_the_shack_log_refuses_is_answered_as_a_refusal() {
    for (reason, code) in [
        (ImportRefusalReason::AutoOn, "autoOn"),
        (ImportRefusalReason::NotADIF, "notADIF"),
        (ImportRefusalReason::CutOff, "cutOff"),
    ] {
        let answer = refused_as(reason);
        assert_refused(&answer, 409, code, None);
        assert!(!answer.json().members().contains_key("fault"), "{code}");
    }
}

/// The answer to an upload whose file the shack log refuses for this reason.
fn refused_as(reason: ImportRefusalReason) -> Answer {
    let link = TestLink::start();
    let file = file(10);
    let refused = ImportRefused {
        log_import: LogImport { file: file.clone() },
        reason,
        callsign_log_counts: Vec::new(),
    };
    link.uis
        .answer_next(ActAnswer::Item(Box::new(AnswerItem::ImportRefused(
            refused,
        ))));
    upload_whole(&link, &file)
}

/// The refusal for a QSO that cannot be read carries its fault, which the page shows.
// Proves: TC-003-005-N
#[test]
fn a_file_with_an_unreadable_qso_is_refused_with_its_fault() {
    let unreadable = fault(ADIFaultKind::MissingRequiredField, "mode", None);
    let answer = refused_as(ImportRefusalReason::QsoUnreadable(unreadable));
    assert_eq!(answer.status, 409, "{answer:?}");
    let mut json = answer.json();
    assert_eq!(json.at(&["code"]).clone(), Json::text("qsoUnreadable"));
    assert!(matches!(json.at(&["message"]), Json::Text(m) if !m.trim().is_empty()));
    assert_fault(json.at(&["fault"]).clone(), "mode", None);
}

/// Another id is busy for idleSeconds after the upload's last request, and taken at it.
// Proves: TC-003-005-N
// Factor: afterIdle=true
#[test]
fn another_id_is_busy_until_the_upload_has_been_idle_long_enough() {
    let link = TestLink::start();
    let file = file(10);
    link.post(PATH, &reservation(ID, 10));
    link.clock.step(30_000);
    link.post(PATH, &part(ID, 10, 0, &file[..4]));
    link.clock.step(IDLE_SECONDS * 1000 - 1);
    let busy = link.post(PATH, &reservation(OTHER_ID, 20));
    assert_refused(&busy, 409, "busy", None);
    link.clock.step(1);
    assert_taken(
        &link.post(PATH, &reservation(OTHER_ID, 20)),
        201,
        OTHER_ID,
        20,
        0,
    );
    // The earlier upload is gone.
    let earlier = link.post(PATH, &part(ID, 10, 4, &file[4..]));
    assert_refused(&earlier, 404, "notFound", None);
}

/// An upload that has ended keeps no other id from a reservation.
// Proves: TC-003-005-P
#[test]
fn after_the_end_another_id_is_reserved_at_once() {
    let link = TestLink::start();
    let file = file(10);
    link.uis.answer_next(imported(&file));
    upload_whole(&link, &file);
    assert_taken(
        &link.post(PATH, &reservation(OTHER_ID, 5)),
        201,
        OTHER_ID,
        5,
        0,
    );
}

// Proves: TC-003-005-N
// Factor: refused=true
#[test]
fn a_reservation_is_refused_by_each_of_its_checks() {
    let link = TestLink::start();
    let invalid_ids = [
        "3F2B8C1E-9A4D-4F6B-8C2D-1E5F7A9B0C3D",
        "3f2b8c1e-9a4d-1f6b-8c2d-1e5f7a9b0c3d",
        "3f2b8c1e-9a4d-4f6b-cc2d-1e5f7a9b0c3d",
        "3f2b8c1e9a4d4f6b8c2d1e5f7a9b0c3d",
        "",
    ];
    for id in invalid_ids {
        let answer = link.post(PATH, &reservation(id, 10));
        assert_refused(&answer, 400, "invalidRequest", Some("id"));
    }
    let as_text = format!(r#"{{"v":1,"id":"{ID}","total_bytes":"10"}}"#);
    assert_refused(
        &link.post(PATH, &as_text),
        400,
        "invalidRequest",
        Some("total_bytes"),
    );
    let fraction = format!(r#"{{"v":1,"id":"{ID}","total_bytes":1.5}}"#);
    assert_refused(
        &link.post(PATH, &fraction),
        400,
        "invalidRequest",
        Some("total_bytes"),
    );
    assert_refused(
        &link.post(PATH, &reservation(ID, 0)),
        400,
        "outOfRange",
        None,
    );
    let above = reservation(ID, UPLOAD_BYTES_MAX + 1);
    assert_refused(&link.post(PATH, &above), 413, "requestTooLarge", None);
    // At the limit it is taken; with another size it conflicts.
    let at_limit = link.post(PATH, &reservation(ID, UPLOAD_BYTES_MAX));
    assert_taken(&at_limit, 201, ID, UPLOAD_BYTES_MAX, 0);
    let other_size = link.post(PATH, &reservation(ID, 10));
    assert_refused(&other_size, 409, "stateConflict", None);
    // Another id while it is in uploading.
    let busy = link.post(PATH, &reservation(OTHER_ID, 10));
    assert_refused(&busy, 409, "busy", None);
    link.uis.assert_no_request();
}

// Proves: TC-003-005-N
// Factor: refused=true
#[test]
fn a_part_is_refused_by_each_of_its_checks() {
    let link = TestLink::start();
    let file = file(UPLOAD_CHUNK_BYTES + 10);
    let total = file.len() as u64;
    link.post(PATH, &reservation(ID, total));
    let empty = link.post(PATH, &part(ID, total, 0, &[]));
    assert_refused(&empty, 400, "invalidRequest", Some("bytes"));
    let without_bytes = format!(r#"{{"v":1,"id":"{ID}","total_bytes":{total},"start":0}}"#);
    let answer = link.post(PATH, &without_bytes);
    assert_eq!(answer.status, 400);
    let not_base64 =
        format!(r#"{{"v":1,"id":"{ID}","total_bytes":{total},"start":0,"bytes":"*!"}}"#);
    assert_refused(
        &link.post(PATH, &not_base64),
        400,
        "invalidRequest",
        Some("bytes"),
    );
    let too_large = part(ID, total, 0, &file[..UPLOAD_CHUNK_BYTES + 1]);
    assert_refused(&link.post(PATH, &too_large), 413, "requestTooLarge", None);
    let other_id = part(OTHER_ID, total, 0, &file[..10]);
    assert_refused(&link.post(PATH, &other_id), 404, "notFound", None);
    let other_total = part(ID, total + 1, 0, &file[..10]);
    assert_refused(&link.post(PATH, &other_total), 409, "stateConflict", None);
    let not_taken_yet = part(ID, total, 5, &file[5..15]);
    assert_refused(&link.post(PATH, &not_taken_yet), 409, "stateConflict", None);
    // Nothing of the refused parts was taken: the first part from 0 is.
    let first = link.post(PATH, &part(ID, total, 0, &file[..10]));
    assert_taken(&first, 202, ID, total, 10);
    let again = part(ID, total, 0, &file[..10]);
    assert_refused(&link.post(PATH, &again), 409, "stateConflict", None);
    // The rest, a part of the largest size, is taken.
    let rest = link.post(PATH, &part(ID, total, 10, &file[10..]));
    assert_ne!(rest.status, 413, "{rest:?}");
    assert_ne!(rest.status, 409, "{rest:?}");
}

/// A part that ends one byte beyond the reserved size; one that ends at it is the last.
// Proves: TC-003-005-N
// Factor: refused=true
#[test]
fn a_part_beyond_the_reserved_size_conflicts() {
    let link = TestLink::start();
    let file = file(11);
    link.post(PATH, &reservation(ID, 10));
    let beyond = link.post(PATH, &part(ID, 10, 0, &file));
    assert_refused(&beyond, 409, "stateConflict", None);
    link.uis.answer_next(imported(&file[..10]));
    assert_import_result(&link.post(PATH, &part(ID, 10, 0, &file[..10])));
}

// Proves: TC-003-005-N
// Factor: refused=true
#[test]
fn a_part_of_an_upload_that_has_ended_conflicts() {
    let link = TestLink::start();
    let file = file(10);
    link.uis.answer_next(imported(&file));
    upload_whole(&link, &file);
    let late = link.post(PATH, &part(ID, 10, 10, b"x"));
    assert_refused(&late, 409, "stateConflict", None);
    let no_upload = TestLink::start();
    let answer = no_upload.post(PATH, &part(ID, 10, 0, b"x"));
    assert_refused(&answer, 404, "notFound", None);
}

/// Of two neighbouring checks the first decides, but for 3/4 of a reservation and 2/3 of a part,
/// which cannot both apply.
// Proves: TC-003-005-N
// Factor: refused=true
#[test]
fn of_two_neighbouring_checks_the_first_decides() {
    let link = TestLink::start();
    // Reservation 1/2: an id of another form and a size of 0.
    let both = reservation("not-an-id", 0);
    assert_refused(&link.post(PATH, &both), 400, "invalidRequest", Some("id"));
    link.post(PATH, &reservation(ID, 10));
    // Reservation 2/3: the upload's own id with a size above the largest.
    let both = reservation(ID, UPLOAD_BYTES_MAX + 1);
    assert_refused(&link.post(PATH, &both), 413, "requestTooLarge", None);
    // Reservation 2/4: another id with a size of 0 while busy.
    let both = reservation(OTHER_ID, 0);
    assert_refused(&link.post(PATH, &both), 400, "outOfRange", None);
    // Part 1/2: no bytes, and an id not the upload's.
    let both = part(OTHER_ID, 10, 0, &[]);
    assert_refused(
        &link.post(PATH, &both),
        400,
        "invalidRequest",
        Some("bytes"),
    );
    // Part 1/3: too many bytes, and a start not taken.
    let both = part(ID, 10, 3, &vec![1; UPLOAD_CHUNK_BYTES + 1]);
    assert_refused(&link.post(PATH, &both), 413, "requestTooLarge", None);
    link.uis.assert_no_request();
}
