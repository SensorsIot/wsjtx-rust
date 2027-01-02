//! WsjtRustShackTime::ShackTime: the part, its CodeSeam filled, its reads and the items it takes.

use crate::port::{
    BandTiming, ClockCorrectionMs, ClockCorrectionRequest, CurrentTimeMs, ReceiveShackTimeValues,
    ShackTimeCondition, SliceTwinTimeValues, StationLetter, TimeConditionValues, TimeOfDayMs,
    TimingEvidence, TxBeginValues,
};
use crate::seams::PcTimeSeam;

/// The OwnStations WsjtRustShack::OwnStation::letter names, A to F.
const STATION_COUNT: usize = 6;

/// The port of WsjtRustShackTime::ShackTime through which it reads, filled by the entry point.
pub struct ShackTimeSeams {
    /// ShackTime::pcTimePort; in the product OperatingSystemPcTime.
    pub pc_time: Box<dyn PcTimeSeam>,
}

/// WsjtRustShackTime::ShackTime ('CL-043-01').
///
/// One serves the whole shack: the entry point gives it the reads of every reader and the items
/// of every OwnStation one after the other. Each read makes one reading of the PC clock, so a
/// reader that needs several values of one moment takes them from one read.
pub struct ShackTime {
    seams: ShackTimeSeams,
    clock_correction: ClockCorrectionMs,
    time_condition: ShackTimeCondition,
    /// The BandTiming kept of each OwnStation, by its letter.
    band_timings: [TimingEvidence; STATION_COUNT],
}

impl ShackTime {
    /// WsjtRustShackTime::ShackTime at the shack's start.
    pub fn new(seams: ShackTimeSeams) -> Self {
        Self {
            seams,
            clock_correction: ClockCorrectionMs(0),
            time_condition: ShackTimeCondition::Synchronized,
            band_timings: [TimingEvidence::NoEvidence; STATION_COUNT],
        }
    }

    /// A read of ShackTime::shackTimePort.
    // WSJT-X divides PC time into periods. A PC clock error would move every OwnStation
    // across the same boundary, so use the correction from the band for both receive
    // and transmit. The slice still dates incoming samples by the unadjusted PC clock.
    pub fn read_shack_time(&self) -> CurrentTimeMs {
        let TimeOfDayMs(time_of_day) = self.seams.pc_time.time_of_day();
        CurrentTimeMs(time_of_day.saturating_add(self.clock_correction.0))
    }

    /// A read of ShackTime::receiveShackTimePort, the same for every OwnStation.
    pub fn read_receive_shack_time(&self) -> ReceiveShackTimeValues {
        ReceiveShackTimeValues {
            current_time: self.read_shack_time(),
            clock_correction: self.clock_correction,
        }
    }

    /// A read of ShackTime::sliceTwinTimePort.
    pub fn read_slice_twin_time(&self) -> SliceTwinTimeValues {
        SliceTwinTimeValues {
            time_of_day: self.seams.pc_time.time_of_day(),
        }
    }

    /// A read of ShackTime::timeConditionPort.
    pub fn read_time_condition(&self) -> TimeConditionValues {
        TimeConditionValues {
            current_time: self.read_shack_time(),
            time_condition: self.time_condition,
        }
    }

    /// A read of ShackTime::txBeginPort.
    pub fn read_tx_begin(&self) -> TxBeginValues {
        TxBeginValues {
            current_time: self.read_shack_time(),
            time_condition: self.time_condition,
        }
    }

    /// ShackTime::receiveShackTimePort.bandTiming, over the end of `own_station`.
    pub fn band_timing(&mut self, own_station: StationLetter, band_timing: BandTiming) {
        self.band_timings[index_of(own_station)] = band_timing.evidence;
        if band_timing.evidence == TimingEvidence::StationDecoded {
            self.time_condition = ShackTimeCondition::Synchronized;
        } else if self.rhythm_off_stands() {
            self.time_condition = ShackTimeCondition::Unsynchronized;
        }
    }

    /// ShackTime::receiveShackTimePort.clockCorrectionRequest, over the end of `own_station`. It
    /// has no answer; what became of it shows at the next read.
    pub fn clock_correction_request(
        &mut self,
        own_station: StationLetter,
        request: ClockCorrectionRequest,
    ) {
        let asks_without_a_station_decoded =
            self.band_timings[index_of(own_station)] != TimingEvidence::StationDecoded;
        if asks_without_a_station_decoded && self.any_kept(TimingEvidence::StationDecoded) {
            return;
        }
        self.clock_correction = request.clock_correction;
        // Found on the shack time that stood before: it says nothing about the new one.
        for kept in &mut self.band_timings {
            if *kept == TimingEvidence::RhythmOff {
                *kept = TimingEvidence::NoEvidence;
            }
        }
    }

    fn rhythm_off_stands(&self) -> bool {
        self.any_kept(TimingEvidence::RhythmOff) && !self.any_kept(TimingEvidence::StationDecoded)
    }

    fn any_kept(&self, evidence: TimingEvidence) -> bool {
        self.band_timings.contains(&evidence)
    }
}

fn index_of(own_station: StationLetter) -> usize {
    match own_station {
        StationLetter::A => 0,
        StationLetter::B => 1,
        StationLetter::C => 2,
        StationLetter::D => 3,
        StationLetter::E => 4,
        StationLetter::F => 5,
    }
}
