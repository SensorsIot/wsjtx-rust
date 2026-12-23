//! TC-044-024 'The AudioEndpoints listed, none opened', verifying CL-044-20 at CaseLevel 3.
//!
//! It works with the OperatingSystem of the PC it runs on: the product's own filler
//! OperatingSystemPcAudio fills pcAudioPort, and the list at the shack's start reads the PC's
//! active AudioEndpoints within the real ReadAudioEndpoints::answerMaxSeconds.
//!
//! The ExpectedValues come from Windows' Core Audio interface (windows_audio/core_audio.ps1),
//! another way to the same AudioEndpoints than the product's: the active ones with their ids,
//! names and containers, and the device each belongs to. The same script watches Windows' audio
//! sessions while the product reads: an opened AudioEndpoint has a session of the process that
//! opened it.
//!
//! Needed on the PC: Windows PowerShell and one active AudioEndpoint at least.

mod common;

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Lines};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use common::*;
use wsjt_rust_settings::*;

/// One watch at a time: the process one test opens an AudioEndpoint with is a descendant of
/// this process for the other's watch too.
static ONE_WATCH: Mutex<()> = Mutex::new(());

/// core_audio.ps1 in one of its modes; ended with its test.
struct Script {
    child: Child,
    lines: Lines<BufReader<ChildStdout>>,
}

