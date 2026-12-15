//! WstxShackTime::ShackTime.

#![forbid(unsafe_code)]

mod limits;
mod operating_system;
mod part;
mod port;
mod seams;

pub use limits::{clock_correction_limits, pc_reading_limits};
pub use operating_system::OperatingSystemPcTime;
pub use part::{ShackTime, ShackTimeSeams};
pub use port::{
    ClockCorrectionMs, ClockCorrectionRequest, CurrentTimeMs, MonotonicMs, PCClockStepped,
    ReceiveShackTimeValues, ShackTimeCondition, SliceTwinTimeValues, TimeConditionValues,
    TimeOfDayMs, TxBeginValues,
};
pub use seams::{PcTimeReading, PcTimeSeam, ReceiveShackTimeSeam};
