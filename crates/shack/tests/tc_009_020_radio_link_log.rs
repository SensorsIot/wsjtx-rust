//! TC-009-020: one line of the radio link log for each CAT exchange that failed, the file in its
//! folder and its rotation ('CL-008-21'). The radio controller of the radio thread writes them with
//! the shack's own filler of RadioLinkLogSeam; the radio is the TestFake of its tests.

mod common;
/// The radio thread of the radio controller's tests, with its TestFake of a radio through CAT.
#[path = "../../radiocontroller/tests/common/mod.rs"]
mod radio_thread;

use std::fs;

use common::TestFolder;
use radio_thread::radio::{kind, Does, COM4, LSB, X};
use radio_thread::{power, Event, Setup, World, A, DIAL_20M_FT8, DIAL_40M_FT8};
use wsjt_rust_radiocontroller::radio_link_log::{FILE_NAME, ROTATE_BYTES};
use wsjt_rust_radiocontroller::{
    ExchangeFailure, ExchangeTimes, HamlibExchange, Meter, RadioLinkLine, RigModel, SplitOperation,
};
use wsjt_rust_shack::RadioLinkLogFolder;
use wsjt_rust_shacktime::TimeOfDayMs;
use wsjt_rust_transmit::TransmitterUse::ForMessage;

const OLDER: &str = "radio-link.1.log";
const REFUSED: Does = Does::Fails(ExchangeFailure::Rejected);
const PORT_FAILED: Does = Does::Fails(ExchangeFailure::PortFailed);

/// The radio thread before the shack is in service, with its radio link log in the folder.
fn logging_to(folder: &TestFolder, setup: Setup) -> World {
    World::filled(setup, |seams| {
        seams.radio_link_log = Box::new(RadioLinkLogFolder::new(folder.path().into()));
    })
}

#[track_caller]
fn linked(folder: &TestFolder) -> World {
    let mut w = logging_to(folder, Setup::cat());
    w.link();
    w
}

/// The file once the radio controller is gone, which writes the lines that wait; none: no file.
fn file_after(w: World, folder: &TestFolder) -> Option<String> {
    drop(w);
    fs::read_to_string(folder.join(FILE_NAME)).ok()
}

/// The text of these lines in the file.
fn text_of(lines: &[RadioLinkLine]) -> String {
    lines.iter().map(|l| l.text() + "\n").collect()
}

/// A line for each exchange since the mark that failed, by its end at the radio and its time. An
/// exchange that is unavailable is no failure. The PC clock was not set meanwhile.
fn failed(w: &World, mark: usize) -> Vec<RadioLinkLine> {
    let to_time_of_day = w.clock.pc_ms() - w.clock.passed_ms();
    w.since(mark, |at, e| match e {
        Event::ExchangeEnd(asked, Err(ended)) if *ended != ExchangeFailure::Unavailable => {
            Some(RadioLinkLine {
                at: TimeOfDayMs(at + to_time_of_day),
                asked: asked.clone(),
                ended: *ended,
            })
        }
        _ => None,
    })
}

/// One reading of a poll ends so, long after the PC clock was set: the file has its one line.
#[track_caller]
fn one_line(does: Does, ended: ExchangeFailure) {
    let folder = TestFolder::new();
    let mut w = linked(&folder);
    w.clock.move_pc(3 * 3_600_000 + 123);
    w.radio.once(X::ReadFrequency, does);
    let mark = w.mark();
    w.until("the failed reading", 5000, |w| {
        !w.ends_of(mark, X::ReadFrequency).is_empty()
    });
    let line = RadioLinkLine {
        at: TimeOfDayMs(w.clock.pc_ms()),
        asked: HamlibExchange::ReadFrequency,
        ended,
    };
    w.run_ms(200);
    let file = file_after(w, &folder);
    assert_eq!(file, Some(text_of(&[line])));
}

// Factor: base
// Proves: TC-009-020-P
#[test]
fn a_reading_without_an_answer_has_one_line_with_its_time_and_end() {
    one_line(Does::NoAnswer, ExchangeFailure::Timeout);
}

// Factor: exchangeEnd=rejected
// Proves: TC-009-020-P
#[test]
fn a_refused_reading_has_one_line() {
    one_line(REFUSED, ExchangeFailure::Rejected);
}

// Factor: exchangeEnd=protocol
// Proves: TC-009-020-P
#[test]
fn an_answer_that_is_not_understood_has_one_line() {
    let not_understood = Does::Fails(ExchangeFailure::Protocol);
    one_line(not_understood, ExchangeFailure::Protocol);
}

