//! The signal of a message (Protocol.md 2.5 to 2.7) and its subtraction from the audio (3.5.9 and
//! 3.6.7).

use crate::code::{Codeword, CODE_BITS};
use crate::fft::Complex;
use crate::math::{cos_turns, erf, sin_cos_turns};

#[cfg(test)]
mod tests;

/// The symbols of an FT8 transmission.
pub const FT8_SYMBOLS: usize = 79;
/// The symbols of an FT4 transmission without its two ramps.
pub const FT4_SYMBOLS: usize = 103;

/// The tones of each of the three FT8 sync patterns.
pub const FT8_SYNC: [usize; 7] = [3, 1, 4, 0, 6, 5, 2];
/// The first symbols of the FT8 sync patterns.
pub const FT8_SYNC_STARTS: [usize; 3] = [0, 36, 72];
/// The tones of the four FT4 sync patterns.
pub const FT4_SYNC: [[usize; 4]; 4] = [[0, 1, 3, 2], [1, 0, 2, 3], [2, 3, 1, 0], [3, 2, 0, 1]];
/// The first symbols of the FT4 sync patterns.
pub const FT4_SYNC_STARTS: [usize; 4] = [0, 33, 66, 99];

/// The tone of each value of three code bits.
pub const FT8_GRAY: [usize; 8] = [0, 1, 3, 2, 5, 6, 4, 7];
/// The tone of each value of two code bits.
pub const FT4_GRAY: [usize; 4] = [0, 1, 3, 2];

/// The first symbols of the data parts of an FT8 transmission.
pub const FT8_DATA_STARTS: [usize; 2] = [7, 43];
/// The symbols of each FT8 data part.
pub const FT8_DATA_SYMBOLS: usize = 29;

/// The tones of an FT8 transmission.
pub fn ft8_tones(codeword: &Codeword) -> [usize; FT8_SYMBOLS] {
    let mut tones = [0; FT8_SYMBOLS];
    for start in FT8_SYNC_STARTS {
        tones[start..start + FT8_SYNC.len()].copy_from_slice(&FT8_SYNC);
    }
    for (symbol, bits) in codeword.chunks_exact(3).enumerate() {
        let part = symbol / FT8_DATA_SYMBOLS;
        let place = FT8_DATA_STARTS[part] + symbol % FT8_DATA_SYMBOLS;
        tones[place] = FT8_GRAY[value_of(bits)];
    }
    tones
}

/// The tones of an FT4 transmission without its two ramps.
pub fn ft4_tones(codeword: &Codeword) -> [usize; FT4_SYMBOLS] {
    const DATA_SYMBOLS: usize = CODE_BITS / 2 / 3;
    let mut tones = [0; FT4_SYMBOLS];
    for (start, pattern) in FT4_SYNC_STARTS.into_iter().zip(FT4_SYNC) {
        tones[start..start + pattern.len()].copy_from_slice(&pattern);
    }
    for (symbol, bits) in codeword.chunks_exact(2).enumerate() {
        let start = FT4_SYNC_STARTS[symbol / DATA_SYMBOLS] + FT4_SYNC[0].len();
        tones[start + symbol % DATA_SYMBOLS] = FT4_GRAY[value_of(bits)];
    }
    tones
}

fn value_of(bits: &[bool]) -> usize {
    bits.iter().fold(0, |sum, &bit| sum << 1 | usize::from(bit))
}

/// Makes the waveforms of one keying: the Gaussian pulse at a number of samples for each symbol.
pub struct Keying {
    samples_per_symbol: usize,
    /// The pulse over three symbols, in turns for each sample and tone spacing.
    pulse: Vec<f64>,
    ramp: usize,
    /// Whether the ramps are symbols of their own.
    ramp_symbols: bool,
}

impl Keying {
    /// FT8's keying.
    pub fn ft8(samples_per_symbol: usize) -> Self {
        Self::new(samples_per_symbol, 2.0, samples_per_symbol / 8, false)
    }

    /// FT4's keying.
    pub fn ft4(samples_per_symbol: usize) -> Self {
        Self::new(samples_per_symbol, 1.0, samples_per_symbol, true)
    }

    fn new(
        samples_per_symbol: usize,
        time_bandwidth: f64,
        ramp: usize,
        ramp_symbols: bool,
    ) -> Self {
        // pi times the square root of 2 over the natural logarithm of 2.
        const KAPPA: f64 = 5.336_446_256_636_997;
        let length = samples_per_symbol as f64;
        let scale = KAPPA * time_bandwidth;
        let pulse = (0..3 * samples_per_symbol)
            .map(|m| {
                let at = (m as f64 + 1.0 - 1.5 * length) / length;
                (erf(scale * (at + 0.5)) - erf(scale * (at - 0.5))) / 2.0 / length
            })
            .collect();
        Self {
            samples_per_symbol,
            pulse,
            ramp,
            ramp_symbols,
        }
    }

