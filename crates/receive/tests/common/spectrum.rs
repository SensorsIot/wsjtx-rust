//! The reference of the detailed spectrum rows and of the free slots, computed here from the words
//! of CL-006-03 and CL-065-01, independently of the product.

#![allow(dead_code)]

use std::f64::consts::PI;

use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};
use wsjt_rust_receive::{free_slot_limits as limits, free_slot_range as range, FreeSlotGridOffset};

use super::signal::RATE;

/// The samples of a detailed row, of its transform, and its levels.
pub const ROW: usize = 2400;
pub const TRANSFORM: usize = 4096;
pub const LEVELS: usize = 1024;

/// To the nearest whole, halves away from zero.
pub fn round(x: f64) -> i32 {
    x.round() as i32
}

/// The power of each bin of the transform of `x`, whose length is a power of two.
pub fn powers(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let bits = n.trailing_zeros();
    let mut re: Vec<f64> = (0..n)
        .map(|i| x[i.reverse_bits() >> (usize::BITS - bits)])
        .collect();
    let mut im = vec![0.0; n];
    let mut size = 2;
    while size <= n {
        let step = -2.0 * PI / size as f64;
        for k in 0..size / 2 {
            let (sin, cos) = (step * k as f64).sin_cos();
            for a in (k..n).step_by(size) {
                let b = a + size / 2;
                let (tr, ti) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                (re[a], im[a]) = (re[a] + tr, im[a] + ti);
            }
        }
        size *= 2;
    }
    re.iter().zip(&im).map(|(r, i)| r * r + i * i).collect()
}

/// The Nuttall window of 4096 points (Protocol.md 3.3).
fn window() -> Vec<f64> {
    (0..TRANSFORM)
        .map(|i| {
            let t = 2.0 * PI * i as f64 / TRANSFORM as f64;
            0.3635819 - 0.4891775 * t.cos() + 0.1365995 * (2.0 * t).cos()
                - 0.0106411 * (3.0 * t).cos()
        })
        .collect()
}

/// The levels of the detailed rows of audio: before they are rounded, and as given.
pub struct Rows {
    window: Vec<f64>,
    /// The power a sine of full scale centred on a bin reads.
    full_scale: f64,
}

impl Rows {
    pub fn new() -> Rows {
        let window = window();
        let full_scale = (window.iter().sum::<f64>() / 2.0).powi(2);
        Rows { window, full_scale }
    }

    /// In dB above -120 dBFS, neither rounded nor limited, of the 4096 samples from this one on.
    pub fn exact(&self, audio: &[f32], first: usize) -> Vec<f64> {
        let x: Vec<f64> = audio[first..first + TRANSFORM]
            .iter()
            .zip(&self.window)
            .map(|(x, w)| f64::from(*x) * w)
            .collect();
        powers(&x)[..LEVELS]
            .iter()
            .map(|p| 10.0 * (p / self.full_scale).max(1e-30).log10() + 120.0)
            .collect()
    }

    /// As a row without Flatten gives them.
    pub fn levels(&self, audio: &[f32], first: usize) -> Vec<u8> {
        self.exact(audio, first)
            .into_iter()
            .map(|l| round(l).clamp(0, 120) as u8)
            .collect()
    }
}

/// The rank of the 10th percentile of n levels, counted from 1.
fn percentile_rank(n: usize) -> usize {
    ((0.1 * n as f64).round() as usize).max(1)
}

/// The polynomial of degree 4 fitted to the points by least squares, as a function.
fn fit4(points: &[(f64, f64)]) -> impl Fn(f64) -> f64 {
    let (lo, hi) = points
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), (x, _)| {
            (lo.min(*x), hi.max(*x))
        });
    let half = ((hi - lo) / 2.0).max(1.0);
    let middle = (lo + hi) / 2.0;
    let scaled = move |x: f64| (x - middle) / half;
    let mut m = [[0.0f64; 6]; 5];
    for (x, y) in points {
        let x = scaled(*x);
        for (i, row) in m.iter_mut().enumerate() {
            for (j, cell) in row[..5].iter_mut().enumerate() {
                *cell += x.powi((i + j) as i32);
            }
            row[5] += y * x.powi(i as i32);
        }
    }
    for i in 0..5 {
        let p = (i..5)
            .max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))
            .unwrap();
        m.swap(i, p);
        let pivot = m[i];
        for (r, row) in m.iter_mut().enumerate() {
            if r != i {
                let factor = row[i] / pivot[i];
                for (cell, p) in row.iter_mut().zip(pivot) {
                    *cell -= factor * p;
                }
            }
        }
    }
    let c: [f64; 5] = std::array::from_fn(|i| m[i][5] / m[i][i]);
    move |x| {
        let x = scaled(x);
        c.iter().rev().fold(0.0, |sum, c| sum * x + c)
    }
}

/// The points of the lower envelope: of each segment those at or below its 10th percentile.
fn envelope(segments: &[Vec<(f64, f64)>]) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    for segment in segments {
        let mut sorted: Vec<f64> = segment.iter().map(|(_, y)| *y).collect();
        sorted.sort_by(f64::total_cmp);
        let limit = sorted[percentile_rank(sorted.len()) - 1];
        points.extend(segment.iter().filter(|(_, y)| *y <= limit));
    }
    points
}

