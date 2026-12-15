//! The filler of StorageSeam: the settings' files, each kept part a file of its own in its
//! directory, and the small file in the program's directory that names settingsDirectory.
//!
//! A step may change several files in several directories, and is kept whole or not at all. Its
//! new files are written beside their places first. Then the open journal, a file in the
//! program's directory, names every change; from then on until the journal takes its ended name,
//! the files of the step count as they were before it: a read looks there for them, and the next
//! keeping puts them back. The renaming of the journal is the one moment at which the step is
//! kept.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::json::{self, Json};
use crate::kept_form::{self, member_name, record, take, Form, ToJson};
use crate::rules;
use crate::seams::StorageSeam;
use crate::storage::{
    KeepOutcome, KeepStep, KeepingId, KeptPart, KeptPartKind, KeptRead, NamedDirectory,
};

/// The filler of StorageSeam: the keepings run one after the other on a thread of their own, and
/// the end of each goes to `ends`, for ShackSettings::kept.
pub struct FileStorage {
    files: Arc<Mutex<Files>>,
    keepings: Sender<(KeepingId, KeepStep)>,
}

impl FileStorage {
    /// The filler over the program's directory, an absolute path; it is created at the first
    /// keeping where it does not exist. One FileStorage at a time works on a directory.
    pub fn new(program_directory: PathBuf, ends: Sender<(KeepingId, KeepOutcome)>) -> Self {
        let files = Arc::new(Mutex::new(Files {
            program: program_directory,
        }));
        let (keepings, begun) = mpsc::channel();
        let kept_files = Arc::clone(&files);
        thread::spawn(move || {
            for (keeping, step) in begun {
                let outcome = match lock(&kept_files).keep(step) {
                    Ok(()) => KeepOutcome::Kept,
                    Err(_) => KeepOutcome::Failed,
                };
                // The receiver is gone when the shack has ended; the end is then for nobody.
                let _ = ends.send((keeping, outcome));
            }
        });
        FileStorage { files, keepings }
    }
}

fn lock(files: &Mutex<Files>) -> MutexGuard<'_, Files> {
    files.lock().unwrap_or_else(PoisonError::into_inner)
}

impl StorageSeam for FileStorage {
    fn named_directory(&self) -> NamedDirectory {
        lock(&self.files).named_directory()
    }

    fn holds_settings(&self, directory: Option<&str>) -> bool {
        lock(&self.files).holds_settings(directory)
    }

    fn read(&self, directory: Option<&str>, part: KeptPartKind) -> KeptRead {
        lock(&self.files).read(directory, part)
    }

    fn keep(&mut self, keeping: KeepingId, step: KeepStep) {
        self.keepings
            .send((keeping, step))
            .expect("the thread of the keepings runs as long as this sender");
    }
}

/// The small file that names settingsDirectory.
const DIRECTORY_FILE: &str = "settings_directory.json";
/// The journal of a step that is not yet kept.
const OPEN_JOURNAL: &str = "settings_step.open.json";
/// The journal of a step that is kept, until what the step replaced is cleared away.
const ENDED_JOURNAL: &str = "settings_step.ended.json";

/// The kinds of SavedPart whose files make a directory one that holds settings.
const SAVED_PARTS: [KeptPartKind; 6] = [
    KeptPartKind::ShackSettings,
    KeptPartKind::OperatingStrategies,
    KeptPartKind::WantedList,
    KeptPartKind::MostWantedList,
    KeptPartKind::ContestFile,
    KeptPartKind::CountryFile,
];

fn file_name(kind: KeptPartKind) -> &'static str {
    match kind {
        KeptPartKind::ShackSettings => "shack_settings.json",
        KeptPartKind::OperatingStrategies => "operating_strategies.json",
        KeptPartKind::WantedList => "wanted_list.json",
        KeptPartKind::MostWantedList => "most_wanted_list.json",
        KeptPartKind::ContestFile => "contest_file.json",
        KeptPartKind::CountryFile => "country_file.txt",
        KeptPartKind::AudioLastNames => "audio_last_names.json",
    }
}

