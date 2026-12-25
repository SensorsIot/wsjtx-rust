//! The AudioEndpoints of the real IC-7300, whether a frequency is free in what is heard on its input,
//! and the tone to play.

use std::f64::consts::TAU;
use std::sync::mpsc::channel;
use std::time::Duration;

use wsjt_rust_radiocontroller::{capture_stream, AudioBlock};
use wsjt_rust_settings::{
    AudioDirection, OperatingSystemPcAudio, PcAudioSeam, ReadAudioEndpoint, ReadAudioEndpoints,
    ReadId,
};

/// What Windows calls the sound device of the IC-7300 in the names of its two AudioEndpoints.
const CODEC: &str = "USB Audio CODEC";

const RATE_HZ: f64 = capture_stream::RATE_HZ as f64;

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
// A tone, and the slice audio.

/// `ms` of a tone at 48 kHz on full scale 1, as a waveform.
pub fn tone_of(hz: f64, ms: usize) -> Vec<f32> {
    let sample = |n| (n as f64 * hz / 48_000.0 * TAU).sin() as f32;
    (0..ms * 48).map(sample).collect()
}

pub fn samples_of(blocks: &[AudioBlock]) -> Vec<f32> {
    blocks.iter().flat_map(|b| b.samples.clone()).collect()
}

pub fn ms_of(samples: &[f32]) -> f64 {
    samples.len() as f64 / RATE_HZ * 1000.0
}
