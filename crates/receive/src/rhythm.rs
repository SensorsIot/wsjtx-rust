//! The rhythm of the transmissions in a period's audio ('CL-043-04').
//!
//! A transmission is found by its likelihood: each place in time and frequency at which the tones
//! of a whole sync pattern stand out is taken for that pattern of a transmission, and every
//! symbol of the transmission that lies in the audio, also of one cut off, then speaks for or
//! against it. The most likely transmission gives the rhythm. It starts at a DT from levelDTS,
//! and the period start is reckoned from the middle of them.

use crate::fft::{Complex, RealFft};
use crate::limits::audio_range;
use crate::math::{ln, parabola_top};
use crate::neighbours::OperatingMode;
use crate::shack_clock::{nominal_start_ms, SAMPLES_PER_MS};
use crate::waveform::{
    FT4_SYMBOLS, FT4_SYNC, FT4_SYNC_STARTS, FT8_SYMBOLS, FT8_SYNC, FT8_SYNC_STARTS,
};

#[cfg(test)]
mod tests;

/// The middle of the DTs at which the transmissions start, DecodeQuality::levelDTS.
const MIDDLE_DT_MS: i64 = 50;
/// The spectra of each symbol length.
const STEPS: usize = 8;
/// The bins of each tone spacing.
const BINS: usize = 2;
/// The least mean power of the tones of a sync pattern, the noise being 1.
const LEAST_SYNC_POWER: f32 = 3.0;
/// The share of their full likelihood the tones of the sync patterns reach at least.
const LEAST_SYNC_SHARE: f32 = 0.6;
/// The least logarithm of a transmission's likelihood against noise alone.
const LEAST_LIKELIHOOD: f64 = 40.0;

/// How the transmissions of an OperatingMode are made.
struct Signal {
    symbol_samples: usize,
    symbols: usize,
    tones: usize,
    /// The first symbol and the tones of each sync pattern.
    sync: Vec<(usize, &'static [usize])>,
    /// The symbols next to a transmission that are quiet before another may be there: the last
    /// and the number of them.
    quiet: (usize, usize),
}

impl Signal {
    fn new(mode: OperatingMode) -> Self {
        match mode {
            OperatingMode::Ft8 => Self {
                symbol_samples: 1920,
                symbols: FT8_SYMBOLS,
                tones: 8,
                sync: FT8_SYNC_STARTS
                    .into_iter()
                    .map(|start| (start, &FT8_SYNC[..]))
                    .collect(),
                quiet: (2, 7),
            },
            OperatingMode::Ft4 => Self {
                symbol_samples: 576,
                symbols: FT4_SYMBOLS,
                tones: 4,
                sync: FT4_SYNC_STARTS
                    .into_iter()
                    .zip(&FT4_SYNC)
                    .map(|(start, pattern)| (start, &pattern[..]))
                    .collect(),
                quiet: (3, 15),
            },
        }
    }