impl Script {
    fn run(args: &[&str]) -> Script {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/windows_audio/core_audio.ps1"
        );
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy"])
            .args(["Bypass", "-File", file])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("Windows PowerShell runs");
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        Script { child, lines }
    }

    fn line(&mut self) -> String {
        self.lines
            .next()
            .expect("the script goes on")
            .expect("a line of text")
    }

    /// The lines up to END.
    fn lines_until_end(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        loop {
            match self.line() {
                end if end == "END" => return lines,
                line => lines.push(line),
            }
        }
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The file whose standing ends a script of this test.
fn stop_file(name: &str) -> PathBuf {
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("settings-audio-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&file);
    file
}

/// The watch over the AudioEndpoints that this process and its descendants open.
struct Watch {
    script: Script,
    stop: PathBuf,
}

impl Watch {
    fn begin(name: &str) -> Watch {
        let stop = stop_file(name);
        let root = std::process::id().to_string();
        let mut script = Script::run(&["watch", &root, stop.to_str().unwrap()]);
        assert_eq!(script.line(), "READY");
        Watch { script, stop }
    }

    /// Ends the watch: the processes that opened an AudioEndpoint, each as OPENED and its id.
    fn end(mut self) -> Vec<String> {
        std::fs::write(&self.stop, "").unwrap();
        let opened = self.script.lines_until_end();
        let _ = std::fs::remove_file(&self.stop);
        opened
    }
}

fn from_base64(text: &str) -> String {
    let digit = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("base64: {text}"),
    };
    let (mut bits, mut held, mut bytes) = (0u32, 0, Vec::new());
    for c in text.bytes().filter(|c| *c != b'=') {
        bits = (bits << 6) | u32::from(digit(c));
        held += 6;
        if held >= 8 {
            held -= 8;
            bytes.push((bits >> held) as u8);
        }
    }
    String::from_utf8(bytes).expect("UTF-8")
}

/// The container and the USB parent of an AudioEndpoint, as RadioPlace defines them.
#[derive(Debug)]
struct Place {
    container: Option<String>,
    usb_parent: Option<String>,
}

impl Place {
    /// The container to the letter, as RadioPlace::container sets its case; the USB parent
    /// without regard to case, as CL-044-07 compares it: Windows spells one id in two ways.
    fn is(&self, other: &Place) -> bool {
        let usb_parent = |p: &Place| p.usb_parent.as_ref().map(|id| id.to_ascii_uppercase());
        self.container == other.container && usb_parent(self) == usb_parent(other)
    }
}

/// The place of an AudioEndpoint with this container ("" where none is read), its device and
/// every device above it in `chain`, the nearest first.
fn place_of(container: &str, chain: &[&str]) -> Place {
    const NAME_NO_DEVICE: [&str; 2] = [
        "{00000000-0000-0000-ffff-ffffffffffff}",
        "{00000000-0000-0000-0000-000000000000}",
    ];
    let container = container.to_ascii_lowercase();
    let named = !container.is_empty() && !NAME_NO_DEVICE.contains(&container.as_str());
    let usb_device = chain.iter().position(|id| {
        let id = id.to_ascii_uppercase();
        id.starts_with("USB\\") && !id.contains("&MI_")
    });
    Place {
        container: named.then_some(container),
        usb_parent: usb_device
            .and_then(|at| chain.get(at + 1))
            .map(|id| id.to_string()),
    }
}

/// An active AudioEndpoint as Core Audio gives it.
#[derive(Debug)]
struct Known {
    direction: AudioDirection,
    id: String,
    name: String,
    place: Place,
}

fn core_audio_endpoints() -> Vec<Known> {
    let lines = Script::run(&["list"]).lines_until_end();
    lines
        .iter()
        .map(|line| {
            let f: Vec<String> = line.split('\t').map(from_base64).collect();
            Known {
                direction: match f[0].as_str() {
                    "input" => AudioDirection::Input,
                    _ => AudioDirection::Output,
                },
                id: f[1].clone(),
                name: f[2].clone(),
                place: place_of(&f[3], &f[4].lines().collect::<Vec<_>>()),
            }
        })
        .collect()
}

// Proves: TC-044-024-P
#[test]
fn the_pcs_active_endpoints_are_listed_in_time_and_none_is_opened() {
    let _one = ONE_WATCH.lock().unwrap_or_else(|e| e.into_inner());
    let mut known = core_audio_endpoints();
    assert!(!known.is_empty(), "this PC has an active AudioEndpoint");
    let watch = Watch::begin("read");

    let (sender, readings) = channel();
    let setup = Setup {
        start_endpoints: None,
        ..Setup::default()
    };
    let storage = Rc::new(RefCell::new(StorageState::default()));
    let asked = Instant::now();
    let mut bench = Bench::start_filled(setup, storage, |seams| {
        seams.pc_audio = Box::new(OperatingSystemPcAudio::new(sender))
    });
    let limit = Duration::from_secs(ReadAudioEndpoints::ANSWER_MAX_SECONDS as u64);
    let reading = readings.recv_timeout(limit.saturating_sub(asked.elapsed()));
    let took = asked.elapsed();
    let opened = watch.end();
    let reading = reading.unwrap_or_else(|e| panic!("no reading before {limit:?} pass: {e}"));
    eprintln!(
        "{} AudioEndpoints read of {} active, {} with a container, {} with a USB parent, in {took:?}",
        reading.endpoints.len(),
        known.len(),
        known.iter().filter(|k| k.place.container.is_some()).count(),
        known.iter().filter(|k| k.place.usb_parent.is_some()).count()
    );
    assert!(!reading.failed, "the reading failed after {took:?}");

    assert_eq!(opened, Vec::<String>::new(), "none opened for it");

    let mut faults: Vec<String> = Vec::new();
    for e in &reading.endpoints {
        let Some(at) = known.iter().position(|k| k.id == e.id) else {
            faults.push(format!("not active, or given twice: {e:?}"));
            continue;
        };
        let k = known.remove(at);
        if (e.friendly_name.as_str(), e.direction) != (k.name.as_str(), k.direction) {
            faults.push(format!("another name or direction: {e:?} of {k:?}"));
        }
        let place = Place {
            container: e.container_id.clone(),
            usb_parent: e.usb_parent.clone(),
        };
        if !place.is(&k.place) {
            faults.push(format!("another container or USB parent: {e:?} of {k:?}"));
        }
    }
    faults.extend(known.iter().map(|k| format!("active, and not read: {k:?}")));
    assert!(faults.is_empty(), "{faults:#?}");

    let ids: Vec<String> = reading.endpoints.iter().map(|e| e.id.clone()).collect();
    bench.settings.audio_endpoints_reading(reading);
    bench.finish_keepings();
    let v = bench.values();
    assert_eq!(v.audio_endpoint_failure, None);
    let listed: Vec<String> = v.audio_endpoints.iter().map(|e| e.id.clone()).collect();
    assert_eq!(listed, ids, "the list is the reading's, in its order");
    assert!(v.audio_endpoints.iter().all(|e| e.present));
}

/// The own test of place_of: each rule of RadioPlace::container and RadioPlace::usbParent.
#[test]
fn place_of_follows_the_rules_of_radio_place() {
    let hub = r"USB\VID_0BDA&PID_5411\7&1";
    let root_hub = r"USB\ROOT_HUB30\4&5";
    let composite = [
        r"USB\VID_08BB&PID_2901&MI_00\8&2",
        r"usb\VID_08BB&PID_2901\7&3",
        hub,
        root_hub,
    ];
    let ftdi = [
        r"FTDIBUS\VID_0403\0000",
        r"USB\VID_0403&PID_6001\A5",
        root_hub,
    ];
    let rows: [(&[&str], Option<&str>); 5] = [
        (&composite, Some(hub)),
        (&ftdi, Some(root_hub)),
        (&[r"USB\VID_08BB&PID_2901&mi_00\8&2", hub], None),
        (&[r"HDAUDIO\FUNC_01\4&1", r"PCI\VEN_8086\3&1"], None),
        (&[], None),
    ];
    for (chain, usb_parent) in rows {
        let place = place_of("", chain);
        assert_eq!(place.usb_parent.as_deref(), usb_parent, "{chain:?}");
    }
    let containers = [
        ("{00000000-0000-0000-FFFF-FFFFFFFFFFFF}", None),
        ("{00000000-0000-0000-0000-000000000000}", None),
        ("", None),
        (
            "{3C9A7A6E-0D5B-5F2C-8E11-0A1B2C3D4E5F}",
            Some("{3c9a7a6e-0d5b-5f2c-8e11-0a1b2c3d4e5f}"),
        ),
    ];
    for (given, container) in containers {
        let place = place_of(given, &[]);
        assert_eq!(place.container.as_deref(), container, "{given}");
    }
}

/// The own test of Place::is: only the letter case of the USB parent is set aside.
#[test]
fn place_is_the_same_whatever_the_case_of_its_usb_parent() {
    let place = |container: &str, usb_parent: Option<&str>| Place {
        container: Some(container.into()),
        usb_parent: usb_parent.map(String::from),
    };
    let parent = r"USB\VID_0451&PID_2046\b&105b71f3&0&2";
    let known = place("{3c9a}", Some(parent));
    let rows = [
        (
            "{3c9a}",
            Some(r"USB\VID_0451&PID_2046\B&105B71F3&0&2"),
            true,
        ),
        (
            "{3c9a}",
            Some(r"USB\VID_0451&PID_2046\B&105B71F3&0&3"),
            false,
        ),
        ("{3c9a}", None, false),
        ("{3C9A}", Some(parent), false),
    ];
    for (container, usb_parent, same) in rows {
        let read = place(container, usb_parent);
        assert_eq!(read.is(&known), same, "{read:?}");
    }
}

/// The watch's own test: an AudioEndpoint opened by a process this one started is seen.
#[test]
fn watch_sees_an_opened_endpoint() {
    let _one = ONE_WATCH.lock().unwrap_or_else(|e| e.into_inner());
    let watch = Watch::begin("control");
    let stop = stop_file("opener");
    let mut opener = Script::run(&["open", stop.to_str().unwrap()]);
    let open = opener.line();
    let process = open
        .strip_prefix("OPEN ")
        .expect("an AudioEndpoint is open");
    let opened = watch.end();
    std::fs::write(&stop, "").unwrap();
    let _ = opener.child.wait();
    let _ = std::fs::remove_file(&stop);
    assert_eq!(opened, vec![format!("OPENED {process}")]);
}
