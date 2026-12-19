//! What the shack and the operator link need of the PC, as the product fills it.

use std::path::PathBuf;

use crate::operator_link::{AppWindowSeam, TrafficLine, TrafficLogSeam};
use crate::shack::{OtherShackSeam, PassedTimeMs, PassedTimeSeam, PcSessionSeam};

/// OtherShackSeam by a file every user of the PC reaches, opened so that no other process opens
/// it: the operating system gives it back however the process ends.
pub struct OperatingSystemOtherShack {
    _file: PathBuf,
}

impl OperatingSystemOtherShack {
    /// Nothing is claimed yet.
    pub fn new() -> Self {
        todo!()
    }
}

impl Default for OperatingSystemOtherShack {
    fn default() -> Self {
        Self::new()
    }
}

impl OtherShackSeam for OperatingSystemOtherShack {
    fn claim(&mut self) -> bool {
        todo!()
    }
}

/// PcSessionSeam by a window that is not shown, on a thread of its own.
pub struct OperatingSystemPcSession {
    _private: (),
}

impl OperatingSystemPcSession {
    /// Follows the session from now on.
    pub fn new() -> Self {
        todo!()
    }
}

impl Default for OperatingSystemPcSession {
    fn default() -> Self {
        Self::new()
    }
}

impl PcSessionSeam for OperatingSystemPcSession {
    fn ends(&self) -> bool {
        todo!()
    }

    fn released(&mut self) {
        todo!()
    }
}

/// PassedTimeSeam by the PC's monotonic clock.
pub struct OperatingSystemPassedTime {
    _private: (),
}

impl OperatingSystemPassedTime {
    /// The passed time counts from now.
    pub fn new() -> Self {
        todo!()
    }
}

impl Default for OperatingSystemPassedTime {
    fn default() -> Self {
        Self::new()
    }
}

impl PassedTimeSeam for OperatingSystemPassedTime {
    fn read(&self) -> PassedTimeMs {
        todo!()
    }
}

/// AppWindowSeam by `msedge --app=<origin>`, else the default browser.
pub struct OperatingSystemAppWindow;

impl AppWindowSeam for OperatingSystemAppWindow {
    fn open(&mut self, origin: &str) {
        todo!()
    }
}

/// TrafficLogSeam by the file LinkTrafficLog::fileName in the program's directory, written on a
/// thread of its own.
pub struct ProgramDirectoryLog {
    _folder: PathBuf,
}

impl ProgramDirectoryLog {
    /// The log in the directory.
    pub fn new(program_directory: PathBuf) -> Self {
        todo!()
    }
}

impl TrafficLogSeam for ProgramDirectoryLog {
    fn line(&mut self, line: TrafficLine) {
        todo!()
    }
}