fn kind_of(part: &KeptPart) -> KeptPartKind {
    match part {
        KeptPart::ShackSettings(_) => KeptPartKind::ShackSettings,
        KeptPart::OperatingStrategies { .. } => KeptPartKind::OperatingStrategies,
        KeptPart::WantedList { .. } => KeptPartKind::WantedList,
        KeptPart::MostWantedList(_) => KeptPartKind::MostWantedList,
        KeptPart::ContestFile(_) => KeptPartKind::ContestFile,
        KeptPart::CountryFile(_) => KeptPartKind::CountryFile,
        KeptPart::AudioLastNames(_) => KeptPartKind::AudioLastNames,
    }
}

/// What a step wants of one file.
struct Wanted {
    file: PathBuf,
    /// The text it holds afterwards; absent: there is no such file.
    text: Option<String>,
    /// What it held before is kept aside.
    aside: bool,
}

/// The change of one file, as the journal names it.
#[derive(Debug, Clone, PartialEq)]
struct Change {
    /// The file's path.
    file: String,
    /// Where what it held before stands during the step; absent: it was not there.
    before: Option<String>,
    /// `before` stays as the part kept aside.
    aside: bool,
    /// Where its new text waits; absent: there is no such file afterwards.
    after: Option<String>,
}
record!(Change {
    file,
    before,
    aside,
    after
});

struct Files {
    program: PathBuf,
}

impl Files {
    fn named_directory(&self) -> NamedDirectory {
        let file = self.place(None).join(DIRECTORY_FILE);
        // With a journal that cannot be read the small file counts as it stands: most steps
        // leave it alone.
        let Some(standing) = self.standing(&file).unwrap_or(Some(file)) else {
            return NamedDirectory::NoneNamed;
        };
        let directory = match there(fs::read(standing)) {
            Ok(None) => return NamedDirectory::NoneNamed,
            Ok(Some(bytes)) => kept_form::directory_of(bytes),
            Err(_) => None,
        };
        match directory {
            Some(directory) if rules::settings_directory_ok(&directory) => NamedDirectory::Named {
                readable: fs::read_dir(&directory).is_ok(),
                directory,
            },
            _ => NamedDirectory::Unusable,
        }
    }

    /// With a journal that cannot be read a directory counts as one that holds settings, so that
    /// its parts are read, and named as ones that cannot be used.
    fn holds_settings(&self, directory: Option<&str>) -> bool {
        let place = self.place(directory);
        SAVED_PARTS
            .iter()
            .any(|&kind| match self.standing(&place.join(file_name(kind))) {
                Ok(standing) => standing.is_some_and(|file| file.exists()),
                Err(_) => true,
            })
    }

    fn read(&self, directory: Option<&str>, kind: KeptPartKind) -> KeptRead {
        match self.content(&self.place(directory).join(file_name(kind))) {
            Ok(None) => KeptRead::Absent,
            Ok(Some(bytes)) => {
                kept_form::part_of(kind, bytes).map_or(KeptRead::Unreadable, KeptRead::Read)
            }
            Err(_) => KeptRead::Unreadable,
        }
    }

    /// The path of a directory, one for each directory that exists, however it is written;
    /// absent: the program's directory.
    fn place(&self, directory: Option<&str>) -> PathBuf {
        let place = directory.map_or_else(|| self.program.clone(), PathBuf::from);
        fs::canonicalize(&place).unwrap_or(place)
    }

    fn content(&self, file: &Path) -> io::Result<Option<Vec<u8>>> {
        match self.standing(file)? {
            Some(standing) => there(fs::read(standing)),
            None => Ok(None),
        }
    }

    /// Where the content of a file stands that counts: that before the open step, if one is
    /// open; `None` where the file was not there.
    fn standing(&self, file: &Path) -> io::Result<Option<PathBuf>> {
        let change = self
            .journal(OPEN_JOURNAL)?
            .into_iter()
            .flatten()
            .find(|change| Path::new(&change.file) == file);
        let Some(change) = change else {
            return Ok(Some(file.to_owned()));
        };
        let Some(before) = change.before.map(PathBuf::from) else {
            return Ok(None);
        };
        Ok(Some(if before.try_exists()? {
            before
        } else {
            file.to_owned()
        }))
    }

