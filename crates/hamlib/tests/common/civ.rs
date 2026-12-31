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
use std::io::{stderr, Error, Read, Write};
use std::mem::size_of;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::panic::Location;
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::time::{Duration, Instant};

use super::real::{
    baud, keying_allowed_at, on_the_real_radio, port, tester, wake_the_radio, TESTER_MS,
};

const TO_RADIO: [u8; 4] = [0xFE, 0xFE, 0x94, 0xE0];
const FROM_RADIO: [u8; 4] = [0xFE, 0xFE, 0xE0, 0x94];
const END: u8 = 0xFD;
const TAKEN: u8 = 0xFB;
const REFUSED: u8 = 0xFA;
const READ_DIAL: &[u8] = &[0x03];
const SET_DIAL: u8 = 0x05;
const TRANSMITTING: &[u8] = &[0x1C, 0x00];
const RF_POWER: &[u8] = &[0x14, 0x0A];
const READ_ALC: &[u8] = &[0x15, 0x13];
/// Its data: the dB in two digits, 0 for off.
const ATTENUATOR: &[u8] = &[0x11];
/// Its data: the number of the preamp, 0 for off.
const PREAMP: &[u8] = &[0x16, 0x02];
/// RF POWER `0003`, the most a test keys the real radio at.
const LOWEST_POWER: u8 = 3;
/// RF POWER `0012`, 4.7 % of the control, for the tests of SOUND_TESTS alone: the lowest at which
/// the radio's Po tells a tone from silence.
const SOUND_POWER: u8 = 12;
/// The file of the tests that key the real radio to hear Windows' sound in its Po.
const SOUND_TESTS: &str = "windows_output.rs";
/// The dial the real radio is set to before a key where it is outside the bands allowed.
const KEYING_DIAL_HZ: u64 = 14_074_000;
/// The longest wait for one byte, and for a command to go out.
const WAIT_MS: u32 = 50;
/// The longest a setting back waits for the port and for each answer.
const SET_BACK_MS: i64 = 10_000;
/// The longest the look before the start waits for the port: Hamlib may still be closing it for
/// the test before.
const FREE_MS: u64 = 10_000;
/// The longest a raised ALC of the simulator takes to go back.
const ALC_BACK_MS: u64 = 90_000;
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

/// Windows' DCB, the settings of a serial port. They stay in the port when it is closed.
#[repr(C)]
#[derive(Debug, Default)]
pub struct Line {
    length: u32,
    pub baud: u32,
    flags: u32,
    reserved: u16,
    xon_limit: u16,
    xoff_limit: u16,
    pub data_bits: u8,
    /// 0 is no parity.
    pub parity: u8,
    /// 0 is one stop bit.
    pub stop_bits: u8,
    characters: [u8; 5],
    reserved_too: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn SetCommTimeouts(file: *mut c_void, timeouts: *const CommTimeouts) -> i32;
    fn GetCommState(file: *mut c_void, line: *mut Line) -> i32;
    fn SetCommState(file: *mut c_void, line: *const Line) -> i32;
}

/// The settings of the port, as Windows tells them.
#[allow(unsafe_code, reason = "std reads no settings of a serial port")]
pub fn line_of(port: &File) -> Line {
    let mut line = Line {
        length: size_of::<Line>() as u32,
        ..Line::default()
    };
    // SAFETY: the handle is open, and Windows writes a DCB of the length given during the call.
    let read = unsafe { GetCommState(port.as_raw_handle(), &mut line) };
    assert_ne!(read, 0, "the port's settings: {}", Error::last_os_error());
    line
}

/// Sets the port to the rate with 8 data bits, no parity and one stop bit.
#[allow(unsafe_code, reason = "std sets no rate of a serial port")]
pub fn set_line(port: &File, baud: u32) {
    let line = Line {
        baud,
        data_bits: 8,
        parity: 0,
        stop_bits: 0,
        ..line_of(port)
    };
    // SAFETY: the handle is open, and Windows only reads the structure during the call.
    let set = unsafe { SetCommState(port.as_raw_handle(), &line) };
    assert_ne!(
        set,
        0,
        "the port at {baud} baud: {}",
        Error::last_os_error()
    );
}

/// The test's own end of the port, open for nobody else, at the rate of `real::baud` whatever was
/// left there. A reading ends after WAIT_MS with nothing.
#[track_caller]
pub fn open_port() -> File {
    match try_open_port() {
        Ok(opened) => with_rate_and_timeouts(opened),
        Err(e) => panic!("{} is there and free: {e}", port()),
    }
}

#[allow(unsafe_code, reason = "std sets no timeouts of a serial port")]
fn with_rate_and_timeouts(port: File) -> File {
    let name = super::real::port();
    set_line(&port, u32::try_from(baud()).expect("a rate in baud"));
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
    let mut port = with_rate_and_timeouts(opened);
    match within(&mut port, READ_DIAL, TESTER_MS, true) {
        Err(NoData::Refused(e)) => panic!("{e}"),
        Err(e) => panic!("inconclusive: {e}"),
        Ok(_) => {}
    }
}

