//! The search for candidates of FT4 signals (Protocol.md 3.6.2; lib/ft4/getcandidates4.f90 and
//! ft4_baseline.f90).

use super::{DECODED_SAMPLES, SYMBOL_SAMPLES, TONE_SPACING_HZ};
use crate::fft::RealFft;
use crate::limits::audio_range;
use crate::math::{nuttall_window, power_ratio};
use crate::soft_bits::noise_floor_db;

/// The samples of a transform, four symbols.
const TRANSFORM: usize = 4 * SYMBOL_SAMPLES;
const BIN_HZ: f64 = 12_000.0 / TRANSFORM as f64;
const SPECTRA: usize = (DECODED_SAMPLES - TRANSFORM) / SYMBOL_SAMPLES;

const THRESHOLD: f64 = 1.18;
const MOST_CANDIDATES: usize = 200;

/// A frequency at which a signal may be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    /// The frequency of its lowest tone.
    pub frequency_hz: f64,
    /// The power of the signal over the noise.
    pub over_noise: f64,
}

/// Searches the audio of a period.
pub struct Search {
    transform: RealFft,
    window: Vec<f32>,
}

impl Search {
    pub fn new() -> Self {
        const SCALE: f32 = 1.0 / 300.0;
        Self {
            transform: RealFft::new(TRANSFORM),
            window: nuttall_window(TRANSFORM)
                .into_iter()
                .map(|w| w * SCALE)
                .collect(),
        }
    }

    /// The candidates in the order in which they are tried: those at the Rx offset first, and
    /// from low to high.
    pub fn candidates(&mut self, audio: &[f32], rx_offset_hz: f64) -> Vec<Candidate> {
        const MIDDLE_HZ: f64 = 1.5 * TONE_SPACING_HZ;
        const AT_OFFSET_HZ: f64 = 20.0;
        const LOWEST_HZ: f64 = 200.0;
        const HIGHEST_HZ: f64 = 4910.0;
        const FIRST: usize = (audio_range::LOW_HZ as f64 / BIN_HZ) as usize;
        const LAST: usize = (audio_range::HIGH_HZ as f64 / BIN_HZ) as usize;
        let relative = self.relative_powers(audio, FIRST, LAST);
        let mut list = Vec::new();
        for (place, neighbours) in relative.windows(3).enumerate() {
            let &[before, here, after] = neighbours else {
                continue;
            };
            if here < before || here < after || here < THRESHOLD {
                continue;
            }
            let bend = before - 2.0 * here + after;
            let shift = if bend == 0.0 {
                0.0
            } else {
                0.5 * (before - after) / bend
            };
            let frequency_hz = ((FIRST + 1 + place) as f64 + shift) * BIN_HZ - MIDDLE_HZ;
            if (LOWEST_HZ..=HIGHEST_HZ).contains(&frequency_hz) {
                list.push(Candidate {
                    frequency_hz,
                    over_noise: here - 0.25 * (before - after) * shift - 1.0,
                });
            }
        }
        list.truncate(MOST_CANDIDATES);
        let (mut first, mut others): (Vec<_>, Vec<_>) = list
            .into_iter()
            .partition(|c: &Candidate| (c.frequency_hz - rx_offset_hz).abs() <= AT_OFFSET_HZ);
        first.append(&mut others);
        first
    }

    /// The smoothed mean spectrum over its noise, from bin `first` to bin `last`.
    fn relative_powers(&mut self, audio: &[f32], first: usize, last: usize) -> Vec<f64> {
        const SMOOTHED: usize = 7;
        let mut mean = vec![0f32; TRANSFORM / 2 + 1];
        let mut bins = Vec::new();
        for spectrum in 0..SPECTRA {
            let part = audio[spectrum * SYMBOL_SAMPLES..].iter().zip(&self.window);
            self.transform.forward(part.map(|(s, w)| s * w), &mut bins);
            for (mean, bin) in mean.iter_mut().zip(&bins) {
                *mean += bin.power() / SPECTRA as f32;
            }
        }
        let floor_db = noise_floor_db(&mean[first..=last]);
        (first..=last)
            .zip(floor_db)
            .map(|(bin, floor_db)| {
                let around = &mean[bin - SMOOTHED..=bin + SMOOTHED];
                let power = around.iter().map(|&p| f64::from(p)).sum::<f64>() / around.len() as f64;
                power / power_ratio(floor_db)
            })
            .collect()
    }
}