/// The levels of a row as Flatten gives them, before they are rounded.
pub fn flattened(levels: &[u8]) -> Vec<f64> {
    let points: Vec<(f64, f64)> = levels
        .iter()
        .enumerate()
        .map(|(k, l)| (k as f64, f64::from(*l)))
        .collect();
    let length = points.len() / 10;
    let segments: Vec<Vec<(f64, f64)>> = (0..10)
        .map(|s| {
            let end = if s == 9 {
                points.len()
            } else {
                (s + 1) * length
            };
            points[s * length..end].to_vec()
        })
        .collect();
    let floor = fit4(&envelope(&segments));
    points.iter().map(|(x, l)| l - floor(*x)).collect()
}

/// The centre of bin k of a detailed row, in Hz.
fn centre(k: usize) -> f64 {
    k as f64 * RATE as f64 / TRANSFORM as f64
}

/// What the bins of a period read: the dB of the mean power over its rows.
pub fn read_bins(rows: &[Vec<u8>]) -> Vec<f64> {
    (0..LEVELS)
        .map(|k| {
            let sum: f64 = rows
                .iter()
                .map(|r| 10f64.powf(f64::from(r[k]) / 10.0))
                .sum();
            10.0 * (sum / rows.len() as f64).log10()
        })
        .collect()
}

/// The passband floor of what the bins read.
fn passband_floor(bins: &[f64]) -> impl Fn(f64) -> f64 {
    let inside: Vec<(f64, f64)> = bins
        .iter()
        .enumerate()
        .filter(|(k, _)| (300.0..2700.0).contains(&centre(*k)))
        .map(|(k, l)| (k as f64, *l))
        .collect();
    let segments: Vec<Vec<(f64, f64)>> = inside
        .chunks_exact(inside.len() / 10)
        .take(10)
        .map(<[_]>::to_vec)
        .collect();
    let fit = fit4(&envelope(&segments));
    move |k| fit(k) + 0.65
}

/// The grid of the OperatingMode: its offsets and the width of a signal.
pub fn grid(mode: OperatingMode) -> (Vec<i64>, i64) {
    let (low, high, width) = match mode {
        Ft8 => (range::FT8_LOW_HZ, range::FT8_HIGH_HZ, limits::FT8_SIGNAL_HZ),
        Ft4 => (range::FT4_LOW_HZ, range::FT4_HIGH_HZ, limits::FT4_SIGNAL_HZ),
    };
    let step = usize::try_from(limits::STEP_HZ).unwrap();
    ((low..=high).step_by(step).collect(), width)
}

/// The level of each offset of the grid in one period, before it is rounded.
pub fn offset_levels(mode: OperatingMode, rows: &[Vec<u8>]) -> Vec<f64> {
    let bins = read_bins(rows);
    let floor = passband_floor(&bins);
    let (offsets, width) = grid(mode);
    offsets
        .iter()
        .map(|f| {
            let signal = *f as f64..(*f + width) as f64;
            let above: Vec<f64> = (0..LEVELS)
                .filter(|k| signal.contains(&centre(*k)))
                .map(|k| bins[k] - floor(k as f64))
                .collect();
            above.iter().sum::<f64>() / above.len() as f64
        })
        .collect()
}

/// The judgement of the grid by CL-065-01, from the rows of each counted period and the
/// frequencies of the stations decoded in them.
pub struct Judged {
    pub offsets: Vec<FreeSlotGridOffset>,
    /// The level of the offset is too near a rounding edge for a test to say its whole dB.
    pub unsure: Vec<bool>,
    pub slots: Vec<(i64, i64)>,
    /// An offset is too near the edge of the highest free level for a test to say the slots.
    pub undecided: bool,
}

/// What single precision leaves of a level in dB.
const EDGE: f64 = 0.005;

pub fn judge(mode: OperatingMode, periods: &[Vec<Vec<u8>>], stations: &[f64]) -> Judged {
    let (grid, width) = grid(mode);
    let levels: Vec<Vec<f64>> = periods
        .iter()
        .map(|rows| offset_levels(mode, rows))
        .collect();
    let highest = |n: usize| levels.iter().map(|l| l[n]).reduce(f64::max);
    let offsets: Vec<FreeSlotGridOffset> = grid
        .iter()
        .enumerate()
        .map(|(n, f)| FreeSlotGridOffset {
            tx_offset_hz: *f,
            level_db: highest(n).map(round),
            decoded: stations
                .iter()
                .any(|d| (*f as f64) < d + width as f64 && *d < (f + width) as f64),
        })
        .collect();
    let unsure = (0..grid.len())
        .map(|n| highest(n).is_some_and(|l| ((l + 0.5) - (l + 0.5).round()).abs() < EDGE))
        .collect();
    let limit = f64::from(limits::HIGHEST_FREE_LEVEL_DB) + 0.5;
    let undecided = offsets
        .iter()
        .enumerate()
        .any(|(n, o)| !o.decoded && highest(n).is_some_and(|l| (l - limit).abs() < EDGE));
    let mut slots: Vec<(i64, i64)> = Vec::new();
    for o in &offsets {
        let free = !o.decoded
            && o.level_db
                .is_some_and(|l| l <= limits::HIGHEST_FREE_LEVEL_DB);
        if !free {
            continue;
        }
        let end = o.tx_offset_hz + width;
        match slots.last_mut() {
            Some((_, hi)) if o.tx_offset_hz < *hi => *hi = end,
            _ => slots.push((o.tx_offset_hz, end)),
        }
    }
    Judged {
        offsets,
        unsure,
        slots,
        undecided,
    }
}
