//! The readings of the PC clock: the pair each one gives, and the steps noticed between them.

use crate::limits::clock_correction_limits::MAX_STEP_MS;
use crate::limits::pc_reading_limits::BRACKET_MAX_MS;
use crate::port::{MonotonicMs, TimeOfDayMs};
use crate::seams::PcTimeReading;

/// ShackTime::timeOfDayMs and ShackTime::monotonicMs, the pair of one reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReadingPair {
    pub(crate) time_of_day: TimeOfDayMs,
    pub(crate) monotonic: MonotonicMs,
}

/// What the readings so far leave behind. Each is kept as its offset, the time of day less the
/// monotonic time, which only a move of the PC clock changes.
#[derive(Debug, Default)]
pub(crate) struct PcClockReadings {
    /// The offset of the last reading that did not fail.
    last_good: Option<i64>,
    /// The offset a step is measured from; `None` until a reading does not fail.
    reference: Option<i64>,
}

impl PcClockReadings {
    /// The pair of `reading`, and the step it notices: how far the PC clock moved, in ms,
    /// positive when it was set forward.
    pub(crate) fn take(&mut self, reading: PcTimeReading) -> (ReadingPair, Option<i64>) {
        let monotonic = reading.monotonic;
        if reading.monotonic_after.0 - monotonic.0 > BRACKET_MAX_MS {
            let time_of_day = self.last_good.map_or(reading.time_of_day, |offset| {
                TimeOfDayMs(monotonic.0 + offset)
            });
            return (
                ReadingPair {
                    time_of_day,
                    monotonic,
                },
                None,
            );
        }
        let offset = reading.time_of_day.0 - monotonic.0;
        self.last_good = Some(offset);
        let moved = offset - *self.reference.get_or_insert(offset);
        let step = (moved.abs() > MAX_STEP_MS).then_some(moved);
        if step.is_some() {
            self.reference = Some(offset);
        }
        (
            ReadingPair {
                time_of_day: reading.time_of_day,
                monotonic,
            },
            step,
        )
    }

    /// A request is taken: a step is measured from the last reading that did not fail.
    pub(crate) fn request_taken(&mut self) {
        self.reference = self.last_good;
    }
}

#[cfg(test)]
mod tests;
