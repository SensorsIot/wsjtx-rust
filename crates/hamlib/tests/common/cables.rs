//! The virtual audio cables of the PC, and what is heard on them.

use std::f64::consts::TAU;
use std::sync::mpsc::channel;
use std::time::Duration;

use wstx_radiocontroller::{capture_stream, tx_level, AudioBlock};
use wstx_settings::{
    AudioDirection, OperatingSystemPcAudio, PcAudioSeam, ReadAudioEndpoints, ReadId,
};

/// The cable from the product to the test: its output AudioEndpoint, and the end to hear it at.
pub const HIFI_IN: &str = "Hi-Fi Cable Input (VB-Audio Hi-Fi Cable)";
pub const HIFI_OUT: &str = "Hi-Fi Cable Output (VB-Audio Hi-Fi Cable)";
/// Where the product hears the FT-8 Band Simulator, which plays to the cable's other end.
pub const CABLE_OUT: &str = "CABLE Output (VB-Audio Virtual Cable)";

const RATE_HZ: f64 = capture_stream::RATE_HZ as f64;
const PER_WINDOW: usize = 120;

/// The id of the active AudioEndpoint of this name, as the settings read it of the PC.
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
    assert_eq!(found.len(), 1, "one {direction:?} {name}");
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
