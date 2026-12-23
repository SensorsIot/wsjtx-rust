//! TC-080-001: one line of the link byte log for each message pushed, the file in the program's
//! directory and its rotation ('CL-003-05').

use std::collections::BTreeMap;
use std::fs;

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shack::link_traffic_log::{FILE_NAME, ROTATE_BYTES};
use wsjt_rust_shack::socket_protocol::EVENT_DELAY_MS;
use wsjt_rust_shack::{ProgramDirectoryLog, TrafficLine, TrafficLogSeam};
use wsjt_rust_shacktime::CurrentTimeMs;
use wsjt_rust_ui::StationValue;

use crate::common::link::{Setup, TestLink};
use crate::common::web::{Arrived, Socket};
use crate::common::{TestClock, TestFolder, T0};

const OLDER: &str = "link-traffic.1.log";

fn line(at: i64, browser_page: u64, bytes: usize) -> TrafficLine {
    TrafficLine {
        at: CurrentTimeMs(at),
        browser_page,
        bytes,
    }
}

/// The texts among all that come at the time on the clock.
fn texts(socket: &Socket) -> Vec<String> {
    let mut texts = Vec::new();
    for arrived in socket.arrived_settled() {
        match arrived {
            Arrived::Text(text) => texts.push(text),
            Arrived::Ping => {}
            other => panic!("the socket stays open: {other:?}"),
        }
    }
    texts
}

/// How many messages of each size.
fn sizes(sizes: impl Iterator<Item = usize>) -> BTreeMap<usize, usize> {
    let mut counted = BTreeMap::new();
    for size in sizes {
        *counted.entry(size).or_default() += 1;
    }
    counted
}

// Proves: TC-080-001-P
#[test]
fn a_line_is_its_time_its_page_and_its_bytes() {
    assert_eq!(line(T0, 3, 120).text(), "1797249600000 3 120");
    assert_eq!(line(0, 0, 0).text(), "0 0 0");
}

/// Each message pushed is one line, with the shack time and its socket's number; two sockets
/// have two numbers.
// Proves: TC-080-001-P
#[test]
fn every_message_pushed_is_one_line_of_its_page() {
    let link = TestLink::start();
    let first = link.socket();
    let first_texts = texts(&first);
    let second = link.socket();
    let mut second_texts = texts(&second);
    link.pass(500);
    link.uis.value(A, StationValue::Band(Some("20m".into())));
    link.pass(EVENT_DELAY_MS);
    let more = texts(&second);
    assert!(!more.is_empty(), "the change goes out");
    second_texts.extend(more.iter().cloned());
    let mut all_first = first_texts;
    all_first.extend(texts(&first));

    let lines = link.traffic.0.lock().expect("the lines").clone();
    // The sockets are numbered in the order they opened.
    let mut pages: Vec<u64> = lines.iter().map(|l| l.browser_page).collect();
    pages.sort();
    pages.dedup();
    assert_eq!(pages.len(), 2, "{lines:?}");
    for (page, texts) in pages.iter().zip([&all_first, &second_texts]) {
        let of_page = lines.iter().filter(|l| l.browser_page == *page);
        assert_eq!(
            sizes(of_page.map(|l| l.bytes)),
            sizes(texts.iter().map(String::len)),
            "page {page}"
        );
    }
    // The opening went out at T0, the change on the shack time it went out at.
    let change = T0 + 500..=T0 + 500 + EVENT_DELAY_MS;
    assert!(lines
        .iter()
        .all(|l| l.at.0 == T0 || change.contains(&l.at.0)));
    assert!(lines.iter().any(|l| change.contains(&l.at.0)));
}

/// The file holds each line given, in order, with a line feed, once the log is dropped.
// Proves: TC-080-001-P
#[test]
fn the_file_in_the_programs_directory_holds_each_line() {
    let folder = TestFolder::new();
    let mut log = ProgramDirectoryLog::new(folder.path().into());
    let given = [line(T0, 1, 300), line(T0 + 20, 2, 45), line(T0 + 40, 1, 9)];
    for line in given {
        log.line(line);
    }
    drop(log);
    let text = fs::read_to_string(folder.join(FILE_NAME)).expect("the log's file");
    let expected: String = given.iter().map(|l| l.text() + "\n").collect();
    assert_eq!(text, expected);
}

