//! The frame of the runs of the assembled program on the IC-7300 simulator and the FT-8 Band
//! Simulator, in the PC's own time. `OnSimulators` starts the program on the serial port or the
//! address the simulator's tool gives (`simulator_port_given`) with the radio named and station A on
//! 20 m, and closes the program with the port free and the simulator receiving; a loss of the band's
//! sound on its way fails the test. `qso_on_the_simulators` puts one whole QSO between the start and
//! the close, from StartCQ and the double-click on the answer until it is kept. The output shows what
//! station A receives and sends.
//!
//! Here stand the tests of this frame and of the other aids of this test program too: the reading of
//! the ADIF text, the stand-in for a program the shack starts, and the way to a real Edge.

use std::collections::HashSet;
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{self, stderr, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wsjt_rust_auto::Leaving;
use wsjt_rust_qso::StartCQ;
use wsjt_rust_radiocontroller::{
    AudioInputEvent, AudioInputSeam, ChooseBand, HamlibAnswer, HamlibExchange,
};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{OperatingMode, RadioKind, SettingChange};
use wsjt_rust_shack::{ShackLife, ShackProgram, UiAct, UiChange, UisSeam};
use wsjt_rust_shacklog::{LogQSO, QSOKept};
use wsjt_rust_ui::{
    ActAnswer, RankedMessageRef, SetOperatingMode, ShackAct, ShackCloseAnswer, ShackValue,
    ShackValueName, SourcedItem, StationAct, StationChosen, StationItem, StationValue,
    StationValueName,
};

use crate::common::band_sound::{BandSound, ADDRESS_VARIABLE};
use crate::common::program::{
    bound_tcp, first_settings, free_port, judges_its_port_first, on_the_pc, put_settings,
    save_anew_on_the_pc, simulator_address, simulator_port_given, taken, HamlibEnd, RadioSetup,
    Start, TestProgram, CALLSIGN, INPUT, SIMULATOR_PORT_VARIABLE,
};
use crate::common::TestFolder;
use crate::stand_in::{self, Host};
use crate::tc_000_001_ft4_simulator::{adif_mode, adif_records, field};
use crate::tc_103_002_main_window::edge;

/// What the run needs, all of it on this PC, under the reservation `simulator`. It stands in the
/// messages for the band's address or sound that is missing and for the looks before the program
/// starts.
fn prepare(mode: OperatingMode) -> String {
    let band_mode = match mode {
        OperatingMode::Ft8 => "FT8",
        OperatingMode::Ft4 => "FT4",
    };
    format!(
        "inconclusive: prepare, under the reservation simulator, the IC-7300 simulator at 115200 \
         baud and CI-V address 94, and the serial port or the address that reaches it in \
         {SIMULATOR_PORT_VARIABLE}, as project-settings/tools/ic7300_simulator.py gives it; the \
         FT-8 Band Simulator in {band_mode} with the callsign K1ABC and one station that answers a \
         CQ, and the address of its sound in {ADDRESS_VARIABLE}, as \
         project-settings/tools/band_simulator.py gives it"
    )
}

/// The band's sound, as the tool that plays the band offers it.
fn joined(prepare: &str) -> BandSound {
    let address = std::env::var(ADDRESS_VARIABLE)
        .unwrap_or_else(|_| panic!("{prepare}. Missing: {ADDRESS_VARIABLE}"));
    BandSound::join(&address).unwrap_or_else(|e| panic!("{prepare}. No sound at {address}: {e}"))
}

/// Fails the test where a block of the sound was lost on its way.
#[track_caller]
fn assert_whole(sound: &BandSound) {
    let lost = sound.lost();
    assert_eq!(lost, None, "the sound between the band and the program");
}

/// The time the band simulator and the IC-7300 simulator take at most to answer for a step.
pub const STEP_MAX: Duration = Duration::from_secs(180);
/// A QSO with one answer: CQ, report, RRR and the 73 heard, with periods of FT8 missed; a period
/// of FT4 is shorter.
const QSO_MAX: Duration = Duration::from_secs(8 * 60);
/// The longest the shack takes to start or to end.
const LIFE_MAX: Duration = Duration::from_secs(60);

/// HH:MM:SS.mmm in UTC of a time in ms since the Unix epoch.
fn utc(ms: i64) -> String {
    let (s, ms) = (ms.div_euclid(1000).rem_euclid(86_400), ms.rem_euclid(1000));
    format!("{:02}:{:02}:{:02}.{ms:03}", s / 3600, s / 60 % 60, s % 60)
}

/// The test's output of what station A receives and sends, as it comes.
#[derive(Default)]
struct Printed {
    /// The source and the message number of each decoded message printed.
    messages: HashSet<(Option<u64>, u32)>,
    /// The start of each period whose decoding is printed as done.
    periods: HashSet<i64>,
}

/// Prints the line after the PC's time of day. The test program holds the output back until the
/// test ends, so the line itself says when it came.
fn print_now(line: &str) {
    println!("{} {line}", utc(pc_now_ms()));
}

/// The PC's time of day, in ms since the Unix epoch.
fn pc_now_ms() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.expect("after 1970").as_millis() as i64
}

