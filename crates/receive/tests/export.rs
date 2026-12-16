//! The exporter of the audio whose reference outputs the baseline's programs make
//! (fixtures/decoder/reference/README.md): the WAV files and streams, and `calls.txt`, one line for
//! each call: the reference file it gives, a tab, and the call.
//!
//! `WSTX_EXPORT=<folder> cargo test -p wstx-receive --test export -- --ignored`

mod common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use common::apriori;
use common::corpus::{label, noise_call, noise_periods};
use common::families::{self, FAMILIES};
use common::signal::*;
use common::SHACK;
use wstx_receive::decoder_run_schedule::FT8_FINAL_SAMPLES;
use wstx_receive::OperatingMode::{Ft4, Ft8};

fn wav(root: &Path, file: &str, audio: &[f32]) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    write_wav(&path, audio);
}

/// The stream wsjt-codec --stream reads: its header, the configuration and the samples.
fn stream(config: &str, audio: &[f32]) -> Vec<u8> {
    let mut bytes = b"WSJT".to_vec();
    bytes.extend([0, 1]);
    bytes.extend(12u16.to_le_bytes());
    bytes.push(2);
    bytes.extend((config.len() as u32).to_le_bytes());
    bytes.extend(config.as_bytes());
    let pcm: Vec<u8> = audio
        .iter()
        .flat_map(|x| ((f64::from(*x) * STEPS) as i16).to_le_bytes())
        .collect();
    bytes.push(1);
    bytes.extend((pcm.len() as u32).to_le_bytes());
    bytes.extend(pcm);
    bytes
}

fn export_apriori(root: &Path, calls: &mut String) {
    for r in apriori::all() {
        let folder = format!("apriori/{}", r.name);
        if r.earlier {
            wav(
                root,
                &format!("{folder}/261214_120000.wav"),
                &r.earlier_audio(),
            );
        }
        let mut audio = r.audio();
        wav(root, &format!("{folder}/261214_{}.wav", r.time()), &audio);
        if r.ap_off {
            // The samples after the final decoder run's place are not decoded (CL-007-10).
            for x in &mut audio[FT8_FINAL_SAMPLES as usize..] {
                *x = 0.0;
            }
            let own = if r.own.is_empty() { SHACK } else { r.own };
            let (other, grid) = r.other.unwrap_or(("", None));
            let config = format!(
                "{{\"t\":\"configure\",\"mode\":\"FT8\",\"depth\":3,\"ft8_ap_on\":false,\
                 \"ap_width_hz\":50,\"mycall\":\"{own}\",\"his_call\":\"{other}\",\
                 \"his_grid\":\"{}\",\"rxfreq\":{},\"utc\":\"12:00:00\",\"nfa\":200,\
                 \"nfb\":{}}}",
                grid.unwrap_or(""),
                r.rx_hz(),
                r.high_hz()
            );
            std::fs::write(root.join(&folder).join("in.bin"), stream(&config, &audio)).unwrap();
        }
        let output = r.output();
        let output = output
            .strip_prefix(common::reference::references())
            .unwrap();
        writeln!(calls, "{}\t{}", output.display(), r.call()).unwrap();
    }
}

#[test]
#[ignore = "run by hand to make the audio of the reference outputs"]
fn export() {
    let root = PathBuf::from(std::env::var("WSTX_EXPORT").expect("the folder WSTX_EXPORT"));
    let mut calls = String::new();

    for (name, _, texts) in FAMILIES {
        wav(
            &root,
            &format!("families/{name}/261214_120000.wav"),
            &families::audio(texts),
        );
        writeln!(calls, "families/{name}.txt\t{}", families::call(name)).unwrap();
    }

    export_apriori(&root, &mut calls);

    for (name, burst) in [("bad-sync", false), ("weak-and-bad-sync", true)] {
        let file = format!("rejected/{name}/261214_120000.wav");
        wav(&root, &file, &weak_and_badly_synchronized(burst));
        let call =
            format!("jt9.exe -8 -d 3 -L 200 -H 3500 -c {SHACK} -x b -g b -a . -t . ../../{file}");
        writeln!(calls, "rejected/{name}.txt\t{call}").unwrap();
    }

    for (mode, name) in [(Ft8, "ft8"), (Ft4, "ft4")] {
        for (n, period) in noise_periods().iter().enumerate() {
            let file = format!("noise/{name}/000101_{}.wav", label(n));
            wav(&root, &file, &period.audio(mode));
            writeln!(calls, "noise/{name}.txt\t{}", noise_call(mode, n)).unwrap();
        }
    }

    std::fs::write(root.join("calls.txt"), calls).unwrap();
}
