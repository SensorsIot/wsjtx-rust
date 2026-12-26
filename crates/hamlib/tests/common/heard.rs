//! The AudioEndpoints of the real IC-7300, whether a frequency is free in what is heard on its input,
//! and the tone to play.

use std::f64::consts::TAU;
use std::fmt::{Display, Formatter};
use std::ops::Range;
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
/// A crackle of the atmosphere or of a switch in the house: so many frames in a row over the limit
/// at the most, and so many in LISTEN_MS. Speech and CW hold more.
const CRACKLE_IN_A_ROW: usize = 2;
const CRACKLE_IN_ALL: usize = 4;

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

/// What was heard within SPOT_HZ of a frequency, as the line of the test's output says it.
pub struct Heard {
    /// The frames whose power there is over OVER_THE_NOISE times the usual, the median of all.
    over: usize,
    /// The most of them in a row.
    in_a_row: usize,
    /// The power of the loudest frame, as a multiple of the usual.
    loudest: f64,
    /// Why the frequency is not free; none where it is.
    pub not_free: Option<String>,
}

impl Display for Heard {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let (over, in_a_row, loudest) = (self.over, self.in_a_row, self.loudest);
        write!(
            f,
            "{over} frames over the limit, {in_a_row} in a row, the loudest {loudest:.1} times the \
             usual power: "
        )?;
        match &self.not_free {
            None => f.write_str("free"),
            Some(why) => write!(f, "used, {why}"),
        }
    }
}

/// What this receive audio holds at the frequencies within SPOT_HZ of `hz`. They are free when none
/// of them holds more than OVER_THE_NOISE times the median power of all frequencies of the
/// passband, which finds a signal that stays, and when the frames in which they together hold more
/// than that many times their own median power are no more than a crackle, which finds a signal
/// that comes and goes, as speech does. The frames of a crackle do not count for a signal that
/// stays. Without receive audio nothing is free. A signal that fills the whole passband evenly and
/// without a pause is not told from noise.
pub fn heard_at(samples: &[f32], hz: f64) -> Heard {
    let (frames, _) = samples.as_chunks::<FRAME>();
    let bins = (PASSBAND_HZ.0..=PASSBAND_HZ.1).step_by(BIN_HZ);
    let powers: Vec<(f64, Vec<f64>)> = bins
        .map(|bin| {
            let bin = bin as f64;
            (bin, frames.iter().map(|f| power_at(f, bin)).collect())
        })
        .collect();
    let spot = || powers.iter().filter(|(bin, _)| (bin - hz).abs() <= SPOT_HZ);
    let at = |frame: usize| spot().map(|(_, p)| p[frame]).sum::<f64>();
    let over_time: Vec<f64> = (0..frames.len()).map(at).collect();
    let usual = median(over_time.clone());
    let is_over: Vec<bool> = over_time
        .iter()
        .map(|power| *power > OVER_THE_NOISE * usual)
        .collect();
    let over = is_over.iter().filter(|over| **over).count();
    let runs = is_over.split(|over| !over).map(<[bool]>::len);
    let in_a_row = runs.max().unwrap_or(0);
    let loudest = over_time.iter().copied().fold(0.0, f64::max);
    let loudest = if loudest > 0.0 { loudest / usual } else { 0.0 };
    let crackle = in_a_row <= CRACKLE_IN_A_ROW && over <= CRACKLE_IN_ALL;

    let mean = |powers: &[f64]| {
        let counted = powers.iter().zip(&is_over);
        let counted = counted.filter(|(_, over)| !(crackle && **over));
        let (sum, count) = counted.fold((0.0, 0), |(sum, n), (power, _)| (sum + power, n + 1));
        sum / f64::from(count.max(1))
    };
    let noise = median(powers.iter().map(|(_, p)| mean(p)).collect());
    let stays = || spot().find(|(_, p)| mean(p) > OVER_THE_NOISE * noise);
    let not_free = if noise <= 0.0 {
        Some("no receive audio".into())
    } else if let Some((bin, p)) = stays() {
        let times = mean(p) / noise;
        Some(format!("{times:.1} times the noise at {bin} Hz"))
    } else {
        (!crackle).then(|| format!("a signal that comes and goes, {loudest:.1} times"))
    };
    Heard {
        over,
        in_a_row,
        loudest,
        not_free,
    }
}

/// The frequency of the own tests below.
const HZ: f64 = 1561.8;

/// Noise of LISTEN_MS, of the power 0.01.
pub fn noise() -> Vec<f32> {
    // Twelve steps of a linear congruential generator make one sample.
    let mut state = 720_u32;
    let mut uniform = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(state) / f64::from(u32::MAX) - 0.5
    };
    (0..LISTEN_MS as usize * 12)
        .map(|_| (0.1 * (0..12).map(|_| uniform()).sum::<f64>()) as f32)
        .collect()
}

