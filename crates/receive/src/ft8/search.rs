//! The search for candidates of FT8 signals (Protocol.md 3.5.3; lib/ft8/sync8.f90,
//! get_spectrum_baseline.f90 and baseline.f90).

use std::ops::RangeInclusive;

use super::PERIOD_SAMPLES;
use crate::fft::{Complex, RealFft};
use crate::math::{nuttall_window, power_ratio};
use crate::soft_bits::noise_floor_db;
use crate::waveform::{FT8_SYNC, FT8_SYNC_STARTS};

#[cfg(test)]
mod tests;

/// The samples of a transform, two symbols.
const TRANSFORM: usize = 3840;
const SYMBOL_SAMPLES: usize = TRANSFORM / 2;
/// A bin of the spectra, half the spacing of the tones.
const BIN_HZ: f64 = 12_000.0 / TRANSFORM as f64;
const BINS_PER_TONE: usize = 2;

/// The spectra follow each other by a quarter of a symbol.
const STEP_SAMPLES: usize = SYMBOL_SAMPLES / STEPS_PER_SYMBOL;
const STEPS_PER_SYMBOL: usize = 4;
/// In WSJT-X's single precision, as the starts below: `listed` tells by its rounding.
const STEP_S: f32 = 0.04;
/// The spectra of a period (NHSYM).
const STEPS: usize = PERIOD_SAMPLES / STEP_SAMPLES - 3;
/// The spectrum of the nominal start, counted from 1.
const NOMINAL_STEP: i64 = 12;

/// The lags searched for each frequency: the near ones have a threshold of their own.
const NEAR_LAG: i64 = 13;
const FAR_LAG: i64 = 62;

const SCALE: f32 = 1.0 / 300.0;
const MOST_CANDIDATES: usize = 1000;

/// A place in the audio where a signal may be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    /// The frequency of its lowest tone.
    pub frequency_hz: f64,
    /// Its start less the nominal start.
    pub dt_s: f32,
    /// How far its sync patterns stand out.
    sync: f32,
}

/// The noise of the audio along the frequency, from the last search.
#[derive(Debug, Default)]
pub struct Noise {
    first_bin: usize,
    floor_db: Vec<f64>,
}

impl Noise {
    /// WSJT-X's xbase, the noise power at a frequency.
    pub fn power_at(&self, frequency_hz: f64) -> f64 {
        let bin = (frequency_hz / BIN_HZ).round().max(1.0) as usize;
        let floor_db = bin
            .checked_sub(self.first_bin)
            .and_then(|place| self.floor_db.get(place));
        power_ratio(floor_db.copied().unwrap_or(0.0) - 40.0)
    }
}

/// Searches the audio of a period.
pub struct Search {
    transform: RealFft,
    window: Vec<f32>,
}

impl Search {
    pub fn new() -> Self {
        let window = nuttall_window(TRANSFORM);
        let sum: f32 = window.iter().sum();
        let scale = 2.0 * SYMBOL_SAMPLES as f32 * SCALE / sum;
        Self {
            transform: RealFft::new(TRANSFORM),
            window: window.into_iter().map(|w| w * scale).collect(),
        }
    }

    /// The candidates between two frequencies in the order in which they are tried, those at the
    /// Rx offset first, and the noise.
    pub fn candidates(
        &mut self,
        audio: &[f32],
        range_hz: RangeInclusive<f64>,
        threshold: f32,
        rx_offset_hz: f64,
    ) -> (Vec<Candidate>, Noise) {
        let first = (range_hz.start() / BIN_HZ).round().max(1.0) as usize;
        let last = (range_hz.end() / BIN_HZ).round() as usize;
        let noise = self.noise(audio, first, last);
        let powers = self.powers(audio, first, last);
        let peaks: Vec<[Peak; 2]> = (0..=last - first).map(|bin| powers.peaks(bin)).collect();
        let list = listed(&peaks, first, threshold);
        (ordered(list, threshold, rx_offset_hz), noise)
    }

    fn noise(&mut self, audio: &[f32], first: usize, last: usize) -> Noise {
        let mut sum = vec![0f32; last + 1 - first];
        let mut bins = Vec::new();
        for start in (0..=PERIOD_SAMPLES - TRANSFORM).step_by(SYMBOL_SAMPLES) {
            let part = audio[start..].iter().zip(&self.window);
            self.transform.forward(part.map(|(s, w)| s * w), &mut bins);
            for (sum, bin) in sum.iter_mut().zip(&bins[first..=last]) {
                *sum += bin.power();
            }
        }
        Noise {
            first_bin: first,
            floor_db: noise_floor_db(&sum),
        }
    }

    fn powers(&mut self, audio: &[f32], first: usize, last: usize) -> TonePowers {
        let bins_kept = last + 1 - first + BINS_PER_TONE * (FT8_SYNC.len() - 1);
        let mut tones = vec![0f32; bins_kept * STEPS];
        let mut bins: Vec<Complex> = Vec::new();
        for step in 0..STEPS {
            let start = step * STEP_SAMPLES;
            let symbol = audio[start..start + SYMBOL_SAMPLES].iter();
            self.transform.forward(symbol.map(|s| s * SCALE), &mut bins);
            for (bin, value) in bins[first..first + bins_kept].iter().enumerate() {
                tones[bin * STEPS + step] = value.power();
            }
        }
        let combs = (0..(last + 1 - first) * STEPS)
            .map(|place| {
                (0..FT8_SYNC.len())
                    .map(|tone| tones[place + tone * BINS_PER_TONE * STEPS])
                    .sum()
            })
            .collect();
        TonePowers { tones, combs }
    }
}

