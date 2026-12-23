//! The corpora of DecodeQuality and NoTransmissionCorpus, and their decoding: each period by a
//! Receive of its own from the shack's start, its values read from the SysmlModel.

#![allow(dead_code)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use wsjt_rust_receive::audio_range;
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};
use wsjt_rust_receive::{APrioriContext, DecodedMessage};

use super::model::{figure, number, numbers, quality, text};
use super::reference::{self, Expected};
use super::signal::*;
use super::{qso_with, Bench, World};

/// The first ms of the year 2000 in UTC, the period start of every decoder run of the corpora
/// (CL-007-06).
const START: i64 = 946_684_800_000;

pub const CQ: &str = "CQ K1ABC FN42";
pub const ANSWER: &str = "W1AW K1ABC RR73";

/// One period with its signals.
pub struct Period {
    pub signals: Vec<Signal>,
    /// The standard deviation of its noise; none: without noise.
    pub noise: Option<f64>,
    pub seed: u64,
}

impl Period {
    pub fn audio(&self, mode: OperatingMode) -> Vec<f32> {
        let samples = period_samples(mode);
        let mut mix = match self.noise {
            Some(std_dev) => Mix::noise(samples, std_dev, self.seed),
            None => Mix::silence(samples),
        };
        for s in &self.signals {
            mix.add(mode, 0, s);
        }
        mix.audio()
    }
}

fn count(name: &str) -> usize {
    quality(name) as usize
}

/// The value of DecodeQuality with the name's `{mode}` replaced.
pub fn of_mode(mode: OperatingMode, name: &str) -> f64 {
    let mode = match mode {
        Ft8 => "ft8",
        Ft4 => "ft4",
    };
    quality(&name.replace("{mode}", mode))
}

/// The periods of a level: each tone with each DT in turn.
pub fn level(snr_db: f64, seed: u64) -> Vec<Period> {
    let tones = numbers("DecodeQuality", "levelTonesHz");
    let dts = numbers("DecodeQuality", "levelDTS");
    let periods = (0..count("levelSignals")).map(|n| Period {
        signals: vec![signal(CQ, tones[n % 3]).dt(dts[n / 3 % 3]).snr(snr_db)],
        noise: Some(NOISE),
        seed: seed + n as u64,
    });
    periods.collect()
}

/// The periods of two signals this many tone spacings apart, the weaker by `difference_db`: in
/// turn the upper and the lower one.
pub fn pairs(mode: OperatingMode, spacings: f64, difference_db: f64, seed: u64) -> Vec<Period> {
    let tones = numbers("DecodeQuality", "pairTonesHz");
    let strong = quality("pairSnrDb");
    let periods = (0..count("pairSignals")).map(|n| {
        let hz = tones[n % 3];
        let (lower, upper) = if n % 2 == 0 {
            (strong, strong - difference_db)
        } else {
            (strong - difference_db, strong)
        };
        let above = hz + spacings * tone_spacing_hz(mode);
        Period {
            signals: vec![signal(CQ, hz).snr(lower), signal(ANSWER, above).snr(upper)],
            noise: Some(NOISE),
            seed: seed + n as u64,
        }
    });
    periods.collect()
}

pub fn accuracy() -> Vec<Period> {
    let tones = numbers("DecodeQuality", "accuracyTonesHz");
    let dts = numbers("DecodeQuality", "levelDTS");
    let amplitude = quality("accuracyAmplitude");
    let periods = (0..count("accuracySignals")).map(|n| Period {
        signals: vec![signal(CQ, tones[n % 3])
            .dt(dts[n / 3 % 3])
            .amplitude(amplitude)],
        noise: None,
        seed: 0,
    });
    periods.collect()
}

