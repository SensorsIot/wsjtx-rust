//! The CodeSeam of ShackTime: the PC clock it reads. It is `Send`, so that the entry point may
//! share ShackTime between threads.

use crate::port::TimeOfDayMs;

/// ShackTime::pcTimePort (~WsjtRustPCClock::PCTimePort). OperatingSystemPcTime fills it.
pub trait PcTimeSeam: Send {
    /// PCTimePort::timeOfDayMs, read now, rounded down to whole ms.
    fn time_of_day(&self) -> TimeOfDayMs;
}
