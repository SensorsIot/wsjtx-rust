//! The audio around one frequency, the exact place of a signal in it and the likelihoods of its
//! bits (Protocol.md 3.6.3 and 3.6.4; lib/ft4/ft4_downsample.f90, sync4d.f90 and
//! get_ft4_bitmetrics.f90).

use std::ops::RangeInclusive;

use super::DECODED_SAMPLES;
use crate::code::{Likelihoods, CODE_BITS};
use crate::fft::{Complex, Fft, RealFft};
use crate::math::cos_turns;
use crate::soft_bits::{bit_powers, scale, strongest, ToneAmplitudes};
use crate::waveform::{FT4_GRAY, FT4_SYMBOLS, FT4_SYNC, FT4_SYNC_STARTS};

/// The samples of the audio for each sample of a channel (NDOWN).
const AUDIO_SAMPLES_PER_SAMPLE: usize = 18;
/// The samples of a channel.
const CHANNEL_SAMPLES: usize = DECODED_SAMPLES / AUDIO_SAMPLES_PER_SAMPLE;
const CHANNEL_RATE: f64 = 12_000.0 / AUDIO_SAMPLES_PER_SAMPLE as f64;
const AUDIO_BIN_HZ: f64 = 12_000.0 / DECODED_SAMPLES as f64;
/// The samples of a symbol in a channel.
const SYMBOL_SAMPLES: usize = 32;

const TONES: usize = 4;
/// The bits of all symbols, the sync patterns among them.
const SYMBOL_BITS: usize = 2 * FT4_SYMBOLS;

/// The sync is reckoned from every second sample.
const SYNC_STEP: usize = 2;
const SYNC_SAMPLES: usize = FT4_SYNC[0].len() * SYMBOL_SAMPLES / SYNC_STEP;
/// The frequency shifts tried, in Hz.
const FARTHEST_SHIFT: i64 = 16;

/// Where a signal may lie in a channel and how well its sync patterns fit there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// The first sample of its first sync pattern.
    pub start: i64,
    /// Its frequency above that of the channel.
    pub shift_hz: i64,
    /// The sync power.
    pub sync: f32,
}

type SyncPatterns = [[Complex; SYNC_SAMPLES]; FT4_SYNC.len()];

/// The audio of a period, from which channels are taken.
pub struct Channels {
    audio_transform: RealFft,
    bins: Vec<Complex>,
    channel_transform: Fft,
    symbol_transform: Fft,
    /// The weight of each bin of a channel.
    window: Vec<f32>,
    /// The conjugates of the sync patterns for each frequency shift.
    patterns: Vec<SyncPatterns>,
}

impl Channels {
    pub fn new() -> Self {
        Self {
            audio_transform: RealFft::new(DECODED_SAMPLES),
            bins: Vec::new(),
            channel_transform: Fft::new(CHANNEL_SAMPLES),
            symbol_transform: Fft::new(SYMBOL_SAMPLES),
            window: window(),
            patterns: (-FARTHEST_SHIFT..=FARTHEST_SHIFT)
                .map(sync_patterns)
                .collect(),
        }
    }

    /// Takes the audio as it stands.
    pub fn load(&mut self, audio: &[f32]) {
        self.audio_transform
            .forward(audio.iter().copied(), &mut self.bins);
    }

    /// The channel at a frequency, which is at 0; its samples have the mean power 1.
    pub fn channel(&mut self, frequency_hz: f64) -> Vec<Complex> {
        let middle = (frequency_hz / AUDIO_BIN_HZ).round() as i64;
        let mut channel: Vec<Complex> = (0..CHANNEL_SAMPLES as i64)
            .zip(&self.window)
            .map(|(place, &weight)| {
                let offset = if place > CHANNEL_SAMPLES as i64 / 2 {
                    place - CHANNEL_SAMPLES as i64
                } else {
                    place
                };
                let bin = usize::try_from(middle + offset).ok();
                let bin = bin.and_then(|bin| self.bins.get(bin));
                bin.map_or(Complex::ZERO, |bin| bin.scaled(weight))
            })
            .collect();
        self.channel_transform.backward(&mut channel);
        let power: f32 = channel.iter().map(|sample| sample.power()).sum();
        if power > 0.0 {
            let scale = (CHANNEL_SAMPLES as f32 / power).sqrt();
            for sample in &mut channel {
                *sample = sample.scaled(scale);
            }
        }
        channel
    }