/// Every period with signals of DecodeQuality.
pub fn all_with_signals(mode: OperatingMode) -> Vec<Period> {
    [
        level(of_mode(mode, "{mode}StrongSnrDb"), 10_000),
        level(of_mode(mode, "{mode}WeakSnrDb"), 11_000),
        pairs(mode, 2.0, 0.0, 12_000),
        pairs(mode, 1.0, quality("oneSpacingDifferenceDb"), 13_000),
        accuracy(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The periods of noise alone; a quarter at each standard deviation.
pub fn noise_periods() -> Vec<Period> {
    let periods = number("NoTransmissionCorpus", "noisePeriods") as usize;
    let std_devs = numbers("NoTransmissionCorpus", "noiseStdDevs");
    let each = periods / std_devs.len();
    (0..periods)
        .map(|n| Period {
            signals: Vec::new(),
            noise: Some(std_devs[n / each]),
            seed: 100_000 + n as u64,
        })
        .collect()
}

/// The time in the name of the WAV file of period n of a corpus, which jt9 prints with its
/// messages: 15 s apart from 00:00:00 on.
pub fn label(n: usize) -> String {
    let s = n * 15;
    format!("{:02}{:02}{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The periods of a corpus of this mode that jt9 is called for, one call for each: `noise`, or
/// `signals`, those of all_with_signals.
pub fn folder(corpus: &str, mode: OperatingMode) -> String {
    let mode = match mode {
        Ft8 => "ft8",
        Ft4 => "ft4",
    };
    format!("{corpus}/{mode}")
}

/// The texts jt9 printed for each period of this folder, by its label; a period without a line
/// has none.
#[track_caller]
pub fn printed(folder: &str) -> std::collections::HashMap<String, Vec<String>> {
    let path = reference::references().join(format!("{folder}.txt"));
    assert!(
        path.is_file(),
        "the reference output {} is not there; README.md beside it says how it is made",
        path.display()
    );
    let mut texts = std::collections::HashMap::new();
    for line in read_text(&path).lines().filter(|l| !l.starts_with('<')) {
        let parsed = reference::parse_jt9(&format!("{line}\n<DecodeFinished>"));
        let entry: &mut Vec<String> = texts.entry(line[..6].to_string()).or_default();
        entry.extend(parsed.into_iter().map(|e| e.text));
    }
    texts
}

/// The WAV file of period n of this folder.
pub fn wav(folder: &str, n: usize) -> String {
    format!("{folder}/000101_{}.wav", label(n))
}

/// The call of jt9 for period n of this folder, in an empty folder, the WAV file two folders
/// above.
pub fn call(mode: OperatingMode, folder: &str, n: usize) -> String {
    let flag = match mode {
        Ft8 => "-8",
        Ft4 => "-5",
    };
    format!(
        "jt9.exe {flag} -d 3 -L 200 -H 3500 -c b -x b -g b -a . -t . ../../{}",
        wav(folder, n)
    )
}

/// The samples of one period decoded from the shack's start.
pub fn decode(
    mode: OperatingMode,
    audio: &[f32],
    set: impl FnOnce(&mut World),
) -> Vec<DecodedMessage> {
    let mut b = Bench::stored(Some(quality("rxOffsetHz") as i64), |w| {
        w.pc_ms = (START - 2000) as f64;
        w.mode = mode;
        w.callsign = String::new();
        w.tx_offset_hz = quality("rxOffsetHz");
        set(w);
    });
    b.start_audio_at(START);
    b.feed(audio);
    assert_eq!(b.periods().len(), 1, "the period is decoded");
    b.messages()
}

/// The knowledge of jt9 without options.
pub fn as_jt9(w: &mut World) {
    w.callsign = "K1ABC".into();
    w.context = APrioriContext {
        qso_active: false,
        ..qso_with("W9XYZ", Some("EN37"), 0)
    };
}

/// A recording as the slice audio of its period; what it lacks is silence.
pub fn recording_audio(mode: OperatingMode, name: &str) -> Vec<f32> {
    let mut audio = wav_audio(&reference::recording(name));
    audio.resize(period_samples(mode), 0.0);
    audio
}

/// The FT8 recordings CL-007-06 names.
pub fn ft8_recordings() -> Vec<String> {
    let sample = sample_recording(Ft4);
    let mut names = reference::recorded("recordings/jt9");
    names.retain(|n| *n != sample);
    assert_eq!(names.len(), 23, "the recordings CL-007-06 names");
    names
}

/// The name of the recording of Repeatability and DecodeBudgets.
pub fn sample_recording(mode: OperatingMode) -> String {
    let path = text(
        "DecodeQuality",
        match mode {
            Ft8 => "ft8Recording",
            Ft4 => "ft4Recording",
        },
    );
    let file = path.rsplit('/').next().unwrap();
    file.trim_end_matches(".wav").into()
}

/// A message of the reference counts when its transmission lies wholly inside the recording and
/// inside the range decoded.
pub fn counts(mode: OperatingMode, samples: usize, e: &Expected) -> bool {
    let (lead_s, mode) = match mode {
        // The ramp before the first sync symbol.
        Ft8 => (0.0, "ft8"),
        Ft4 => (0.048, "ft4"),
    };
    let start_s = 0.5 + e.dt_s - lead_s;
    let end_s = start_s + figure(&format!("{mode}FrameMs")) / 1000.0;
    let high_hz = audio_range::HIGH_HZ as f64 - figure(&format!("{mode}BandwidthHz"));
    start_s >= 0.0
        && end_s * RATE as f64 <= samples as f64
        && (audio_range::LOW_HZ as f64..=high_hz).contains(&e.hz)
}

pub fn matches(e: &Expected, m: &DecodedMessage) -> bool {
    m.content == e.text
        && (m.frequency_hz - e.hz).abs() <= quality("jt9MatchHz")
        && f64::from((m.snr_db - e.snr_db).abs()) <= quality("jt9SnrToleranceDb")
}

/// Works on every item on all processors, and gives the results in the items' order.
pub fn on_all_processors<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(n) else {
                    return;
                };
                let result = work(item);
                results.lock().unwrap().push((n, result));
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|(n, _)| *n);
    results.into_iter().map(|(_, r)| r).collect()
}
