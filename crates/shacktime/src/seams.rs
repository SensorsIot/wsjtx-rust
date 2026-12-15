//! The CodeSeams of ShackTime: the PC clock it reads, and each receive it tells of a step.

use crate::port::{MonotonicMs, PCClockStepped, TimeOfDayMs};

/// ShackTime::pcTimePort (~WstxPCClock::PCTimePort).
pub trait PcTimeSeam {
    /// PCTimePort::monotonicMs and timeOfDayMs, read now, once for each call: the shack time
    /// calls it once for each reading 'CL-043-01' names, and at no other time. Whether the
    /// reading failed is the shack time's to judge.
    fn read(&self) -> PcTimeReading;
}

/// The time of day with the monotonic time read before it and again after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PcTimeReading {
    /// The monotonic time before the time of day, rounded down to whole ms: the monotonic time
    /// of the reading.
    pub monotonic: MonotonicMs,
    /// The time of day, rounded down to whole ms.
    pub time_of_day: TimeOfDayMs,
    /// The monotonic time after the time of day, rounded up to whole ms, so that the bracket
    /// from `monotonic` never looks shorter than it was. It serves to judge the bracket only.
    pub monotonic_after: MonotonicMs,
}

/// The out item of ShackTime::receiveShackTimePort, to one station's receive.
pub trait ReceiveShackTimeSeam {
    /// ReceiveShackTimePort::pcClockStepped. It comes during the read or the request that
    /// notices the step, whoever made it, so the filler calls no operation of ShackTime in it.
    fn pc_clock_stepped(&mut self, stepped: PCClockStepped);
}
