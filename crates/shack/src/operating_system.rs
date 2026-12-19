//! What the shack and the operator link need of the PC, as the product fills it.

use std::io;
use std::path::PathBuf;

use crate::operator_link::{AppWindowSeam, StartProgramSeam, TrafficLine, TrafficLogSeam};
use crate::shack::{OtherShackSeam, PassedTimeMs, PassedTimeSeam, PcSessionSeam};

/// OtherShackSeam by a file every user of the PC reaches, opened so that no other process opens
/// it: the operating system gives it back however the process ends.
pub struct OperatingSystemOtherShack {
    _file: PathBuf,
}

impl OperatingSystemOtherShack {
    /// The product's file, the same for every user of the PC. Nothing is claimed yet.
    pub fn new() -> Self {
        todo!()
    }

    /// Another file in its place, so that a claim meets only those on the same file. Nothing is
    /// claimed yet.
    pub fn at(file: PathBuf) -> Self {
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

/// AppWindowSeam by the program `msedge` with the argument `--app=<origin>`; where that does not
/// start, by `explorer` with the argument `<origin>`, which opens it in the default browser.
pub struct OperatingSystemAppWindow {
    _start_program: Box<dyn StartProgramSeam>,
}

impl OperatingSystemAppWindow {
    /// Nothing is opened yet; in the product with OperatingSystemStartProgram.
    pub fn new(start_program: Box<dyn StartProgramSeam>) -> Self {
        todo!()
    }
}

impl AppWindowSeam for OperatingSystemAppWindow {
    fn open(&mut self, origin: &str) {
        todo!()
    }
}

/// StartProgramSeam by the PC, which finds a program on its search path and among the programs
/// registered by their names (App Paths), where Edge stands.
pub struct OperatingSystemStartProgram;

impl StartProgramSeam for OperatingSystemStartProgram {
    fn start(&mut self, program: &str, arguments: &[String]) -> io::Result<()> {
        todo!()
    }
}

/// TrafficLogSeam by the file LinkTrafficLog::fileName in the program's directory, written on a
/// thread of its own: each TrafficLine::text with a line feed. The bytes of a file that is already
/// there count towards LinkTrafficLog::rotateBytes. Dropping the log writes the lines that still
/// wait and returns once they are written or lost.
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
