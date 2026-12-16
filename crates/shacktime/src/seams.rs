//! The CodeSeam of ShackTime: the PC clock it reads.

use crate::port::TimeOfDayMs;

/// ShackTime::pcTimePort (~WstxPCClock::PCTimePort). OperatingSystemPcTime fills it.
pub trait PcTimeSeam {
    /// PCTimePort::timeOfDayMs, read now, rounded down to whole ms.
    fn time_of_day(&self) -> TimeOfDayMs;
}
