//! WstxPCClock::PCTimeLink, carried by WstxCarriers::OperatingSystem: the filler of PcTimeSeam.

use crate::seams::{PcTimeReading, PcTimeSeam};

/// The filler of PcTimeSeam: the clock of the PC the shack runs on.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemPcTime;

impl PcTimeSeam for OperatingSystemPcTime {
    fn read(&self) -> PcTimeReading {
        todo!()
    }
}
