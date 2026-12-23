use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use wsjt_rust_settings::{Json, RadioChoice, StationLetter};
use wsjt_rust_ui::{ActAnswer, Features, ShackAct};

use super::{integer, is_upload_id, LogImportAnswer, LogImportPart, LogImportRequest, LogUpload};
use crate::operator_link::{Answered, UiAct, UiChange, UisSeam};
use crate::shack::{PassedTimeMs, PassedTimeSeam};
use crate::LogImportRefusal;

const ID: &str = "6ec0bd7f-11c0-43da-975e-2a8ad9ebae0b";
const OTHER_ID: &str = "0b7e4f2a-9d35-4c11-8f00-aa00bb11cc22";

struct StandingTime;

impl PassedTimeSeam for StandingTime {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(0)
    }
}

/// UIs whose acts wait for the test to answer them.
#[derive(Default)]
struct HeldUis {
    acts: Mutex<Vec<(UiAct, Answered)>>,
}

impl UisSeam for HeldUis {
    fn has_station(&self, _: StationLetter) -> bool {
        false
    }
    fn act(&self, act: UiAct, answered: Answered) {
        self.acts.lock().unwrap().push((act, answered));
    }
    fn radio_list(&self) -> Vec<RadioChoice> {
        Vec::new()
    }
    fn follow(&self, _: Sender<Arc<UiChange>>) -> Vec<Arc<UiChange>> {
        Vec::new()
    }
}

fn upload() -> (Arc<HeldUis>, LogUpload) {
    let uis = Arc::new(HeldUis::default());
    let upload = LogUpload::new(uis.clone(), Arc::new(StandingTime));
    (uis, upload)
}

fn give(upload: &LogUpload, id: &str, total: i64, part: &[u8]) -> Receiver<LogImportAnswer> {
    let (answered, answer) = channel();
    let part = (!part.is_empty()).then(|| LogImportPart {
        start: 0,
        bytes: part.to_vec(),
    });
    let request = LogImportRequest {
        id: id.to_owned(),
        total_bytes: total,
        part,
    };
    upload.request(request, Box::new(move |a| answered.send(a).unwrap()));
    answer
}

fn body(members: &[(&str, &str)]) -> Features {
    let member = |(name, json): &(&str, &str)| ((*name).to_owned(), Json::parse(json).unwrap());
    members.iter().map(member).collect()
}

#[test]
fn the_first_fault_of_a_body_is_named() {
    for (members, field) in [
        (
            &[("id", "1"), ("total_bytes", "1"), ("other", "1")][..],
            "other",
        ),
        (&[("id", "1")], "total_bytes"),
        (&[("total_bytes", "1"), ("start", "0")], "id"),
        (
            &[("id", "\"a\""), ("total_bytes", "1"), ("bytes", "\"\"")],
            "start",
        ),
        (
            &[("id", "\"a\""), ("total_bytes", "1"), ("start", "0")],
            "bytes",
        ),
        // The id of a reservation is checked before its total_bytes.
        (&[("id", "\"a\""), ("total_bytes", "1.5")], "id"),
        (
            &[
                ("id", "\"6ec0bd7f-11c0-43da-975e-2a8ad9ebae0b\""),
                ("total_bytes", "1e3"),
            ],
            "total_bytes",
        ),
        (
            &[
                ("id", "\"a\""),
                ("total_bytes", "1"),
                ("start", "0"),
                ("bytes", "\"Zg=\""),
            ],
            "bytes",
        ),
    ] {
        let fault = LogImportRequest::read(body(members)).unwrap_err();
        assert_eq!(fault.path, field, "{members:?}");
    }
}

#[test]
fn an_integer_beyond_i64_stays_an_integer() {
    assert_eq!(integer("99999999999999999999"), Some(i64::MAX));
    assert_eq!(integer("-99999999999999999999"), Some(i64::MIN));
    assert_eq!(integer("-7"), Some(-7));
    assert_eq!(integer("1.0"), None);
    assert_eq!(integer("1E3"), None);
}

#[test]
fn only_a_small_letter_uuid_of_version_4_is_an_upload_id() {
    assert!(is_upload_id(ID));
    for other in [
        "",
        "6EC0BD7F-11C0-43DA-975E-2A8AD9EBAE0B",
        "6ec0bd7f-11c0-13da-975e-2a8ad9ebae0b",
        "6ec0bd7f-11c0-43da-c75e-2a8ad9ebae0b",
        "6ec0bd7f011c0-43da-975e-2a8ad9ebae0b",
        "6ec0bd7f-11c0-43da-975e-2a8ad9ebae0",
    ] {
        assert!(!is_upload_id(other), "{other}");
    }
}

#[test]
fn requests_that_wait_for_the_shack_log_are_answered_by_its_answer() {
    let (uis, upload) = upload();
    let _ = give(&upload, ID, 2, b"");
    let last = give(&upload, ID, 2, b"ab");
    let again = give(&upload, ID, 2, b"");
    let late_part = give(&upload, ID, 2, b"ab");
    for waits in [&last, &again, &late_part] {
        assert!(waits.try_recv().is_err());
    }

    let (act, answered) = uis.acts.lock().unwrap().remove(0);
    assert!(matches!(act, UiAct::Shack(ShackAct::LogImport(import)) if import.file == b"ab"));
    answered(ActAnswer::Given);
    let given = LogImportAnswer::Imported(ActAnswer::Given);
    assert_eq!(last.try_recv(), Ok(given.clone()));
    assert_eq!(again.try_recv(), Ok(given.clone()));
    assert_eq!(
        late_part.try_recv(),
        Ok(LogImportAnswer::Refused(LogImportRefusal::StateConflict))
    );
    assert_eq!(give(&upload, ID, 2, b"").try_recv(), Ok(given));
}

#[test]
fn an_answer_of_an_earlier_upload_does_not_end_the_one_reserved_meanwhile() {
    let (uis, upload) = upload();
    let _ = give(&upload, ID, 1, b"");
    let last = give(&upload, ID, 1, b"a");
    let other = give(&upload, OTHER_ID, 2, b"");
    assert!(matches!(other.try_recv(), Ok(LogImportAnswer::Reserved(_))));

    let (_, answered) = uis.acts.lock().unwrap().remove(0);
    answered(ActAnswer::Given);
    assert!(matches!(last.try_recv(), Ok(LogImportAnswer::Imported(_))));
    let part = give(&upload, OTHER_ID, 2, b"b");
    assert!(matches!(part.try_recv(), Ok(LogImportAnswer::PartTaken(_))));
}

#[test]
fn requests_that_wait_go_unanswered_when_the_shack_ends() {
    let (uis, upload) = upload();
    let _ = give(&upload, ID, 1, b"");
    let last = give(&upload, ID, 1, b"a");
    let again = give(&upload, ID, 1, b"");
    uis.acts.lock().unwrap().clear();
    assert!(last.recv().is_err());
    assert!(again.recv().is_err());
    assert!(give(&upload, ID, 1, b"").recv().is_err());
}