/// Prints a decoded message. The band picture and ranking have a type each for it, with the same
/// fields.
macro_rules! print_decoded {
    ($printed:expr, $source:expr, $message:expr) => {
        let m = $message;
        if $printed.messages.insert(($source, m.message_number)) {
            print_now(&format!(
                "decoded: period {}, SNR {} dB, dt {:.1} s, {:.0} Hz, {}",
                utc(m.period_start_ms),
                m.snr_db,
                m.dt_s,
                m.frequency_hz,
                m.content,
            ));
        }
    };
}

impl Printed {
    /// Prints the change where it has a line.
    fn print(&mut self, change: &UiChange) {
        match change {
            UiChange::StationValue(A, value) => match value {
                StationValue::AudioCondition(condition) => {
                    print_now(&format!("slice audio: {condition:?}"));
                }
                StationValue::ReceiveReady(true) => print_now("receive ready"),
                // ReceiveReady(false) comes with its reason, which has the line.
                StationValue::NotReadyReason(Some(reason)) => {
                    print_now(&format!("receive not ready: {reason:?}"));
                }
                _ => {}
            },
            UiChange::StationItem(A, sourced) => self.print_item(sourced),
            _ => {}
        }
    }

    /// No item alone has every decoded message: DecodedMessage only those for the Rx frequency,
    /// RankedMessage only those that name another station, and RankedList all, but only once the
    /// period's decoding is done. Each is printed where it comes first.
    fn print_item(&mut self, sourced: &SourcedItem) {
        let source = sourced.source;
        match &sourced.item {
            StationItem::DecodedMessage(message) => {
                print_decoded!(self, source, message);
            }
            StationItem::RankedMessage(ranked) => {
                print_decoded!(self, source, &ranked.decoded_message);
            }
            StationItem::RankedList(list) => {
                for ranked in &list.ranked_messages {
                    print_decoded!(self, source, &ranked.decoded_message);
                }
                // Ranking gives the latest list again when a worked set changes.
                let period = &list.period_decoded;
                if self.periods.insert(period.period_start_ms) {
                    let mark = |holds: bool, mark: &'static str| if holds { mark } else { "" };
                    print_now(&format!(
                        "decoding done: period {}, {} messages, {}complete{}{}",
                        utc(period.period_start_ms),
                        period.next_number.wrapping_sub(period.first_number),
                        mark(!period.complete, "in"),
                        mark(period.transmit_period, ", transmit period"),
                        mark(period.decoded_late, ", decoded late"),
                    ));
                }
            }
            StationItem::SentMessage(m) => print_now(&format!(
                "sent: period {}, {:.0} Hz, {}",
                utc(m.period_start_ms),
                m.frequency_hz,
                m.content,
            )),
            _ => {}
        }
    }
}

/// What the UIs of the shack were given, in order.
pub struct Shown {
    changes: Arc<Mutex<Vec<Arc<UiChange>>>>,
}

impl Shown {
    /// Follows the UIs until the shack has ended.
    fn follow(uis: &Arc<dyn UisSeam>) -> Shown {
        let (changes, coming) = mpsc::channel();
        let first = uis.follow(changes);
        let mut printed = Printed::default();
        first.iter().for_each(|change| printed.print(change));
        let shown = Arc::new(Mutex::new(first));
        let kept = Arc::clone(&shown);
        thread::spawn(move || {
            for change in coming {
                printed.print(&change);
                kept.lock().expect("shown").push(change);
            }
        });
        Shown { changes: shown }
    }

    /// How many changes were shown: the place from which a test looks on.
    pub fn mark(&self) -> usize {
        self.changes.lock().expect("shown").len()
    }

    /// What `found` takes of each change from the mark on, in order.
    pub fn all_from<T>(&self, mark: usize, found: impl Fn(&UiChange) -> Option<T>) -> Vec<T> {
        let shown = self.changes.lock().expect("shown");
        shown[mark..].iter().filter_map(|c| found(c)).collect()
    }

    fn last<T>(&self, found: impl Fn(&UiChange) -> Option<T>) -> Option<T> {
        let shown = self.changes.lock().expect("shown");
        shown.iter().rev().find_map(|c| found(c))
    }

    pub fn last_station_value(&self, name: StationValueName) -> Option<StationValue> {
        self.last(|change| match change {
            UiChange::StationValue(A, value) if value.name() == name => Some(value.clone()),
            _ => None,
        })
    }

    pub fn last_shack_value(&self, name: ShackValueName) -> Option<ShackValue> {
        self.last(|change| match change {
            UiChange::ShackValue(value) if value.name() == name => Some(value.clone()),
            _ => None,
        })
    }

    fn revision(&self) -> Option<i64> {
        match self.last_shack_value(ShackValueName::Revision)? {
            ShackValue::Revision(revision) => Some(revision),
            _ => None,
        }
    }
}

