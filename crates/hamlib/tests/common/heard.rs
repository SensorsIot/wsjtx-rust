//! The AudioEndpoints of the real IC-7300, and what is heard on an input AudioEndpoint: a tone, and
//! whether a frequency is free.

use std::f64::consts::TAU;
use std::sync::mpsc::channel;
use std::time::Duration;

use wsjt_rust_radiocontroller::{capture_stream, tx_level, AudioBlock};
use wsjt_rust_settings::{
    AudioDirection, OperatingSystemPcAudio, PcAudioSeam, ReadAudioEndpoint, ReadAudioEndpoints,
    ReadId,
};

/// What Windows calls the sound device of the IC-7300 in the names of its two AudioEndpoints.
const CODEC: &str = "USB Audio CODEC";

const RATE_HZ: f64 = capture_stream::RATE_HZ as f64;
const PER_WINDOW: usize = 120;

/// The id of the radio's one active AudioEndpoint of this direction, as the settings read it of
/// the PC.
#[track_caller]
pub fn codec(direction: AudioDirection) -> String {
    let (sender, readings) = channel();
    let read = ReadId(1);
    OperatingSystemPcAudio::new(sender).read_audio_endpoints(ReadAudioEndpoints { read });
    let reading = readings
        .recv_timeout(Duration::from_secs(30))
        .expect("the AudioEndpoints of the PC");
    codec_of(reading.endpoints, direction).unwrap_or_else(|why| panic!("{why}"))
}

fn codec_of(
    mut there: Vec<ReadAudioEndpoint>,
    direction: AudioDirection,
) -> Result<String, String> {
    there.retain(|e| e.friendly_name.contains(CODEC) && e.direction == direction);
    match &there[..] {
        [codec] => Ok(codec.id.clone()),
        _ => Err(format!(
            "inconclusive: the PC has {} AudioEndpoints {direction:?} of a {CODEC}, not one",
            there.len()
        )),
    }
}

/// The own test of `codec`: the one of its direction, and none where there are none or two.
pub fn the_codec_is_found_by_its_name() {
    let endpoint = |id: &str, name: &str, direction| ReadAudioEndpoint {
        id: id.into(),
        friendly_name: name.into(),
        direction,
        container_id: None,
        usb_parent: None,
    };
    let (input, output) = (AudioDirection::Input, AudioDirection::Output);
    let mut there = vec![
        endpoint("a", "Speakers (Realtek Audio)", output),
        endpoint("b", "Speakers (2- USB Audio CODEC )", output),
        endpoint("c", "Microphone (2- USB Audio CODEC )", input),
    ];
    assert_eq!(codec_of(there.clone(), output), Ok("b".into()));
    assert_eq!(codec_of(there.clone(), input), Ok("c".into()));
    there.push(endpoint("d", "Speakers (USB Audio CODEC)", output));
    for (there, count) in [(there, 2), (Vec::new(), 0)] {
        let why = codec_of(there, output).expect_err("not one");
        assert!(why.starts_with("inconclusive: "), "{why}");
        assert!(why.contains(&format!("has {count} ")), "{why}");
    }
}

// ---------------------------------------------------------------------------------------------
// A free frequency.

/// How long the test listens before it keys.
pub const LISTEN_MS: i64 = 10_000;
/// 50 ms of the slice audio, in which a frequency is told from one 20 Hz away.
const FRAME: usize = 600;
const BIN_HZ: usize = 20;
/// The part of the receive audio whose noise is the measure, inside the radio's SSB filter.
const PASSBAND_HZ: (usize, usize) = (500, 2500);
/// How far to each side of the tone it is to be free.
const SPOT_HZ: f64 = 300.0;
/// 6 dB: noise alone stays below it by far, in the mean of LISTEN_MS and in each FRAME of a spot.
const OVER_THE_NOISE: f64 = 4.0;

/// The power of these samples at `hz`, on a scale of its own.
fn power_at(samples: &[f32], hz: f64) -> f64 {
    let turn = 2.0 * (hz / RATE_HZ * TAU).cos();
    let (mut last, mut before) = (0.0, 0.0);
    for sample in samples {
        let next = f64::from(*sample) + turn * last - before;
        before = last;
        last = next;
    }
    last * last + before * before - turn * last * before
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}

