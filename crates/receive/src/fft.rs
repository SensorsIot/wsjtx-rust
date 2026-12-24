//! The discrete Fourier transform of any length whose prime factors are small.

use std::ops::{Add, AddAssign, Mul, Neg, Sub};

use crate::math::sin_cos_turns;

#[cfg(test)]
mod tests;

/// A complex number.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Complex {
    /// The real part.
    pub re: f32,
    /// The imaginary part.
    pub im: f32,
}

impl Complex {
    /// Zero.
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };

    /// A complex number of its parts.
    pub const fn new(re: f32, im: f32) -> Self {
        Self { re, im }
    }

    /// The point of the unit circle at an angle in turns.
    pub fn from_turns(turns: f64) -> Self {
        let (sine, cosine) = sin_cos_turns(turns);
        Self::new(cosine as f32, sine as f32)
    }

    /// The conjugate.
    pub fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }

    /// The square of the absolute value.
    pub fn power(self) -> f32 {
        self.re * self.re + self.im * self.im
    }

    /// The absolute value.
    pub fn abs(self) -> f32 {
        self.power().sqrt()
    }

    /// The product with a real number.
    pub fn scaled(self, factor: f32) -> Self {
        Self::new(self.re * factor, self.im * factor)
    }

    fn times_i(self) -> Self {
        Self::new(-self.im, self.re)
    }

    fn swapped(self) -> Self {
        Self::new(self.im, self.re)
    }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.re + other.re, self.im + other.im)
    }
}

impl AddAssign for Complex {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.re - other.re, self.im - other.im)
    }
}

impl Neg for Complex {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.re, -self.im)
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Self::new(
            self.re * other.re - self.im * other.im,
            self.re * other.im + self.im * other.re,
        )
    }
}

/// The transforms of one length, with the room they work in.
pub struct Fft {
    length: usize,
    factors: Vec<usize>,
    /// exp(-2 pi i k / length).
    twiddles: Vec<Complex>,
    room: Vec<Complex>,
}

impl Fft {
    /// The transforms of a length.
    pub fn new(length: usize) -> Self {
        Self {
            length,
            factors: factors_of(length),
            twiddles: (0..length)
                .map(|k| Complex::from_turns(-(k as f64) / length as f64))
                .collect(),
            room: vec![Complex::ZERO; length],
        }
    }

    /// The forward transform in place, unscaled.
    pub fn forward(&mut self, data: &mut [Complex]) {
        assert_eq!(data.len(), self.length, "the length of the transform");
        let mut length = self.length;
        let mut stride = 1;
        let mut in_room = false;
        for &factor in &self.factors {
            let (from, to) = if in_room {
                (&self.room[..], &mut *data)
            } else {
                (&*data, &mut self.room[..])
            };
            pass(from, to, &self.twiddles, factor, length, stride);
            in_room = !in_room;
            length /= factor;
            stride *= factor;
        }
        if in_room {
            data.copy_from_slice(&self.room);
        }
    }

    /// The backward transform in place, unscaled.
    pub fn backward(&mut self, data: &mut [Complex]) {
        for value in data.iter_mut() {
            *value = value.swapped();
        }
        self.forward(data);
        for value in data.iter_mut() {
            *value = value.swapped();
        }
    }
}

/// Fours first, then the other prime factors.
fn factors_of(length: usize) -> Vec<usize> {
    let mut rest = length;
    let mut factors = Vec::new();
    while rest.is_multiple_of(4) {
        factors.push(4);
        rest /= 4;
    }
    let mut factor = 2;
    while rest > 1 {
        while rest.is_multiple_of(factor) {
            factors.push(factor);
            rest /= factor;
        }
        factor += 1;
    }
    factors
}

/// One pass of Stockham's transform: `length` is what is left to transform, `stride` what is
/// done.
fn pass(
    from: &[Complex],
    to: &mut [Complex],
    twiddles: &[Complex],
    factor: usize,
    length: usize,
    stride: usize,
) {
    match factor {
        2 => pass_of::<2>(from, to, twiddles, length, stride, |[a, b]| [a + b, a - b]),
        3 => pass_of::<3>(from, to, twiddles, length, stride, butterfly_3),
        4 => pass_of::<4>(from, to, twiddles, length, stride, butterfly_4),
        5 => pass_of::<5>(from, to, twiddles, length, stride, butterfly_5),
        7 => {
            let seventh = twiddles.len() / 7;
            let roots: [Complex; 7] = std::array::from_fn(|k| twiddles[k * seventh]);
            pass_of::<7>(from, to, twiddles, length, stride, |values| {
                std::array::from_fn(|k| {
                    let terms = values.iter().enumerate();
                    terms.fold(Complex::ZERO, |sum, (n, &value)| {
                        sum + value * roots[n * k % 7]
                    })
                })
            });
        }
        _ => unreachable!("no transform has the prime factor {factor}"),
    }
}