/// The powers of the spectra: for each bin its value in each step.
struct TonePowers {
    tones: Vec<f32>,
    /// The sum over the seven tones of a signal at that bin.
    combs: Vec<f32>,
}

/// The best lag of a frequency and how far the sync patterns stand out there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Peak {
    sync: f32,
    lag: i64,
}

impl TonePowers {
    /// The peaks of a bin within the near lags and within all.
    fn peaks(&self, bin: usize) -> [Peak; 2] {
        let syncs: Vec<f32> = (-FAR_LAG..=FAR_LAG)
            .map(|lag| self.sync(bin, lag))
            .collect();
        [NEAR_LAG, FAR_LAG].map(|reach| {
            let mut peak = Peak {
                sync: f32::NEG_INFINITY,
                lag: -reach,
            };
            for lag in -reach..=reach {
                let sync = syncs[(lag + FAR_LAG) as usize];
                if sync > peak.sync {
                    peak = Peak { sync, lag };
                }
            }
            peak
        })
    }

    /// The power of the sync patterns over that of the tones beside them: of all three, or of the
    /// last two.
    fn sync(&self, bin: usize, lag: i64) -> f32 {
        let mut patterns = [(0f32, 0f32); FT8_SYNC_STARTS.len()];
        for (pattern, start) in patterns.iter_mut().zip(FT8_SYNC_STARTS) {
            for (symbol, tone) in FT8_SYNC.into_iter().enumerate() {
                let symbols = (start + symbol) * STEPS_PER_SYMBOL;
                let step = usize::try_from(lag + NOMINAL_STEP - 1 + symbols as i64);
                if let Some(step) = step.ok().filter(|&step| step < STEPS) {
                    pattern.0 += self.tones[(bin + BINS_PER_TONE * tone) * STEPS + step];
                    pattern.1 += self.combs[bin * STEPS + step];
                }
            }
        }
        let [first, second, third] = patterns;
        let late = (second.0 + third.0, second.1 + third.1);
        stands_out(first.0 + late.0, first.1 + late.1).max(stands_out(late.0, late.1))
    }
}

/// The power of the expected tones over the mean of the six others; 0 without any.
fn stands_out(expected: f32, all: f32) -> f32 {
    const OTHERS: f32 = 6.0;
    let others = (all - expected) / OTHERS;
    if others > 0.0 {
        expected / others
    } else {
        0.0
    }
}

/// The peaks above the threshold, each over the level that two fifths of the bins do not reach,
/// the strongest near ones first, and the weaker of two close together without a sync.
fn listed(peaks: &[[Peak; 2]], first_bin: usize, threshold: f32) -> Vec<Candidate> {
    const COMMON_PART: f64 = 0.40;
    const CLOSE_HZ: f64 = 4.0;
    let common = (COMMON_PART * peaks.len() as f64).round() as usize;
    let Some(common) = common.checked_sub(1) else {
        return Vec::new();
    };
    let ordered_by = |reach: usize| {
        let mut order: Vec<usize> = (0..peaks.len()).collect();
        order.sort_by(|&a, &b| peaks[a][reach].sync.total_cmp(&peaks[b][reach].sync));
        order
    };
    let near_order = ordered_by(0);
    let bases = [
        peaks[near_order[common]][0].sync,
        peaks[ordered_by(1)[common]][1].sync,
    ];
    let mut list: Vec<Candidate> = Vec::new();
    for &bin in near_order.iter().rev().take(MOST_CANDIDATES) {
        let candidates = peaks[bin].iter().zip(bases).map(|(peak, base)| Candidate {
            frequency_hz: (first_bin + bin) as f64 * BIN_HZ,
            dt_s: (peak.lag as f32 - 0.5) * STEP_S,
            sync: peak.sync / base,
        });
        let same = peaks[bin][0].lag == peaks[bin][1].lag;
        list.extend(
            candidates
                .take(if same { 1 } else { 2 })
                // Silence has no base, and no sync.
                .filter(|candidate| candidate.sync >= threshold),
        );
    }
    list.truncate(MOST_CANDIDATES);
    for later in 1..list.len() {
        for earlier in 0..later {
            let (a, b) = (list[later], list[earlier]);
            // Of neighbouring steps some lie closer than a step by the rounding of single
            // precision: WSJT-X drops the weaker there, and the order of its messages shows it.
            let close = (a.frequency_hz - b.frequency_hz).abs() < CLOSE_HZ
                && (a.dt_s - b.dt_s).abs() < STEP_S;
            if close {
                let weaker = if a.sync >= b.sync { earlier } else { later };
                list[weaker].sync = 0.0;
            }
        }
    }
    list
}

/// Those at the Rx offset first, in their order, then the others, the strongest first.
fn ordered(list: Vec<Candidate>, threshold: f32, rx_offset_hz: f64) -> Vec<Candidate> {
    const AT_OFFSET_HZ: f64 = 10.0;
    let (mut first, mut others): (Vec<_>, Vec<_>) = list
        .into_iter()
        .filter(|candidate| candidate.sync >= threshold)
        .partition(|candidate| (candidate.frequency_hz - rx_offset_hz).abs() <= AT_OFFSET_HZ);
    others.sort_by(|a, b| b.sync.total_cmp(&a.sync));
    first.append(&mut others);
    first
}
