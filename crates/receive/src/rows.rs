//! The spectrum rows and the detailed spectrum rows of the slice audio ('CL-006-03').

use std::collections::VecDeque;

use crate::fft::{Complex, RealFft};
use crate::math::{decibels, fit_polynomial, nuttall_window, percentile, polynomial};
use crate::shack_clock::SampleTime;

#[cfg(test)]
mod tests;

/// The levels of a spectrum row.
pub const ROW_LEVELS: usize = 128;
/// The levels of a detailed spectrum row.
pub const DETAILED_LEVELS: usize = 1024;

const ROW_SAMPLES: usize = 12_000;
const ROW_TRANSFORM: usize = 2048;
/// The transforms of a spectrum row, spread evenly over it.
const ROW_TRANSFORMS: usize = 6;
const DETAILED_SAMPLES: usize = 2400;
const DETAILED_TRANSFORM: usize = 4096;

/// The level of a sine of full scale, in dB above the lowest level.
const FULL_SCALE_LEVEL: f64 = 120.0;

/// A finished row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row<const LEVELS: usize> {
    /// The count of its first sample since the shack's start.
    pub first_sample: u64,
    /// The levels, not flattened.
    pub levels: [u8; LEVELS],
    /// The shack time of its middle sample.
    pub middle: SampleTime,
}

/// What the samples of a block finish.
#[derive(Debug, Default, PartialEq)]
pub struct FinishedRows {
    /// The spectrum rows.
    pub rows: Vec<Row<ROW_LEVELS>>,
    /// The detailed spectrum rows.
    pub detailed: Vec<Row<DETAILED_LEVELS>>,
}

/// The samples of the rows that are not finished.
pub struct Rows {
    /// The count of the next sample since the shack's start.
    count: u64,
    /// The samples up to it that a row to come is formed from, none of them before a break.
    samples: VecDeque<f32>,
    /// From which count on, up to the next entry, the samples have which shack time.
    times: VecDeque<(u64, SampleTime)>,
    next_row: u64,
    next_detailed: u64,
    row_transform: Transform,
    detailed_transform: Transform,
}

impl Rows {
    /// No sample yet.
    pub fn new() -> Self {
        Self {
            count: 0,
            samples: VecDeque::new(),
            times: VecDeque::new(),
            next_row: 0,
            next_detailed: 0,
            row_transform: Transform::new(ROW_TRANSFORM),
            detailed_transform: Transform::new(DETAILED_TRANSFORM),
        }
    }

    /// A break of the slice audio, with the samples of a gap of known length.
    pub fn break_off(&mut self, gap_samples: u64) {
        self.count += gap_samples;
        self.samples.clear();
        self.times.clear();
        self.next_row = first_multiple(self.count, ROW_SAMPLES);
        self.next_detailed = first_multiple(self.count, DETAILED_SAMPLES);
    }

    /// Takes samples, the first of them at a shack time.
    pub fn take(&mut self, samples: &[f32], first: SampleTime) -> FinishedRows {
        self.times.push_back((self.count, first));
        self.samples.extend(samples);
        self.count += samples.len() as u64;
        let mut finished = FinishedRows::default();
        while self.next_row + ROW_SAMPLES as u64 <= self.count {
            finished.rows.push(self.row());
            self.next_row += ROW_SAMPLES as u64;
        }
        while self.next_detailed + DETAILED_TRANSFORM as u64 <= self.count {
            finished.detailed.push(self.detailed_row());
            self.next_detailed += DETAILED_SAMPLES as u64;
        }
        self.forget();
        finished
    }

    fn row(&mut self) -> Row<ROW_LEVELS> {
        let first = self.place(self.next_row);
        let samples = self.samples.make_contiguous();
        let mut powers = [0.0; ROW_TRANSFORM / 2];
        for transform in 0..ROW_TRANSFORMS {
            let start = first + transform * (ROW_SAMPLES - ROW_TRANSFORM) / (ROW_TRANSFORMS - 1);
            let bins = self
                .row_transform
                .powers(&samples[start..start + ROW_TRANSFORM]);
            for (sum, power) in powers.iter_mut().zip(bins) {
                *sum += power / ROW_TRANSFORMS as f64;
            }
        }
        const BINS: usize = 4;
        Row {
            first_sample: self.next_row,
            levels: std::array::from_fn(|group| {
                let bins = &powers[BINS * group..BINS * (group + 1)];
                level_of(bins.iter().copied().fold(0.0, f64::max))
            }),
            middle: self.time(self.next_row + ROW_SAMPLES as u64 / 2),
        }
    }