    /// The changes a journal names; `None` without the journal, and for one not of its form,
    /// which no keeping leaves.
    fn journal(&self, name: &str) -> io::Result<Option<Vec<Change>>> {
        let bytes = there(fs::read(self.place(None).join(name)))?;
        Ok(bytes.and_then(|bytes| {
            let Json::Object(mut members) = json::parse(std::str::from_utf8(&bytes).ok()?)? else {
                return None;
            };
            take(&mut members, "changes")
        }))
    }

    /// Keeps a step whole and durably, or leaves every file as it was.
    fn keep(&self, step: KeepStep) -> io::Result<()> {
        if let Some(changes) = self.journal(OPEN_JOURNAL)? {
            self.put_back(&changes)?;
        }
        self.clear_away();
        let mut made = Vec::new();
        let kept = self.keep_in(step, &mut made);
        if kept.is_err() {
            for directory in made.iter().rev() {
                // It stays where it holds something.
                let _ = fs::remove_dir(directory);
            }
        }
        kept
    }

    fn keep_in(&self, step: KeepStep, made: &mut Vec<PathBuf>) -> io::Result<()> {
        make_directory(&self.program, made)?;
        let wanted = self.wanted_by(step, made)?;
        let changes = wanted
            .iter()
            .map(|wanted| {
                let before = match (wanted.file.try_exists()?, wanted.aside) {
                    (false, _) => None,
                    (true, true) => Some(free_name(&wanted.file, "aside")?),
                    (true, false) => Some(free_name(&wanted.file, "before")?),
                };
                let after = match wanted.text {
                    Some(_) => Some(free_name(&wanted.file, "after")?),
                    None => None,
                };
                Ok(Change {
                    file: path_text(&wanted.file)?,
                    before,
                    aside: wanted.aside,
                    after,
                })
            })
            .collect::<io::Result<Vec<Change>>>()?;
        let kept = write_texts(&wanted, &changes).and_then(|()| self.carry_out(&changes));
        if kept.is_err() {
            // What cannot be put back now is put back by the next keeping, and until then read
            // as it was: the open journal stays.
            let _ = self.put_back(&changes);
            return kept;
        }
        self.clear_away();
        Ok(())
    }

    /// What a step wants of each file it touches, its directories made.
    fn wanted_by(&self, step: KeepStep, made: &mut Vec<PathBuf>) -> io::Result<Vec<Wanted>> {
        let mut all = Vec::new();
        let mut place = |directory: Option<&str>| {
            make_directory(&self.place(directory), made)?;
            Ok::<PathBuf, io::Error>(self.place(directory))
        };
        match step {
            KeepStep::Parts {
                directory,
                set_aside,
                removed,
                parts,
            } => {
                let place = place(directory.as_deref())?;
                want_aside(&mut all, &place, &set_aside);
                for kind in removed {
                    want(&mut all, place.join(file_name(kind)), None);
                }
                want_parts(&mut all, &place, &parts);
            }
            KeepStep::SettingsDirectory {
                directory,
                parts,
                current_directory,
                set_aside,
                current_parts,
            } => {
                let current = place(current_directory.as_deref())?;
                want_aside(&mut all, &current, &set_aside);
                want_parts(&mut all, &current, &current_parts);
                let new = place(directory.as_deref())?;
                want_parts(&mut all, &new, &parts);
                let small_file = self.place(None).join(DIRECTORY_FILE);
                let text = directory.as_deref().map(kept_form::directory_text);
                want(&mut all, small_file, text);
            }
        }
        Ok(all)
    }

    /// Names the changes in the open journal, makes them, and ends the journal.
    fn carry_out(&self, changes: &Vec<Change>) -> io::Result<()> {
        let program = self.place(None);
        let (open, ended) = (program.join(OPEN_JOURNAL), program.join(ENDED_JOURNAL));
        let waiting = program.join("settings_step.json");
        let journal = Json::Object(vec![("changes".to_owned(), changes.to_json())]);
        write_durably(&waiting, &journal.text())?;
        fs::rename(&waiting, &open)?;
        settle(&open)?;
        for change in changes {
            if let Some(before) = &change.before {
                fs::rename(&change.file, before)?;
            }
            if let Some(after) = &change.after {
                fs::rename(after, &change.file)?;
            }
        }
        for change in changes {
            let standing = match change.after {
                Some(_) => Some(&change.file),
                None => change.before.as_ref(),
            };
            standing.map_or(Ok(()), |file| settle(Path::new(file)))?;
        }
        fs::rename(&open, &ended)?;
        settle(&ended).or_else(|e| fs::rename(&ended, &open).and(Err(e)))
    }