    /// The tone of a symbol that a sync pattern sets.
    fn sync_tone(&self, symbol: usize) -> Option<usize> {
        self.sync
            .iter()
            .find_map(|&(start, pattern)| pattern.get(symbol.checked_sub(start)?).copied())
    }
}

/// The rhythm's period start in the audio of a period: the ms from its first sample, as if this
/// were at the period start; none where no transmission is found.
pub fn period_start_ms(audio: &[i16], mode: OperatingMode) -> Option<i64> {
    let signal = Signal::new(mode);
    let spectra = Spectra::new(audio, &signal);
    let found = spectra.likeliest(&signal)?;
    let start_ms = found / SAMPLES_PER_MS as f64;
    Some(start_ms.round() as i64 - nominal_start_ms(mode) - MIDDLE_DT_MS)
}

/// The powers in the audio at each step of time and frequency, the noise being 1.
struct Spectra {
    powers: Vec<f32>,
    /// The bins of a spectrum.
    width: usize,
    /// Whether there is audio at each step.
    known: Vec<bool>,
    step_samples: usize,
}

/// A transmission in steps of time and frequency.
#[derive(Clone, Copy)]
struct Place {
    /// The step at which its first symbol starts, which may lie before the audio.
    start: i64,
    /// The bin of its lowest tone.
    bin: usize,
}

impl Spectra {
    fn new(audio: &[i16], signal: &Signal) -> Self {
        let symbol = signal.symbol_samples;
        let step_samples = symbol / STEPS;
        let spacing_hz = 12_000.0 / symbol as f64;
        let bin_of = |hz: i64| (hz as f64 / spacing_hz * BINS as f64) as usize;
        let bins =
            bin_of(audio_range::LOW_HZ)..bin_of(audio_range::HIGH_HZ) + BINS * signal.tones + 1;
        let mut transform = RealFft::new(BINS * symbol);
        let mut spectrum: Vec<Complex> = Vec::new();
        let mut powers = Vec::new();
        let mut known = Vec::new();
        for window in audio.windows(symbol).step_by(step_samples) {
            // A place without a sample is 0, as no sample of a radio stays for a whole symbol.
            let heard = window.iter().any(|&s| s != 0);
            known.push(heard);
            if heard {
                transform.forward(window.iter().map(|&s| f32::from(s)), &mut spectrum);
                powers.extend(spectrum[bins.clone()].iter().map(|bin| bin.power()));
            } else {
                powers.extend(bins.clone().map(|_| 0.0));
            }
        }
        let mut spectra = Self {
            powers,
            width: bins.len(),
            known,
            step_samples,
        };
        spectra.scale_to_noise(symbol);
        spectra
    }

    /// Makes the noise 1 in each part of the audio's range, taking the weakest fifth of the
    /// powers there for noise.
    fn scale_to_noise(&mut self, symbol_samples: usize) {
        const PART_HZ: usize = 300;
        const EVERY: usize = 5;
        // The fifth of the powers of noise lies this far up its mean power: -ln(0.8).
        const FIFTH_OF_NOISE: f32 = 0.223;
        // The rounding of the samples makes a noise of a twelfth.
        let rounding = symbol_samples as f32 / 12.0;
        let part = PART_HZ * BINS * symbol_samples / 12_000;
        let heard: Vec<usize> = (0..self.known.len()).filter(|&t| self.known[t]).collect();
        if heard.is_empty() {
            return;
        }
        for first in (0..self.width).step_by(part) {
            let bins = first..(first + part).min(self.width);
            let mut sampled: Vec<f32> = heard
                .iter()
                .step_by(EVERY)
                .flat_map(|&t| &self.powers[t * self.width..][bins.clone()])
                .copied()
                .collect();
            let fifth = sampled.len() / 5;
            let low = *sampled.select_nth_unstable_by(fifth, f32::total_cmp).1;
            let scale = 1.0 / (low / FIFTH_OF_NOISE).max(rounding);
            for spectrum in self.powers.chunks_exact_mut(self.width) {
                for power in &mut spectrum[bins.clone()] {
                    *power *= scale;
                }
            }
        }
    }

    /// The powers of the tones of a symbol, none outside the audio.
    fn tones(&self, place: Place, symbol: i64, tones: usize) -> Option<impl Fn(usize) -> f32 + '_> {
        let step = usize::try_from(place.start + symbol * STEPS as i64).ok()?;
        if !self.known.get(step).copied().unwrap_or(false) {
            return None;
        }
        let spectrum = &self.powers[step * self.width..][place.bin..place.bin + BINS * tones];
        Some(move |tone: usize| spectrum[BINS * tone])
    }

    /// The sample at which the first symbol of the most likely transmission starts.
    fn likeliest(&self, signal: &Signal) -> Option<f64> {
        let mut likeliest: Option<(f64, Place)> = None;
        for &(first, pattern) in &signal.sync {
            for step in 0..self.known.len() as i64 {
                for bin in 0..self.width - BINS * signal.tones + 1 {
                    if !self.shows(Place { start: step, bin }, pattern, signal.tones) {
                        continue;
                    }
                    let start = step - (first * STEPS) as i64;
                    let place = Place { start, bin };
                    let likelihood = self.likelihood(place, signal);
                    if likelihood > likeliest.map_or(LEAST_LIKELIHOOD, |(most, _)| most) {
                        likeliest = Some((likelihood, place));
                    }
                }
            }
        }
        likeliest.map(|(_, place)| self.refined_start(place, signal))
    }

