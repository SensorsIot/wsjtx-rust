//! The program that the test target `install` has installed: the assembled product
//! (ShackProgram::start) on COM4 alone, never the plain program.
//!
//! The install tool puts it under the program's name into a folder of the test. Beside that folder
//! the test writes `test-program.txt`: the dataDirectory on the first line, the lock file on the
//! second. Without that file, as `cargo test` starts it, it ends at once.

use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use wsjt_rust_shack::ShackProgram;

#[path = "common/mod.rs"]
mod common;

/// Nothing of a test that was stopped runs longer than this.
const LONGEST: Duration = Duration::from_secs(40 * 60);

fn main() -> ExitCode {
    let program = std::env::current_exe().expect("the running program");
    let folder = program.parent().expect("its folder");
    let told = folder.with_file_name("test-program.txt");
    let Ok(told) = std::fs::read_to_string(told) else {
        return ExitCode::SUCCESS;
    };
    let mut lines = told.lines().map(|line| Path::new(line).to_owned());
    let (Some(data_directory), Some(lock_file)) = (lines.next(), lines.next()) else {
        panic!("test-program.txt names the dataDirectory and the lock file");
    };
    std::thread::spawn(|| {
        std::thread::sleep(LONGEST);
        std::process::exit(1);
    });
    let mut on = common::program::on_the_pc(data_directory, lock_file, || {
        Box::new(wsjt_rust_hamlib::LinkedHamlib::new())
    });
    on.seams.program_directory = folder.to_owned();
    ShackProgram::start(on.seams).wait()
}
