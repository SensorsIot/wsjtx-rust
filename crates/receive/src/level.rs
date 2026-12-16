//! Receive::receiveLevelDb and its mark ('CL-006-09').

use crate::limits::level_marks::{HIGH_ABOVE_DB, LOW_BELOW_DB};
use crate::limits::receive_level_scale::{FULL_SCALE, LEVEL_SECONDS, MAX_DB};
use crate::math::decibels;
use crate::port::LevelMark;
use crate::seams::PassedTimeMs;

#[cfg(test)]
mod tests;

/// The receive level and the samples of its next value.
#[derive(Debug, Default)]
pub struct Level {
    value_db: Option<i32>,
    /// The samples since the previous value; none while nothing is measured.
    measured: Option<Measured>,
}

impl Level {
    /// No value, and nothing measured.
    pub const NONE: Self = Self {
        value_db: None,
        measured: None,
    };
}

#[derive(Debug)]
struct Measured {
    since: PassedTimeMs,
    /// The sum of the squares, full scale 1.
    energy: f64,
    samples: u64,
}

impl Level {
    /// The value.
    pub fn value_db(&self) -> Option<i32> {
        self.value_db
    }

    /// The mark of the value.
    pub fn mark(&self) -> Option<LevelMark> {
        match self.value_db? {
            value if value < LOW_BELOW_DB => Some(LevelMark::Low),
            value if value > HIGH_ABOVE_DB => Some(LevelMark::High),
            _ => None,
        }
    }

    /// Ends the measuring; the next block starts it again.
    pub fn halt(&mut self) {
        *self = Self::default();
    }

    /// Starts the measuring again.
    pub fn start(&mut self, now: PassedTimeMs) {
        self.value_db = None;
        self.measured = Some(Measured::since(now));
    }

    /// Takes the samples of a block that is measured.
    pub fn take(&mut self, samples: &[f32], now: PassedTimeMs) {
        let measured = self.measured.get_or_insert_with(|| Measured::since(now));
        measured.energy += samples.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>();
        measured.samples += samples.len() as u64;
        if now.0 - measured.since.0 >= LEVEL_SECONDS * 1000 && measured.samples > 0 {
            let full_scale = f64::from(FULL_SCALE);
            let power = measured.energy / measured.samples as f64 * full_scale * full_scale;
            let level = decibels(power).round().clamp(0.0, f64::from(MAX_DB));
            self.value_db = Some(level as i32);
            self.measured = Some(Measured::since(now));
        }
    }
}

impl Measured {
    fn since(now: PassedTimeMs) -> Self {
        Self {
            since: now,
            energy: 0.0,
            samples: 0,
        }
    }
}
