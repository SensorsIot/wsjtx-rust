//! The virtual audio cables of the PC, and what is heard on them.

use std::f64::consts::TAU;
use std::sync::mpsc::channel;
use std::time::Duration;

use wsjt_rust_radiocontroller::{capture_stream, tx_level, AudioBlock};
use wsjt_rust_settings::{
    AudioDirection, OperatingSystemPcAudio, PcAudioSeam, ReadAudioEndpoints, ReadId,
};

/// The cable from the product to the test: its output AudioEndpoint, and the end to hear it at.
pub const HIFI_IN: &str = "Hi-Fi Cable Input (VB-Audio Hi-Fi Cable)";
pub const HIFI_OUT: &str = "Hi-Fi Cable Output (VB-Audio Hi-Fi Cable)";
/// Where the product hears the FT-8 Band Simulator, which plays to the cable's other end.
pub const CABLE_OUT: &str = "CABLE Output (VB-Audio Virtual Cable)";

const RATE_HZ: f64 = capture_stream::RATE_HZ as f64;
const PER_WINDOW: usize = 120;

/// The id of the active AudioEndpoint of this name, as the settings read it of the PC. Without
/// exactly one the cable is not there, and the TestRun can judge nothing.
#[track_caller]
pub fn id_of(name: &str, direction: AudioDirection) -> String {
    let (sender, readings) = channel();
    let read = ReadId(1);
    OperatingSystemPcAudio::new(sender).read_audio_endpoints(ReadAudioEndpoints { read });
    let reading = readings
        .recv_timeout(Duration::from_secs(30))
        .expect("the AudioEndpoints of the PC");
    let mut found = reading.endpoints;
    found.retain(|e| e.friendly_name == name && e.direction == direction);
    let count = found.len();
    assert_eq!(count, 1, "inconclusive: one {direction:?} {name} on the PC");
    found.remove(0).id
}

/// `ms` of a tone at 48 kHz on full scale 1, as a waveform.
pub fn tone_of(hz: f64, ms: usize) -> Vec<f32> {
    let sample = |n| (n as f64 * hz / 48_000.0 * TAU).sin() as f32;
    (0..ms * 48).map(sample).collect()
}

/// The peak at which a waveform on full scale 1 is played at this level.
pub fn played_peak(drive_db: i64) -> f64 {
    tx_level::PLAYBACK_SCALE * 10_f64.powf(drive_db as f64 / 20.0)
}

/// The peak of the tone of `hz` in samples of the slice audio, over whole turns of it.
pub fn peak_of(samples: &[f32], hz: f64) -> f64 {
    let (mut s, mut c) = (0.0, 0.0);
    for (n, sample) in samples.iter().enumerate() {
        let (sin, cos) = (n as f64 * hz / RATE_HZ * TAU).sin_cos();
        s += f64::from(*sample) * sin;
        c += f64::from(*sample) * cos;
    }
    2.0 * s.hypot(c) / samples.len() as f64
}

pub fn samples_of(blocks: &[AudioBlock]) -> Vec<f32> {
    blocks.iter().flat_map(|b| b.samples.clone()).collect()
}

/// The samples from the first 10 ms with more than half of the peak `loud` to the last of them.
pub fn heard(samples: &[f32], loud: f64) -> &[f32] {
    let over = |w: &[f32]| w.iter().any(|s| f64::from(s.abs()) > loud / 2.0);
    let loud: Vec<bool> = samples.chunks(PER_WINDOW).map(over).collect();
    let Some(first) = loud.iter().position(|l| *l) else {
        return &[];
    };
    let last = loud.iter().rposition(|l| *l).unwrap_or(first);
    let end = samples.len().min((last + 1) * PER_WINDOW);
    &samples[first * PER_WINDOW..end]
}

pub fn ms_of(samples: &[f32]) -> f64 {
    samples.len() as f64 / RATE_HZ * 1000.0
}

/// A jump of the phase of a steady tone from one window to the next beyond the usual step: a
/// stretch of the audio left out or played twice.
const SPLICE_DEGREES: f64 = 5.0;
/// Windows at each end of a tone that are not judged for a splice: its ramp and a partial window.
const EDGE_WINDOWS: usize = 2;

/// The part of the peak below which a window of the recording is silent. A tone that plays below
/// its level is above it, so that its low level is no break.
const SILENT_PART: f64 = 0.1;

