//! The dataDirectory made ready at the start: created ('CL-005-19'), and given the files an earlier
//! version kept in the program's directory, all of them or none ('CL-005-20').
//!
//! The files taken over are first written whole into a folder of their own in the dataDirectory.
//! Then a record names them, and each is moved to its place; the renaming of the record is the one
//! moment at which they are taken over. While the record stands, a file it names that is not in
//! that folder is one the taking over has put into its place: to undo it, the file is moved back.
//! So a file somebody else has put there meanwhile is never taken for one of them.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use wsjt_rust_settings::{is_settings_file, settings_to_take_over, ContentToTakeOver, FileFailure};
use wsjt_rust_shacklog::is_log_file;

use crate::limits::link_traffic_log;
use crate::operating_system::OLDER_FILE_NAME;

/// The dataDirectory's folder of the link byte log and the radio link log.
const LOGS: &str = "Logs";
/// The folder in the dataDirectory where the files wait to be put into their places.
const STAGING: &str = "taking_over";
/// The record in that folder: the names of the files, a line each.
const RECORD: &str = "files.txt";
/// The record while it is written.
const WAITING_RECORD: &str = "files.new.txt";
/// The record of files that are taken over, until the folder is cleared.
const ENDED_RECORD: &str = "files.ended.txt";

/// Moves a file of a taking over ('CL-005-19'): into its place in the dataDirectory, or back out of
/// it. The SysmlModel has no port or part for it. The product fills it with an
/// OperatingSystemFileMove.
pub trait FileMoveSeam {
    /// Moves the file `from` to `to`, where none stands, in one step: after an error it is where it
    /// was.
    fn move_file(&mut self, from: &Path, to: &Path) -> io::Result<()>;
}

/// FileMoveSeam by the PC's renaming of a file.
pub struct OperatingSystemFileMove;

impl FileMoveSeam for OperatingSystemFileMove {
    fn move_file(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }
}

/// The folder of the link byte log and the radio link log in the dataDirectory.
pub(crate) fn logs(data_directory: &Path) -> PathBuf {
    data_directory.join(LOGS)
}

/// Makes the dataDirectory ready; an error names the file or directory that kept it from that.
pub(crate) fn make_ready(
    data_directory: &Path,
    program_directory: &Path,
    file_move: &mut dyn FileMoveSeam,
) -> Result<(), FileFailure> {
    let at_data = FileFailure::at(data_directory);
    fs::create_dir_all(data_directory).map_err(&at_data)?;
    // Without it only lines of these two logs are lost.
    let _ = fs::create_dir(logs(data_directory));
    let mut taking_over = TakingOver {
        data: data_directory,
        staging: data_directory.join(STAGING),
        file_move,
    };
    taking_over.undo()?;
    let names = names_in(data_directory).map_err(&at_data)?;
    let holds_one = names
        .iter()
        .any(|name| is_settings_file(name) || is_log_file(name));
    if holds_one || same_directory(data_directory, program_directory) {
        return Ok(());
    }
    let files = files_of(program_directory, data_directory)?;
    if files.is_empty() {
        return Ok(());
    }
    let made = taking_over.make(&files);
    if made.is_err() {
        // What cannot be undone now is undone at the next start.
        let _ = taking_over.undo();
    }
    made
}

/// A file to take over: its name and what it holds.
type FileOf = (String, ContentToTakeOver);

/// The files of an earlier version in the program's directory.
fn files_of(program_directory: &Path, data_directory: &Path) -> Result<Vec<FileOf>, FileFailure> {
    let names = names_in(program_directory).map_err(FileFailure::at(program_directory))?;
    let settings = settings_to_take_over(program_directory, data_directory)?;
    let settings = settings
        .into_iter()
        .map(|file| (file.file_name, file.content));
    let logs = names
        .into_iter()
        .filter(|name| is_log_file(name) || is_link_log(name))
        .map(|name| {
            let file = program_directory.join(&name);
            (name, ContentToTakeOver::Of(file))
        });
    Ok(settings.chain(logs).collect())
}

/// Whether a name is one of the two of the link byte log: left out where it cannot be taken over.
fn is_link_log(name: &str) -> bool {
    [link_traffic_log::FILE_NAME, OLDER_FILE_NAME]
        .iter()
        .any(|log| log.eq_ignore_ascii_case(name))
}

struct TakingOver<'a> {
    data: &'a Path,
    staging: PathBuf,
    file_move: &'a mut dyn FileMoveSeam,
}

