//! The decoding of what the QSO's other station is likely to send at the Rx offset (a8;
//! Protocol.md 3.5.11, lib/ft8/ft8_a8d.f90).

use super::channel::{Channels, CHANNEL_RATE, CHANNEL_SAMPLES, NOMINAL_START, SYMBOL_SAMPLES};
use super::likely_texts::{
    is_plain_or_portable, likely_text, report_of, without_portable, Pair, CQ_TEXT, LIKELY_TEXTS,
};
use super::InRun;
use crate::code::encode;
use crate::decoder_run::SignalValues;
use crate::fft::{Complex, Fft};
use crate::math::{decibels, ln};
use crate::payload::Payload;
use crate::soft_bits::strongest;
use crate::unpack::Unpacked;
use crate::waveform::{ft8_tones, Keying, FT8_SYMBOLS};

/// The a-priori type of these messages.
const A_PRIORI: u8 = 8;

/// The samples of a transmission in a channel.
const WAVE_SAMPLES: usize = FT8_SYMBOLS * SYMBOL_SAMPLES;

/// The bins on each side of the middle of a spectrum.
const HALF: usize = CHANNEL_SAMPLES / 2;
const BIN_HZ: f64 = CHANNEL_RATE / CHANNEL_SAMPLES as f64;

/// Looks for one signal with a known list of texts.
pub struct SoleSignal {
    keying: Keying,
    transform: Fft,
}

/// The best fit of a text: the top of the spectrum that is left when its keying is taken away.
struct Fit {
    peak: f32,
    /// The bin of the top, 0 at the frequency searched.
    bin: i64,
    /// The start less the nominal start, in samples of the channel.
    lag: i64,
    spectrum: Vec<f32>,
}

impl SoleSignal {
    pub fn new() -> Self {
        Self {
            keying: Keying::ft8(SYMBOL_SAMPLES),
            transform: Fft::new(CHANNEL_SAMPLES),
        }
    }

    /// The message at the Rx offset, where the knowledge has the other station and a text fits.
    pub fn find(
        &mut self,
        channels: &mut Channels,
        in_run: &InRun<'_>,
    ) -> Option<(Unpacked, SignalValues)> {
        const GRID: usize = 4;
        const FARTHEST_HZ: f64 = 5.0;
        const DOUBTFUL_LOGARITHM: f64 = -147.0;
        const DOUBTFUL: f64 = 0.16;
        let knowledge = in_run.knowledge;
        let other = knowledge.other()?;
        let grid = knowledge.other_grid.get(..GRID)?;
        let own = &knowledge.own_callsign;

        let mut channel = channels.channel(knowledge.rx_offset_hz);
        let mut best: Option<(Fit, Option<Payload>, [usize; FT8_SYMBOLS])> = None;
        let mut tried: Vec<[usize; FT8_SYMBOLS]> = Vec::new();
        for text in texts(own, other, grid) {
            let payload = text.and_then(|text| in_run.callsigns.learn_packed(&text, own));
            // WSJT-X tries a text it cannot send as a carrier.
            let tones = payload.map_or([0; FT8_SYMBOLS], |payload| ft8_tones(&encode(payload)));
            if tried.contains(&tones) {
                continue;
            }
            tried.push(tones);
            let fit = self.fit(&channel, &tones);
            let least = best.as_ref().map_or(0.0, |(best, ..)| best.peak);
            if fit.peak > least {
                best = Some((fit, payload, tones));
            }
        }
        let (fit, payload, tones) = best?;
        let shift_hz = fit.bin as f64 * BIN_HZ;
        if shift_hz.abs() > FARTHEST_HZ {
            return None;
        }
        let payload = payload?;
        for (place, sample) in channel.iter_mut().enumerate() {
            let turns = -shift_hz / CHANNEL_RATE * place as f64;
            *sample = *sample * Complex::from_turns(turns - turns.floor());
        }
        let logarithm = probability_logarithm(channels, &channel, fit.lag, &tones)?;
        let unpacked = in_run.callsigns.unpack(payload, knowledge)?;
        Some((
            unpacked,
            SignalValues {
                snr_db: snr_db(&fit.spectrum).round() as i32,
                dt_s: fit.lag as f64 / CHANNEL_RATE,
                frequency_hz: knowledge.rx_offset_hz + shift_hz,
                a_priori: Some(A_PRIORI),
                quality: if logarithm < DOUBTFUL_LOGARITHM {
                    DOUBTFUL
                } else {
                    1.0
                },
            },
        ))
    }

    /// The best start and frequency of a text's signal.
    fn fit(&mut self, channel: &[Complex], tones: &[usize; FT8_SYMBOLS]) -> Fit {
        const REACH: i64 = 200;
        const WIDE_STEP: usize = 4;
        const NARROW_REACH: i64 = 8;
        let keying: Vec<Complex> = self
            .keying
            .waveform(tones, 0.0)
            .into_iter()
            .map(Complex::conj)
            .collect();
        let mut best = Fit {
            peak: 0.0,
            bin: 0,
            lag: 0,
            spectrum: Vec::new(),
        };
        for lag in (-REACH..=REACH).step_by(WIDE_STEP) {
            self.try_lag(channel, &keying, lag, &mut best);
        }
        for lag in best.lag - NARROW_REACH..=best.lag + NARROW_REACH {
            self.try_lag(channel, &keying, lag, &mut best);
        }
        best
    }