#[inline(always)]
fn pass_of<const FACTOR: usize>(
    from: &[Complex],
    to: &mut [Complex],
    twiddles: &[Complex],
    length: usize,
    stride: usize,
    butterfly: impl Fn([Complex; FACTOR]) -> [Complex; FACTOR],
) {
    let parts = length / FACTOR;
    for (part, outputs) in to.chunks_exact_mut(stride * FACTOR).enumerate() {
        let inputs: [&[Complex]; FACTOR] = std::array::from_fn(|n| {
            let start = stride * (part + parts * n);
            &from[start..start + stride]
        });
        let turns: [Complex; FACTOR] = std::array::from_fn(|k| twiddles[part * k * stride]);
        for place in 0..stride {
            let values = butterfly(std::array::from_fn(|n| inputs[n][place]));
            outputs[place] = values[0];
            for k in 1..FACTOR {
                outputs[k * stride + place] = values[k] * turns[k];
            }
        }
    }
}

#[inline(always)]
fn butterfly_3([a, b, c]: [Complex; 3]) -> [Complex; 3] {
    const SINE: f32 = 0.866_025_4;
    let sum = b + c;
    let difference = (c - b).times_i().scaled(SINE);
    let middle = a - sum.scaled(0.5);
    [a + sum, middle + difference, middle - difference]
}

#[inline(always)]
fn butterfly_4([a, b, c, d]: [Complex; 4]) -> [Complex; 4] {
    let (even_sum, even_difference) = (a + c, a - c);
    let (odd_sum, odd_difference) = (b + d, (d - b).times_i());
    [
        even_sum + odd_sum,
        even_difference + odd_difference,
        even_sum - odd_sum,
        even_difference - odd_difference,
    ]
}

#[inline(always)]
fn butterfly_5([a, b, c, d, e]: [Complex; 5]) -> [Complex; 5] {
    const COSINE_1: f32 = 0.309_017;
    const COSINE_2: f32 = -0.809_017;
    const SINE_1: f32 = 0.951_056_5;
    const SINE_2: f32 = 0.587_785_25;
    let (outer_sum, inner_sum) = (b + e, c + d);
    let (outer, inner) = ((e - b).times_i(), (d - c).times_i());
    let first = a + outer_sum.scaled(COSINE_1) + inner_sum.scaled(COSINE_2);
    let second = a + outer_sum.scaled(COSINE_2) + inner_sum.scaled(COSINE_1);
    let first_turned = outer.scaled(SINE_1) + inner.scaled(SINE_2);
    let second_turned = outer.scaled(SINE_2) - inner.scaled(SINE_1);
    [
        a + outer_sum + inner_sum,
        first + first_turned,
        second + second_turned,
        second - second_turned,
        first - first_turned,
    ]
}

/// The forward transform of real samples of an even number.
pub struct RealFft {
    half: Fft,
    /// exp(-2 pi i k / length), up to the half of the length.
    twiddles: Vec<Complex>,
}

impl RealFft {
    /// The transform of a length.
    pub fn new(length: usize) -> Self {
        assert_eq!(length % 2, 0, "an even length");
        Self {
            half: Fft::new(length / 2),
            twiddles: (0..=length / 2)
                .map(|k| Complex::from_turns(-(k as f64) / length as f64))
                .collect(),
        }
    }

    /// The bins from 0 to the half of the length, unscaled. Samples after the given ones are 0.
    pub fn forward(&mut self, samples: impl IntoIterator<Item = f32>, bins: &mut Vec<Complex>) {
        let half = self.half.length;
        let mut samples = samples.into_iter();
        bins.clear();
        bins.extend((0..half).map(|_| {
            let even = samples.next().unwrap_or(0.0);
            Complex::new(even, samples.next().unwrap_or(0.0))
        }));
        self.half.forward(bins);
        bins.push(bins[0]);
        for low in 0..=half / 2 {
            let high = half - low;
            let (a, b) = (bins[low], bins[high].conj());
            let even = (a + b).scaled(0.5);
            let odd = -(a - b).scaled(0.5).times_i();
            let turned = odd * self.twiddles[low];
            bins[low] = even + turned;
            bins[high] = (even - turned).conj();
        }
    }
}
