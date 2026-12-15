//! How far the requests that are not coarse may still move the clock correction in their span.

use std::num::NonZeroU32;

use crate::limits::clock_correction_limits::MAX_SLEW_PER_SPAN_MS;
use crate::port::TimeOfDayMs;

/// A span: the length of its period, and which whole multiple of it the span starts at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    period_ms: NonZeroU32,
    number: i64,
}

/// The last span in which the clock correction moved, with the total of the moves in it.
#[derive(Debug, Default)]
pub(crate) struct SlewTotal {
    last: Option<(Span, i64)>,
}

impl SlewTotal {
    /// The part of `difference_ms` the span of `time_of_day` still allows; it counts as moved.
    pub(crate) fn take(
        &mut self,
        difference_ms: i64,
        period_ms: NonZeroU32,
        time_of_day: TimeOfDayMs,
    ) -> i64 {
        let span = Span {
            period_ms,
            number: time_of_day.0.div_euclid(i64::from(period_ms.get())),
        };
        let total = match self.last {
            Some((last, total)) if last == span => total,
            _ => 0,
        };
        let left = MAX_SLEW_PER_SPAN_MS - total;
        let moved = difference_ms.clamp(-left, left);
        // A request that moves nothing leaves the total of the span before it standing.
        if moved != 0 {
            self.last = Some((span, total + moved.abs()));
        }
        moved
    }
}

#[cfg(test)]
mod tests;