/// Whether it holds before the time is up.
fn comes_within(max: Duration, mut holds: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + max;
    while !holds() {
        if Instant::now() >= end {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Waits for what the product owes: that it does not come is its fail.
#[track_caller]
fn holds_within(what: &str, max: Duration, holds: impl FnMut() -> bool) {
    let came = comes_within(max, holds);
    assert!(came, "{what}: did not come within {max:?}");
}

/// The end of a QSO the operator has started.
#[derive(Debug, Clone, PartialEq, Eq)]
enum QsoEnd {
    /// The QSO with this callsign is kept.
    Kept(String),
    /// The station was given up by the operating strategy ('CL-010-41'); nothing starts after it but
    /// by the operator.
    GivenUp(Leaving),
}

/// The end of the QSO the operator started at the mark, once the station shows it. `left` is absent
/// from the start on, so one shown since then is of this QSO.
fn qso_end(shown: &Shown, started: usize) -> Option<QsoEnd> {
    let ends = shown.all_from(started, |c| match c {
        UiChange::StationItem(A, sourced) => match &sourced.item {
            StationItem::QsoKept(kept) => Some(QsoEnd::Kept(kept.qso.call.clone())),
            _ => None,
        },
        UiChange::StationValue(A, StationValue::Left(Some(left))) => {
            Some(QsoEnd::GivenUp(left.clone()))
        }
        _ => None,
    });
    ends.into_iter().next()
}

/// Whether the CQ started at the mark has ended: its message was shown and is gone.
fn cq_ended(shown: &Shown, started: usize) -> bool {
    let messages = shown.all_from(started, |c| match c {
        UiChange::StationValue(A, StationValue::MessageToSend(message)) => Some(message.is_some()),
        _ => None,
    });
    messages.contains(&true) && messages.last() == Some(&false)
}

/// The first message since the mark in which a station calls the shack, as an act names it.
fn call_heard(shown: &Shown, from: usize) -> Option<RankedMessageRef> {
    let to_us = format!("{CALLSIGN} ");
    let calls = shown.all_from(from, |c| match c {
        UiChange::StationItem(A, sourced) => match &sourced.item {
            StationItem::RankedMessage(m) if m.decoded_message.content.starts_with(&to_us) => {
                Some(RankedMessageRef {
                    source: sourced.source.unwrap_or(0),
                    message_number: m.decoded_message.message_number,
                    dxpedition_addressee: m.dxpedition_addressee,
                })
            }
            _ => None,
        },
        _ => None,
    });
    calls.into_iter().next()
}

/// The self-tests of what ends the waits for the logged QSO.
mod qso_wait_ends {
    use super::*;
    use crate::common::uis::ranked_message;
    use crate::common::T0;
    use wsjt_rust_auto::LeaveReason;

    fn shown(changes: Vec<UiChange>) -> Shown {
        Shown {
            changes: Arc::new(Mutex::new(changes.into_iter().map(Arc::new).collect())),
        }
    }

    fn left(left: Option<Leaving>) -> UiChange {
        UiChange::StationValue(A, StationValue::Left(left))
    }

    fn message(message: Option<&str>) -> UiChange {
        UiChange::StationValue(A, StationValue::MessageToSend(message.map(str::to_owned)))
    }

    fn item(item: StationItem) -> UiChange {
        let sourced = SourcedItem {
            source: None,
            hidden: false,
            item,
        };
        UiChange::StationItem(A, sourced)
    }

    fn kept() -> UiChange {
        item(StationItem::QsoKept(QSOKept {
            qso: LogQSO {
                contact_id: "c-0001".into(),
                station_letter: "A".into(),
                call: "W9XYZ".into(),
                qso_date: "20261220".into(),
                time_on: "120130".into(),
            },
        }))
    }

    fn given_up() -> Leaving {
        Leaving {
            other_callsign: "W9XYZ".into(),
            leave_reason: LeaveReason::Repetitions,
        }
    }

    #[test]
    fn the_wait_ends_with_the_qso_kept_or_the_station_given_up_since_its_start() {
        let goes_on = vec![left(None), message(Some("W9XYZ K1ABC -10"))];
        assert_eq!(qso_end(&shown(goes_on), 0), None);
        let ended = Some(QsoEnd::Kept("W9XYZ".into()));
        assert_eq!(qso_end(&shown(vec![left(None), kept()]), 0), ended);
        let ended = Some(QsoEnd::GivenUp(given_up()));
        let shows = shown(vec![left(Some(given_up())), message(None)]);
        assert_eq!(qso_end(&shows, 0), ended);
        assert_eq!(qso_end(&shows, 1), None, "one of an earlier QSO");
    }

    #[test]
    fn the_call_heard_is_the_first_one_to_the_shack_since_the_mark() {
        let texts = ["K1ABC W9XYZ -10", "CQ W9XYZ EN37", "K1ABC W9XYZ EN37"];
        let numbered = (0..).zip(texts);
        let rows = numbered.map(|(number, text)| {
            let row = Box::new(ranked_message(number, text, T0));
            item(StationItem::RankedMessage(row))
        });
        let shows = shown(rows.collect());
        let number = |from| call_heard(&shows, from).map(|call| call.message_number);
        assert_eq!((number(0), number(1), number(3)), (Some(0), Some(2), None));
    }

    #[test]
    fn a_cq_has_ended_once_its_message_was_shown_and_is_gone() {
        let cq = || message(Some("CQ K1ABC FN42"));
        assert!(!cq_ended(&shown(vec![message(None)]), 0), "not shown yet");
        assert!(!cq_ended(&shown(vec![message(None), cq()]), 0));
        let ended = shown(vec![cq(), message(None)]);
        assert!(cq_ended(&ended, 0));
        assert!(!cq_ended(&ended, 1), "one of an earlier CQ");
    }
}

#[track_caller]
fn act(uis: &Arc<dyn UisSeam>, act: UiAct) -> ActAnswer {
    let (answer, answered) = mpsc::channel();
    uis.act(
        act,
        Box::new(move |a| {
            let _ = answer.send(a);
        }),
    );
    answered
        .recv_timeout(Duration::from_secs(30))
        .expect("an answer")
}

/// Windows' COMMTIMEOUTS.
#[repr(C)]
struct CommTimeouts {
    read_interval: u32,
    read_multiplier: u32,
    read_constant: u32,
    write_multiplier: u32,
    write_constant: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn SetCommTimeouts(file: *mut c_void, timeouts: *const CommTimeouts) -> i32;
}

/// The test's own end of the way to the IC-7300 simulator, as `simulator_port_given` names it.
pub enum OwnEnd {
    /// Open for nobody else: it opens only where no other holds the port, before the program starts
    /// and once it has ended.
    SerialPort(File),
    Network(TcpStream),
}

/// How long a reading of the test's own end waits for a byte.
const BYTE_MAX: Duration = Duration::from_millis(50);
/// How long the simulator's address has to take a connection.
const CONNECT_MAX: Duration = Duration::from_secs(5);

impl OwnEnd {
    fn open(given: &str) -> io::Result<OwnEnd> {
        let Some(address) = simulator_address(given) else {
            return open_port(given).map(OwnEnd::SerialPort);
        };
        let stream = TcpStream::connect_timeout(&address, CONNECT_MAX)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(BYTE_MAX))?;
        Ok(OwnEnd::Network(stream))
    }

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            OwnEnd::SerialPort(port) => port.write_all(bytes),
            OwnEnd::Network(stream) => stream.write_all(bytes),
        }
    }

    /// The next byte; none where none came within BYTE_MAX.
    fn next_byte(&mut self) -> io::Result<Option<u8>> {
        let mut byte = [0];
        let count = match self {
            OwnEnd::SerialPort(port) => port.read(&mut byte)?,
            OwnEnd::Network(stream) => {
                // The wait only looks: Windows can lose what comes just as a read that takes it
                // runs out of time.
                match stream.peek(&mut byte) {
                    Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                    Ok(_) => stream.read(&mut byte)?,
                    Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => 0,
                    Err(e) => return Err(e),
                }
            }
        };
        Ok((count > 0).then_some(byte[0]))
    }
}