    fn try_lag(&mut self, channel: &[Complex], keying: &[Complex], lag: i64, best: &mut Fit) {
        const SCALE: f32 = 1e-6;
        let mut rest = [Complex::ZERO; CHANNEL_SAMPLES];
        for (place, (rest, &keying)) in rest.iter_mut().zip(keying).enumerate() {
            let sample = usize::try_from(place as i64 + lag + NOMINAL_START);
            if let Some(sample) = sample.ok().filter(|&sample| sample < WAVE_SAMPLES) {
                *rest = channel[sample] * keying;
            }
        }
        self.transform.forward(&mut rest);
        rest.rotate_left(HALF + 1);
        // Half a turn below the middle WSJT-X has an empty bin besides the one above it.
        let powers = rest.iter().map(|value| SCALE * value.power());
        let spectrum = smoothed(std::iter::once(0.0).chain(powers).collect());
        for (place, &power) in spectrum.iter().enumerate() {
            if power > best.peak {
                best.peak = power;
                best.bin = place as i64 - HALF as i64;
                best.lag = lag;
            }
        }
        if best.lag == lag && best.peak > 0.0 {
            best.spectrum = spectrum;
        }
    }
}

/// Each value with a quarter of its neighbours and half of itself; the two ends stay.
fn smoothed(mut values: Vec<f32>) -> Vec<f32> {
    let mut before = values[0];
    for place in 1..values.len() - 1 {
        let here = values[place];
        values[place] = 0.5 * here + 0.25 * (before + values[place + 1]);
        before = here;
    }
    values
}

/// The signal-to-noise ratio of the top of a spectrum over the noise beside it.
fn snr_db(spectrum: &[f32]) -> f64 {
    const BAND_DB: f64 = 35.0;
    const LEAST_DB: f64 = -30.0;
    const LEAST_RATIO: f64 = 1.259e-10;
    const NEAR: usize = 32;
    let sides = [HALF - 200..=HALF - 100, HALF + 100..=HALF + 200];
    let noise: Vec<f64> = sides
        .into_iter()
        .flat_map(|side| spectrum[side].iter().map(|&power| f64::from(power)))
        .collect();
    let noise = noise.iter().sum::<f64>() / noise.len() as f64;
    let over: Vec<f64> = spectrum[HALF - NEAR..=HALF + NEAR]
        .iter()
        .map(|&power| f64::from(power) / noise - 1.0)
        .collect();
    let top = over.iter().copied().fold(f64::MIN, f64::max);
    let high: Vec<f64> = over.into_iter().filter(|&v| v >= 0.5 * top).collect();
    let signal = high.iter().sum::<f64>() / high.len().max(1) as f64;
    if signal > LEAST_RATIO {
        (decibels(signal) - BAND_DB).max(LEAST_DB)
    } else {
        LEAST_DB
    }
}

/// The logarithm of the probability that the symbols are those of the text; None where they are
/// too unlike it.
fn probability_logarithm(
    channels: &mut Channels,
    channel: &[Complex],
    lag: i64,
    tones: &[usize; FT8_SYMBOLS],
) -> Option<f64> {
    const MOST_OTHERS: usize = 54;
    const LEAST_LOGARITHM: f64 = -159.0;
    const LEAST_SHARE: f64 = 0.71;
    const TONES: f64 = 8.0;
    let mut logarithm = 0.0;
    let mut others = 0;
    let mut expected_power = 0.0;
    let mut strongest_power = 0.0;
    for (symbol, &tone) in tones.iter().enumerate() {
        let first = (symbol * SYMBOL_SAMPLES) as i64 + lag + NOMINAL_START;
        let amplitudes = channels.tones(std::array::from_fn(|place| {
            let sample = usize::try_from(first + place as i64).ok();
            let sample = sample.and_then(|sample| channel.get(sample));
            sample.copied().unwrap_or(Complex::ZERO)
        }));
        let powers = amplitudes.map(|amplitude| f64::from(amplitude.power()));
        let sum: f64 = powers.iter().sum();
        logarithm += if sum > 0.0 {
            ln(powers[tone] / sum)
        } else {
            -ln(TONES)
        };
        let top = strongest(&amplitudes);
        others += usize::from(top != tone);
        expected_power += powers[tone];
        strongest_power += powers[top];
    }
    let fits = others <= MOST_OTHERS
        && logarithm >= LEAST_LOGARITHM
        && expected_power >= LEAST_SHARE * strongest_power;
    fits.then_some(logarithm)
}

/// The texts tried (getmsg), in their order; None for one that WSJT-X leaves empty.
fn texts<'a>(
    own: &'a str,
    other: &'a str,
    grid: &'a str,
) -> impl Iterator<Item = Option<String>> + 'a {
    const MOST_REPORT: i32 = 30;
    let sent =
        |number: &usize| report_of(*number).map_or(true, |report| report.abs() <= MOST_REPORT);
    let pair = Pair {
        to: own,
        to_plain: is_plain_or_portable(own),
        from: other,
        from_plain: is_plain_or_portable(other),
        grid,
    };
    let common = (1..=LIKELY_TEXTS).map(move |number| {
        Some(number)
            .filter(sent)
            .map(|number| likely_text(number, &pair))
    });
    // A portable station may also be named as one with a callsign that is not standard.
    let is_portable = pair.from_plain && without_portable(other).is_some();
    let as_nonstandard = Pair {
        from_plain: false,
        ..pair
    };
    let further = (1..=LIKELY_TEXTS)
        .filter(move |&number| is_portable && (pair.to_plain || number == CQ_TEXT))
        .map(move |number| {
            Some(number)
                .filter(sent)
                .map(|number| likely_text(number, &as_nonstandard))
        });
    common.chain(further)
}