/// Why the frequencies within SPOT_HZ of `hz` are not free in this receive audio; none where they
/// are. They are free when none of them holds more than OVER_THE_NOISE times the median power of
/// all frequencies of the passband, which finds a signal that stays, and when they together hold
/// at no time more than that many times their own median power, which finds one that comes and
/// goes, as speech does. Without receive audio nothing is free. A signal that fills the whole
/// passband evenly and without a pause is not told from noise.
pub fn not_free(samples: &[f32], hz: f64) -> Option<String> {
    let frames: Vec<&[f32]> = samples.chunks_exact(FRAME).collect();
    let bins = (PASSBAND_HZ.0..=PASSBAND_HZ.1).step_by(BIN_HZ);
    let powers: Vec<(f64, Vec<f64>)> = bins
        .map(|bin| {
            let bin = bin as f64;
            (bin, frames.iter().map(|f| power_at(f, bin)).collect())
        })
        .collect();
    let mean = |powers: &[f64]| powers.iter().sum::<f64>() / powers.len().max(1) as f64;
    let noise = median(powers.iter().map(|(_, p)| mean(p)).collect());
    if noise <= 0.0 {
        return Some("no receive audio".into());
    }
    let spot = || powers.iter().filter(|(bin, _)| (bin - hz).abs() <= SPOT_HZ);
    if let Some((bin, p)) = spot().find(|(_, p)| mean(p) > OVER_THE_NOISE * noise) {
        let times = mean(p) / noise;
        return Some(format!("{times:.1} times the noise at {bin} Hz"));
    }
    let at = |frame: usize| spot().map(|(_, p)| p[frame]).sum::<f64>();
    let over_time: Vec<f64> = (0..frames.len()).map(at).collect();
    let usual = median(over_time.clone());
    let loudest = over_time.iter().copied().fold(0.0, f64::max);
    (loudest > OVER_THE_NOISE * usual)
        .then(|| format!("a signal that comes and goes, {:.1} times", loudest / usual))
}

/// The own test of `not_free`: noise is free; a weak carrier, a keyed one and speech-like bursts at
/// the spot are not, nor is silence; a carrier elsewhere in the passband leaves the spot free.
pub fn a_free_frequency_is_told_from_a_used_one() {
    const HZ: f64 = 1561.8;
    let count = LISTEN_MS as usize * 12;
    // Twelve steps of a linear congruential generator make one sample of noise of the power 0.01.
    let mut state = 720_u32;
    let mut uniform = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(state) / f64::from(u32::MAX) - 0.5
    };
    let noise: Vec<f32> = (0..count)
        .map(|_| (0.1 * (0..12).map(|_| uniform()).sum::<f64>()) as f32)
        .collect();
    let with = |add: &dyn Fn(usize, f64) -> f64| -> Vec<f32> {
        let samples = noise.iter().enumerate();
        samples
            .map(|(n, s)| (f64::from(*s) * add(n, 0.0) + add(n, 1.0)) as f32)
            .collect()
    };
    let sine = |n: usize, hz: f64, peak: f64| peak * (n as f64 * hz / RATE_HZ * TAU).sin();
    assert_eq!(not_free(&noise, HZ), None, "noise");
    // 20 dB below the noise of the whole audio.
    let carrier = |hz: f64| move |n: usize, on: f64| (1.0 - on) + on * sine(n, hz, 0.02);
    for hz in [1300.0, HZ, 1840.0] {
        let why = not_free(&with(&carrier(hz)), HZ).expect("a carrier");
        assert!(why.contains("times the noise"), "{hz}: {why}");
    }
    assert_eq!(not_free(&with(&carrier(700.0)), HZ), None, "elsewhere");
    let keyed = |n: usize, on: f64| (1.0 - on) + on * sine(n, HZ, 0.03) * (n / 6000 % 2) as f64;
    assert!(not_free(&with(&keyed), HZ).is_some(), "keyed");
    // The whole audio 9 dB louder for 200 ms of the 10 s.
    let burst = |n: usize, on: f64| {
        let loud = (60_000..62_400).contains(&n);
        (1.0 - on) * if loud { 2.8 } else { 1.0 }
    };
    let why = not_free(&with(&burst), HZ).expect("a burst");
    assert!(why.contains("comes and goes"), "{why}");
    for silent in [vec![0.0; count], Vec::new()] {
        assert_eq!(not_free(&silent, HZ), Some("no receive audio".into()));
    }
}

// ---------------------------------------------------------------------------------------------
// A tone.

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

/// What makes a recording of a steady tone of `hz` at peak `loud` unfit to measure its length by:
/// a gap or a new start of the slice audio, a silence inside the tone, and a splice of the tone.
/// Each is named with where it lies, in ms from the start of the recording. None: the recording
/// holds the tone whole. A stretch left out or played twice in which the tone turns by a whole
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
    let over = |w: &[f32]| w.iter().any(|s| f64::from(s.abs()) > loud / 2.0);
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

/// The blocks of the slice audio that hold these samples, cut as `cuts` says.
fn blocks_of(samples: &[f32], cuts: &[usize]) -> Vec<AudioBlock> {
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
