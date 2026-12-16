//! The audio around one frequency, the exact place of a signal in it and the likelihoods of its
//! bits (Protocol.md 3.5.4 and 3.5.5; lib/ft8/ft8_downsample.f90, sync8d.f90 and ft8b.f90).

use crate::code::{Likelihoods, CODE_BITS};
use crate::fft::{Complex, Fft, RealFft};
use crate::math::cos_turns;
use crate::soft_bits::{bit_powers, scale, strongest, ToneAmplitudes};
use crate::waveform::{
    FT8_DATA_STARTS, FT8_DATA_SYMBOLS, FT8_GRAY, FT8_SYMBOLS, FT8_SYNC, FT8_SYNC_STARTS,
};

/// The samples of a second of a channel.
pub const CHANNEL_RATE: f64 = 200.0;
/// The samples of a channel.
pub const CHANNEL_SAMPLES: usize = 3200;
/// The samples of a symbol in a channel.
pub const SYMBOL_SAMPLES: usize = 32;
/// The samples of the audio for each sample of a channel (NDOWN).
const AUDIO_SAMPLES_PER_SAMPLE: i64 = 60;
/// The place of the nominal start of a signal.
pub const NOMINAL_START: i64 = 100;

const TONES: usize = 8;
const TONE_SPACING_HZ: f64 = 6.25;

/// The audio with the silence after it.
const AUDIO_TRANSFORM: usize = 192_000;
const AUDIO_BIN_HZ: f64 = 12_000.0 / AUDIO_TRANSFORM as f64;

/// The samples of a channel in which a symbol may lie (NP2).
const USED_SAMPLES: usize = 2812;

/// A signal's place and the amplitudes of its symbols.
pub struct Place {
    /// The place of its first sample in the channel, WSJT-X's ibest.
    start: i64,
    /// The frequency of its lowest tone.
    pub frequency_hz: f64,
    /// The amplitudes of the eight tones in each symbol.
    symbols: Vec<ToneAmplitudes<TONES>>,
}

impl Place {
    /// The start less the nominal start.
    pub fn dt_s(&self) -> f64 {
        (self.start - 1 - NOMINAL_START) as f64 / CHANNEL_RATE
    }

    /// The first sample in the audio.
    pub fn first_sample(&self) -> i64 {
        (self.start - 1) * AUDIO_SAMPLES_PER_SAMPLE
    }

    /// The symbols of the sync patterns whose strongest tone is the expected one.
    pub fn hard_sync(&self) -> usize {
        let expected = FT8_SYNC_STARTS
            .into_iter()
            .flat_map(|start| FT8_SYNC.into_iter().zip(&self.symbols[start..]));
        expected
            .filter(|(tone, symbol)| strongest(symbol) == *tone)
            .count()
    }

    /// The power of the tones of a message.
    pub fn power_of(&self, tones: &[usize; FT8_SYMBOLS]) -> f64 {
        let symbols = self.symbols.iter().zip(tones);
        symbols
            .map(|(symbol, &tone)| f64::from(symbol[tone].power()))
            .sum()
    }

    /// The likelihoods of the bits; `squared` takes the powers of the tones for their amplitudes.
    pub fn likelihoods(&self, squared: bool) -> BitLikelihoods {
        let metric = |power: f32| if squared { power } else { power.sqrt() };
        let mut together = [[0f32; CODE_BITS]; 3];
        let mut by_bit = [0f32; CODE_BITS];
        for (part, start) in FT8_DATA_STARTS.into_iter().enumerate() {
            for count in 1..=together.len() {
                for first in (0..FT8_DATA_SYMBOLS).step_by(count) {
                    let group = &self.symbols[start + first..start + first + count];
                    let first_bit = 3 * (part * FT8_DATA_SYMBOLS + first);
                    // The last group of the first part reaches beyond its bits; the second part
                    // overwrites them.
                    let bits = (first_bit..CODE_BITS).zip(bit_powers(group, &FT8_GRAY));
                    for (bit, powers) in bits {
                        let [zero, one] = powers.map(metric);
                        together[count - 1][bit] = one - zero;
                        if count == 1 {
                            let larger = one.max(zero);
                            by_bit[bit] = if larger > 0.0 {
                                (one - zero) / larger
                            } else {
                                0.0
                            };
                        }
                    }
                }
            }
        }
        let largest = std::array::from_fn(|bit| {
            let mut largest = together[0][bit];
            for metrics in &together[1..] {
                if metrics[bit].abs() > largest.abs() {
                    largest = metrics[bit];
                }
            }
            largest
        });
        let [one, two, three] = together;
        let [one, two, three, by_bit, largest] =
            [one, two, three, by_bit, largest].map(|mut metrics: Likelihoods| {
                scale(&mut metrics);
                metrics
            });
        BitLikelihoods {
            one,
            two,
            three,
            by_bit,
            largest,
        }
    }
}