/// The serial port of this name; a reading ends after BYTE_MAX with nothing.
#[allow(unsafe_code, reason = "std sets no timeouts of a serial port")]
fn open_port(name: &str) -> io::Result<File> {
    let options = &mut OpenOptions::new();
    let options = options.read(true).write(true).share_mode(0);
    let port = options.open(format!(r"\\.\{name}"))?;
    let timeouts = CommTimeouts {
        read_interval: 0,
        read_multiplier: 0,
        read_constant: BYTE_MAX.as_millis() as u32,
        write_multiplier: 0,
        write_constant: 50,
    };
    // SAFETY: the handle is open, and Windows only reads the structure during the call.
    let set = unsafe { SetCommTimeouts(port.as_raw_handle(), &timeouts) };
    assert_ne!(set, 0, "the timeouts of {name}");
    Ok(port)
}

/// The IC-7300 simulator's own answer to a CI-V command, asked by the test at its own end: the data
/// after the command, empty for a command taken. It is asked `tries` times for 1 s each; a failed
/// write or read is no answer.
#[track_caller]
fn answer_within(port: &mut OwnEnd, command: &[u8], tries: u64) -> Option<Vec<u8>> {
    let ask = [&[0xFE, 0xFE, 0x94, 0xE0], command, &[0xFD]].concat();
    for _ in 0..tries {
        let _ = port.write_all(&ask);
        let until = Instant::now() + Duration::from_secs(1);
        let mut frame = Vec::new();
        while Instant::now() < until {
            let byte = match port.next_byte() {
                Ok(Some(byte)) => byte,
                Ok(None) => continue,
                // Also a connection the other end has closed: each reading of it ends at once.
                Err(_) => {
                    thread::sleep(BYTE_MAX);
                    continue;
                }
            };
            frame.push(byte);
            if byte != 0xFD {
                continue;
            }
            if let [0xFE, 0xFE, 0xE0, 0x94, body @ .., 0xFD] = &frame[..] {
                if body == [0xFB] {
                    return Some(Vec::new());
                }
                assert_ne!(body, [0xFA], "the simulator refused {command:02X?}");
                if let Some(data) = body.strip_prefix(command) {
                    return Some(data.to_vec());
                }
            }
            frame.clear();
        }
    }
    None
}