    /// The best fit of the sync patterns among some starts, first in wide steps, then in narrow
    /// ones around the best.
    pub fn fit(&self, channel: &[Complex], starts: RangeInclusive<i64>) -> Fit {
        const WIDE_SHIFT: i64 = 12;
        const WIDE_SHIFT_STEP: usize = 3;
        const WIDE_START_STEP: usize = 4;
        const NARROW_SHIFT: i64 = 4;
        const NARROW_START: i64 = 5;
        let coarse = self.best(
            channel,
            (-WIDE_SHIFT..=WIDE_SHIFT).step_by(WIDE_SHIFT_STEP),
            starts.step_by(WIDE_START_STEP),
        );
        self.best(
            channel,
            coarse.shift_hz - NARROW_SHIFT..=coarse.shift_hz + NARROW_SHIFT,
            coarse.start - NARROW_START..=coarse.start + NARROW_START,
        )
    }

    fn best(
        &self,
        channel: &[Complex],
        shifts: impl Iterator<Item = i64>,
        starts: impl Iterator<Item = i64> + Clone,
    ) -> Fit {
        let mut best = Fit {
            start: -1,
            shift_hz: 0,
            sync: f32::NEG_INFINITY,
        };
        for shift_hz in shifts {
            let patterns = &self.patterns[(shift_hz + FARTHEST_SHIFT) as usize];
            for start in starts.clone() {
                let sync = sync_power(channel, start, patterns);
                if sync > best.sync {
                    best = Fit {
                        start,
                        shift_hz,
                        sync,
                    };
                }
            }
        }
        best
    }

    /// The likelihoods of the bits of a signal that begins at a sample; None where its sync
    /// patterns are not those of FT4.
    pub fn likelihoods(&mut self, channel: &[Complex], start: i64) -> Option<BitLikelihoods> {
        let symbols = self.symbols(channel, start);
        has_sync_tones(&symbols).then_some(())?;
        let [mut one, mut two, mut four] = [1, 2, 4].map(|count| metrics(&symbols, count));
        // The groups do not reach the last symbols.
        two[SYMBOL_BITS - 2..].copy_from_slice(&one[SYMBOL_BITS - 2..]);
        four[SYMBOL_BITS - 6..].copy_from_slice(&two[SYMBOL_BITS - 6..]);
        for metrics in [&mut one, &mut two, &mut four] {
            scale(metrics);
        }
        has_sync_bits(&one).then(|| BitLikelihoods {
            one: data_bits(&one),
            two: data_bits(&two),
            four: data_bits(&four),
        })
    }

    fn symbols(&mut self, channel: &[Complex], start: i64) -> Vec<ToneAmplitudes<TONES>> {
        const SIGNAL: i64 = (FT4_SYMBOLS * SYMBOL_SAMPLES) as i64;
        // Where a signal begins before the audio, WSJT-X leaves out as much at its end.
        let end = SIGNAL + start.min(0);
        (0..FT4_SYMBOLS)
            .map(|symbol| {
                let mut samples: [Complex; SYMBOL_SAMPLES] = std::array::from_fn(|place| {
                    let place = (symbol * SYMBOL_SAMPLES + place) as i64;
                    let sample = usize::try_from(start + place).ok();
                    let sample = sample.filter(|_| place < end);
                    let sample = sample.and_then(|sample| channel.get(sample));
                    sample.copied().unwrap_or(Complex::ZERO)
                });
                self.symbol_transform.forward(&mut samples);
                std::array::from_fn(|tone| samples[tone])
            })
            .collect()
    }
}

/// The likelihoods of the bits of a signal, reckoned in three ways.
pub struct BitLikelihoods {
    /// Each symbol by itself (llra).
    pub one: Likelihoods,
    /// Two symbols together (llrb).
    pub two: Likelihoods,
    /// Four symbols together (llrc).
    pub four: Likelihoods,
}

/// From a tone spacing below the lowest tone to half a spacing above the highest, with a soft edge
/// of half a spacing inside.
fn window() -> Vec<f32> {
    const SPACING: usize = 126;
    const EDGE: usize = SPACING / 2;
    const FLAT: usize = TONES * SPACING;
    let edge = |m: usize| (0.5 * (1.0 + cos_turns(m as f64 / (2 * EDGE) as f64))) as f32;
    let mut window: Vec<f32> = (0..EDGE)
        .rev()
        .map(edge)
        .chain(std::iter::repeat(1.0).take(FLAT))
        .chain((0..EDGE).map(edge))
        .collect();
    window.resize(CHANNEL_SAMPLES, 0.0);
    window.rotate_left(SPACING);
    window
}