// Factor: exchangeEnd=portFailed
// Proves: TC-009-020-P
#[test]
fn a_serial_port_that_fails_has_one_line() {
    one_line(PORT_FAILED, ExchangeFailure::PortFailed);
}

// Factor: exchangeEnd=answered
// Proves: TC-009-020-P
#[test]
fn exchanges_that_are_answered_have_no_line() {
    let folder = TestFolder::new();
    let mut w = linked(&folder);
    w.choose_band(A, "40m");
    w.run_ms(5000);
    assert!(w.count(0, X::SetFrequency) == 1 && w.count(0, X::ReadFrequency) > 5);
    assert_eq!(file_after(w, &folder).unwrap_or_default(), "");
}

/// Also a setting of the dial, which counts as rejected where it is unavailable.
// Factor: exchangeEnd=unavailable
// Proves: TC-009-020-P
#[test]
fn an_exchange_that_is_unavailable_has_no_line() {
    let folder = TestFolder::new();
    let mut w = logging_to(&folder, Setup::cat());
    let unavailable = Does::Fails(ExchangeFailure::Unavailable);
    for on in [X::ReadVox, X::SetFrequency] {
        w.radio.always(on, unavailable.clone());
    }
    w.link();
    w.choose_band(A, "40m");
    w.run_ms(2000);
    assert!(w.slice(A).value_not_set_back, "it counts as rejected");
    assert!(w.count(0, X::ReadVox) == 1 && w.count(0, X::SetFrequency) >= 1);
    assert_eq!(file_after(w, &folder).unwrap_or_default(), "");
}

/// The shack ends during a reading that then ends so, and the link is closed.
#[track_caller]
fn closed_under_a_reading(folder: &TestFolder, does: Does) -> (World, usize) {
    let mut w = linked(folder);
    w.radio.set(|r| r.exchange_ms = 200);
    w.radio.once(X::ReadFrequency, does);
    let mark = w.mark();
    w.until("the reading", 1000, |w| w.radio.in_work(X::ReadFrequency));
    w.shack_ends();
    w.until("the link closed", 5000, |w| w.rc.link_closed());
    assert_eq!(w.ends_of(mark, X::ReadFrequency).len(), 1);
    (w, mark)
}

// Factor: exchangeEnd=cancelled
// Proves: TC-009-020-P
#[test]
fn an_exchange_in_work_when_the_closing_begins_has_no_line() {
    for does in [REFUSED, Does::NoAnswer] {
        let folder = TestFolder::new();
        let (w, _) = closed_under_a_reading(&folder, does.clone());
        let file = file_after(w, &folder);
        assert_eq!(file.unwrap_or_default(), "", "{does:?}");
    }
}

// Factor: exchangeEnd=portFailed; from the requirement
// Proves: TC-009-020-E
#[test]
fn a_serial_port_that_fails_under_an_exchange_in_closing_has_one_line() {
    let folder = TestFolder::new();
    let (w, mark) = closed_under_a_reading(&folder, PORT_FAILED);
    let lines = failed(&w, mark);
    let ends: Vec<_> = lines.iter().map(|l| (&l.asked, l.ended)).collect();
    let port_failed = ExchangeFailure::PortFailed;
    assert_eq!(ends, [(&HamlibExchange::ReadFrequency, port_failed)]);
    assert_eq!(file_after(w, &folder), Some(text_of(&lines)));
}

/// The release and the close that follow the begin of the closing are no exchanges in work then.
// Factor: exchangeEnd=rejected; from the requirement
// Proves: TC-009-020-E
#[test]
fn a_release_and_a_close_that_fail_in_closing_have_a_line_each() {
    let folder = TestFolder::new();
    let mut w = linked(&folder);
    w.on_the_air(A);
    w.radio.once(X::Release, REFUSED);
    w.radio.once(X::Close, REFUSED);
    let mark = w.mark();
    w.shack_ends();
    w.until("the link closed", 5000, |w| w.rc.link_closed());
    let lines = failed(&w, mark);
    let asked: Vec<X> = lines.iter().map(|l| kind(&l.asked)).collect();
    assert_eq!(asked, [X::Release, X::Close]);
    assert_eq!(file_after(w, &folder), Some(text_of(&lines)));
}

/// The search asks at two rates in vain, and later attempts cannot open the port.
// Factor: base; from the requirement
// Proves: TC-009-020-E
#[test]
fn the_failed_exchanges_of_a_search_and_of_an_attempt_have_their_lines() {
    let folder = TestFolder::new();
    let mut w = logging_to(&folder, Setup::cat());
    let at = Some((COM4.to_owned(), 38_400));
    w.radio.set(|r| r.answers_at = at);
    w.link();
    let searched = failed(&w, 0).len();
    assert_eq!(searched, 2, "one at each rate without an answer");
    w.radio.times(X::Open, PORT_FAILED, 2);
    w.port_fails();
    w.until_ready();
    let lines = failed(&w, 0);
    let opens = lines.iter().filter(|l| kind(&l.asked) == X::Open).count();
    assert_eq!((lines.len(), opens), (searched + 3, 2));
    assert_eq!(file_after(w, &folder), Some(text_of(&lines)));
}