/// The test's own end at an address, with a listener of the test in the simulator's place.
mod own_end_at_an_address {
    use super::*;

    /// The listener's end of a connection, and the test's.
    fn connected() -> (TcpStream, OwnEnd) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
        let address = listener.local_addr().expect("its address").to_string();
        let own = OwnEnd::open(&address).expect("connected");
        let (simulator, _) = listener.accept().expect("the test's own end");
        (simulator, own)
    }

    /// As on the CI-V bus: the question comes back first, then the answer, here in two pieces with
    /// more than BYTE_MAX between them. The listener answers every question until the test's own end
    /// closes: on a busy PC an answer can come after its try has ended.
    #[test]
    fn a_question_gets_the_answer_that_comes_over_the_connection() {
        let (mut simulator, mut own) = connected();
        let answers = thread::spawn(move || {
            let answer = [0xFE, 0xFE, 0xE0, 0x94, 0x1C, 0x00, 0x01, 0xFD];
            let mut questions = Vec::new();
            let mut asked = [0; 7];
            while simulator.read_exact(&mut asked).is_ok() {
                questions.push(asked);
                // A write fails only once the test has its answer and has closed its end.
                let _ = simulator.write_all(&asked);
                let _ = simulator.write_all(&answer[..5]);
                thread::sleep(2 * BYTE_MAX);
                let _ = simulator.write_all(&answer[5..]);
            }
            questions
        });
        assert_eq!(answer_within(&mut own, &TRANSMITS, 10), Some(vec![1]));
        drop(own);
        let questions = answers.join().expect("the listener");
        assert_eq!(questions[0], [0xFE, 0xFE, 0x94, 0xE0, 0x1C, 0x00, 0xFD]);
    }

    /// No byte yet and the end of the connection are two things: a wait goes on after the first
    /// alone.
    #[test]
    fn a_connection_the_simulator_has_closed_is_an_error_and_gives_no_answer() {
        let (simulator, mut own) = connected();
        assert!(matches!(own.next_byte(), Ok(None)), "nothing yet");
        drop(simulator);
        assert!(own.next_byte().is_err(), "closed");
        assert_eq!(answer_within(&mut own, &TRANSMITS, 1), None);
    }

    #[test]
    fn an_address_where_nobody_listens_gives_an_error() {
        let port = free_port();
        // Bound without listening, so that no other program listens there meanwhile.
        let _held = bound_tcp(Ipv4Addr::LOCALHOST, port).expect("the port");
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        assert!(OwnEnd::open(&address.to_string()).is_err());
    }
}

/// Whether a sample of the band is not zero within STEP_MAX, heard at an input of the test's own
/// that is closed again. The band has noise at all times, so silence is the simulator's fault.
#[track_caller]
fn band_heard(sound: &BandSound) -> bool {
    let mut input = AudioInputSeam::open(&mut sound.clone(), INPUT);
    let not_zero = |data: &[u8]| {
        let (samples, _) = data.as_chunks::<4>();
        samples.iter().any(|s| f32::from_le_bytes(*s) != 0.0)
    };
    comes_within(STEP_MAX, || {
        assert_whole(sound);
        let events = input.events();
        events
            .iter()
            .any(|e| matches!(e, AudioInputEvent::Buffer(b) if not_zero(&b.data)))
    })
}

/// CI-V 1C 00: whether the radio transmits.
const TRANSMITS: [u8; 2] = [0x1C, 0x00];

/// The test's own end before the program starts, where the IC-7300 simulator answers: without it the
/// TestRun can judge nothing.
#[track_caller]
pub fn ic_7300_before_the_start(band_mode: OperatingMode) -> OwnEnd {
    let name = simulator_port_given();
    let prepare = prepare(band_mode);
    let mut port = OwnEnd::open(&name)
        .unwrap_or_else(|e| panic!("{prepare}. {name} is not there or not free: {e}"));
    assert!(
        answer_within(&mut port, &TRANSMITS, STEP_MAX.as_secs()).is_some(),
        "{prepare}. The IC-7300 simulator did not answer at {name} within {STEP_MAX:?}"
    );
    port
}

/// The simulator's answer to a CI-V command; where it gives none, the TestRun can judge nothing.
#[track_caller]
pub fn simulator_answers(port: &mut OwnEnd, command: &[u8]) -> Vec<u8> {
    answer_within(port, command, 10).unwrap_or_else(|| {
        panic!("inconclusive: the IC-7300 simulator did not answer {command:02X?}")
    })
}

/// Whether the simulator transmits, by its own answer.
#[track_caller]
pub fn simulator_transmits(port: &mut OwnEnd) -> bool {
    match simulator_answers(port, &TRANSMITS)[..] {
        [on] => on == 1,
        ref other => panic!("whether the simulator transmits: {other:02X?}"),
    }
}

/// An order to the simulator, in the words `ic7300_simulator.py` (class Tester) knows. The line
/// goes past the capture of the test's output, in one piece.
pub fn tester(does: &str) {
    let _ = stderr().write_all(format!("TESTER: {does}\n").as_bytes());
}