/// The likelihoods of the bits of a signal, reckoned in five ways.
pub struct BitLikelihoods {
    /// Each symbol by itself (llra).
    pub one: Likelihoods,
    /// Two symbols together (llrb).
    pub two: Likelihoods,
    /// Three symbols together (llrc).
    pub three: Likelihoods,
    /// Each symbol by itself, each bit by its own strength (llrd).
    pub by_bit: Likelihoods,
    /// For each bit the clearest of the first three (llre).
    pub largest: Likelihoods,
}

type SyncPatterns = [[Complex; SYMBOL_SAMPLES]; FT8_SYNC.len()];

/// The audio of a period, from which channels are taken.
pub struct Channels {
    audio_transform: RealFft,
    bins: Vec<Complex>,
    channel_transform: Fft,
    symbol_transform: Fft,
    taper: Vec<f32>,
    /// The frequencies tried around a candidate, and the conjugates of the sync patterns there.
    shifted_patterns: Vec<(f64, SyncPatterns)>,
    patterns: SyncPatterns,
}

impl Channels {
    pub fn new() -> Self {
        const TAPERED: usize = 100;
        const SHIFTS: i32 = 5;
        const SHIFT_HZ: f64 = 0.5;
        Self {
            audio_transform: RealFft::new(AUDIO_TRANSFORM),
            bins: Vec::new(),
            channel_transform: Fft::new(CHANNEL_SAMPLES),
            symbol_transform: Fft::new(SYMBOL_SAMPLES),
            taper: (0..=TAPERED)
                .map(|i| (0.5 * (1.0 - cos_turns(i as f64 / (2 * TAPERED) as f64))) as f32)
                .collect(),
            shifted_patterns: (-SHIFTS..=SHIFTS)
                .map(|shift| f64::from(shift) * SHIFT_HZ)
                .map(|shift_hz| (shift_hz, sync_patterns(shift_hz)))
                .collect(),
            patterns: sync_patterns(0.0),
        }
    }

    /// Takes the audio as it stands.
    pub fn load(&mut self, audio: &[f32]) {
        self.audio_transform
            .forward(audio.iter().copied(), &mut self.bins);
    }

    /// The channel at a frequency: that frequency is at 0.
    pub fn channel(&mut self, frequency_hz: f64) -> Vec<Complex> {
        let bin = |frequency_hz: f64| (frequency_hz / AUDIO_BIN_HZ).round() as usize;
        let first = bin((frequency_hz - 1.5 * TONE_SPACING_HZ).max(AUDIO_BIN_HZ));
        let last = bin(frequency_hz + 8.5 * TONE_SPACING_HZ).min(AUDIO_TRANSFORM / 2);
        let mut channel = vec![Complex::ZERO; CHANNEL_SAMPLES];
        let used = &mut channel[..=last - first];
        used.copy_from_slice(&self.bins[first..=last]);
        for (place, &factor) in self.taper.iter().enumerate() {
            used[place] = used[place].scaled(factor);
            let last = used.len() - 1 - place;
            used[last] = used[last].scaled(factor);
        }
        channel.rotate_left(bin(frequency_hz) - first);
        self.channel_transform.backward(&mut channel);
        let scale = 1.0 / ((AUDIO_TRANSFORM * CHANNEL_SAMPLES) as f64).sqrt();
        for sample in &mut channel {
            *sample = sample.scaled(scale as f32);
        }
        channel
    }

