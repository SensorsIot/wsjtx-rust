//! WstxQSO::FoxVerificationLink: the foxVerification connection, HTTP over TLS ('CL-024-07').

use wstx_bandpicture::RootCertificate;

use crate::port::{FoxVerificationAnswer, FoxVerificationQuery};
use crate::seams::FoxVerificationSeam;

/// The filler of FoxVerificationSeam. Each query is carried on a thread of its own.
pub struct FoxVerificationLink {}

impl FoxVerificationLink {
    /// The connection of a program of `program_version`, which its User-Agent names. The chain of
    /// the Fox verifier's certificate ends at one of `accepted_roots`.
    pub fn new(program_version: &str, accepted_roots: Vec<RootCertificate>) -> Self {
        let _ = (program_version, accepted_roots);
        todo!()
    }
}

impl FoxVerificationSeam for FoxVerificationLink {
    fn query(&mut self, _url: &str, _query: FoxVerificationQuery) {
        todo!()
    }

    fn answers(&mut self) -> Vec<FoxVerificationAnswer> {
        todo!()
    }
}