/// The breaks in a recording of a steady tone of `hz` at peak `loud`, which make it unfit to judge
/// the tone by: a gap or a new start of the slice audio, a silence inside the tone, and a splice of
/// the tone. Each is named with where it lies, in ms from the start of the recording. None: the
/// recording holds the tone as it was played. A stretch left out or played twice in which the tone turns by a whole
/// number of turns shows no splice: at 1500 Hz every 32 samples at 48 kHz, at 1561.8 Hz none of
/// the stretches of 10 to 100 ms in whole 10 ms.
pub fn flaws_of(blocks: &[AudioBlock], loud: f64, hz: f64) -> Vec<String> {
    let mut flaws = Vec::new();
    let mut place = 0;
    for (n, block) in blocks.iter().enumerate() {
        let at = place as f64 / RATE_HZ * 1000.0;
        if block.gap_samples > 0 {
            flaws.push(format!(
                "a gap of {} samples at {at:.0} ms",
                block.gap_samples
            ));
        }
        if block.new_start && n > 0 {
            flaws.push(format!("a new start at {at:.0} ms"));
        }
        place += block.samples.len();
    }
    let samples = samples_of(blocks);
    let windows: Vec<&[f32]> = samples.chunks(PER_WINDOW).collect();
    let over = |w: &[f32]| w.iter().any(|s| f64::from(s.abs()) > loud * SILENT_PART);
    let is_loud: Vec<bool> = windows.iter().map(|w| over(w)).collect();
    let (Some(first), Some(last)) = (
        is_loud.iter().position(|l| *l),
        is_loud.iter().rposition(|l| *l),
    ) else {
        return flaws;
    };
    let ms = |window: usize| (window * PER_WINDOW) as f64 / RATE_HZ * 1000.0;
    let mut quiet_from = None;
    for (k, loud) in is_loud.iter().enumerate().take(last + 1).skip(first) {
        match (*loud, quiet_from) {
            (false, None) => quiet_from = Some(k),
            (true, Some(from)) => {
                let long = ms(k) - ms(from);
                flaws.push(format!("a silence of {long:.0} ms at {:.0} ms", ms(from)));
                quiet_from = None;
            }
            _ => {}
        }
    }
    // The phase of each whole loud window against one steady tone from the first sample on.
    let phase = |k: usize| {
        let (mut s, mut c) = (0.0, 0.0);
        for (i, sample) in windows[k].iter().enumerate() {
            let n = (k * PER_WINDOW + i) as f64;
            let (sin, cos) = (n * hz / RATE_HZ * TAU).sin_cos();
            s += f64::from(*sample) * sin;
            c += f64::from(*sample) * cos;
        }
        c.atan2(s).to_degrees()
    };
    let wrap = |d: f64| (d + 540.0).rem_euclid(360.0) - 180.0;
    let judged = |k: usize| is_loud[k] && windows[k].len() == PER_WINDOW;
    let inner = (first + EDGE_WINDOWS)..last.saturating_sub(EDGE_WINDOWS);
    let steps: Vec<(usize, f64)> = inner
        .filter(|k| judged(*k) && judged(k + 1))
        .map(|k| (k + 1, wrap(phase(k + 1) - phase(k))))
        .collect();
    if steps.is_empty() {
        return flaws;
    }
    let mut sorted: Vec<f64> = steps.iter().map(|(_, d)| *d).collect();
    sorted.sort_by(f64::total_cmp);
    let usual = sorted[sorted.len() / 2];
    for (k, step) in steps {
        let jump = wrap(step - usual);
        if jump.abs() > SPLICE_DEGREES {
            flaws.push(format!(
                "a splice of the tone, {jump:.0} degrees, at {:.0} ms",
                ms(k)
            ));
        }
    }
    flaws
}

/// How far the length of a tone heard may be from the length played.
const LENGTH_MS: f64 = 30.0;
/// Where the level of a tone is judged: a second of it that ends before half of a tone of 3 s,
/// where the reading of the meters may move the level.
const JUDGED_SECOND: std::ops::Range<usize> = 1200..13_200;

/// Judges the recording of a steady tone of `hz` that was to play for `ms` at the peak `expected`.
/// `Err` holds the message of the failure. A break judges nothing, whatever else is wrong: the
/// cable makes one when it resyncs, and the product would make the same.
pub fn plays_whole(blocks: &[AudioBlock], expected: f64, hz: f64, ms: f64) -> Result<(), String> {
    let flaws = flaws_of(blocks, expected, hz);
    if !flaws.is_empty() {
        return Err(format!(
            "inconclusive: the recording has {flaws:?}; it cannot tell whether the shack or the \
             cable made this"
        ));
    }
    let samples = samples_of(blocks);
    // A tone below half of its level is found by its own peak.
    let loudest = samples.iter().fold(0f32, |peak, s| peak.max(s.abs()));
    let tone = heard(&samples, expected.min(f64::from(loudest)));
    let level = match tone.get(JUDGED_SECOND).unwrap_or(tone) {
        [] => 0.0,
        judged => peak_of(judged, hz),
    };
    let length = ms_of(tone);
    let mut wrong = Vec::new();
    if (length - ms).abs() > LENGTH_MS {
        wrong.push("the length");
    }
    if !within_1_db(level, expected) {
        wrong.push("the level");
    }
    if wrong.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} of the tone, without a break in the recording: heard {length} ms of {ms} ms, at the \
         peak {level:.4} for {expected:.4}",
        wrong.join(" and ")
    ))
}