    /// The place of the signal nearest to a frequency and a start.
    pub fn place(&mut self, frequency_hz: f64, dt_s: f64) -> Place {
        const FIRST_REACH: i64 = 10;
        const SECOND_REACH: i64 = 4;
        let channel = self.channel(frequency_hz);
        let expected = (dt_s * CHANNEL_RATE).round() as i64 + NOMINAL_START;
        let starts = expected - FIRST_REACH..=expected + FIRST_REACH;
        let start = first_best(starts, 0, |&start| {
            sync_power(&channel, start, &self.patterns)
        });
        let shift_hz = first_best(
            self.shifted_patterns
                .iter()
                .map(|(shift_hz, patterns)| (*shift_hz, patterns)),
            (0.0, &self.patterns),
            |(_, patterns)| sync_power(&channel, start, patterns),
        )
        .0;
        let frequency_hz = frequency_hz + shift_hz;
        let channel = self.channel(frequency_hz);
        let starts = start - SECOND_REACH..=start + SECOND_REACH;
        let start = first_best(starts, start - SECOND_REACH, |&start| {
            sync_power(&channel, start, &self.patterns)
        });
        let symbols = (0..FT8_SYMBOLS)
            .map(|symbol| {
                let first = start + (symbol * SYMBOL_SAMPLES) as i64;
                let samples = symbol_at(&channel, first, USED_SAMPLES);
                self.tones(samples.copied().unwrap_or([Complex::ZERO; SYMBOL_SAMPLES]))
            })
            .collect();
        Place {
            start,
            frequency_hz,
            symbols,
        }
    }

    /// The amplitudes of the eight tones in the samples of a symbol.
    pub fn tones(&mut self, mut samples: [Complex; SYMBOL_SAMPLES]) -> ToneAmplitudes<TONES> {
        self.symbol_transform.forward(&mut samples);
        std::array::from_fn(|tone| samples[tone])
    }
}

/// The item with the largest value above 0, the first of equal ones; without one, `otherwise`.
fn first_best<T>(items: impl Iterator<Item = T>, otherwise: T, value: impl Fn(&T) -> f32) -> T {
    let mut best = otherwise;
    let mut most = 0.0;
    for item in items {
        let value = value(&item);
        if value > most {
            most = value;
            best = item;
        }
    }
    best
}

/// The conjugates of the symbols of the sync pattern, all of them higher by a frequency.
fn sync_patterns(shift_hz: f64) -> SyncPatterns {
    FT8_SYNC.map(|tone| {
        let turns = tone as f64 / SYMBOL_SAMPLES as f64 + shift_hz / CHANNEL_RATE;
        std::array::from_fn(|sample| Complex::from_turns(-turns * sample as f64))
    })
}

/// The samples of a symbol, where they lie wholly among the first `used` ones.
fn symbol_at(channel: &[Complex], first: i64, used: usize) -> Option<&[Complex; SYMBOL_SAMPLES]> {
    let first = usize::try_from(first).ok()?;
    channel[..used]
        .get(first..first + SYMBOL_SAMPLES)?
        .try_into()
        .ok()
}

/// The power of the sync patterns of a signal that begins at a sample.
fn sync_power(channel: &[Complex], start: i64, patterns: &SyncPatterns) -> f32 {
    let mut power = 0.0;
    for (symbol, pattern) in patterns.iter().enumerate() {
        for pattern_start in FT8_SYNC_STARTS {
            let first = start + ((pattern_start + symbol) * SYMBOL_SAMPLES) as i64;
            if let Some(samples) = symbol_at(channel, first, USED_SAMPLES) {
                let products = samples.iter().zip(pattern).map(|(&s, &p)| s * p);
                power += products.fold(Complex::ZERO, |sum, p| sum + p).power();
            }
        }
    }
    power
}
