//! WsjtRustShackTime::ShackTime.

#![forbid(unsafe_code)]

mod operating_system;
mod part;
mod port;
mod seams;

pub use operating_system::OperatingSystemPcTime;
pub use part::{ShackTime, ShackTimeSeams};
pub use port::{
    BandTiming, ClockCorrectionMs, ClockCorrectionRequest, CurrentTimeMs, ReceiveShackTimeValues,
    ShackTimeCondition, SliceTwinTimeValues, StationLetter, TimeConditionValues, TimeOfDayMs,
    TimingEvidence, TxBeginValues,
};
pub use seams::PcTimeSeam;
