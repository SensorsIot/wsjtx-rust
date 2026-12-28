//! The dataDirectory made ready at the start ('CL-005-19').

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The dataDirectory's folder of the radio link log and the journal.
const LOGS: &str = "Logs";

/// The folder of the radio link log and the journal in the dataDirectory.
pub(crate) fn logs(data_directory: &Path) -> PathBuf {
    data_directory.join(LOGS)
}

/// Creates the dataDirectory and its folder of logs where they are not there; an error where the
/// dataDirectory cannot be created.
pub(crate) fn make_ready(data_directory: &Path) -> io::Result<()> {
    fs::create_dir_all(data_directory)?;
    // Without it only lines of the radio link log and of the journal are lost.
    let _ = fs::create_dir(logs(data_directory));
    Ok(())
}