/// Each kind of exchange, refused once in a course that has them all: the radio is found
/// transmitting and with every kept value differing, and then sends a message in a split.
// Factor: exchangeEnd=rejected; from the requirement
// Proves: TC-009-020-E
#[test]
fn every_kind_of_exchange_that_fails_has_its_line() {
    let kinds = [
        X::Open,
        X::Close,
        X::ReadFrequency,
        X::SetFrequency,
        X::ReadRadioMode,
        X::SetRadioMode,
        X::ReadSplit,
        X::SetSplit,
        X::ReadSecondVfo,
        X::SetSecondVfo,
        X::SetSecondVfoRadioMode,
        X::ReadTransmitting,
        X::Key,
        X::Release,
        X::ReadVox,
        X::SetVox,
        X::ReadOutputPower,
        X::SetOutputPower,
        X::ReadMeter,
    ];
    for refused in kinds {
        let folder = TestFolder::new();
        let setup = Setup::cat().direct().with(|s| {
            s.split = SplitOperation::Rig;
            s.kept_tx_powers = vec![power("20m", 50)];
        });
        let mut w = logging_to(&folder, setup);
        w.radio.set(|r| {
            r.transmitting = true;
            r.dial_hz = DIAL_40M_FT8;
            r.radio_mode = LSB;
            r.vox = true;
        });
        w.radio.once(refused, REFUSED);
        w.in_service();
        w.run_ms(15_000);
        if w.ends_of(0, refused).iter().all(|(_, end)| end.is_ok()) {
            w.request_at(A, ForMessage, 2400.0);
            w.run_ms(1500);
        }
        if w.radio.transmitting() {
            w.waveform(A, 6000, 0);
            w.run_ms(6000);
        }
        let lines = failed(&w, 0);
        // A refused opening or reading lets the search go on at the other rates, in vain.
        let rejected = |l: &&RadioLinkLine| l.ended == ExchangeFailure::Rejected;
        let asked: Vec<X> = lines
            .iter()
            .filter(rejected)
            .map(|l| kind(&l.asked))
            .collect();
        assert_eq!(asked, [refused], "{lines:?}");
        assert_eq!(file_after(w, &folder), Some(text_of(&lines)));
    }
}

/// The form of the text is left open: it is one line, and another time, another exchange or
/// another end is another text.
// Factor: base; from the requirement
// Proves: TC-009-020-E
#[test]
fn the_text_of_a_line_tells_its_time_what_was_asked_and_its_end() {
    let open = |serial_port: &str, serial_rate| HamlibExchange::Open {
        model: RigModel(3073),
        serial_port: serial_port.into(),
        serial_rate,
    };
    let asked = [
        open(COM4, 115_200),
        open(COM4, 9600),
        open("COM5", 9600),
        HamlibExchange::Close,
        HamlibExchange::ReadFrequency,
        HamlibExchange::SetFrequency(DIAL_20M_FT8),
        HamlibExchange::SetFrequency(DIAL_20M_FT8 + 1.0),
        HamlibExchange::ReadRadioMode,
        HamlibExchange::ReadSplit,
        HamlibExchange::SetSplit(true),
        HamlibExchange::SetSplit(false),
        HamlibExchange::ReadSecondVfo,
        HamlibExchange::SetSecondVfo(DIAL_20M_FT8),
        HamlibExchange::ReadTransmitting,
        HamlibExchange::Key { data_input: true },
        HamlibExchange::Release,
        HamlibExchange::ReadVox,
        HamlibExchange::SetVox(true),
        HamlibExchange::SetVox(false),
        HamlibExchange::ReadOutputPower,
        HamlibExchange::SetOutputPower(0.5),
        HamlibExchange::SetOutputPower(0.51),
        HamlibExchange::ReadMeter(Meter::Alc),
        HamlibExchange::ReadMeter(Meter::Po),
        HamlibExchange::ReadMeter(Meter::Swr),
    ];
    let ends = [
        ExchangeFailure::Rejected,
        ExchangeFailure::Timeout,
        ExchangeFailure::Protocol,
        ExchangeFailure::PortFailed,
    ];
    let t0 = common::T0;
    let mut texts = Vec::new();
    for at in [t0, t0 + 1, t0 + 60_000, t0 + 86_400_000] {
        for asked in &asked {
            for ended in ends {
                let (at, asked) = (TimeOfDayMs(at), asked.clone());
                texts.push(RadioLinkLine { at, asked, ended }.text());
            }
        }
    }
    assert!(texts.iter().all(|t| !t.contains(['\n', '\r'])));
    assert!(texts[0].contains(COM4), "{}", texts[0]);
    let all = texts.len();
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), all, "no two are the same");
}