/// Until the simulator's ALC reads 0, for the end of a test that had it raised: it goes back by
/// itself after a minute, and the next test counts on its audio drive. It reads raised only
/// while the simulator transmits, so each look keys it; the real radio is never keyed here.
#[track_caller]
pub fn until_no_alc() {
    assert!(!on_the_real_radio(), "SAFETY: keys the simulator alone");
    let until = Instant::now() + Duration::from_millis(ALC_BACK_MS);
    loop {
        key(true);
        let alc = ask(READ_ALC);
        key(false);
        if alc.iter().all(|digits| *digits == 0) {
            return;
        }
        assert!(
            Instant::now() < until,
            "inconclusive: the ALC of the simulator stays raised"
        );
        std::thread::sleep(Duration::from_secs(1));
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

/// For a test of the real IC-7300 alone, before anything else: without the radio, with it off, its
/// port held by another program or somebody transmitting, the TestRun can judge nothing.
#[track_caller]
pub fn the_real_radio_is_there_and_receives() {
    assert!(
        on_the_real_radio(),
        "inconclusive: needs the real IC-7300; {} is unset",
        super::real::PORT_VARIABLE
    );
    if let Err(e) = try_open_port() {
        panic!("inconclusive: {} is not there or not free: {e}", port());
    }
    match within(&mut open_port(), TRANSMITTING, SET_BACK_MS, true) {
        Ok(on) => assert_eq!(on, [0], "inconclusive: the radio transmits before the test"),
        Err(e) => panic!("inconclusive: {e}"),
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

/// The attenuator in dB and the number of the preamp the simulator has; 0 is off.
#[track_caller]
pub fn attenuator_and_preamp() -> (i64, i64) {
    let (attenuator, preamp) = (ask(ATTENUATOR), ask(PREAMP));
    let ([db], [number]) = (attenuator.as_slice(), preamp.as_slice()) else {
        panic!("inconclusive: attenuator {attenuator:02X?}, preamp {preamp:02X?}");
    };
    (i64::from(db / 16 * 10 + db % 16), i64::from(*number))
}

/// The attenuator and the preamp of the simulator switched on, both off again when it is dropped, also
/// when the test fails. The test holds it from before the product opens the port until its end.
pub struct SwitchedOn;

/// Switches the attenuator of 20 dB and preamp 2 on. Never on the real radio, where `Kept` does not
/// set them back.
#[track_caller]
pub fn attenuator_20_db_and_preamp_2() -> SwitchedOn {
    assert!(!on_the_real_radio(), "SAFETY: switches the simulator alone");
    let switched = SwitchedOn;
    ask(&[ATTENUATOR, &[0x20]].concat());
    ask(&[PREAMP, &[2]].concat());
    let read = attenuator_and_preamp();
    assert_eq!(read, (20, 2), "inconclusive: the simulator has not both on");
    switched
}

impl Drop for SwitchedOn {
    fn drop(&mut self) {
        let off = port_when_free().and_then(|mut port| {
            for of in [ATTENUATOR, PREAMP] {
                let command = [of, &[0]].concat();
                within(&mut port, &command, SET_BACK_MS, true).map_err(|e| e.to_string())?;
            }
            Ok(())
        });
        if let Err(why) = off {
            let said = format!("the attenuator and the preamp of the simulator stay on: {why}");
            let _ = writeln!(stderr(), "{said}");
            assert!(std::thread::panicking(), "inconclusive: {said}");
        }
    }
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

/// The RF POWER a test may key the real radio at now, between `keying` and the end of its guard;
/// 0 outside them, where no key is allowed.
static KEYING_AT: AtomicU8 = AtomicU8::new(0);

pub fn keying_armed() -> bool {
    KEYING_AT.load(SeqCst) > 0
}

/// The highest RF POWER the product may set now, as the part of the full power Hamlib sets.
pub fn highest_power() -> f64 {
    f64::from(KEYING_AT.load(SeqCst).max(LOWEST_POWER)) / 255.0
}

/// The highest output power in whole percent within `highest_power`: what a test on the real radio
/// enters for each band, since the product sets 100 percent where nothing is entered.
pub fn permitted_pct() -> i64 {
    (highest_power() * 100.0).floor() as i64
}

/// The data of RF POWER: four digits.
fn power_digits(power: u8) -> [u8; 2] {
    [power / 100, power / 10 % 10 * 16 + power % 10]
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
    keying_at(LOWEST_POWER)
}

/// `keying` with RF POWER `0012`, for the tests in SOUND_TESTS and refused to any other.
#[track_caller]
pub fn keying_for_the_sound() -> Kept {
    let caller = Path::new(Location::caller().file());
    assert!(
        caller.file_name().is_some_and(|name| name == SOUND_TESTS),
        "SAFETY: RF POWER 0012 is for {SOUND_TESTS} alone, not for {}",
        caller.display()
    );
    keying_at(SOUND_POWER)
}

#[track_caller]
fn keying_at(power: u8) -> Kept {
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
        let digits = power_digits(power);
        if ask(RF_POWER) != digits {
            ask(&[RF_POWER, &digits].concat());
        }
        assert_eq!(ask(RF_POWER), digits, "RF POWER {power:04} read back");
        KEYING_AT.store(power, SeqCst);
    }
    kept
}

impl Kept {
    /// Each setting that differs from what was found is set and read back; the faults.
    fn set_back(&self) -> Vec<String> {
        let mut port = match port_when_free() {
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
}

/// The port, once the product has closed it.
fn port_when_free() -> Result<File, String> {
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

impl Drop for Kept {
    fn drop(&mut self) {
        KEYING_AT.store(0, SeqCst);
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