    /// Whether the tones of a whole sync pattern stand out at a place.
    fn shows(&self, place: Place, pattern: &[usize], tones: usize) -> bool {
        let mut sum = 0.0;
        for (symbol, &tone) in pattern.iter().enumerate() {
            match self.tones(place, symbol as i64, tones) {
                Some(power) => sum += power(tone),
                None => return false,
            }
        }
        sum >= LEAST_SYNC_POWER * pattern.len() as f32
    }

    /// The logarithm of the likelihood of a transmission against noise alone; minus infinity for
    /// one that its sync patterns or the audio next to it speak against.
    fn likelihood(&self, place: Place, signal: &Signal) -> f64 {
        let values = ln(signal.tones as f64) as f32;
        let strongest =
            |power: &dyn Fn(usize) -> f32| (0..signal.tones).map(power).fold(0.0, f32::max);
        let mut sync_power = 0.0;
        let mut sync_symbols = 0.0;
        let mut sync_likelihood = 0.0;
        for &(first, pattern) in &signal.sync {
            for (symbol, &tone) in pattern.iter().enumerate() {
                if let Some(power) = self.tones(place, (first + symbol) as i64, signal.tones) {
                    let power_of_tone = power(tone);
                    // One symbol speaks against it by no more than it can speak for it.
                    let behind = strongest(&power) - power_of_tone;
                    sync_likelihood += values - behind.min(2.0 * values);
                    sync_power += power_of_tone;
                    sync_symbols += 1.0;
                }
            }
        }
        if sync_likelihood < LEAST_SYNC_SHARE * values * sync_symbols {
            return f64::NEG_INFINITY;
        }
        let energy = f64::from(sync_power / sync_symbols - 1.0).max(1.0);
        let of_symbol = |symbol: i64, tone: Option<usize>| {
            let power = self.tones(place, symbol, signal.tones)?;
            let (power, choice) = match tone {
                Some(tone) => (power(tone), 0.0),
                None => (strongest(&power), f64::from(values)),
            };
            Some(ln_bessel(2.0 * (energy * f64::from(power)).sqrt()) - energy - choice)
        };
        let (nearest, number) = signal.quiet;
        let beside = |distance: usize, after: bool| {
            let distance = (nearest + distance) as i64;
            if after {
                signal.symbols as i64 - 1 + distance
            } else {
                -distance
            }
        };
        for after in [false, true] {
            let next_to = (0..number).filter_map(|n| of_symbol(beside(n, after), None));
            if next_to.sum::<f64>() > 0.0 {
                return f64::NEG_INFINITY;
            }
        }
        (0..signal.symbols)
            .filter_map(|symbol| of_symbol(symbol as i64, signal.sync_tone(symbol)))
            .sum()
    }

    /// The start of a transmission between the steps of time, by the power of its sync patterns.
    fn refined_start(&self, place: Place, signal: &Signal) -> f64 {
        let sync_power = |shift: i64| {
            let place = Place {
                start: place.start + shift,
                ..place
            };
            let of_patterns = signal.sync.iter().flat_map(|&(first, pattern)| {
                pattern.iter().enumerate().filter_map(move |(n, &tone)| {
                    Some(self.tones(place, (first + n) as i64, signal.tones)?(tone))
                })
            });
            let powers: Vec<f32> = of_patterns.collect();
            f64::from(powers.iter().sum::<f32>()) / powers.len().max(1) as f64
        };
        let reach = STEPS as i64 / 2;
        let best = (-reach..=reach)
            .max_by(|&a, &b| sync_power(a).total_cmp(&sync_power(b)))
            .unwrap_or_default();
        let between = parabola_top(sync_power(best - 1), sync_power(best), sync_power(best + 1));
        (place.start as f64 + best as f64 + between.clamp(-0.5, 0.5)) * self.step_samples as f64
    }
}

/// The logarithm of the modified Bessel function of order 0, near enough to weigh by.
fn ln_bessel(x: f64) -> f64 {
    if x < 1.5 {
        x * x / 4.0
    } else {
        x - ln(std::f64::consts::TAU * x) / 2.0
    }
}
