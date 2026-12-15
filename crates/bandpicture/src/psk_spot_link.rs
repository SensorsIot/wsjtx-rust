//! WstxBandPicture::PSKSpotLink: the session with the broker of PSK Reporter's spots.

use std::sync::Arc;

use crate::port::{FeedCondition, PSKSpot};
use crate::seams::{
    AcceptedRootsSeam, FeedInputs, MonotonicMs, NameResolutionSeam, PskSpotsSeam, RootCertificate,
};

/// WstxBandPicture::PSKSpotLink ('CL-039-27'), the filler of PskSpotsSeam. Each band picture has
/// one of its own.
pub struct PSKSpotLink {
    _name_resolution: Arc<dyn NameResolutionSeam>,
    _accepted_roots: Box<dyn AcceptedRootsSeam>,
}

impl PSKSpotLink {
    /// The connection before its first attempt, its FeedCondition off. It reaches the network
    /// in `run` only.
    ///
    /// The TCP connection goes to the addresses `name_resolution` gives. The certificate chain
    /// is checked for the host the resolution was asked for, whatever its addresses, and for
    /// the PC clock's date.
    pub fn new(
        name_resolution: Arc<dyn NameResolutionSeam>,
        accepted_roots: Box<dyn AcceptedRootsSeam>,
    ) -> Self {
        let _ = (name_resolution, accepted_roots);
        todo!()
    }
}

impl PskSpotsSeam for PSKSpotLink {
    fn run(&mut self, inputs: &FeedInputs, now: MonotonicMs) -> Vec<PSKSpot> {
        let _ = (inputs, now);
        todo!()
    }

    fn feed_condition(&self) -> FeedCondition {
        todo!()
    }
}

/// The filler of AcceptedRootsSeam: ISRG Root X1 and X2, built into the program.
#[derive(Debug, Clone, Copy)]
pub struct BuiltInRoots;

impl AcceptedRootsSeam for BuiltInRoots {
    fn accepted_roots(&self) -> Vec<RootCertificate> {
        todo!()
    }
}
