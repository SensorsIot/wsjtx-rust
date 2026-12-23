//! The exporter of the audio whose reference outputs the baseline's programs make
//! (fixtures/decoder/reference/README.md): the WAV files and streams, and `calls.txt`, one line for
//! each call: the reference file it gives, a tab, and the call.
//!
//! `cargo test -p wsjt-rust-receive --test export -- --ignored --nocapture` writes them to the
//! folder of the environment variable WSJT_RUST_EXPORT, without it to `reference-export` in Cargo's
//! folder for the files of tests.

mod common;

use std::path::{Path, PathBuf};

use common::apriori::{self, Program};
use common::corpus::{self, all_with_signals, noise_periods, Period};
use common::families::{self, FAMILIES};
use common::signal::*;
use common::SHACK;
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};

struct Export {
    root: PathBuf,
    /// The lines of calls.txt.
    calls: Vec<String>,
}

impl Export {
    fn file(&self, file: &str) -> PathBuf {
        let path = self.root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        path
    }

    fn wav(&self, file: &str, audio: &[f32]) {
        write_wav(&self.file(file), audio);
    }

    fn call(&mut self, output: &str, call: &str) {
        self.calls.push(format!("{output}\t{call}"));
    }

    /// The periods of a corpus, one call for each.
    fn corpus(&mut self, name: &str, mode: OperatingMode, periods: &[Period]) {
        let folder = corpus::folder(name, mode);
        for (n, period) in periods.iter().enumerate() {
            self.wav(&corpus::wav(&folder, n), &period.audio(mode));
            let call = corpus::call(mode, &folder, n);
            self.call(&format!("{folder}.txt"), &call);
        }
    }

    fn apriori(&mut self) {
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
    fn rejected(&mut self) {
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
fn stream(periods: &[(String, Vec<f32>)]) -> Vec<u8> {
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
fn root() -> PathBuf {
    match std::env::var_os("WSJT_RUST_EXPORT") {
        Some(folder) => folder.into(),
        None => Path::new(env!("CARGO_TARGET_TMPDIR")).join("reference-export"),
    }
}

#[test]
#[ignore = "run by hand to make the audio of the reference outputs"]
fn export() {
    let mut export = Export {
        root: root(),
        calls: Vec::new(),
    };
    for (name, _, texts) in FAMILIES {
        export.wav(
            &format!("families/{name}/261214_120000.wav"),
            &families::audio(texts),
        );
        export.call(&format!("families/{name}.txt"), &families::call(name));
    }
    export.apriori();
    export.rejected();
    // FT4 needs no reference for the periods with signals: no other message is allowed in them.
    export.corpus("signals", Ft8, &all_with_signals(Ft8));
    for mode in [Ft8, Ft4] {
        export.corpus("noise", mode, &noise_periods());
    }

    let calls = export.file("calls.txt");
    std::fs::write(&calls, export.calls.join("\n") + "\n").unwrap();
    println!("{} lines in {}", export.calls.len(), calls.display());
}

#[test]
fn stream_tells_the_whole_knowledge_with_each_period() {
    use wsjt_rust_receive::decoder_run_schedule::FT8_FINAL_SAMPLES;
    let same = "\"ap_width_hz\":50,\"mycall\":\"HB9BLA\"";
    let common = "\"rxfreq\":1500,\"tx_audio_offset_hz\":2400";
    let fixed = "\"contest_type\":\"none\",\"superfox_mode\":false,\"nfa\":200,\"nfb\":3500";
    let both = "\"his_call\":\"K1ABC\",\"his_grid\":\"FN42\"";
    let cq_only = "\"ft8_ap_on\":true,\"ap_cq_only\":true";
    let two = &["12:00:00", "12:00:30"][..];
    for (name, mode, ap, his, step, utcs) in [
        (
            "ft8-ap-off",
            Ft8,
            "\"ft8_ap_on\":false,\"ap_cq_only\":false",
            "\"his_call\":\"\",\"his_grid\":\"\"",
            0,
            two,
        ),
        ("ft8-step3-cq-only", Ft8, cq_only, both, 3, two),
        ("ft4-step2-cq-only", Ft4, cq_only, both, 2, &two[..1]),
    ] {
        let reference = apriori::reference(name);
        let periods = reference.stream_periods();
        assert_eq!(periods.len(), utcs.len());
        let shown = if mode == Ft8 { "FT8" } else { "FT4" };
        for ((config, audio), utc) in periods.iter().zip(utcs) {
            let expected = format!(
                "{{\"t\":\"configure\",\"mode\":\"{shown}\",\"depth\":3,{ap},{same},{his},\
                 {common},\"qso_progress_state\":{step},{fixed},\"utc\":\"{utc}\"}}"
            );
            assert_eq!(*config, expected);
            assert_eq!(audio.len(), period_samples(mode));
            if mode == Ft4 {
                assert!(*audio == reference.audio(), "the FT4 samples as they are");
                continue;
            }
            let (heard, after) = audio.split_at(FT8_FINAL_SAMPLES as usize);
            assert!(heard.iter().any(|x| *x != 0.0));
            assert!(after.iter().all(|x| *x == 0.0));
        }
    }
}

#[test]
fn stream_holds_each_period_after_its_configuration() {
    let bytes = stream(&[("{1}".into(), vec![0.5]), ("{2}".into(), vec![0.0, -0.5])]);
    let expected = [
        &b"WSJT\x00\x01\x0c\x00"[..],
        b"\x02\x03\x00\x00\x00{1}",
        b"\x01\x02\x00\x00\x00\x00\x40",
        b"\x02\x03\x00\x00\x00{2}",
        b"\x01\x04\x00\x00\x00\x00\x00\x00\xc0",
    ];
    assert_eq!(bytes, expected.concat());
}
