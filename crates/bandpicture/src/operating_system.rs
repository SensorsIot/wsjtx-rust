//! WstxCarriers::OperatingSystem as the band picture uses it: the fillers of NameResolutionSeam
//! and RandomSeam.

use std::io;
use std::net::SocketAddr;

use crate::seams::{NameResolutionSeam, RandomSeam};

/// The filler of NameResolutionSeam: the operating system resolves the name.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemNameResolution;

impl NameResolutionSeam for OperatingSystemNameResolution {
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        let _ = (host, port);
        todo!()
    }
}

/// The filler of RandomSeam.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemRandom;

impl RandomSeam for OperatingSystemRandom {
    fn random_u32(&mut self) -> u32 {
        todo!()
    }
}
