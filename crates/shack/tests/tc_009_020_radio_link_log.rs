//! TC-009-020: one line of the radio link log for each CAT exchange that failed, the file in its
//! folder and its rotation (ROTATE_BYTES). The radio controller of the radio thread writes them
//! with the shack's own filler of RadioLinkLogSeam; the radio is the TestFake of its tests.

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
    ExchangeFailure, HamlibExchange, Meter, RadioLinkLine, RigModel, SplitOperation,
};
use wsjt_rust_shack::RadioLinkLogFolder;
use wsjt_rust_shacktime::TimeOfDayMs;
use wsjt_rust_transmit::TransmitterUse::ForMessage;

const OLDER: &str = "radio-link.1.log";
const REFUSED: Does = Does::Fails(ExchangeFailure::Rejected);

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

/// Each kind of exchange but the readings of the attenuator and the preamp, whose refusal has no line
/// (TC-008-012), refused once in a course that has them all: the radio is found
/// transmitting and with every kept value differing, the operator switches its attenuator on, and
/// then it sends a message in a split.
// Proves: TC-009-020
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
        X::SetAttenuator,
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
        w.set_attenuator(A, true);
        w.run_ms(1500);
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
// Proves: TC-009-020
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
        HamlibExchange::SetAttenuator(20),
        HamlibExchange::SetAttenuator(0),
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
/// the first line needs before it has ROTATE_BYTES. Gives both lines.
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

/// At ROTATE_BYTES the file moves into the place of the older one, and no line is lost.
// Proves: TC-009-020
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