/// `noise` with a carrier of `peak` at `hz`, on in the samples `on` takes.
fn noise_and_carrier(hz: f64, peak: f64, on: impl Fn(usize) -> bool) -> Vec<f32> {
    let mut samples = noise();
    for (n, sample) in samples.iter_mut().enumerate().filter(|(n, _)| on(*n)) {
        *sample += (peak * (n as f64 * hz / RATE_HZ * TAU).sin()) as f32;
    }
    samples
}

/// `noise` with a weak carrier at `hz`, 20 dB below the noise of the whole audio.
pub fn noise_and_weak_carrier(hz: f64) -> Vec<f32> {
    noise_and_carrier(hz, 0.02, |_| true)
}

/// The samples of `count` frames from the frame `first` on.
fn frames(first: usize, count: usize) -> Range<usize> {
    first * FRAME..(first + count) * FRAME
}

/// `noise`, the whole audio `db` louder in these samples.
fn noise_louder(db: f64, places: &[Range<usize>]) -> Vec<f32> {
    let mut samples = noise();
    for place in places {
        for sample in &mut samples[place.clone()] {
            *sample = (f64::from(*sample) * 10_f64.powf(db / 20.0)) as f32;
        }
    }
    samples
}

/// The own test of `heard_at`: noise is free; a weak carrier, a keyed one and speech-like bursts at
/// the spot are not, nor is silence; a carrier elsewhere in the passband leaves the spot free.
pub fn a_free_frequency_is_told_from_a_used_one() {
    let not_free = |samples: &[f32]| heard_at(samples, HZ).not_free;
    assert_eq!(not_free(&noise()), None, "noise");
    for hz in [1300.0, HZ, 1840.0] {
        let why = not_free(&noise_and_weak_carrier(hz)).expect("a carrier");
        assert!(why.contains("times the noise"), "{hz}: {why}");
    }
    assert_eq!(not_free(&noise_and_weak_carrier(700.0)), None, "elsewhere");
    let keyed = noise_and_carrier(HZ, 0.03, |n| n / 6000 % 2 == 1);
    assert!(not_free(&keyed).is_some(), "keyed");
    let burst = noise_louder(9.0, &[frames(100, 4)]);
    let why = not_free(&burst).expect("a burst of 200 ms");
    assert!(why.contains("comes and goes"), "{why}");
    for silent in [vec![0.0; noise().len()], Vec::new()] {
        assert_eq!(not_free(&silent), Some("no receive audio".into()));
    }
}

/// The own test of `heard_at` at the edge between a crackle, which leaves the frequency free, and a
/// signal that comes and goes.
pub fn a_crackle_is_told_from_a_signal() {
    // 5 ms at the end of a frame, and 10 ms across the end of one.
    let within = |n: usize| (n + 1) * FRAME - 60..(n + 1) * FRAME;
    let across = |n: usize| (n + 1) * FRAME - 60..(n + 1) * FRAME + 60;
    let singles = |count: usize| (1..=count).map(|n| frames(30 * n, 1)).collect::<Vec<_>>();
    for (what, db, places, over, in_a_row, free) in [
        ("within one frame", 20.0, vec![within(100)], 1, 1, true),
        ("across two frames", 20.0, vec![across(100)], 2, 2, true),
        (
            "two crackles",
            20.0,
            vec![across(50), across(100)],
            4,
            2,
            true,
        ),
        (
            "30 dB above the noise",
            30.0,
            vec![frames(100, 1)],
            1,
            1,
            true,
        ),
        ("four single frames", 9.0, singles(4), 4, 1, true),
        ("five single frames", 9.0, singles(5), 5, 1, false),
        ("three in a row", 9.0, vec![frames(100, 3)], 3, 3, false),
    ] {
        let heard = heard_at(&noise_louder(db, &places), HZ);
        assert_eq!((heard.over, heard.in_a_row), (over, in_a_row), "{what}");
        assert_eq!(heard.not_free.is_none(), free, "{what}: {heard}");
    }
    // A crackle at one frequency, so loud that its mean over LISTEN_MS is that of a carrier.
    let rings = noise_and_carrier(HZ, 0.5, |n| frames(100, 1).contains(&n));
    let heard = heard_at(&rings, HZ);
    assert_eq!((heard.over, &heard.not_free), (1, &None), "it rings");
    // A crackle hides no carrier.
    let mut samples = noise_and_weak_carrier(HZ);
    samples[frames(100, 1)].iter_mut().for_each(|s| *s *= 30.0);
    let heard = heard_at(&samples, HZ);
    assert_eq!(heard.over, 1);
    let why = heard.not_free.expect("a carrier beside a crackle");
    assert!(why.contains("times the noise"), "{why}");
}

/// The own test of the line of the test's output.
pub fn what_was_heard_is_told_in_a_line() {
    let mut heard = Heard {
        over: 3,
        in_a_row: 2,
        loudest: 21.46,
        not_free: None,
    };
    let numbers = "3 frames over the limit, 2 in a row, the loudest 21.5 times the usual power: ";
    assert_eq!(heard.to_string(), format!("{numbers}free"));
    heard.not_free = Some("the reason".into());
    assert_eq!(heard.to_string(), format!("{numbers}used, the reason"));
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
