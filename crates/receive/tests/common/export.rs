//! The exporter of the audio whose reference outputs the baseline's programs make
//! (fixtures/decoder/reference/README.md): the WAV files and streams, and `calls.txt`, one line for
//! each call: the reference file it gives, a tab, and the call.
//!
//! `cargo test -p wsjt-rust-receive --test fakes export -- --ignored --nocapture` writes them to the
//! folder of the environment variable WSJT_RUST_EXPORT, without it to `reference-export` in Cargo's
//! folder for the files of tests.

use std::path::{Path, PathBuf};

use wsjt_rust_receive::OperatingMode;

use super::apriori::{self, Program};
use super::corpus::{self, Period};
use super::signal::*;
use super::SHACK;

pub struct Export {
    pub root: PathBuf,
    /// The lines of calls.txt.
    pub calls: Vec<String>,
}

impl Export {
    pub fn file(&self, file: &str) -> PathBuf {
        let path = self.root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        path
    }

    pub fn wav(&self, file: &str, audio: &[f32]) {
        write_wav(&self.file(file), audio);
    }

    pub fn call(&mut self, output: &str, call: &str) {
        self.calls.push(format!("{output}\t{call}"));
    }

    /// The periods of a corpus, one call for each.
    pub fn corpus(&mut self, name: &str, mode: OperatingMode, periods: &[Period]) {
        let folder = corpus::folder(name, mode);
        for (n, period) in periods.iter().enumerate() {
            self.wav(&corpus::wav(&folder, n), &period.audio(mode));
            let call = corpus::call(mode, &folder, n);
            self.call(&format!("{folder}.txt"), &call);
        }
    }

    pub fn apriori(&mut self) {
        for r in apriori::all() {
            let calls = r.calls();
            if calls.iter().any(|(_, call)| call.starts_with("jt9")) {
                for (time, audio) in r.periods() {
                    self.wav(&r.wav(time), &audio);
                }
            }
            if r.program == Program::Stream {
                let path = self.file(&format!("apriori/{}/in.bin", r.name));
                std::fs::write(path, stream(&r.stream_periods())).unwrap();
            }
            for (output, call) in calls {
                self.call(&output, &call);
            }
        }
    }

    /// The second file of each call shows the callsign the first one taught.
    pub fn rejected(&mut self) {
        for (name, burst) in [("bad-sync", false), ("weak-and-bad-sync", true)] {
            let first = format!("rejected/{name}/261214_120000.wav");
            let second = format!("rejected/{name}/261214_120015.wav");
            self.wav(&first, &weak_and_badly_synchronized(burst));
            self.wav(&second, &after_weak_and_badly_synchronized());
            let call = format!(
                "jt9.exe -8 -d 3 -L 200 -H 3500 -c {SHACK} -x b -g b -a . -t . \
                 ../../{first} ../../{second}"
            );
            self.call(&format!("rejected/{name}.txt"), &call);
        }
    }
}

/// The stream wsjt-codec --stream reads: its header, and for each period the configuration and
/// the samples.
pub fn stream(periods: &[(String, Vec<f32>)]) -> Vec<u8> {
    let mut bytes = b"WSJT".to_vec();
    bytes.extend([0, 1]);
    bytes.extend(12u16.to_le_bytes());
    for (config, audio) in periods {
        let pcm: Vec<u8> = audio
            .iter()
            .flat_map(|x| ((f64::from(*x) * STEPS) as i16).to_le_bytes())
            .collect();
        for (kind, body) in [(2, config.as_bytes()), (1, &pcm[..])] {
            bytes.push(kind);
            bytes.extend((body.len() as u32).to_le_bytes());
            bytes.extend(body);
        }
    }
    bytes
}

/// The folder the files go to.
pub fn root() -> PathBuf {
    match std::env::var_os("WSJT_RUST_EXPORT") {
        Some(folder) => folder.into(),
        None => Path::new(env!("CARGO_TARGET_TMPDIR")).join("reference-export"),
    }
}