/// A file already there is written on, and its bytes count.
// Proves: TC-080-001-P
#[test]
fn a_file_already_there_is_written_on() {
    let folder = TestFolder::new();
    fs::write(folder.join(FILE_NAME), "1 1 1\n").expect("a file");
    let mut log = ProgramDirectoryLog::new(folder.path().into());
    log.line(line(T0, 1, 5));
    drop(log);
    let text = fs::read_to_string(folder.join(FILE_NAME)).expect("the log's file");
    assert_eq!(text, format!("1 1 1\n{} 1 5\n", T0));
}

/// A file of `size` bytes of lines of the earlier run.
fn earlier(folder: &TestFolder, size: u64) {
    let filler = "x".repeat(size as usize - 1) + "\n";
    fs::write(folder.join(FILE_NAME), filler).expect("an earlier file");
}

// Proves: TC-080-001-P
// Factor: rotate=true
#[test]
fn just_below_its_size_the_file_stays() {
    let folder = TestFolder::new();
    let next = line(T0, 1, 5);
    let length = next.text().len() as u64 + 1;
    earlier(&folder, ROTATE_BYTES - 1 - length);
    let mut log = ProgramDirectoryLog::new(folder.path().into());
    log.line(next);
    drop(log);
    assert!(!folder.join(OLDER).exists());
    let size = fs::metadata(folder.join(FILE_NAME))
        .expect("the file")
        .len();
    assert_eq!(size, ROTATE_BYTES - 1);
}

/// At rotateBytes the file moves into the place of the older one, and no line is lost.
// Proves: TC-080-001-P
// Factor: rotate=true
#[test]
fn at_its_size_the_file_moves_in_the_place_of_the_older() {
    let folder = TestFolder::new();
    fs::write(folder.join(OLDER), "the oldest\n").expect("an older file");
    let next = line(T0, 1, 5);
    let length = next.text().len() as u64 + 1;
    earlier(&folder, ROTATE_BYTES - length);
    let mut log = ProgramDirectoryLog::new(folder.path().into());
    log.line(next);
    log.line(line(T0 + 1, 1, 6));
    drop(log);
    let older = fs::read_to_string(folder.join(OLDER)).expect("the older file");
    assert!(!older.contains("the oldest"), "the older file is replaced");
    assert!(older.starts_with("xxx"), "the earlier lines moved");
    let newer = fs::read_to_string(folder.join(FILE_NAME)).unwrap_or_default();
    let both = older + &newer;
    assert!(both.contains(&format!("{}\n", next.text())));
    assert!(both.ends_with(&format!("{} 1 6\n", T0 + 1)));
    let size = fs::metadata(folder.join(FILE_NAME)).map(|m| m.len());
    assert!(size.unwrap_or(0) < ROTATE_BYTES);
}

/// The log's file cannot be written: the messages go on all the same.
// Proves: TC-080-001-P
// Factor: lineNotWritten=true
#[test]
fn a_line_that_cannot_be_written_changes_nothing_else() {
    let folder = TestFolder::new();
    // A folder in the place of the file.
    fs::create_dir(folder.join(FILE_NAME)).expect("a folder");
    let mut setup = Setup::plain(&folder);
    setup.traffic_log = Some(Box::new(ProgramDirectoryLog::new(folder.path().into())));
    let link: TestLink = setup.listen(&TestClock::at(T0)).expect("the link listens");
    let (socket, opening) = link.opened();
    assert!(!opening.is_empty());
    link.uis.value(A, StationValue::Band(Some("20m".into())));
    link.pass(EVENT_DELAY_MS);
    let mut change = socket.message_of("values");
    assert_eq!(
        change.at(&["station"]).clone(),
        crate::common::json::Json::text("A")
    );
    assert_eq!(link.get("/").status, 200);
    assert!(folder.join(FILE_NAME).is_dir());
}
