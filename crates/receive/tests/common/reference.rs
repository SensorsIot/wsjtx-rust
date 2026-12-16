//! What the behaviour baseline's own programs gave for an audio file, and where the recordings
//! stand. fixtures/decoder/reference/README.md says which program made each file.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use super::signal::{read_text, repository_file};

/// One message a reference program decoded.
#[derive(Debug, Clone, PartialEq)]
pub struct Expected {
    pub text: String,
    pub snr_db: i32,
    pub dt_s: f64,
    pub hz: f64,
    /// The N of jt9's aN.
    pub a_priori: Option<u8>,
    /// jt9's `?`.
    pub low_confidence: bool,
}

/// The lines jt9 prints (Protocol.md 3.1.4): time, SNR, DT, frequency, the mode's sign, the text
/// in 37 places, and behind it the marks.
pub fn parse_jt9(output: &str) -> Vec<Expected> {
    let mut finished = false;
    let mut messages = Vec::new();
    for line in output.lines() {
        if line.starts_with("<DecodeFinished>") {
            finished = true;
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        let (values, rest) = line
            .split_once(" ~  ")
            .or_else(|| line.split_once(" +  "))
            .unwrap_or_else(|| panic!("jt9 printed: {line}"));
        let values: Vec<&str> = values.split_whitespace().collect();
        let [_, snr, dt, hz] = values[..] else {
            panic!("jt9 printed: {line}");
        };
        // The `?` stands in the last of the text's 37 places.
        let (text, marks) = rest.split_at(rest.len().min(37));
        let (text, low_confidence) = match text.strip_suffix(" ?") {
            Some(text) => (text, true),
            None => (text, false),
        };
        messages.push(Expected {
            text: text.trim_end().into(),
            snr_db: snr.parse().unwrap(),
            dt_s: dt.parse().unwrap(),
            hz: hz.parse().unwrap(),
            a_priori: marks
                .split_whitespace()
                .find_map(|m| m.strip_prefix('a'))
                .map(|n| n.parse().unwrap()),
            low_confidence,
        });
    }
    assert!(finished, "jt9 ended its decoding");
    messages
}

/// The decode events of wsjt-codec --stream: one object on each line. It shows no a-priori type.
pub fn parse_codec(output: &str) -> Vec<Expected> {
    assert!(
        output.contains("\"t\":\"decode_finished\""),
        "wsjt-codec ended the decoding of the period"
    );
    assert!(!output.contains("\"t\":\"error\""), "{output}");
    let decodes = output
        .lines()
        .filter(|l| l.contains("\"t\":\"decode\","))
        .map(|line| {
            let value = |name: &str| {
                let (_, rest) = line
                    .split_once(&format!("\"{name}\":"))
                    .unwrap_or_else(|| panic!("{name} in {line}"));
                match rest.strip_prefix('"') {
                    Some(text) => text.split('"').next().unwrap(),
                    None => rest.split([',', '}']).next().unwrap(),
                }
            };
            // The `?` stands in the last of the text's 37 places.
            let text = value("message");
            let without = text.strip_suffix(" ?");
            Expected {
                text: without.unwrap_or(text).trim_end().into(),
                snr_db: value("snr").parse().unwrap(),
                dt_s: value("dt").parse().unwrap(),
                hz: value("freq").parse().unwrap(),
                a_priori: None,
                low_confidence: without.is_some(),
            }
        });
    decodes.collect()
}

/// The folder of the reference outputs.
pub fn references() -> PathBuf {
    repository_file("fixtures/decoder/reference")
}

/// A reference output; without it the test that needs it fails and says which it is.
fn output(path: &Path) -> String {
    assert!(
        path.is_file(),
        "the reference output {} is not there; README.md beside it says how it is made",
        path.display()
    );
    read_text(path)
}

pub fn jt9(name: &str) -> Vec<Expected> {
    parse_jt9(&output(&references().join(name)))
}

/// Of a run over several files what jt9 gave for the one of this time.
pub fn jt9_at(name: &str, time: &str) -> Vec<Expected> {
    let output = output(&references().join(name));
    let lines = output
        .lines()
        .filter(|l| l.starts_with(time) || l.starts_with('<'));
    parse_jt9(&lines.collect::<Vec<_>>().join("\n"))
}

pub fn codec(name: &str) -> Vec<Expected> {
    parse_codec(&output(&references().join(name)))
}

/// The lines of a stream's output that tell of the period of this time, and its errors.
pub fn of_period(output: &str, time: &str) -> String {
    let events = [
        format!("\"time\":\"{time}\""),
        format!("\"period_end\":\"{time}\""),
        "\"t\":\"error\"".into(),
    ];
    let lines = output
        .lines()
        .filter(|l| events.iter().any(|e| l.contains(e)));
    lines.collect::<Vec<_>>().join("\n")
}

/// Of a stream of several periods what wsjt-codec gave for the one of this time.
pub fn codec_at(name: &str, time: &str) -> Vec<Expected> {
    parse_codec(&of_period(&output(&references().join(name)), time))
}

/// The names of the recordings of DecodeQuality with a reference in this folder, without their
/// endings.
pub fn recorded(folder: &str) -> Vec<String> {
    let folder = references().join(folder);
    let entries =
        std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
    let mut names: Vec<String> = entries
        .map(|e| e.unwrap().path())
        .map(|p| p.file_stem().unwrap().to_str().unwrap().into())
        .collect();
    names.sort();
    names
}

/// A recording, which is not in this repository: WSJT-X's samples in the checkout `wsjtx` beside
/// the project, and ft8_lib's recordings in the project's `migration-data/recordings`.
pub fn recording(name: &str) -> PathBuf {
    let root = repository_file(".")
        .canonicalize()
        .expect("the repository's folder");
    let places = [
        "migration-data/recordings",
        ".git/migration-data/recordings",
    ];
    let samples = ["wsjtx/samples/FT8", "wsjtx/samples/FT4"];
    let file = format!("{name}.wav");
    root.ancestors()
        .flat_map(|a| places.iter().chain(&samples).map(|p| a.join(p).join(&file)))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("the recording {file} above {}", root.display()))
}
