//! What the decoders of FT8 and FT4 have in common between the spectrum of a symbol and the
//! likelihood of a bit, and the noise under a spectrum (Protocol.md 3.3 and 3.5.5).

use crate::fft::Complex;
use crate::math::{decibels, fit_polynomial, percentile, polynomial};

#[cfg(test)]
mod tests;

/// WSJT-X's scale of the likelihoods.
const SCALE: f32 = 2.83;

/// The complex amplitudes of the tones in one symbol.
pub type ToneAmplitudes<const TONES: usize> = [Complex; TONES];

/// For each bit that a group of symbols carries together, the most significant first: the largest
/// power among the tone sequences in which it is 0, and among those in which it is 1.
pub fn bit_powers<const TONES: usize>(
    group: &[ToneAmplitudes<TONES>],
    gray: &[usize; TONES],
) -> Vec<[f32; 2]> {
    let mut sums = vec![Complex::ZERO];
    for symbol in group {
        sums = sums
            .iter()
            .flat_map(|&sum| gray.iter().map(move |&tone| sum + symbol[tone]))
            .collect();
    }
    let bits = sums.len().trailing_zeros();
    let powers: Vec<f32> = sums.into_iter().map(Complex::power).collect();
    (0..bits)
        .rev()
        .map(|place| {
            let mut most = [0f32; 2];
            for (value, &power) in powers.iter().enumerate() {
                let most = &mut most[value >> place & 1];
                *most = most.max(power);
            }
            most
        })
        .collect()
}

/// The first of the strongest tones of a symbol.
pub fn strongest<const TONES: usize>(symbol: &ToneAmplitudes<TONES>) -> usize {
    let mut strongest = 0;
    for (tone, amplitude) in symbol.iter().enumerate() {
        if amplitude.power() > symbol[strongest].power() {
            strongest = tone;
        }
    }
    strongest
}

/// Makes likelihoods of bit metrics: they get one standard deviation.
pub fn scale(metrics: &mut [f32]) {
    let count = metrics.len() as f32;
    let mean = metrics.iter().sum::<f32>() / count;
    let mean_square = metrics.iter().map(|m| m * m).sum::<f32>() / count;
    let variance = mean_square - mean * mean;
    let size = if variance > 0.0 {
        variance
    } else {
        mean_square
    }
    .sqrt();
    if size > 0.0 {
        for metric in metrics {
            *metric *= SCALE / size;
        }
    }
}

/// The noise under a power spectrum, in dB: a polynomial through its lowest parts.
pub fn noise_floor_db(spectrum: &[f32]) -> Vec<f64> {
    let levels: Vec<f32> = spectrum
        .iter()
        .map(|&power| decibels(f64::from(power.max(f32::MIN_POSITIVE))) as f32)
        .collect();
    floor_under(&levels)
}

/// The noise under a spectrum whose levels are in dB.
pub fn floor_under(levels: &[f32]) -> Vec<f64> {
    const SEGMENTS: usize = 10;
    const LOWEST_PERCENT: f64 = 10.0;
    const MOST_POINTS: usize = 1000;
    const ABOVE_LOWEST_DB: f64 = 0.65;
    let middle = (levels.len() / 2) as f64;
    let mut points: Vec<(f64, f64)> = Vec::new();
    let segment = levels.len() / SEGMENTS;
    for (number, part) in levels
        .chunks_exact(segment.max(1))
        .take(SEGMENTS)
        .enumerate()
    {
        let low = percentile(part, LOWEST_PERCENT);
        for (place, &level) in part.iter().enumerate() {
            if level <= low {
                // Beyond the most points, each further one takes the place of the last.
                points.truncate(MOST_POINTS - 1);
                let x = (number * segment + place) as f64 - middle;
                points.push((x, f64::from(level)));
            }
        }
    }
    let curve = fit_polynomial(&points).unwrap_or_default();
    (0..levels.len())
        .map(|bin| polynomial(&curve, bin as f64 - middle) + ABOVE_LOWEST_DB)
        .collect()
}
