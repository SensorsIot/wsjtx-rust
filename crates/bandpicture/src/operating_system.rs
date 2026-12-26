//! WsjtRustCarriers::OperatingSystem as the band picture uses it: the fillers of NameResolutionSeam
//! and RandomSeam, and the passed time of ShackTimeSeam.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use crate::seams::{MonotonicMs, NameResolutionSeam, RandomSeam};

/// What gives ShackTimeReading::monotonic in the product: the PC's monotonic clock, from the
/// moment `new` is called. The time the PC sleeps counts: on Windows Instant reads
/// QueryPerformanceCounter, which includes standby and hibernation (Microsoft, "Acquiring
/// high-resolution time stamps").
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemPassedTime {
    origin: Instant,
}

impl OperatingSystemPassedTime {
    /// The passed time, 0 at this moment.
    #[allow(
        clippy::new_without_default,
        reason = "it reads a clock, which a default does not tell"
    )]
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }

    /// The passed time, read now.
    pub fn read(&self) -> MonotonicMs {
        let passed = self.origin.elapsed().as_millis();
        MonotonicMs(passed.try_into().unwrap_or(i64::MAX))
    }
}

/// The filler of NameResolutionSeam: the operating system resolves the name.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemNameResolution;

impl NameResolutionSeam for OperatingSystemNameResolution {
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        Ok((host, port).to_socket_addrs()?.collect())
    }
}

/// Starts to resolve a name on a thread of its own. The answer comes over the Receiver, which
/// is disconnected without one where the thread could not start.
pub(crate) fn begin_to_resolve(
    name_resolution: &Arc<dyn NameResolutionSeam>,
    host: &str,
    port: u16,
) -> Receiver<io::Result<Vec<SocketAddr>>> {
    let (answer, answered) = mpsc::channel();
    let name_resolution = Arc::clone(name_resolution);
    let host = host.to_owned();
    let thread = thread::Builder::new().name("psk-name-resolution".to_owned());
    let _ = thread.spawn(move || {
        // Who asked may have given up meanwhile; the answer is then for nobody.
        let _ = answer.send(name_resolution.resolve(&host, port));
    });
    answered
}

/// The filler of RandomSeam.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemRandom;

impl RandomSeam for OperatingSystemRandom {
    /// The keyed hash of nothing, whose key std draws from the operating system's random source.
    fn random_u32(&mut self) -> u32 {
        RandomState::new().build_hasher().finish() as u32
    }
}