/// The program in service on the simulators, with the IC-7300 named and station A on 20 m. One
/// that is dropped without `close`, by a test that fails, is ended by the end of the PC's session,
/// so that the next test finds the port free.
pub struct OnSimulators {
    /// The serial port or the address given, which alone reaches the IC-7300 simulator.
    port: String,
    program: Option<ShackProgram>,
    uis: Arc<dyn UisSeam>,
    /// The exchanges with the radio.
    ends: Arc<Mutex<Vec<HamlibEnd>>>,
    session_ends: Arc<AtomicBool>,
    /// The band's sound.
    sound: BandSound,
    /// What the shack has shown.
    pub shown: Shown,
    data_directory: PathBuf,
    folder: Option<TestFolder>,
}

impl OnSimulators {
    /// `band_mode` is the OperatingMode of the band simulator. The port is judged before all else,
    /// and both simulators are looked at before the program starts.
    #[track_caller]
    pub fn start(band_mode: OperatingMode) -> OnSimulators {
        let port = simulator_port_given();
        let prepare = prepare(band_mode);
        let sound = joined(&prepare);
        drop(ic_7300_before_the_start(band_mode));
        assert!(
            band_heard(&sound),
            "{prepare}. The band gave nothing but silence for {STEP_MAX:?}"
        );
        let folder = TestFolder::new();
        let directory = folder.join("data");
        // The test's own settings: PSK Reporter off, no UDPTarget, no LoTW station location.
        let settings = first_settings(format!("127.0.0.1:{}", free_port()));
        assert!(!settings.reception_reports_sent && !settings.psk_spots_read);
        assert!(settings.udp_targets.is_empty() && settings.lotw_station_locations.is_empty());
        put_settings(&directory, settings);

        let lock_file = folder.join("shack.lock");
        let on = on_the_pc(&sound, &port, directory.clone(), lock_file, || {
            Box::new(wsjt_rust_hamlib::LinkedHamlib::new())
        });
        let ends = Arc::clone(&on.hamlib_ends);
        let session_ends = Arc::clone(&on.pc_session_ends);
        let program = ShackProgram::start(on.seams);
        let uis = program.uis();
        let shown = Shown::follow(&uis);
        let run = OnSimulators {
            port,
            program: Some(program),
            uis,
            ends,
            session_ends,
            sound,
            shown,
            data_directory: directory,
            folder: Some(folder),
        };
        run.wait_in_service();

        // The link comes up: the IC-7300 named as the radio list offers it.
        let ic_7300 = || {
            let list = run.uis.radio_list();
            list.into_iter()
                .find(|c| c.kind == RadioKind::Cat && c.model.contains("IC-7300"))
        };
        run.until("the IC-7300 in the radio list", STEP_MAX, || {
            ic_7300().is_some()
        });
        let answer = run.save(vec![
            SettingChange::Radio(ic_7300()),
            SettingChange::SliceCount(1),
        ]);
        assert!(taken(&answer), "the radio named: {answer:?}");
        run.wait_active();
        let choose = StationAct::ChooseBand(ChooseBand {
            band: "20m".into(),
            dial_frequency_hz: None,
        });
        assert!(taken(&run.act(UiAct::Station(A, choose))));
        run
    }

    fn program(&self) -> &ShackProgram {
        self.program.as_ref().expect("the program runs")
    }

    /// Waits until this holds, while the band's sound is whole.
    #[track_caller]
    pub fn until(&self, what: &str, max: Duration, mut holds: impl FnMut() -> bool) {
        holds_within(what, max, || {
            assert_whole(&self.sound);
            holds()
        });
    }

    #[track_caller]
    fn wait_in_service(&self) {
        self.until("the shack in service", LIFE_MAX, || {
            self.program().life() == ShackLife::InService
        });
    }

    #[track_caller]
    fn wait_active(&self) {
        self.until("the link up and station A active", STEP_MAX, || {
            self.slice_live()
        });
    }

    #[track_caller]
    pub fn act(&self, asked: UiAct) -> ActAnswer {
        act(&self.uis, asked)
    }

    #[track_caller]
    fn save(&self, changes: Vec<SettingChange>) -> ActAnswer {
        save_anew_on_the_pc(
            || self.shown.revision(),
            |save| self.act(UiAct::Shack(ShackAct::SaveShack(save))),
            changes,
        )
    }

    pub fn slice_live(&self) -> bool {
        self.shown.last_station_value(StationValueName::SliceLive)
            == Some(StationValue::SliceLive(true))
    }

    /// A message of the band simulator decoded and ranked at station A since the mark.
    pub fn decoded_since(&self, mark: usize) -> bool {
        let decoded = |c: &UiChange| match c {
            UiChange::StationItem(A, sourced)
                if matches!(sourced.item, StationItem::RankedMessage(_)) =>
            {
                Some(())
            }
            _ => None,
        };
        !self.shown.all_from(mark, decoded).is_empty()
    }

