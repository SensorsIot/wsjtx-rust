//! The AudioEndpoints of the real IC-7300, whether a frequency is free in what is heard on its input,
//! and the tone to play.

use std::f64::consts::TAU;
use std::fmt::{Display, Formatter};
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
/// 10 dB: the local noise at the radio crackles, and at 6 dB a free frequency is taken for a used one.
/// Speech, CW and FT8 that are well readable are over it; what stays below it counts as free.
const OVER_THE_NOISE: f64 = 10.0;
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