/// The blocks of the slice audio that hold these samples, cut as `cuts` says.
pub fn blocks_of(samples: &[f32], cuts: &[usize]) -> Vec<AudioBlock> {
    let mut blocks = Vec::new();
    let mut from = 0;
    for to in cuts.iter().copied().chain([samples.len()]) {
        blocks.push(AudioBlock {
            samples: samples[from..to].to_vec(),
            first_sample_time_ms: 0.0,
            gap_samples: 0,
            new_start: blocks.is_empty(),
        });
        from = to;
    }
    blocks
}

/// The own test of the flaws: a steady tone, also a longer one, has none; a silence inside, a
/// stretch played twice or left out, a gap and a new start each are one.
pub fn the_flaws_of_a_recording_are_found() {
    let hz = 1561.8;
    let level = 0.2;
    let at_12_khz = |ms: usize| -> Vec<f32> {
        let tone = tone_of(hz, ms);
        tone.iter().step_by(4).map(|s| s * level as f32).collect()
    };
    let in_silence = |tone: Vec<f32>| {
        let mut samples = vec![0.0; 12_000];
        samples.extend(tone);
        samples.extend([0.0; 6000]);
        samples
    };
    let steady = in_silence(at_12_khz(3000));
    assert_eq!(
        flaws_of(&blocks_of(&steady, &[]), level, hz),
        Vec::<String>::new()
    );
    let longer = in_silence(at_12_khz(3080));
    assert_eq!(
        flaws_of(&blocks_of(&longer, &[]), level, hz),
        Vec::<String>::new()
    );
    let tone = at_12_khz(3000);
    let middle = 18_000;
    for stretch in [12, 120, 960] {
        let mut twice = tone[..middle].to_vec();
        twice.extend(&tone[middle - stretch..]);
        let flaws = flaws_of(&blocks_of(&in_silence(twice), &[]), level, hz);
        assert_eq!(flaws.len(), 1, "{stretch} twice: {flaws:?}");
        assert!(flaws[0].starts_with("a splice"), "{flaws:?}");
        let mut left_out = tone[..middle].to_vec();
        left_out.extend(&tone[middle + stretch..]);
        let flaws = flaws_of(&blocks_of(&in_silence(left_out), &[]), level, hz);
        assert_eq!(flaws.len(), 1, "{stretch} left out: {flaws:?}");
    }
    let mut holed = tone[..middle].to_vec();
    holed.extend([0.0; 960]);
    holed.extend(&tone[middle..]);
    let flaws = flaws_of(&blocks_of(&in_silence(holed), &[]), level, hz);
    assert!(
        flaws.contains(&"a silence of 80 ms at 2500 ms".to_string()),
        "{flaws:?}"
    );
    let mut blocks = blocks_of(&steady, &[6000, 24_000]);
    blocks[1].gap_samples = 48;
    blocks[2].new_start = true;
    let flaws = flaws_of(&blocks, level, hz);
    assert_eq!(
        flaws,
        ["a gap of 48 samples at 500 ms", "a new start at 2000 ms"]
    );
}

/// Whether the two peaks are within 1 dB.
pub fn within_1_db(peak: f64, expected: f64) -> bool {
    (20.0 * (peak / expected).log10()).abs() < 1.0
}

/// The own test of the measures: 500 ms of a tone in 2 s of silence.
pub fn a_tone_in_silence_is_measured() {
    let tone = tone_of(1500.0, 500);
    let at_12_khz: Vec<f32> = tone.iter().step_by(4).map(|s| s * 0.2).collect();
    let mut samples = vec![0.0; 12_000];
    samples.extend(&at_12_khz);
    samples.extend([0.0; 6000]);
    let heard = heard(&samples, 0.2);
    assert_eq!(heard, at_12_khz);
    assert_eq!(ms_of(heard), 500.0);
    assert!((peak_of(heard, 1500.0) - 0.2).abs() < 0.001);
    assert!(peak_of(heard, 1000.0) < 0.001);
    assert!(within_1_db(0.21, 0.2) && !within_1_db(0.23, 0.2));
}
