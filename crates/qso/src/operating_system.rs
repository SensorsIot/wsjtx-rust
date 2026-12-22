//! WsjtRustCarriers::OperatingSystem as the QSO uses it.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use crate::seams::RandomSeam;

/// The filler of RandomSeam.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemRandom;

impl RandomSeam for OperatingSystemRandom {
    fn random_u64(&mut self) -> u64 {
        // The keys of a RandomState come from the random source of the operating system, and the
        // keyed hash spreads them over all values.
        RandomState::new().build_hasher().finish()
    }
}
