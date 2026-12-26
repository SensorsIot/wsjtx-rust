//! The program that the test target `install` has installed: the assembled product
//! (ShackProgram::start) on the IC-7300 simulator's port or address alone, never the plain program.
//!
//! The install tool puts it under the program's name into a folder of the test. Beside that folder
//! the test writes `test-program.txt`: the dataDirectory on the first line, the lock file on the
//! second, the address of the band's sound on the third, the simulator's serial port or address, as
//! the test was given it, on the fourth. Without that file, as `cargo test` starts it, it ends at
//! once. Where the band's sound was lost, it writes the reason to `sound-lost.txt` beside that file
//! as it ends.

use std::process::ExitCode;
use std::time::Duration;

use wsjt_rust_shack::ShackProgram;

#[path = "common/mod.rs"]
mod common;

use common::band_sound::BandSound;

/// Nothing of a test that was stopped runs longer than this.
const LONGEST: Duration = Duration::from_secs(40 * 60);

fn main() -> ExitCode {
    let program = std::env::current_exe().expect("the running program");
    let folder = program.parent().expect("its folder");
    let told = folder.with_file_name("test-program.txt");
    let Ok(told) = std::fs::read_to_string(told) else {
        return ExitCode::SUCCESS;
    };
    let [data_directory, lock_file, address, port] = told.lines().collect::<Vec<_>>()[..] else {
        panic!(
            "test-program.txt names the dataDirectory, the lock file, the band's sound, the port"
        );
    };
    std::thread::spawn(|| {
        std::thread::sleep(LONGEST);
        std::process::exit(1);
    });
    let sound = BandSound::join(address).expect("the band's sound");
    let (data_directory, lock_file) = (data_directory.into(), lock_file.into());
    let mut on = common::program::on_the_pc(&sound, port, data_directory, lock_file, || {
        Box::new(wsjt_rust_hamlib::LinkedHamlib::new())
    });
    on.seams.program_directory = folder.to_owned();
    let ended = ShackProgram::start(on.seams).wait();
    if let Some(lost) = sound.lost() {
        std::fs::write(folder.with_file_name("sound-lost.txt"), lost).expect("the loss written");
    }
    ended
}
