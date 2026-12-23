//! What stands behind the FlexRadio's seam while its link is not there: no FlexRadio is ever found.

use wsjt_rust_radiocontroller::{
    AudioPacket, FlexCommand, FlexPlace, FlexReport, FlexSessionSeam, FlexSetup, SessionEnd,
};
use wsjt_rust_shacktime::TimeOfDayMs;

/// FlexSessionSeam without a FlexRadio. It opens no socket.
#[derive(Default)]
pub(super) struct NoFlexRadio {
    reports: Vec<FlexReport>,
}

impl FlexSessionSeam for NoFlexRadio {
    fn begin_search(&mut self, _place: FlexPlace) {
        self.reports
            .push(FlexReport::Ended(SessionEnd::RadioNotFound));
    }

    fn begin_attempt(&mut self, _setup: FlexSetup) {
        self.reports
            .push(FlexReport::Ended(SessionEnd::RadioNotFound));
    }

    /// No session ever opens, so none comes.
    fn begin_command(&mut self, _command: FlexCommand) {}

    fn close(&mut self) {
        self.reports = vec![FlexReport::Closed];
    }

    fn reports(&mut self) -> Vec<FlexReport> {
        std::mem::take(&mut self.reports)
    }

    fn audio_packets(&mut self, _letter: char, _now: TimeOfDayMs) -> Vec<AudioPacket> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests;
