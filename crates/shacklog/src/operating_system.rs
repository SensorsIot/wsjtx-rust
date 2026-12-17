//! The product's fillers of the CodeSeams that reach the PC: the folder of the kept records, UDP,
//! TQSL's process, the upload file, the passed time, the shack time and the random source.

use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use wstx_settings::OperatingSystemRandom;
use wstx_shacktime::{CurrentTimeMs, ShackTime};

use crate::seams::{
    FileNotWritten, LinkOpening, PassedTimeMs, PassedTimeSeam, RandomSeam, ShackTimeSeam,
    StoreSeam, TqslCommand, TqslProcess, TqslSeam, UdpLink, UdpSeam, UploadFileSeam,
};

/// StoreSeam on a folder of the PC. It creates no folder: a call on a folder that is not there
/// is refused.
pub struct LogFolder {
    _inside: (),
}

impl LogFolder {
    /// The folder `folder`: the path of SettingsPort::runDirectory, or the program's directory
    /// where it has none, as the entry point takes it at the shack's start.
    pub fn new(folder: PathBuf) -> Self {
        let _ = folder;
        todo!()
    }
}

impl StoreSeam for LogFolder {
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>> {
        let _ = name;
        todo!()
    }

    fn write(&mut self, name: &str, content: &[u8]) -> io::Result<()> {
        let _ = (name, content);
        todo!()
    }

    fn append(&mut self, name: &str, content: &[u8]) -> io::Result<()> {
        let _ = (name, content);
        todo!()
    }

    fn replace(&mut self, from: &str, to: &str) -> io::Result<()> {
        let _ = (from, to);
        todo!()
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        let _ = name;
        todo!()
    }
}

/// UdpSeam on the PC's UDP sockets.
pub struct OperatingSystemUdp {
    _inside: (),
}

impl OperatingSystemUdp {
    /// The PC's UDP.
    pub fn new() -> Self {
        todo!()
    }
}

impl Default for OperatingSystemUdp {
    fn default() -> Self {
        Self::new()
    }
}

impl UdpSeam for OperatingSystemUdp {
    fn open(&mut self, opening: &LinkOpening) -> io::Result<Box<dyn UdpLink>> {
        let _ = opening;
        todo!()
    }
}

/// TqslSeam on the PC's processes.
pub struct OperatingSystemTqsl {
    _inside: (),
}

impl OperatingSystemTqsl {
    /// The PC's processes.
    pub fn new() -> Self {
        todo!()
    }
}

impl Default for OperatingSystemTqsl {
    fn default() -> Self {
        Self::new()
    }
}

impl TqslSeam for OperatingSystemTqsl {
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>> {
        let _ = command;
        todo!()
    }
}

/// UploadFileSeam on a folder of the PC.
pub struct UploadFolder {
    _inside: (),
}

impl UploadFolder {
    /// The folder `folder`, which the entry point names, in which each upload file stands.
    pub fn new(folder: PathBuf) -> Self {
        let _ = folder;
        todo!()
    }
}

impl UploadFileSeam for UploadFolder {
    fn write(&mut self, text: &str) -> Result<PathBuf, FileNotWritten> {
        let _ = text;
        todo!()
    }

    fn remove(&mut self, path: &Path) -> io::Result<()> {
        let _ = path;
        todo!()
    }
}

/// The filler of PassedTimeSeam: the PC's monotonic clock, from the moment `new` is called. The
/// time the PC sleeps counts.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemPassedTime {
    _inside: (),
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

/// The shack's one ShackTime, which the entry point shares among its readers.
impl ShackTimeSeam for Rc<RefCell<ShackTime>> {
    fn current_time(&self) -> CurrentTimeMs {
        todo!()
    }
}

impl RandomSeam for OperatingSystemRandom {
    fn random_u32(&mut self) -> u32 {
        todo!()
    }
}
