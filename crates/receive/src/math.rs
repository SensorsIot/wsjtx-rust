//! The functions the decoder reckons with. They use nothing but additions, multiplications,
//! divisions and square roots, which every PC gives alike: the C library's sine, exponential and
//! logarithm differ with the processor, and so would the decoded messages ('CL-057-02').

use std::f64::consts::{FRAC_2_SQRT_PI, LN_10, LN_2, SQRT_2, TAU};

#[cfg(test)]
mod tests;

/// The sine and the cosine of an angle in turns.
pub fn sin_cos_turns(turns: f64) -> (f64, f64) {
    let quarters = (turns * 4.0).round();
    let angle = (turns - quarters / 4.0) * TAU;
    let square = angle * angle;
    let mut sine = 0.0;
    let mut cosine = 0.0;
    // The power series, from its smallest term: 1/15! and 1/16! end them below 1e-17.
    for pair in (0..8).rev() {
        let n = f64::from(2 * pair);
        sine = 1.0 - square * sine / ((n + 2.0) * (n + 3.0));
        cosine = 1.0 - square * cosine / ((n + 1.0) * (n + 2.0));
    }
    let sine = angle * sine;
    match (quarters.rem_euclid(4.0)) as u8 {
        0 => (sine, cosine),
        1 => (cosine, -sine),
        2 => (-sine, -cosine),
        _ => (-cosine, sine),
    }
}

/// The cosine of an angle in turns.
pub fn cos_turns(turns: f64) -> f64 {
    sin_cos_turns(turns).1
}

/// The exponential function; 0 and infinity beyond the range of a number.
pub fn exp(x: f64) -> f64 {
    const HIGHEST: f64 = 700.0;
    if x > HIGHEST {
        return f64::INFINITY;
    }
    if x < -HIGHEST {
        return 0.0;
    }
    let twos = (x / LN_2).round();
    let rest = x - twos * LN_2;
    let mut series = 1.0;
    for n in (1..=13).rev() {
        series = 1.0 + rest * series / f64::from(n);
    }
    let power_of_two = f64::from_bits(((1023 + twos as i64) as u64) << 52);
    series * power_of_two
}

/// The natural logarithm of a positive number; minus infinity for 0.
pub fn ln(x: f64) -> f64 {
    const FRACTION_BITS: u32 = 52;
    const SMALLEST_NORMAL: f64 = f64::MIN_POSITIVE;
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if x < SMALLEST_NORMAL {
        return ln(x * 4_503_599_627_370_496.0) - f64::from(FRACTION_BITS) * LN_2;
    }
    let bits = x.to_bits();
    let mut exponent = (bits >> FRACTION_BITS) as i32 - 1023;
    let mut fraction = f64::from_bits(bits & ((1 << FRACTION_BITS) - 1) | 1023 << FRACTION_BITS);
    if fraction > SQRT_2 {
        fraction /= 2.0;
        exponent += 1;
    }
    let ratio = (fraction - 1.0) / (fraction + 1.0);
    let square = ratio * ratio;
    let series = (0..11)
        .rev()
        .fold(0.0, |sum, n| sum * square + 1.0 / f64::from(2 * n + 1));
    2.0 * ratio * series + f64::from(exponent) * LN_2
}

/// Ten times the logarithm to the base 10: a power ratio in dB.
pub fn decibels(ratio: f64) -> f64 {
    10.0 * ln(ratio) / LN_10
}

/// The power ratio of a number of dB.
pub fn power_ratio(decibels: f64) -> f64 {
    exp(decibels / 10.0 * LN_10)
}

/// The hyperbolic tangent.
pub fn tanh(x: f32) -> f32 {
    // From here on it is 1 in single precision.
    const SATURATED: f32 = 9.5;
    if x.abs() > SATURATED {
        return 1f32.copysign(x);
    }
    let power = exp(2.0 * f64::from(x));
    ((power - 1.0) / (power + 1.0)) as f32
}

/// The error function.
pub fn erf(x: f64) -> f64 {
    const SATURATED: f64 = 6.0;
    if x.abs() > SATURATED {
        return 1f64.copysign(x);
    }
    let square = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1.0;
    while term.abs() > 1e-18 {
        term *= 2.0 * square / (2.0 * n + 1.0);
        sum += term;
        n += 1.0;
    }
    FRAC_2_SQRT_PI * exp(-square) * sum
}

/// The coefficients, lowest power first, of the polynomial of degree 4 nearest to the points by
/// least squares; None where the points do not settle it.
pub fn fit_polynomial(points: &[(f64, f64)]) -> Option<[f64; 5]> {
    const TERMS: usize = 5;
    // Reckoned in x over the largest one, so that its powers stay near 1.
    let scale = points
        .iter()
        .fold(1.0f64, |scale, (x, _)| scale.max(x.abs()));
    let mut rows = [[0.0; TERMS + 1]; TERMS];
    for &(x, y) in points {
        let x = x / scale;
        let mut powers = [1.0; TERMS];
        for n in 1..TERMS {
            powers[n] = powers[n - 1] * x;
        }
        for (row, power) in rows.iter_mut().zip(powers) {
            for (cell, other) in row.iter_mut().zip(powers) {
                *cell += power * other;
            }
            row[TERMS] += power * y;
        }
    }
    for step in 0..TERMS {
        let pivot =
            (step..TERMS).max_by(|&a, &b| rows[a][step].abs().total_cmp(&rows[b][step].abs()))?;
        rows.swap(step, pivot);
        let pivot_row = rows[step];
        if pivot_row[step].abs() < 1e-12 {
            return None;
        }
        for (index, row) in rows.iter_mut().enumerate() {
            if index != step {
                let factor = row[step] / pivot_row[step];
                for (cell, pivot) in row.iter_mut().zip(pivot_row) {
                    *cell -= factor * pivot;
                }
            }
        }
    }
    let mut unscale = 1.0;
    Some(std::array::from_fn(|n| {
        let coefficient = rows[n][TERMS] / rows[n][n] / unscale;
        unscale *= scale;
        coefficient
    }))
}

/// The value of a polynomial, its coefficients lowest power first.
pub fn polynomial(coefficients: &[f64], x: f64) -> f64 {
    coefficients.iter().rev().fold(0.0, |sum, c| sum * x + c)
}

/// The value `percent` of the way up the sorted values.
pub fn percentile(values: &[f32], percent: f64) -> f32 {
    let mut sorted = values.to_vec();
    let place = (values.len() as f64 * percent / 100.0).round() as usize;
    let index = place.clamp(1, values.len()) - 1;
    *sorted.select_nth_unstable_by(index, f32::total_cmp).1
}

/// The place of the top of the parabola through three values at -1, 0 and 1; 0 where they lie on
/// a line.
pub fn parabola_top(before: f64, middle: f64, after: f64) -> f64 {
    let bend = after + before - 2.0 * middle;
    if bend == 0.0 {
        0.0
    } else {
        -(after - before) / (2.0 * bend)
    }
}

/// The Nuttall window of a number of points.
pub fn nuttall_window(points: usize) -> Vec<f32> {
    const WEIGHTS: [f64; 4] = [0.363_581_9, -0.489_177_5, 0.136_599_5, -0.010_641_1];
    (0..points)
        .map(|i| {
            let turns = i as f64 / points as f64;
            let terms = WEIGHTS
                .iter()
                .enumerate()
                .map(|(n, w)| w * cos_turns(turns * n as f64));
            terms.sum::<f64>() as f32
        })
        .collect()
}
