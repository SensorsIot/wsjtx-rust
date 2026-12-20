//! The radio asked by the test itself, over CI-V and without Hamlib: the DeviceFeedback of the
//! tests with the IC-7300 simulator. It opens COM4, so it works only while the product has it
//! closed.
//!
//! The frames are those of Icom's CI-V reference for the IC-7300: FE FE, the address of the
//! radio (94) and of the controller (E0), the command, its data, FD; the answer has the addresses
//! the other way round, FB is a command taken and FA one refused.

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::time::{Duration, Instant};

use super::{tester, TESTER_MS};

const PORT: &str = r"\\.\COM4";
const TO_RADIO: [u8; 4] = [0xFE, 0xFE, 0x94, 0xE0];
const FROM_RADIO: [u8; 4] = [0xFE, 0xFE, 0xE0, 0x94];
const END: u8 = 0xFD;
const TAKEN: u8 = 0xFB;
const REFUSED: u8 = 0xFA;
const READ_DIAL: &[u8] = &[0x03];
const SET_DIAL: u8 = 0x05;
const TRANSMITTING: &[u8] = &[0x1C, 0x00];
/// The longest wait for one byte, and for a command to go out.
const WAIT_MS: u32 = 50;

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

/// The test's own end of COM4, open for nobody else. A reading ends after WAIT_MS with nothing.
pub fn open_port() -> File {
    let options = &mut OpenOptions::new();
    let options = options.read(true).write(true).share_mode(0);
    let port = options.open(PORT).expect("COM4 is there and free");
    let timeouts = CommTimeouts {
        read_interval: 0,
        read_multiplier: 0,
        read_constant: WAIT_MS,
        write_multiplier: 0,
        write_constant: WAIT_MS,
    };
    // SAFETY: the handle is open, and Windows only reads the structure during the call.
    let set = unsafe { SetCommTimeouts(port.as_raw_handle(), &timeouts) };
    assert_ne!(set, 0, "the timeouts of COM4");
    port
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
/// given again each second, with the port kept open, until the tester has the simulator answer.
#[track_caller]
fn ask(command: &[u8]) -> Vec<u8> {
    let mut port = open_port();
    let sent = [&TO_RADIO, command, &[END]].concat();
    let hangs = Instant::now() + Duration::from_millis(TESTER_MS as u64);
    let mut asked = 0;
    while Instant::now() < hangs {
        if asked == 2 {
            tester("transport_start of the IC-7300 simulator on COM5, if it does not run");
        }
        asked += 1;
        // A port with nobody behind it may take nothing: the command goes out again.
        let _ = port.write_all(&sent);
        if let Some(data) = answer_within_a_second(&mut port, command) {
            return data;
        }
    }
    panic!("the radio never answered {command:02X?}");
}

fn answer_within_a_second(port: &mut File, command: &[u8]) -> Option<Vec<u8>> {
    let until = Instant::now() + Duration::from_secs(1);
    let mut frame = Vec::new();
    let mut byte = [0];
    while Instant::now() < until {
        if port.read(&mut byte).expect("COM4 is read") == 0 {
            continue;
        }
        frame.push(byte[0]);
        if byte[0] == END {
            if let Some(data) = answer_to(command, &frame) {
                return Some(data);
            }
            frame.clear();
        }
    }
    None
}

/// The data of a frame that is the radio's answer to this command; none for any other frame.
fn answer_to(command: &[u8], frame: &[u8]) -> Option<Vec<u8>> {
    let body = frame.strip_prefix(&FROM_RADIO)?.strip_suffix(&[END])?;
    assert_ne!(body, [REFUSED], "the radio refused {command:02X?}");
    if body == [TAKEN] {
        return Some(Vec::new());
    }
    Some(body.strip_prefix(command)?.to_vec())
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

/// The own test of the frames, with the dial at 14.074000 MHz.
pub fn frames_are_read_and_written() {
    let digits = [0x00, 0x40, 0x07, 0x14, 0x00];
    assert_eq!(to_bcd(14_074_000), digits);
    assert_eq!(from_bcd(&digits), 14_074_000.0);
    let answer = [&FROM_RADIO[..], READ_DIAL, &digits, &[END]].concat();
    assert_eq!(answer_to(READ_DIAL, &answer), Some(digits.to_vec()));
    let echo = [&TO_RADIO[..], READ_DIAL, &[END]].concat();
    assert_eq!(answer_to(READ_DIAL, &echo), None);
    let taken = [&FROM_RADIO[..], &[TAKEN, END]].concat();
    assert_eq!(answer_to(&[SET_DIAL], &taken), Some(Vec::new()));
}