/// A file of `size` bytes of an earlier run.
fn earlier(folder: &TestFolder, size: u64) {
    let filler = "x".repeat(size as usize - 1) + "\n";
    fs::write(folder.join(FILE_NAME), filler).expect("an earlier file");
}

/// Two readings that fail one after the other, over a file with room for `room` bytes more than
/// the first line needs before it has rotateBytes. Gives both lines.
#[track_caller]
fn two_lines_over_an_earlier_file(folder: &TestFolder, room: u64) -> [String; 2] {
    // The text has the length of any other of the same exchange and end.
    let sample = RadioLinkLine {
        at: TimeOfDayMs(common::T0),
        asked: HamlibExchange::ReadFrequency,
        ended: ExchangeFailure::Timeout,
    };
    let length = text_of(&[sample]).len() as u64;
    earlier(folder, ROTATE_BYTES - length - room);
    let mut w = linked(folder);
    w.radio.times(X::ReadFrequency, Does::NoAnswer, 2);
    let mark = w.mark();
    w.run_ms(5000);
    let lines = failed(&w, mark);
    drop(w);
    assert_eq!(lines.len(), 2);
    let texts = [text_of(&lines[..1]), text_of(&lines[1..])];
    assert_eq!(texts[0].len() as u64, length, "the room the test made");
    texts
}

/// At rotateBytes the file moves into the place of the older one, and no line is lost.
// Factor: rotate=true
// Proves: TC-009-020-P
#[test]
fn at_its_size_the_radio_link_log_moves_in_the_place_of_the_older() {
    let folder = TestFolder::new();
    fs::write(folder.join(OLDER), "the oldest\n").expect("an older file");
    let [first, second] = two_lines_over_an_earlier_file(&folder, 0);
    let older = fs::read_to_string(folder.join(OLDER)).expect("the older file");
    assert!(!older.contains("the oldest"), "the older file is replaced");
    assert!(older.starts_with("xxx"), "the earlier lines moved");
    let newer = fs::read_to_string(folder.join(FILE_NAME)).unwrap_or_default();
    assert!((newer.len() as u64) < ROTATE_BYTES);
    assert!((older + &newer).ends_with(&(first + &second)));
    assert_eq!(folder.names().len(), 2, "{:?}", folder.names());
}

// Factor: rotate=true
// Proves: TC-009-020-E
#[test]
fn a_file_one_byte_below_its_size_is_written_on() {
    let folder = TestFolder::new();
    let [first, second] = two_lines_over_an_earlier_file(&folder, 1);
    let read = |name| fs::read_to_string(folder.join(name)).unwrap_or_default();
    let (older, newer) = (read(OLDER), read(FILE_NAME));
    assert!((older.clone() + &newer).ends_with(&(first.clone() + &second)));
    // One byte below its size after the first line, it had not moved then.
    assert!(!newer.starts_with(&first), "it moved too early");
}

/// The exchanges of the radio thread with their times and bounds, from the link on, with two
/// readings that fail.
#[track_caller]
fn course(folder: &TestFolder) -> Vec<(i64, HamlibExchange, ExchangeTimes)> {
    let mut w = linked(folder);
    w.radio.times(X::ReadFrequency, Does::NoAnswer, 2);
    let mark = w.mark();
    w.run_ms(10_000);
    assert_eq!(failed(&w, mark).len(), 2);
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.halt_causes(mark), []);
    w.since(mark, |at, e| match e {
        Event::Exchange(exchange, times) => Some((at, exchange.clone(), *times)),
        _ => None,
    })
}

/// A folder stands in the place of the file: the exchanges go on as with a file that is written.
// Factor: lineNotWritten=true
// Proves: TC-009-020-P
#[test]
fn a_line_of_the_radio_link_log_that_cannot_be_written_changes_nothing_else() {
    let written = TestFolder::new();
    let with_lines = course(&written);
    assert!(written.join(FILE_NAME).is_file());

    let folder = TestFolder::new();
    fs::create_dir(folder.join(FILE_NAME)).expect("a folder");
    assert_eq!(course(&folder), with_lines);
    assert!(folder.join(FILE_NAME).is_dir());
    assert_eq!(folder.names(), [FILE_NAME]);
}
