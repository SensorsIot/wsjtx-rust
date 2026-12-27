//! The PC's active AudioEndpoints and its audio sessions as Windows' Core Audio interface gives
//! them (windows_audio/core_audio.ps1), another way than the product's.

use std::io::{BufRead, BufReader, Lines};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};

use wsjt_rust_settings::AudioDirection;

/// core_audio.ps1 in one of its modes; ended with its test.
pub struct Script {
    pub child: Child,
    lines: Lines<BufReader<ChildStdout>>,
}

impl Script {
    pub fn run(args: &[&str]) -> Script {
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

    pub fn line(&mut self) -> String {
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
pub fn stop_file(name: &str) -> PathBuf {
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("settings-audio-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&file);
    file
}

/// The watch over the AudioEndpoints that this process and its descendants open.
pub struct Watch {
    script: Script,
    stop: PathBuf,
}

impl Watch {
    pub fn begin(name: &str) -> Watch {
        let stop = stop_file(name);
        let root = std::process::id().to_string();
        let mut script = Script::run(&["watch", &root, stop.to_str().unwrap()]);
        assert_eq!(script.line(), "READY");
        Watch { script, stop }
    }

    /// Ends the watch: the processes that opened an AudioEndpoint, each as OPENED and its id.
    pub fn end(mut self) -> Vec<String> {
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
pub struct Place {
    pub container: Option<String>,
    pub usb_parent: Option<String>,
}

impl Place {
    /// The container to the letter, as RadioPlace::container sets its case; the USB parent
    /// without regard to case, as CL-044-07 compares it: Windows spells one id in two ways.
    pub fn is(&self, other: &Place) -> bool {
        let usb_parent = |p: &Place| p.usb_parent.as_ref().map(|id| id.to_ascii_uppercase());
        self.container == other.container && usb_parent(self) == usb_parent(other)
    }
}

/// The place of an AudioEndpoint with this container ("" where none is read), its device and
/// every device above it in `chain`, the nearest first.
pub fn place_of(container: &str, chain: &[&str]) -> Place {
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
pub struct Known {
    pub direction: AudioDirection,
    pub id: String,
    pub name: String,
    pub place: Place,
}

pub fn core_audio_endpoints() -> Vec<Known> {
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