    fn detailed_row(&mut self) -> Row<DETAILED_LEVELS> {
        let first = self.place(self.next_detailed);
        let samples = self.samples.make_contiguous();
        let mut levels = [0; DETAILED_LEVELS];
        let bins = self
            .detailed_transform
            .powers(&samples[first..first + DETAILED_TRANSFORM]);
        for (level, power) in levels.iter_mut().zip(bins) {
            *level = level_of(power);
        }
        Row {
            first_sample: self.next_detailed,
            levels,
            middle: self.time(self.next_detailed + DETAILED_SAMPLES as u64 / 2),
        }
    }

    /// Where the sample of a count lies in the samples kept.
    fn place(&self, count: u64) -> usize {
        self.samples.len() - (self.count - count) as usize
    }

    fn time(&self, count: u64) -> SampleTime {
        let of_block = self.times.iter().rev().find(|(first, _)| *first <= count);
        let &(first, time) = of_block.expect("the samples of a row have their times");
        time.after((count - first) as i64)
    }

    /// Forgets what no row to come is formed from.
    fn forget(&mut self) {
        let needed = self.next_row.min(self.next_detailed);
        let kept = self.count.saturating_sub(needed) as usize;
        let passed = self.samples.len().saturating_sub(kept);
        self.samples.drain(..passed);
        while self.times.get(1).is_some_and(|(first, _)| *first <= needed) {
            self.times.pop_front();
        }
    }
}

/// The first multiple of a length at or after a count.
fn first_multiple(count: u64, length: usize) -> u64 {
    let length = length as u64;
    count.div_ceil(length) * length
}

/// A windowed transform that gives a sine of full scale in the middle of a bin the power 1.
struct Transform {
    fft: RealFft,
    window: Vec<f32>,
    scale: f64,
    bins: Vec<Complex>,
}

impl Transform {
    fn new(points: usize) -> Self {
        let window = nuttall_window(points);
        let sum: f64 = window.iter().map(|&w| f64::from(w)).sum();
        Self {
            fft: RealFft::new(points),
            window,
            scale: 4.0 / (sum * sum),
            bins: Vec::new(),
        }
    }

    fn powers(&mut self, samples: &[f32]) -> impl Iterator<Item = f64> + '_ {
        let windowed = samples.iter().zip(&self.window).map(|(s, w)| s * w);
        self.fft.forward(windowed, &mut self.bins);
        let scale = self.scale;
        self.bins
            .iter()
            .map(move |bin| f64::from(bin.power()) * scale)
    }
}

fn level_of(power: f64) -> u8 {
    limited(decibels(power) + FULL_SCALE_LEVEL)
}

fn limited(level: f64) -> u8 {
    level.round().clamp(0.0, FULL_SCALE_LEVEL) as u8
}

/// The levels of a row as Flatten shows them.
pub fn flattened<const LEVELS: usize>(levels: &[u8; LEVELS]) -> [u8; LEVELS] {
    const SEGMENTS: usize = 10;
    const LOWEST_PERCENT: f64 = 10.0;
    let from_middle = |place: usize| place as f64 - (LEVELS / 2) as f64;
    let mut envelope = Vec::new();
    for segment in 0..SEGMENTS {
        let start = segment * (LEVELS / SEGMENTS);
        let end = if segment + 1 == SEGMENTS {
            LEVELS
        } else {
            start + LEVELS / SEGMENTS
        };
        let part: Vec<f32> = levels[start..end].iter().map(|&l| f32::from(l)).collect();
        let low = percentile(&part, LOWEST_PERCENT);
        for (place, &level) in part.iter().enumerate() {
            if level <= low {
                envelope.push((from_middle(start + place), f64::from(level)));
            }
        }
    }
    let curve = fit_polynomial(&envelope).unwrap_or_default();
    std::array::from_fn(|place| {
        limited(f64::from(levels[place]) - polynomial(&curve, from_middle(place)))
    })
}
