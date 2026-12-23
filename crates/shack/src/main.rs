//! The program's entry point: the shack with its real parts, its links and the PC behind its
//! CodeSeams.

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    wsjt_rust_shack::run()
}
