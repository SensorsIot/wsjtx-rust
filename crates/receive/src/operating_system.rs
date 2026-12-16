//! WstxCarriers::OperatingSystem as Receive uses it: the fillers of PassedTimeSeam and
//! DecoderPaceSeam.

use std::time::Instant;

use crate::seams::{DecoderPaceSeam, DecoderStep, PassedTimeMs, PassedTimeSeam};

/// The filler of PassedTimeSeam: the PC's monotonic clock, from the moment `new` is called. The
/// time the PC sleeps counts: on Windows Instant reads QueryPerformanceCounter, which includes
/// standby and hibernation (Microsoft, "Acquiring high-resolution time stamps").
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemPassedTime {
    _origin: Instant,
}

impl OperatingSystemPassedTime {
    /// The passed time, 0 at this moment.
    #[allow(clippy::new_without_default)] // It reads a clock, which a default does not tell.
    pub fn new() -> Self {
        todo!()
    }
}

impl PassedTimeSeam for OperatingSystemPassedTime {
    fn read(&self) -> PassedTimeMs {
        todo!()
    }
}

/// The filler of DecoderPaceSeam: the decoder goes on at once.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemDecoderPace;

impl DecoderPaceSeam for OperatingSystemDecoderPace {
    fn reached(&self, step: DecoderStep) {
        let _ = step;
        todo!()
    }
}