    /// Every exchange with the radio that has ended, in order.
    pub fn exchanges(&self) -> Vec<HamlibEnd> {
        self.ends.lock().expect("the exchanges").clone()
    }

    /// One QSO, once Receive decodes the band: the CQ, the answer of the band simulator's station,
    /// the operator's double-click on it, and the QSO logged. Its call.
    #[track_caller]
    fn qso(&self) -> String {
        self.until("a message of the band decoded", STEP_MAX, || {
            self.decoded_since(0)
        });
        let from = self.shown.mark();
        let cq = self.act(UiAct::Station(A, StationAct::StartCq(StartCQ)));
        assert!(taken(&cq), "StartCQ: {cq:?}");
        let mut answer = None;
        self.until("an answer to the CQ", QSO_MAX, || {
            answer = call_heard(&self.shown, from);
            answer.is_some() || cq_ended(&self.shown, from)
        });
        let ranked_message = answer.expect("no QSO logged: the CQ ended, and no station answered");

        let started = self.shown.mark();
        let chosen = StationAct::StationChosen(StationChosen { ranked_message });
        let chosen = self.act(UiAct::Station(A, chosen));
        assert!(taken(&chosen), "the double-click on the answer: {chosen:?}");
        let mut end = None;
        self.until("the QSO logged", QSO_MAX, || {
            end = qso_end(&self.shown, started);
            end.is_some()
        });
        match end.expect("the end of the wait") {
            QsoEnd::Kept(call) => call,
            QsoEnd::GivenUp(left) => panic!("no QSO logged: the station was given up: {left:?}"),
        }
    }

    /// The link's release and close since `from`, in this order.
    #[track_caller]
    fn released_before_closed(&self, from: usize) {
        let since = self.exchanges().split_off(from);
        let closed = since.iter().position(|(x, _)| *x == HamlibExchange::Close);
        let closed = closed.unwrap_or_else(|| panic!("closed: {since:?}"));
        let released =
            |(x, a): &HamlibEnd| *x == HamlibExchange::Release && *a == Ok(HamlibAnswer::Done);
        assert!(
            since[..closed].iter().any(released),
            "released, then closed: {since:?}"
        );
    }

    /// The close: the program ends, the port is free and the simulator receives. The test has its own
    /// end then.
    #[track_caller]
    pub fn close(&mut self) -> OwnEnd {
        let _closing = self.act(UiAct::Shack(ShackAct::ShackCloseAnswer(ShackCloseAnswer)));
        self.until("the shack ended", LIFE_MAX, || {
            self.program().life() == ShackLife::Ended
        });
        let _ = self.program.take().expect("the program").wait();
        assert_whole(&self.sound);
        let name = &self.port;
        let mut port = OwnEnd::open(name)
            .unwrap_or_else(|e| panic!("{name} is free once the program has ended: {e}"));
        let transmits = simulator_transmits(&mut port);
        assert!(!transmits, "the simulator still transmits");
        port
    }

    /// The close after the QSO with this call, the release before the close of the link.
    #[track_caller]
    fn close_after(mut self, call: String) -> RunOnSimulators {
        let _port = self.close();
        let ends = self.exchanges();
        let keyed = ends
            .iter()
            .rposition(|(x, a)| matches!(x, HamlibExchange::Key { .. }) && a.is_ok());
        let keyed = keyed.unwrap_or_else(|| panic!("keyed for the QSO: {ends:?}"));
        self.released_before_closed(keyed);
        RunOnSimulators {
            _folder: self.folder.take().expect("the folder"),
            data_directory: self.data_directory.clone(),
            call,
        }
    }
}

