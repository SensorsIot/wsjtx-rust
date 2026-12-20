//! The VerificationCases of the shack that need the assembled program (setup A): every part of the
//! product, with TestFakes only at the OutsideThings and at the clock (`common::program`).
//!
//! No test here starts the plain program: each hands ShackProgram::start a list of serial ports
//! that holds COM4 alone. The one that needs the simulators carries `#[ignore]` and says what must
//! be prepared.

#[path = "../common/mod.rs"]
mod common;

mod tc_005_004_start_end;
mod tc_009_015_emergency_halt;
