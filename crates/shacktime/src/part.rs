//! WstxShackTime::ShackTime: the part, its CodeSeam filled, its reads and the items it takes.

use crate::port::{
    BandTiming, ClockCorrectionRequest, CurrentTimeMs, ReceiveShackTimeValues, SliceTwinTimeValues,
    StationLetter, TimeConditionValues, TxBeginValues,
};
use crate::seams::PcTimeSeam;

/// The port of WstxShackTime::ShackTime through which it reads, filled by the entry point.
pub struct ShackTimeSeams {
    /// ShackTime::pcTimePort; in the product OperatingSystemPcTime.
    pub pc_time: Box<dyn PcTimeSeam>,
}

/// WstxShackTime::ShackTime ('CL-043-01').
///
/// One serves the whole shack: the entry point gives it the reads of every reader and the items
/// of every station one after the other. Each read makes one reading of the PC clock, so a
/// reader that needs several values of one moment takes them from one read.
pub struct ShackTime {
    _seams: ShackTimeSeams,
}

impl ShackTime {
    /// WstxShackTime::ShackTime at the shack's start.
    pub fn new(seams: ShackTimeSeams) -> Self {
        let _ = seams;
        todo!()
    }

    /// A read of ShackTime::shackTimePort.
    pub fn read_shack_time(&self) -> CurrentTimeMs {
        todo!()
    }

    /// A read of ShackTime::receiveShackTimePort, the same for every station.
    pub fn read_receive_shack_time(&self) -> ReceiveShackTimeValues {
        todo!()
    }

    /// A read of ShackTime::sliceTwinTimePort.
    pub fn read_slice_twin_time(&self) -> SliceTwinTimeValues {
        todo!()
    }

    /// A read of ShackTime::timeConditionPort.
    pub fn read_time_condition(&self) -> TimeConditionValues {
        todo!()
    }

    /// A read of ShackTime::txBeginPort.
    pub fn read_tx_begin(&self) -> TxBeginValues {
        todo!()
    }

    /// ShackTime::receiveShackTimePort.bandTiming, over the end of `station`.
    pub fn band_timing(&mut self, station: StationLetter, band_timing: BandTiming) {
        let _ = (station, band_timing);
        todo!()
    }

    /// ShackTime::receiveShackTimePort.clockCorrectionRequest, over the end of `station`. It has
    /// no answer; what became of it shows at the next read.
    pub fn clock_correction_request(
        &mut self,
        station: StationLetter,
        request: ClockCorrectionRequest,
    ) {
        let _ = (station, request);
        todo!()
    }
}