/// The conjugates of the sync patterns, all of them higher by a frequency.
fn sync_patterns(shift_hz: i64) -> SyncPatterns {
    const SYMBOL_POINTS: usize = SYMBOL_SAMPLES / SYNC_STEP;
    let shift = shift_hz as f64 * SYNC_STEP as f64 / CHANNEL_RATE;
    FT4_SYNC.map(|tones| {
        std::array::from_fn(|point| {
            // The tones have whole turns in each symbol.
            let tone = tones[point / SYMBOL_POINTS] as f64;
            let turns = tone * (point % SYMBOL_POINTS) as f64 / SYMBOL_POINTS as f64;
            Complex::from_turns(-turns - shift * (point + 1) as f64)
        })
    })
}

/// The sync power of a signal that begins at a sample. The first and the last pattern may lie
/// partly outside the channel.
fn sync_power(channel: &[Complex], start: i64, patterns: &SyncPatterns) -> f32 {
    const FEWEST: usize = 16;
    let mut power = 0.0;
    for (pattern, symbol) in patterns.iter().zip(FT4_SYNC_STARTS) {
        let first = start + (symbol * SYMBOL_SAMPLES) as i64;
        let (samples, pattern) = match usize::try_from(first) {
            Ok(first) => {
                let inside = channel.len().saturating_sub(first) / SYNC_STEP;
                if inside <= FEWEST {
                    continue;
                }
                (&channel[first..], &pattern[..inside.min(SYNC_SAMPLES)])
            }
            Err(_) => {
                let last = (first + (SYNC_SAMPLES * SYNC_STEP) as i64 - 1) / SYNC_STEP as i64;
                let last = last.max(0) as usize;
                if last <= FEWEST {
                    continue;
                }
                (channel, &pattern[SYNC_SAMPLES - 1 - last..])
            }
        };
        let products = samples.iter().step_by(SYNC_STEP).zip(pattern);
        let sum = products.fold(Complex::ZERO, |sum, (&s, &p)| sum + s * p);
        power += sum.abs() / SYNC_SAMPLES as f32;
    }
    power
}

fn has_sync_tones(symbols: &[ToneAmplitudes<TONES>]) -> bool {
    const FEWEST: usize = 8;
    let expected = FT4_SYNC_STARTS
        .into_iter()
        .zip(FT4_SYNC)
        .flat_map(|(start, pattern)| pattern.into_iter().zip(&symbols[start..]));
    let right = expected.filter(|(tone, symbol)| strongest(symbol) == *tone);
    right.count() >= FEWEST
}

/// The metric of each bit, from groups of `count` symbols; 0 for the symbols after the last
/// group.
fn metrics(symbols: &[ToneAmplitudes<TONES>], count: usize) -> [f32; SYMBOL_BITS] {
    let mut metrics = [0.0; SYMBOL_BITS];
    let groups = symbols.chunks_exact(count);
    for (group, metrics) in groups.zip(metrics.chunks_mut(2 * count)) {
        for (metric, [zero, one]) in metrics.iter_mut().zip(bit_powers(group, &FT4_GRAY)) {
            *metric = one.sqrt() - zero.sqrt();
        }
    }
    metrics
}

/// Whether the hard decisions of the sync patterns are right in most bits.
fn has_sync_bits(metrics: &[f32; SYMBOL_BITS]) -> bool {
    const FEWEST: usize = 20;
    let expected = FT4_SYNC_STARTS.into_iter().zip(FT4_SYNC);
    let right = expected.flat_map(|(start, pattern)| {
        pattern.into_iter().enumerate().map(move |(place, tone)| {
            // The map from the bits to the tones is its own inverse.
            let value = FT4_GRAY[tone];
            let first = 2 * (start + place);
            usize::from((metrics[first] >= 0.0) == (value >> 1 == 1))
                + usize::from((metrics[first + 1] >= 0.0) == (value & 1 == 1))
        })
    });
    right.sum::<usize>() >= FEWEST
}

/// The bits between the sync patterns.
fn data_bits(metrics: &[f32; SYMBOL_BITS]) -> Likelihoods {
    const PARTS: usize = FT4_SYNC.len() - 1;
    const PART_BITS: usize = CODE_BITS / PARTS;
    std::array::from_fn(|bit| {
        let sync = FT4_SYNC_STARTS[bit / PART_BITS] + FT4_SYNC[0].len();
        metrics[2 * sync + bit % PART_BITS]
    })
}

/// The start of a signal in seconds after the period start, by WSJT-X's rounded sample rate.
pub fn start_s(start: i64) -> f64 {
    const ROUNDED_RATE: f64 = 666.67;
    start as f64 / ROUNDED_RATE
}
