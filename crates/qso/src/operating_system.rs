//! WstxCarriers::OperatingSystem as the QSO uses it.

use crate::seams::RandomSeam;

/// The filler of RandomSeam.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemRandom;

impl RandomSeam for OperatingSystemRandom {
    fn random_u64(&mut self) -> u64 {
        todo!()
    }
}