impl TakingOver<'_> {
    /// Where a file taken over stands.
    fn place(&self, name: &str) -> PathBuf {
        if is_link_log(name) {
            logs(self.data).join(name)
        } else {
            self.data.join(name)
        }
    }

    /// Takes the files over, or leaves what `undo` undoes.
    fn make(&mut self, files: &[FileOf]) -> Result<(), FileFailure> {
        fs::create_dir_all(&self.staging).map_err(FileFailure::at(&self.staging))?;
        let mut names = Vec::new();
        for (name, content) in files {
            match self.stage(name, content) {
                Err(_) if is_link_log(name) => {}
                staged => {
                    staged?;
                    names.push(name.as_str());
                }
            }
        }
        let record = self.staging.join(RECORD);
        self.write_record(&record, &names)
            .map_err(FileFailure::at(&record))?;
        for name in names {
            let place = self.place(name);
            match self.put(name, &place) {
                Err(_) if is_link_log(name) => {}
                put => put.map_err(FileFailure::at(&place))?,
            }
        }
        let ended = self.staging.join(ENDED_RECORD);
        fs::rename(&record, &ended)
            .and_then(|()| settle(&ended).or_else(|e| fs::rename(&ended, &record).and(Err(e))))
            .map_err(FileFailure::at(&record))?;
        // They are taken over; what is left of the folder goes at the next start.
        let _ = self.clear();
        Ok(())
    }

    /// Writes what a file holds into the folder.
    fn stage(&self, name: &str, content: &ContentToTakeOver) -> Result<(), FileFailure> {
        let bytes = match content {
            ContentToTakeOver::Of(file) => fs::read(file).map_err(FileFailure::at(file))?,
            ContentToTakeOver::Text(text) => text.clone().into_bytes(),
        };
        write_new(&self.staging.join(name), &bytes).map_err(FileFailure::at(&self.place(name)))
    }

    fn write_record(&self, record: &Path, names: &[&str]) -> io::Result<()> {
        let waiting = self.staging.join(WAITING_RECORD);
        write_new(&waiting, names.join("\n").as_bytes())?;
        fs::rename(&waiting, record)?;
        settle(record)
    }

    /// Moves a file from the folder to its place, over none that stands there.
    fn put(&mut self, name: &str, place: &Path) -> io::Result<()> {
        if place.try_exists()? {
            return Err(ErrorKind::AlreadyExists.into());
        }
        self.file_move.move_file(&self.staging.join(name), place)?;
        settle(place)
    }

    /// Undoes an unfinished taking over, if there is one: moves the files it has put into their
    /// places back, then clears the folder.
    fn undo(&mut self) -> Result<(), FileFailure> {
        let staged = match names_in(&self.staging) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            names => names.map_err(FileFailure::at(&self.staging))?,
        };
        let record = self.staging.join(RECORD);
        let recorded = names_recorded(&record).map_err(FileFailure::at(&record))?;
        for name in recorded.iter().filter(|name| !staged.contains(name)) {
            let place = self.place(name);
            there(self.file_move.move_file(&place, &self.staging.join(name)))
                .map_err(FileFailure::at(&place))?;
        }
        let holds = |name: &str| staged.iter().any(|staged| staged == name);
        let is_finished = holds(ENDED_RECORD) && !holds(RECORD);
        match self.clear() {
            // What a finished one left keeps no start from working.
            Err(_) if is_finished => Ok(()),
            cleared => cleared,
        }
    }

    /// Removes the record, then the other files of a taking over from the folder, the record of
    /// files that are taken over as the last, and the folder where it then holds nothing.
    fn clear(&self) -> Result<(), FileFailure> {
        let record = self.staging.join(RECORD);
        there(fs::remove_file(&record)).map_err(FileFailure::at(&record))?;
        let mut names = names_in(&self.staging).map_err(FileFailure::at(&self.staging))?;
        names.sort_by_key(|name| name == ENDED_RECORD);
        let is_ours = |name: &String| {
            can_be_taken_over(name) || [WAITING_RECORD, ENDED_RECORD].contains(&name.as_str())
        };
        for name in names.iter().filter(|name| is_ours(name)) {
            let file = self.staging.join(name);
            there(fs::remove_file(&file)).map_err(FileFailure::at(&file))?;
        }
        let _ = fs::remove_dir(&self.staging);
        Ok(())
    }
}

/// The names a record holds, none without a record. An error where it names a file no taking over
/// puts there: then nobody can tell what was put.
fn names_recorded(record: &Path) -> io::Result<Vec<String>> {
    let text = there(fs::read_to_string(record))?.unwrap_or_default();
    let names: Vec<String> = text.lines().map(str::to_owned).collect();
    if names.iter().all(|name| can_be_taken_over(name)) {
        Ok(names)
    } else {
        Err(ErrorKind::InvalidData.into())
    }
}

fn can_be_taken_over(name: &str) -> bool {
    is_settings_file(name) || is_log_file(name) || is_link_log(name)
}

/// Whether the program's file stands in the dataDirectory itself.
fn same_directory(one: &Path, other: &Path) -> bool {
    match (fs::canonicalize(one), fs::canonicalize(other)) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}

fn names_in(directory: &Path) -> io::Result<Vec<String>> {
    fs::read_dir(directory)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect()
}

fn write_new(file: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(file)?;
    file.write_all(content)?;
    file.sync_all()
}

/// Makes the last move of a file durable: Windows writes the records of its volume with it.
fn settle(file: &Path) -> io::Result<()> {
    OpenOptions::new().write(true).open(file)?.sync_all()
}

/// A result with a file that is not there told from a failure.
fn there<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests;