    /// The complex waveform of the tones, its lowest tone at a frequency in turns for each
    /// sample.
    pub fn waveform(&self, tones: &[usize], lowest: f64) -> Vec<Complex> {
        let length = self.samples_per_symbol;
        let first = if self.ramp_symbols { 0 } else { tones[0] };
        let last = if self.ramp_symbols {
            0
        } else {
            tones[tones.len() - 1]
        };
        // The symbols sent with a neighbour at each end.
        let ends = if self.ramp_symbols { 2 } else { 1 };
        let mut sent = vec![first as f64; ends];
        sent.extend(tones.iter().map(|&tone| tone as f64));
        sent.extend(std::iter::repeat(last as f64).take(ends));

        let samples = (sent.len() - 2) * length;
        let mut wave = Vec::with_capacity(samples);
        let mut turns = 0.0;
        for neighbours in sent.windows(3) {
            for place in 0..length {
                wave.push(Complex::from_turns(turns));
                let keyed = neighbours[0] * self.pulse[2 * length + place]
                    + neighbours[1] * self.pulse[length + place]
                    + neighbours[2] * self.pulse[place];
                turns += keyed + lowest;
                turns -= turns.floor();
            }
        }
        for place in 0..self.ramp {
            let cosine = cos_turns(place as f64 / (2 * self.ramp) as f64);
            let (up, down) = ((1.0 - cosine) / 2.0, (1.0 + cosine) / 2.0);
            wave[place] = wave[place].scaled(up as f32);
            let late = samples - self.ramp + place;
            wave[late] = wave[late].scaled(down as f32);
        }
        wave
    }
}

/// Finds a decoded signal's amplitude and phase along its waveform and takes it out of the
/// audio.
pub struct Subtractor {
    /// The low-pass filter reaches so many samples to each side.
    reach: usize,
    /// The sine and the cosine of half a turn over the reach, for two of them.
    circle: Vec<(f64, f64)>,
    /// What the filter lacks at the ends of the waveform, from the end inwards.
    ends: Vec<f32>,
}

impl Subtractor {
    /// Takes out FT8 signals.
    pub fn ft8() -> Self {
        const REACH: usize = 2000;
        let weight =
            |j: usize| (1.0 + cos_turns(j as f64 / (2 * REACH) as f64)) / 2.0 / REACH as f64;
        let mut beyond = 0.0;
        let mut ends: Vec<f32> = (0..=REACH)
            .rev()
            .map(|j| {
                beyond += weight(j);
                (1.0 / (1.0 - beyond)) as f32
            })
            .collect();
        ends.reverse();
        Self::new(REACH, ends)
    }

    /// Takes out FT4 signals.
    pub fn ft4() -> Self {
        Self::new(700, Vec::new())
    }

    fn new(reach: usize, ends: Vec<f32>) -> Self {
        Self {
            reach,
            circle: (0..2 * reach)
                .map(|j| sin_cos_turns(j as f64 / (2 * reach) as f64))
                .collect(),
            ends,
        }
    }

    /// The signal in the audio that has the waveform, its first sample at `start`.
    pub fn signal(&self, audio: &[f32], start: i64, wave: &[Complex]) -> Vec<f32> {
        let mut envelope = self.filtered(&mixed(audio, start, wave));
        let last = envelope.len() - 1;
        for (place, &factor) in self.ends.iter().enumerate() {
            envelope[place] = envelope[place].scaled(factor);
            envelope[last - place] = envelope[last - place].scaled(factor);
        }
        let along = envelope.into_iter().zip(wave);
        along
            .map(|(envelope, &wave)| 2.0 * (envelope * wave).re)
            .collect()
    }

    /// The low-pass of a squared cosine, which is half the sum over the reach and half that sum
    /// with a cosine of one turn over it: both move on by one sample at a time. It is centred
    /// one sample late, as WSJT-X's is.
    fn filtered(&self, mixed: &[Complex]) -> Vec<Complex> {
        let turn = self.circle.len();
        let mut plain = (0.0, 0.0);
        let mut cosine = (0.0, 0.0);
        let mut sine = (0.0, 0.0);
        let mut change = |place: usize, sign: f64| {
            if let Some(value) = mixed.get(place) {
                let (re, im) = (sign * f64::from(value.re), sign * f64::from(value.im));
                let (s, c) = self.circle[place % turn];
                plain = (plain.0 + re, plain.1 + im);
                cosine = (cosine.0 + c * re, cosine.1 + c * im);
                sine = (sine.0 + s * re, sine.1 + s * im);
            }
            (plain, cosine, sine)
        };
        for place in 0..=self.reach {
            change(place, 1.0);
        }
        let scale = 1.0 / (2 * self.reach) as f64;
        (0..mixed.len())
            .map(|place| {
                if place >= self.reach {
                    change(place - self.reach, -1.0);
                }
                let (plain, cosine, sine) = change(place + 1 + self.reach, 1.0);
                let (s, c) = self.circle[(place + 1) % turn];
                let re = plain.0 + c * cosine.0 + s * sine.0;
                let im = plain.1 + c * cosine.1 + s * sine.1;
                Complex::new((re * scale) as f32, (im * scale) as f32)
            })
            .collect()
    }

    /// Takes a signal out of the audio.
    pub fn subtract(&self, audio: &mut [f32], start: i64, wave: &[Complex]) {
        let signal = self.signal(audio, start, wave);
        for (place, value) in signal.into_iter().enumerate() {
            if let Some(sample) = index(start, place).and_then(|index| audio.get_mut(index)) {
                *sample -= value;
            }
        }
    }
}

/// The audio mixed with the waveform's conjugate; 0 outside the audio.
fn mixed(audio: &[f32], start: i64, wave: &[Complex]) -> Vec<Complex> {
    wave.iter()
        .enumerate()
        .map(|(place, wave)| wave.conj().scaled(sample(audio, start, place)))
        .collect()
}

fn index(start: i64, place: usize) -> Option<usize> {
    usize::try_from(start + place as i64).ok()
}

/// A sample counted from `start`; 0 outside the audio.
pub fn sample(audio: &[f32], start: i64, place: usize) -> f32 {
    let sample = index(start, place).and_then(|index| audio.get(index));
    sample.copied().unwrap_or(0.0)
}
