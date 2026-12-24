//! The radio asked by the test itself, over CI-V and without Hamlib: the DeviceFeedback of the
//! tests with a radio. It opens the one port of `real::port`, so it works only while the product
//! has it closed.
//!
//! The frames are those of Icom's CI-V reference for the IC-7300: FE FE, the address of the
//! radio (94) and of the controller (E0), the command, its data, FD; the answer has the addresses
//! the other way round, FB is a command taken and FA one refused.

use std::ffi::c_void;
use std::fmt::{Display, Formatter};
use std::fs::{File, OpenOptions};
use std::io::{stderr, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};

use super::real::{keying_allowed_at, on_the_real_radio, port, tester, wake_the_radio, TESTER_MS};

const TO_RADIO: [u8; 4] = [0xFE, 0xFE, 0x94, 0xE0];
const FROM_RADIO: [u8; 4] = [0xFE, 0xFE, 0xE0, 0x94];
const END: u8 = 0xFD;
const TAKEN: u8 = 0xFB;
const REFUSED: u8 = 0xFA;
const READ_DIAL: &[u8] = &[0x03];
const SET_DIAL: u8 = 0x05;
const TRANSMITTING: &[u8] = &[0x1C, 0x00];
const RF_POWER: &[u8] = &[0x14, 0x0A];
/// RF POWER `0003`, the most a test keys the real radio at.
const LOWEST_POWER: [u8; 2] = [0x00, 0x03];
/// The dial the real radio is set to before a key where it is outside the bands allowed.
const KEYING_DIAL_HZ: u64 = 14_074_000;
/// The longest wait for one byte, and for a command to go out.
const WAIT_MS: u32 = 50;
/// The longest a setting back waits for the port and for each answer.
const SET_BACK_MS: i64 = 10_000;
/// The longest the look before the start waits for the port: Hamlib may still be closing it for
/// the test before.
const FREE_MS: u64 = 10_000;
/// How long the short question asks.
const SHORT_MS: i64 = 10_000;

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

/// The test's own end of the port, open for nobody else. A reading ends after WAIT_MS with nothing.
#[track_caller]
pub fn open_port() -> File {
    match try_open_port() {
        Ok(opened) => with_timeouts(opened),
        Err(e) => panic!("{} is there and free: {e}", port()),
    }
}

fn with_timeouts(port: File) -> File {
    let name = super::real::port();
    let timeouts = CommTimeouts {
        read_interval: 0,
        read_multiplier: 0,
        read_constant: WAIT_MS,
        write_multiplier: 0,
        write_constant: WAIT_MS,
    };
    // SAFETY: the handle is open, and Windows only reads the structure during the call.
    let set = unsafe { SetCommTimeouts(port.as_raw_handle(), &timeouts) };
    assert_ne!(set, 0, "the timeouts of {name}");
    port
}

fn try_open_port() -> std::io::Result<File> {
    let options = &mut OpenOptions::new();
    let options = options.read(true).write(true).share_mode(0);
    options.open(format!(r"\\.\{}", port()))
}

