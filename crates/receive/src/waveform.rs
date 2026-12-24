//! The signal of a message (Protocol.md 2.5 to 2.7) and its subtraction from the audio (3.5.9 and
//! 3.6.7).

use std::f32::consts::{LN_2, PI, TAU};

use crate::code::{Codeword, CODE_BITS};
use crate::decoder_run::SAMPLE_RATE;
use crate::fft::Complex;
use crate::math::{cos_turns, erf, sin_cos_turns};
use crate::neighbours::OperatingMode;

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
    for (symbol, bits) in codeword.as_chunks::<3>().0.iter().enumerate() {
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
    for (symbol, bits) in codeword.as_chunks::<2>().0.iter().enumerate() {
        let start = FT4_SYNC_STARTS[symbol / DATA_SYMBOLS] + FT4_SYNC[0].len();
        tones[start + symbol % DATA_SYMBOLS] = FT4_GRAY[value_of(bits)];
    }
    tones
}

fn value_of(bits: &[bool]) -> usize {
    bits.iter().fold(0, |sum, &bit| sum << 1 | usize::from(bit))
}

/// Makes the waveforms of one keying: the Gaussian pulse at a number of samples for each symbol.
///
/// It reckons in single precision and in the order of gen_ft8wave.f90 and gen_ft4wave.f90: how
/// their phase is rounded shows in what a subtraction leaves, and that decides whether a weak
/// message beside it is decoded ('CL-007-03').
pub struct Keying {
    samples_per_symbol: usize,
    samples_per_second: u32,
    /// The pulse over three symbols, as a share of the tone spacing.
    pulse: Vec<f32>,
    ramp: usize,
    /// Whether the ramps are symbols of their own.
    ramp_symbols: bool,
    /// The steps of a turn to which the phase is cut off; none where it is taken as it is.
    phase_steps: Option<f32>,
}

impl Keying {
    /// FT8's keying.
    pub fn ft8(samples_per_symbol: usize) -> Self {
        // WSJT-X takes the sine and the cosine from a table of so many entries.
        const TABLE_ENTRIES: f32 = 65_536.0;
        Self {
            samples_per_symbol,
            samples_per_second: SAMPLE_RATE as u32,
            pulse: pulse(samples_per_symbol, 2.0),
            ramp: samples_per_symbol / 8,
            ramp_symbols: false,
            phase_steps: Some(TABLE_ENTRIES),
        }
    }

    /// FT4's keying.
    pub fn ft4(samples_per_symbol: usize) -> Self {
        Self {
            samples_per_symbol,
            samples_per_second: SAMPLE_RATE as u32,
            pulse: pulse(samples_per_symbol, 1.0),
            ramp: samples_per_symbol,
            ramp_symbols: true,
            phase_steps: None,
        }
    }

    /// The keying of WSJT-X's transmitter, which takes the phase as it is in both modes.
    pub fn transmitter(operating_mode: OperatingMode, samples_per_second: u32) -> Self {
        // A symbol lasts 160 ms in FT8, its ramp an eighth of it, and 48 ms in FT4.
        let (symbol_ms, ramp_ms) = match operating_mode {
            OperatingMode::Ft8 => (160, 20),
            OperatingMode::Ft4 => (48, 48),
        };
        let samples = u64::from(samples_per_second) * symbol_ms / 1000;
        assert!(
            samples_per_second > 0 && u64::from(samples_per_second) * ramp_ms % 1000 == 0,
            "{operating_mode:?} has no whole number of samples at {samples_per_second} a second"
        );
        let keying = match operating_mode {
            OperatingMode::Ft8 => Self::ft8(samples as usize),
            OperatingMode::Ft4 => Self::ft4(samples as usize),
        };
        Self {
            samples_per_second,
            phase_steps: None,
            ..keying
        }
    }

    /// The complex waveform of the tones, its lowest tone at a frequency.
    pub fn waveform(&self, tones: &[usize], lowest_hz: f64) -> Vec<Complex> {
        let length = self.samples_per_symbol;
        let spacing = TAU / length as f32;
        // The phase steps of the tones, of the symbol before them and of the one after them.
        let mut steps = vec![0f32; (tones.len() + 2) * length];
        for (symbol, &tone) in tones.iter().enumerate() {
            for (step, pulse) in steps[symbol * length..].iter_mut().zip(&self.pulse) {
                *step += spacing * pulse * tone as f32;
            }
        }
        if !self.ramp_symbols {
            // The first and the last tone have a neighbour like themselves.
            let (first, last) = (tones[0] as f32, tones[tones.len() - 1] as f32);
            for (step, pulse) in steps.iter_mut().zip(&self.pulse[length..]) {
                *step += spacing * first * pulse;
            }
            let after = tones.len() * length;
            for (step, pulse) in steps[after..].iter_mut().zip(&self.pulse) {
                *step += spacing * last * pulse;
            }
            steps.truncate(after + length);
            steps.drain(..length);
        }

        let lowest = TAU * lowest_hz as f32 * (1.0 / self.samples_per_second as f32);
        let mut phase = 0f32;
        let mut wave: Vec<Complex> = steps
            .into_iter()
            .map(|step| {
                let point = self.point(phase);
                phase = (phase + (step + lowest)) % TAU;
                point
            })
            .collect();
        let late = wave.len() - self.ramp;
        for place in 0..self.ramp {
            let cosine = circle(TAU * place as f32 / (2 * self.ramp) as f32).re;
            wave[place] = wave[place].scaled((1.0 - cosine) / 2.0);
            wave[late + place] = wave[late + place].scaled((1.0 + cosine) / 2.0);
        }
        wave
    }

    /// The point of the unit circle that WSJT-X takes for a phase.
    fn point(&self, phase: f32) -> Complex {
        circle(match self.phase_steps {
            Some(steps) => (phase * steps / TAU).trunc() * TAU / steps,
            None => phase,
        })
    }
}

/// The Gaussian pulse over three symbols (gfsk_pulse.f90).
fn pulse(samples_per_symbol: usize, time_bandwidth: f32) -> Vec<f32> {
    let length = samples_per_symbol as f32;
    let scale = PI * (2.0 / LN_2).sqrt() * time_bandwidth;
    let erf = |x: f32| erf(f64::from(x)) as f32;
    (1..=3 * samples_per_symbol)
        .map(|i| {
            let at = (i as f32 - 1.5 * length) / length;
            0.5 * (erf(scale * (at + 0.5)) - erf(scale * (at - 0.5)))
        })
        .collect()
}

/// The point of the unit circle at an angle.
fn circle(angle: f32) -> Complex {
    Complex::from_turns(f64::from(angle) / std::f64::consts::TAU)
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
