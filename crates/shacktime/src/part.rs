//! WstxShackTime::ShackTime: the part, its CodeSeams filled, its reads and the item it takes.

use crate::port::{
    ClockCorrectionRequest, CurrentTimeMs, ReceiveShackTimeValues, SliceTwinTimeValues,
    TimeConditionValues, TxBeginValues,
};
use crate::seams::{PcTimeSeam, ReceiveShackTimeSeam};

/// The ports of WstxShackTime::ShackTime through which it reads and sends, filled by the entry
/// point.
pub struct ShackTimeSeams {
    /// ShackTime::pcTimePort.
    pub pc_time: Box<dyn PcTimeSeam>,
    /// ShackTime::receiveShackTimePort, its out item: one for the receive of each station of
    /// the shack.
    pub receives: Vec<Box<dyn ReceiveShackTimeSeam>>,
}

/// WstxShackTime::ShackTime ('CL-043-01').
///
/// One serves the whole shack: the entry point gives it the reads of every reader and the
/// requests of every station one after the other. Each read and each request makes one reading,
/// so a reader that needs several values of one moment takes them from one read.
pub struct ShackTime {
    _seams: ShackTimeSeams,
}

impl ShackTime {
    /// WstxShackTime::ShackTime at the shack's start. It makes no reading of the PC clock.
    pub fn new(seams: ShackTimeSeams) -> Self {
        let _ = seams;
        todo!()
    }

    /// A read of ShackTime::shackTimePort.
    pub fn read_shack_time(&mut self) -> CurrentTimeMs {
        todo!()
    }

    /// A read of ShackTime::receiveShackTimePort.
    pub fn read_receive_shack_time(&mut self) -> ReceiveShackTimeValues {
        todo!()
    }

    /// A read of ShackTime::sliceTwinTimePort.
    pub fn read_slice_twin_time(&mut self) -> SliceTwinTimeValues {
        todo!()
    }

    /// A read of ShackTime::timeConditionPort.
    pub fn read_time_condition(&mut self) -> TimeConditionValues {
        todo!()
    }

    /// A read of ShackTime::txBeginPort.
    pub fn read_tx_begin(&mut self) -> TxBeginValues {
        todo!()
    }

    /// ShackTime::receiveShackTimePort.clockCorrectionRequest, of any station's receive. It has
    /// no answer; what became of it shows at the next read.
    pub fn clock_correction_request(&mut self, request: ClockCorrectionRequest) {
        let _ = request;
        todo!()
    }
}