/// The look at the simulator before the product starts: without its port or its answer the TestRun
/// can judge nothing. On the real radio nothing is asked.
#[track_caller]
pub fn the_simulator_answers_before_the_start() {
    if on_the_real_radio() {
        return;
    }
    let until = Instant::now() + Duration::from_millis(FREE_MS);
    let opened = loop {
        match try_open_port() {
            Ok(opened) => break opened,
            Err(e) if Instant::now() > until => {
                panic!("inconclusive: {} is not there or not free: {e}", port())
            }
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    let mut port = with_timeouts(opened);
    match within(&mut port, READ_DIAL, TESTER_MS, true) {
        Err(NoData::Refused(e)) => panic!("{e}"),
        Err(e) => panic!("inconclusive: {e}"),
        Ok(_) => {}
    }
}

/// The short question: whether the radio answers within SHORT_MS. It writes no line `TESTER:`: the
/// tool makes a silent simulator answer again at the one `ask` writes.
#[track_caller]
pub fn answers_the_short_question() -> bool {
    match within(&mut open_port(), READ_DIAL, SHORT_MS, false) {
        Ok(_) | Err(NoData::Refused(_)) => true,
        Err(NoData::Never(_)) => false,
        Err(e @ NoData::Unread(_)) => panic!("{e}"),
    }
}

/// The dial frequency in Hz.
#[track_caller]
pub fn dial_hz() -> f64 {
    from_bcd(&ask(READ_DIAL))
}

#[track_caller]
pub fn set_dial_hz(hz: u64) {
    ask(&[&[SET_DIAL][..], &to_bcd(hz)].concat());
}

#[track_caller]
pub fn transmitting() -> bool {
    ask(TRANSMITTING) == [1]
}

/// Keys the radio or releases it.
#[track_caller]
pub fn key(on: bool) {
    ask(&[TRANSMITTING, &[u8::from(on)]].concat());
}

/// The data of the radio's answer to the command, empty for a command taken. The command is
/// given again each second, with the port kept open, until the radio answers. Without an answer the
/// test can judge nothing.
#[track_caller]
fn ask(command: &[u8]) -> Vec<u8> {
    let mut port = open_port();
    match within(&mut port, command, TESTER_MS, true) {
        Ok(data) => data,
        Err(e @ NoData::Never(_)) => panic!("inconclusive: {e}"),
        Err(e) => panic!("{e}"),
    }
}

/// Why a command brought no data.
#[derive(Debug, PartialEq)]
enum NoData {
    /// The radio never answered it.
    Never(String),
    /// The radio refused it.
    Refused(String),
    /// The port cannot be read.
    Unread(String),
}

impl Display for NoData {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let (NoData::Never(why) | NoData::Refused(why) | NoData::Unread(why)) = self;
        f.write_str(why)
    }
}

/// `wakes`: at the third try the tester is asked to make the radio answer.
fn within(port: &mut File, command: &[u8], max_ms: i64, wakes: bool) -> Result<Vec<u8>, NoData> {
    let sent = [&TO_RADIO, command, &[END]].concat();
    let hangs = Instant::now() + Duration::from_millis(max_ms as u64);
    let mut asked = 0;
    while Instant::now() < hangs {
        if wakes && asked == 2 {
            wake_the_radio();
        }
        asked += 1;
        // A port with nobody behind it may take nothing: the command goes out again.
        let _ = port.write_all(&sent);
        if let Some(answer) = answer_within_a_second(port, command) {
            return answer;
        }
    }
    let seconds = max_ms / 1000;
    Err(NoData::Never(format!(
        "the radio never answered {command:02X?} within {seconds} s"
    )))
}

fn answer_within_a_second(port: &mut File, command: &[u8]) -> Option<Result<Vec<u8>, NoData>> {
    let until = Instant::now() + Duration::from_secs(1);
    let mut frame = Vec::new();
    let mut byte = [0];
    while Instant::now() < until {
        match port.read(&mut byte) {
            Ok(0) => continue,
            Ok(_) => {}
            Err(e) => {
                let why = format!("{} is read: {e}", super::real::port());
                return Some(Err(NoData::Unread(why)));
            }
        }
        frame.push(byte[0]);
        if byte[0] == END {
            if let Some(answer) = answer_to(command, &frame) {
                return Some(answer);
            }
            frame.clear();
        }
    }
    None
}

/// The data of a frame that is the radio's answer to this command; none for any other frame.
fn answer_to(command: &[u8], frame: &[u8]) -> Option<Result<Vec<u8>, NoData>> {
    let body = frame.strip_prefix(&FROM_RADIO)?.strip_suffix(&[END])?;
    if body == [REFUSED] {
        let why = format!("the radio refused {command:02X?}");
        return Some(Err(NoData::Refused(why)));
    }
    if body == [TAKEN] {
        return Some(Ok(Vec::new()));
    }
    Some(Ok(body.strip_prefix(command)?.to_vec()))
}

/// Five bytes of two digits each, the lowest first.
fn to_bcd(hz: u64) -> Vec<u8> {
    let digits = |place: u32| (hz / 100_u64.pow(place) % 100) as u8;
    let byte = |place| digits(place) / 10 * 16 + digits(place) % 10;
    (0..5).map(byte).collect()
}

fn from_bcd(bytes: &[u8]) -> f64 {
    assert_eq!(bytes.len(), 5, "{bytes:02X?}");
    let digits = bytes.iter().rev().flat_map(|b| [b / 16, b % 16]);
    digits.fold(0.0, |hz, digit| hz * 10.0 + f64::from(digit))
}

// ---------------------------------------------------------------------------------------------
// The SafetyLimit of the real IC-7300.

/// Whether a test may key the real radio now: between `keying` and the end of its guard.
static KEYING_ARMED: AtomicBool = AtomicBool::new(false);

pub fn keying_armed() -> bool {
    KEYING_ARMED.load(SeqCst)
}

/// What a test may change on the real radio and sets back: the command that reads it and the one
/// that sets it, each answered or followed by the same data. The dial comes before the mode, and
/// the mode before the data mode, which a change of the mode clears; RF POWER is last.
const SETTINGS: [(&str, &[u8], &[u8]); 6] = [
    ("the dial", READ_DIAL, &[SET_DIAL]),
    ("the mode", &[0x04], &[0x06]),
    ("the data mode", &[0x1A, 0x06], &[0x1A, 0x06]),
    ("split", &[0x0F], &[0x0F]),
    ("VOX", &[0x16, 0x46], &[0x16, 0x46]),
    ("RF POWER", RF_POWER, RF_POWER),
];

/// The settings of the real radio as the test found them, set back when it is dropped, also when
/// the test fails; it ends a key of the radio first. On the simulator it holds and does nothing.
/// The test holds it until its end, as its first binding, so that the shack is gone before.
pub struct Kept {
    found: Vec<Vec<u8>>,
}

/// The guard of a test that opens the real radio and does not key it, with the look at the
/// simulator before the product starts.
#[track_caller]
pub fn kept() -> Kept {
    the_simulator_answers_before_the_start();
    let mut kept = Kept { found: Vec::new() };
    if on_the_real_radio() {
        kept.found = SETTINGS.iter().map(|(_, read, _)| ask(read)).collect();
    }
    kept
}

/// The guard of a test that keys: on the real radio the dial is put on 20 m FT8 where it is
/// outside 10, 15, 20 and 40 m, and RF POWER set to `0003`, both read back, before a key is let
/// through to Hamlib.
#[track_caller]
pub fn keying() -> Kept {
    let kept = kept();
    if on_the_real_radio() {
        if !keying_allowed_at(dial_hz()) {
            set_dial_hz(KEYING_DIAL_HZ);
        }
        let dial = dial_hz();
        assert!(
            keying_allowed_at(dial),
            "a dial a key is allowed at: {dial} Hz"
        );
        if ask(RF_POWER) != LOWEST_POWER {
            ask(&[RF_POWER, &LOWEST_POWER].concat());
        }
        assert_eq!(ask(RF_POWER), LOWEST_POWER, "RF POWER 0003 read back");
        KEYING_ARMED.store(true, SeqCst);
    }
    kept
}

impl Kept {
    /// Each setting that differs from what was found is set and read back; the faults.
    fn set_back(&self) -> Vec<String> {
        let mut port = match self.port_when_free() {
            Ok(port) => port,
            Err(e) => return vec![e],
        };
        let mut faults = Vec::new();
        let mut exchange = |command: &[u8]| within(&mut port, command, SET_BACK_MS, true);
        let released =
            exchange(&[TRANSMITTING, &[0]].concat()).and_then(|_| exchange(TRANSMITTING));
        if released != Ok(vec![0]) {
            faults.push(format!("the key released: {released:02X?}"));
        }
        for (&(name, read, set), found) in SETTINGS.iter().zip(&self.found) {
            let now = exchange(read);
            if now.as_ref() == Ok(found) {
                continue;
            }
            let again = exchange(&[set, &found[..]].concat()).and_then(|_| exchange(read));
            if again.as_ref() != Ok(found) {
                faults.push(format!("{name} {found:02X?}, read {again:02X?}"));
            }
        }
        faults
    }

    /// The port, once the product has closed it.
    fn port_when_free(&self) -> Result<File, String> {
        let until = Instant::now() + Duration::from_millis(SET_BACK_MS as u64);
        loop {
            match try_open_port() {
                Ok(port) => {
                    drop(port);
                    return Ok(open_port());
                }
                Err(e) if Instant::now() > until => return Err(format!("{}: {e}", port())),
                Err(_) => std::thread::sleep(Duration::from_millis(500)),
            }
        }
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        KEYING_ARMED.store(false, SeqCst);
        if self.found.is_empty() {
            return;
        }
        let faults = self.set_back();
        if faults.is_empty() {
            return;
        }
        let said = format!("the real IC-7300 is not set back; set by hand: {faults:?}");
        let _ = writeln!(stderr(), "SAFETY: {said}");
        tester(&said);
        if !std::thread::panicking() {
            panic!("{said}");
        }
    }
}

/// The own test of the frames, with the dial at 14.074000 MHz.
pub fn frames_are_read_and_written() {
    let digits = [0x00, 0x40, 0x07, 0x14, 0x00];
    assert_eq!(to_bcd(14_074_000), digits);
    assert_eq!(from_bcd(&digits), 14_074_000.0);
    let answer = [&FROM_RADIO[..], READ_DIAL, &digits, &[END]].concat();
    assert_eq!(answer_to(READ_DIAL, &answer), Some(Ok(digits.to_vec())));
    let echo = [&TO_RADIO[..], READ_DIAL, &[END]].concat();
    assert_eq!(answer_to(READ_DIAL, &echo), None);
    let taken = [&FROM_RADIO[..], &[TAKEN, END]].concat();
    assert_eq!(answer_to(&[SET_DIAL], &taken), Some(Ok(Vec::new())));
    let refused = [&FROM_RADIO[..], &[REFUSED, END]].concat();
    let refusal = answer_to(&[SET_DIAL], &refused);
    assert!(matches!(refusal, Some(Err(NoData::Refused(_)))));
}