    /// Puts every file of a step back as it was before it, however far the step came, and
    /// takes the open journal away.
    fn put_back(&self, changes: &[Change]) -> io::Result<()> {
        for change in changes {
            match &change.before {
                Some(before) if Path::new(before).try_exists()? => {
                    fs::rename(before, &change.file)?;
                }
                Some(_) => {}
                None => remove(Path::new(&change.file))?,
            }
            if let Some(after) = &change.after {
                remove(Path::new(after))?;
            }
        }
        remove(&self.place(None).join(OPEN_JOURNAL))
    }

    /// Clears away what the last step kept has replaced, and its journal; what cannot be cleared
    /// away now is at the next keeping.
    fn clear_away(&self) {
        let Ok(Some(changes)) = self.journal(ENDED_JOURNAL) else {
            return;
        };
        let cleared = changes
            .iter()
            .filter(|change| !change.aside)
            .filter_map(|change| change.before.as_ref())
            .try_for_each(|before| remove(Path::new(before)));
        if cleared.is_ok() {
            let _ = remove(&self.place(None).join(ENDED_JOURNAL));
        }
    }
}

/// Adds what is wanted of a file; a text wanted later for the same file stands.
fn want(all: &mut Vec<Wanted>, file: PathBuf, text: Option<String>) {
    match all.iter_mut().find(|wanted| wanted.file == file) {
        Some(wanted) => wanted.text = text,
        None => all.push(Wanted {
            file,
            text,
            aside: false,
        }),
    }
}

fn want_parts(all: &mut Vec<Wanted>, place: &Path, parts: &[KeptPart]) {
    for part in parts {
        let file = place.join(file_name(kind_of(part)));
        want(all, file, Some(kept_form::text_of(part)));
    }
}

fn want_aside(all: &mut Vec<Wanted>, place: &Path, kinds: &[KeptPartKind]) {
    all.extend(kinds.iter().map(|&kind| Wanted {
        file: place.join(file_name(kind)),
        text: None,
        aside: true,
    }));
}

/// Creates a directory and those above it that do not exist, and adds each to `made`.
fn make_directory(directory: &Path, made: &mut Vec<PathBuf>) -> io::Result<()> {
    let missing: Vec<&Path> = directory
        .ancestors()
        .take_while(|above| !above.exists())
        .collect();
    for directory in missing.into_iter().rev() {
        fs::create_dir(directory)?;
        made.push(directory.to_owned());
    }
    Ok(())
}

/// The first free path `<name>.<word>-<n>.<ending>` beside a file.
fn free_name(file: &Path, word: &str) -> io::Result<String> {
    let name = path_text(Path::new(file.file_stem().unwrap_or_default()))?;
    let ending = path_text(Path::new(file.extension().unwrap_or_default()))?;
    let mut n = 1u64;
    loop {
        let free = file.with_file_name(format!("{name}.{word}-{n}.{ending}"));
        if !free.try_exists()? {
            return path_text(&free);
        }
        n += 1;
    }
}

fn path_text(path: &Path) -> io::Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| ErrorKind::InvalidInput.into())
}

/// Writes the new text of each change where it waits.
fn write_texts(wanted: &[Wanted], changes: &[Change]) -> io::Result<()> {
    for (wanted, change) in wanted.iter().zip(changes) {
        if let (Some(text), Some(after)) = (&wanted.text, &change.after) {
            write_durably(Path::new(after), text)?;
        }
    }
    Ok(())
}

fn write_durably(path: &Path, text: &str) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

/// Makes the last renaming of a file durable: Windows writes the records of its volume with it.
fn settle(path: &Path) -> io::Result<()> {
    OpenOptions::new().write(true).open(path)?.sync_all()
}

fn remove(file: &Path) -> io::Result<()> {
    there(fs::remove_file(file)).map(|_| ())
}

/// A result with a file that is not there told from a failure.
fn there<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests;