impl Drop for OnSimulators {
    fn drop(&mut self) {
        let Some(program) = self.program.take() else {
            return;
        };
        self.session_ends.store(true, Ordering::SeqCst);
        let end = Instant::now() + LIFE_MAX;
        while program.life() != ShackLife::Ended {
            if Instant::now() > end {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let _ = program.wait();
    }
}

/// What a run on the simulators leaves for its test: the dataDirectory, in a folder kept
/// as long as this, and the call of the QSO kept.
pub struct RunOnSimulators {
    _folder: TestFolder,
    pub data_directory: PathBuf,
    pub call: String,
}

/// One run of the frame with a QSO. `set_mode` is the OperatingMode the operator sets at station A
/// before the CQ; `None` leaves the one the settings start with.
pub fn qso_on_the_simulators(set_mode: Option<OperatingMode>) -> RunOnSimulators {
    let run = OnSimulators::start(set_mode.unwrap_or(OperatingMode::Ft8));

    // The operator sets the OperatingMode, which the station shows.
    if let Some(operating_mode) = set_mode {
        let set = StationAct::SetOperatingMode(SetOperatingMode { operating_mode });
        let answer = run.act(UiAct::Station(A, set));
        assert!(taken(&answer), "the OperatingMode set: {answer:?}");
        run.until("the OperatingMode shown", STEP_MAX, || {
            run.shown
                .last_station_value(StationValueName::OperatingMode)
                == Some(StationValue::OperatingMode(operating_mode))
        });
    }
    let call = run.qso();
    run.close_after(call)
}

// Each test of this program that uses the frame judges its serial port before all else, so that its
// CQ never reaches the real IC-7300. No simulator is needed: the child stops at the port.

#[test]
fn the_qso_on_the_simulators_judges_its_port_before_the_sound() {
    judges_its_port_first(
        "tc_005_008_simulator::the_program_on_the_simulators_runs_a_qso_and_frees_the_port",
    );
}

#[test]
fn the_ft4_qso_on_the_simulators_judges_its_port_before_the_sound() {
    judges_its_port_first(
        "tc_000_001_ft4_simulator::\
         an_ft4_qso_started_on_the_simulators_is_carried_on_and_in_the_shack_log",
    );
}

#[test]
fn the_tests_of_a_lost_link_judge_their_port_before_the_sound() {
    for test in [
        "a_lost_link_is_shown_with_the_wait_and_a_start_transmits_nothing_without_a_halt",
        "a_link_that_is_back_has_the_stations_dial_and_radio_mode_without_an_act",
        "a_key_not_confirmed_halts_the_station_and_stays_when_the_radio_would_transmit_again",
    ] {
        judges_its_port_first(&format!("tc_000_005_radio_link::{test}"));
    }
}

// ---------------------------------------------------------------------------------------------
// The reading of the ADIF text (tc_000_001_ft4_simulator).

#[test]
fn the_adif_reading_of_the_test_finds_each_record_and_its_mode() {
    let text = "header <ADIF_VER:5>3.1.4 <EOH>\n\
        <call:5>K1ABC <mode:3>FT8 <eor>\n\
        <CALL:5>W9XYZ <MODE:4:S>MFSK <SUBMODE:3>ft4 <EOR>\n\
        <call:5>G4ABC <mode:4>MFSK <EOR>\n";
    let records = adif_records(text);
    assert_eq!(records.len(), 3);
    assert_eq!(field(&records[0], "call"), Some("K1ABC"));
    assert_eq!(adif_mode(&records[0]).as_deref(), Some("FT8"));
    assert_eq!(field(&records[1], "call"), Some("W9XYZ"));
    assert_eq!(adif_mode(&records[1]).as_deref(), Some("FT4"));
    assert_eq!(adif_mode(&records[2]).as_deref(), Some("MFSK"));
    assert!(adif_records("<EOH>").is_empty());
}

// ---------------------------------------------------------------------------------------------
// The stand-in for a program the shack starts (stand_in).

/// The self-test of the stand-in: it sees a console window where there is one.
#[test]
fn a_stand_in_reports_its_console_window() {
    let folder = TestFolder::new();
    let mut host = Host::start(folder.path(), "starts with a console", &["program"], "");
    host.end();
    let reports = stand_in::wait_reports(folder.path(), 1);
    assert!(reports[0].console_window, "{reports:?}");
    stand_in::wait("the stand-in's end", || stand_in::ended(folder.path()) == 1);
}

/// The self-test of the reading to the end: a stand-in that holds the output keeps it from its end.
#[test]
fn an_output_handed_on_to_a_stand_in_ends_only_with_the_stand_in() {
    let folder = TestFolder::new();
    stand_in::hold_stand_ins(folder.path());
    let role = "hands its output on";
    let mut host = Host::start(folder.path(), role, &["program"], "");
    host.end();
    stand_in::wait_reports(folder.path(), 1);
    thread::scope(|scope| {
        scope.spawn(|| {
            // Time for a reading that nothing holds to end first, which would fail below.
            thread::sleep(Duration::from_millis(500));
            stand_in::release_stand_ins(folder.path());
        });
        host.written();
        assert_eq!(stand_in::ended(folder.path()), 1);
    });
}

// ---------------------------------------------------------------------------------------------
// The app windows of a real Edge on a desktop of the test's own (tc_103_002_main_window::edge).

/// The self-test of the two ways to wait and of the time that goes on: only `comes` leaves the
/// clock as it is.
#[test]
fn the_clock_stands_while_something_comes_and_goes_on_else() {
    let folder = TestFolder::new();
    let program = TestProgram::start(&Start::in_folder(&folder, RadioSetup::Cat).with_settings());
    program.wait_in_service();
    let third_look = || {
        let mut looks = 0;
        move || {
            looks += 1;
            (looks == 3).then_some(looks)
        }
    };
    let begun = program.clock.now();
    assert_eq!(edge::comes(&program, "the third look", third_look()), 3);
    assert_eq!(program.clock.now(), begun);
    assert_eq!(edge::waits(&program, "the third look", third_look()), 3);
    assert_eq!(program.clock.now(), begun + 2 * edge::CLOCK_MS);
    edge::goes_on_for(&program, 3 * edge::REAL);
    assert_eq!(program.clock.now(), begun + 5 * edge::CLOCK_MS);
}

/// The self-test of the way to the desktop: a scenario that fails fails the test, and says why.
#[test]
#[should_panic(expected = "a scenario")]
fn a_scenario_that_fails_on_its_desktop_fails_the_test() {
    edge::on_a_desktop_of_its_own("no such one");
}
