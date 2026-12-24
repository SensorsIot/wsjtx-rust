//! The filler of StorageSeam: the settings' files, each kept part a file of its own in its
//! directory, and the small file in the dataDirectory that names settingsDirectory; and those of an
//! earlier version in the program's directory, to be taken over.
//!
//! A step may change several files in several directories, and is kept whole or not at all. Its
//! new files are written beside their places first. Then the open journal, a file in the
//! dataDirectory, names every change; from then on until the journal takes its ended name,
//! the files of the step count as they were before it: a read looks there for them, and the next
//! keeping puts them back. The renaming of the journal is the one moment at which the step is
//! kept. A file that keeping cannot put back, or leaves alone, goes over to the journal of the
//! files left, and counts as it was before its step until a later keeping has put it back.
//!
//! The journal has the text the step writes, so that a file somebody else has put in its place
//! meanwhile is known as not the step's: it counts as it stands and stays ('CL-005-02').
//!
//! The copy a file of an earlier form is owed ('CL-005-21') is that file itself: its first change
//! renames it to the name of the copy, as it does with a part kept aside, so that the copy comes
//! and goes with the step.
//!
//! Directories are compared by their written text alone.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::json::{self, Json};
use crate::kept_form::{
    self, member_name, object_of, record, take, FaultyField, FromJson, InForm, ToJson,
};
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
    /// The filler over the dataDirectory, an absolute path; it is created at the first keeping
    /// where it does not exist. One FileStorage at a time works on a directory, from one start of
    /// the shack to its end: a file it reads is one read at that start.
    pub fn new(data_directory: PathBuf, ends: Sender<(KeepingId, KeepOutcome)>) -> Self {
        let files = Arc::new(Mutex::new(Files::of(data_directory)));
        let (keepings, begun) = mpsc::channel();
        let kept_files = Arc::clone(&files);
        thread::Builder::new()
            .name("settings-files".to_owned())
            .spawn(move || {
                for (keeping, step) in begun {
                    let outcome = match lock(&kept_files).keep(step) {
                        Ok(()) => KeepOutcome::Kept,
                        Err(NotKept(outcome)) => outcome,
                    };
                    // The receiver is gone when the shack has ended; the end is then for nobody.
                    let _ = ends.send((keeping, outcome));
                }
            })
            .expect("the PC starts the threads of the program");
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

    fn absolute_path(&self, directory: Option<&str>) -> Option<String> {
        Some(match directory {
            Some(directory) => directory.to_owned(),
            None => lock(&self.files).data.to_string_lossy().into_owned(),
        })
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
/// The journal of the files of steps not kept that are still to be put back.
const LEFT_JOURNAL: &str = "settings_step.left.json";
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

/// Why a step is not kept.
#[derive(Debug, PartialEq)]
struct NotKept(KeepOutcome);

impl From<io::Error> for NotKept {
    fn from(_: io::Error) -> Self {
        NotKept(KeepOutcome::Failed)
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
    /// `before` stays, as the part kept aside or as the copy of a file of an earlier form.
    aside: bool,
    /// Where its new text waits; absent: there is no such file afterwards.
    after: Option<String>,
    /// Its new text; a journal of an earlier version has `after` without it.
    written: Option<String>,
}
record!(Change {
    file,
    before,
    aside,
    after,
    written
});

impl Change {
    /// Whether the change may have written this content; one whose journal does not have the text
    /// may have written any.
    fn wrote(&self, content: &[u8]) -> bool {
        match (&self.after, &self.written) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(_), Some(written)) => written.as_bytes() == content,
        }
    }

    /// What counts of the file, whose place holds `in_place`.
    fn counts(&self, in_place: &io::Result<Option<Vec<u8>>>) -> io::Result<Counts> {
        let before = self.before.as_ref().map(PathBuf::from);
        if let Some(before) = &before {
            if !before.try_exists()? {
                return Ok(Counts::AsItStands);
            }
        }
        Ok(match in_place {
            Ok(Some(content)) if !self.wrote(content) => Counts::AsItStands,
            _ => Counts::AsBefore(before),
        })
    }
}

/// What counts of a file that an unfinished change names ('CL-005-02').
enum Counts {
    /// What stands in its place: the change has not moved it yet, or somebody else put it there.
    AsItStands,
    /// What it held before the change, under this path; `None`: it was not there.
    AsBefore(Option<PathBuf>),
}

/// How the file of a change was put back.
struct PutBack {
    /// It is as it was before the change, and nothing of somebody else stands in its place.
    as_before: bool,
    /// Where the change's own content is now kept aside.
    taken_out: Option<PathBuf>,
}

struct Files {
    /// The dataDirectory.
    data: PathBuf,
    /// The files read that can be used and are of an earlier form, each with its form number, until
    /// they are changed: those a copy is owed for.
    earlier: Vec<(PathBuf, i64)>,
    /// The files of an unfinished change that could not be read when their part was, until they are
    /// put back or changed. One that is found not to be the change's was never read in this run, and
    /// so its next change keeps it aside.
    unread: Vec<PathBuf>,
}

impl Files {
    fn of(data: PathBuf) -> Self {
        Files {
            data,
            earlier: Vec::new(),
            unread: Vec::new(),
        }
    }

    fn named_directory(&mut self) -> NamedDirectory {
        let file = self.place(None).join(DIRECTORY_FILE);
        // With a journal that cannot be read the small file counts as it stands: most steps
        // leave it alone.
        let standing = self.standing(&file).unwrap_or(Some(file.clone()));
        let read = match standing.map(|standing| there(fs::read(standing))) {
            None | Some(Ok(None)) => return NamedDirectory::NoneNamed,
            Some(Ok(Some(bytes))) => directory_in(bytes),
            Some(Err(_)) => None,
        };
        self.note_unread(&file);
        self.read_in_form(file, read.as_ref().and_then(|read| read.earlier_form));
        match read {
            Some(InForm {
                value: directory, ..
            }) => NamedDirectory::Named {
                readable: fs::read_dir(self.place(Some(&directory))).is_ok(),
                directory,
            },
            None => NamedDirectory::Unusable,
        }
    }

    /// Notes the form a file was read in; absent: the present one, or it cannot be used.
    fn read_in_form(&mut self, file: PathBuf, earlier_form: Option<i64>) {
        self.earlier.retain(|(of, _)| !same_path(of, &file));
        if let Some(form) = earlier_form {
            self.earlier.push((file, form));
        }
    }

    /// Notes a file that cannot be read and stands in for one that an unfinished change replaced.
    fn note_unread(&mut self, file: &Path) {
        let counts_as_before =
            || matches!(self.standing(file), Ok(standing) if standing.as_deref() != Some(file));
        if is_kept_aside(file) && there(fs::read(file)).is_err() && counts_as_before() {
            self.unread.push(file.to_owned());
        }
    }

    /// A directory whose files cannot be checked counts as one that holds settings, so that
    /// nothing is written there; `keep` then fails by the same error.
    fn holds_settings(&self, directory: Option<&str>) -> bool {
        self.settings_in(&self.place(directory)).unwrap_or(true)
    }

    fn settings_in(&self, place: &Path) -> io::Result<bool> {
        for kind in SAVED_PARTS {
            if let Some(file) = self.standing(&place.join(file_name(kind)))? {
                if file.try_exists()? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn read(&mut self, directory: Option<&str>, kind: KeptPartKind) -> KeptRead {
        let file = self.place(directory).join(file_name(kind));
        let (read, earlier_form) = match self.content(&file) {
            Ok(None) => (KeptRead::Absent, None),
            Ok(Some(bytes)) => match kept_form::part_of(kind, bytes) {
                Some(part) => (KeptRead::Read(part.value), part.earlier_form),
                None => (KeptRead::Unreadable, None),
            },
            Err(_) => (KeptRead::Unreadable, None),
        };
        self.note_unread(&file);
        self.read_in_form(file, earlier_form);
        read
    }

    /// The path of a directory as `written_place` gives it; absent: the dataDirectory.
    fn place(&self, directory: Option<&str>) -> PathBuf {
        written_place(directory.map_or(self.data.as_path(), Path::new))
    }

    fn content(&self, file: &Path) -> io::Result<Option<Vec<u8>>> {
        match self.standing(file)? {
            Some(standing) => there(fs::read(standing)),
            None => Ok(None),
        }
    }

    /// Where the content of a file stands that counts, a step not kept that changes it left out of
    /// account; `None` where there is none.
    fn standing(&self, file: &Path) -> io::Result<Option<PathBuf>> {
        let left = self.journal(LEFT_JOURNAL)?.unwrap_or_default();
        let open = self.journal(OPEN_JOURNAL)?.unwrap_or_default();
        standing_by(&unfinished(&left, open), file)
    }

    /// The changes a journal names; `None` without the journal, and for one not of its form,
    /// which no keeping leaves.
    fn journal(&self, name: &str) -> io::Result<Option<Vec<Change>>> {
        let bytes = there(fs::read(self.place(None).join(name)))?;
        Ok(bytes.and_then(|bytes| {
            let Json::Object(mut members) = json::parse(std::str::from_utf8(&bytes).ok()?)? else {
                return None;
            };
            take(&mut members, "changes").ok()
        }))
    }

    fn write_journal(&self, name: &str, changes: &[Change]) -> io::Result<()> {
        let data = self.place(None);
        let (waiting, journal) = (data.join("settings_step.json"), data.join(name));
        write_durably(&waiting, &journal_text(changes))?;
        fs::rename(&waiting, &journal)?;
        settle(&journal)
    }

    /// Keeps a step whole and durably, or leaves every file as it was.
    fn keep(&mut self, step: KeepStep) -> Result<(), NotKept> {
        let mut made = Vec::new();
        let kept = self.keep_in(&step, &mut made);
        if kept.is_err() {
            for directory in made.iter().rev() {
                // It stays where it holds something.
                let _ = fs::remove_dir(directory);
            }
        }
        kept
    }

    fn keep_in(&mut self, step: &KeepStep, made: &mut Vec<PathBuf>) -> Result<(), NotKept> {
        self.refuse(step)?;
        let alone = self.left_alone(step);
        let new = self.new_directory(step, alone.as_deref());
        let mut wanted = self.wanted_by(step, new.as_ref());
        make_directory(&self.place(None), made)?;
        // Made before the files of an earlier step are put back: those of a directory that is
        // not there cannot be, and nothing is written over them.
        for wanted in wanted.iter().filter(|wanted| wanted.text.is_some()) {
            if let Some(directory) = wanted.file.parent() {
                make_directory(directory, made)?;
            }
        }
        let left = self.put_earlier_back(alone.as_deref())?;
        self.clear_away(alone.as_deref());
        if let Some((new, parts)) = new {
            fs::read_dir(&new)?;
            // What the step writes there was decided before its turn came.
            if self.settings_in(&new)? != parts.is_empty() {
                return Err(NotKept(KeepOutcome::Failed));
            }
        }
        let not_put_back = |wanted: &Wanted| {
            left.iter()
                .any(|change| same_path(Path::new(&change.file), &wanted.file))
        };
        if wanted.iter().any(not_put_back) {
            return Err(NotKept(KeepOutcome::Failed));
        }
        for one in &mut wanted {
            one.aside |= self.unread.iter().any(|of| same_path(of, &one.file));
        }
        let mut changes = Vec::new();
        let kept =
            prepare(wanted, &self.earlier, &mut changes).and_then(|()| self.carry_out(&changes));
        if let Err(failure) = kept {
            // What cannot be put back now is put back by the next keeping, and until then read
            // as it was: the open journal stays, and so does the new content kept aside.
            let (left, taken_out) = self.put_back(&changes, None);
            if left.is_empty() {
                for own in taken_out {
                    let _ = remove(&own);
                }
                let _ = remove(&self.place(None).join(OPEN_JOURNAL));
            }
            return Err(failure.into());
        }
        // What was in their places is kept, and what stands there now is of the present form.
        let changed = |file: &Path| {
            let mut changes = changes.iter();
            changes.any(|change| same_path(Path::new(&change.file), file))
        };
        self.earlier.retain(|(file, _)| !changed(file));
        self.unread.retain(|file| !changed(file));
        self.clear_away(None);
        Ok(())
    }

    /// What fails a step of 'CL-005-24' before anything is done for it.
    fn refuse(&self, step: &KeepStep) -> Result<(), NotKept> {
        match step {
            KeepStep::NewSettings { directory, .. } => {
                if self.settings_in(&self.place(directory.as_deref()))? {
                    return Err(NotKept(KeepOutcome::SettingsFound));
                }
            }
            KeepStep::DirectoryName { directory } => {
                if fs::read_dir(self.place(directory.as_deref())).is_err() {
                    return Err(NotKept(KeepOutcome::DirectoryNotFound));
                }
            }
            KeepStep::Parts { .. } | KeepStep::SettingsDirectory { .. } => {}
        }
        Ok(())
    }

    /// The current directory of a change of settingsDirectory that keeps nothing there.
    fn left_alone(&self, step: &KeepStep) -> Option<PathBuf> {
        match step {
            KeepStep::SettingsDirectory {
                current_directory,
                set_aside,
                current_parts,
                ..
            } if set_aside.is_empty() && current_parts.is_empty() => {
                Some(self.place(current_directory.as_deref()))
            }
            _ => None,
        }
    }

    /// The directory a change of settingsDirectory names, with what it writes there; `None`
    /// where it names the one left alone.
    fn new_directory<'a>(
        &self,
        step: &'a KeepStep,
        alone: Option<&Path>,
    ) -> Option<(PathBuf, &'a [KeptPart])> {
        let KeepStep::SettingsDirectory {
            directory, parts, ..
        } = step
        else {
            return None;
        };
        let new = self.place(directory.as_deref());
        let is_alone = alone.is_some_and(|alone| same_path(alone, &new));
        (!is_alone).then_some((new, parts.as_slice()))
    }

    /// What a step wants of each file it touches.
    fn wanted_by(&self, step: &KeepStep, new: Option<&(PathBuf, &[KeptPart])>) -> Vec<Wanted> {
        let mut all = Vec::new();
        let want_directory = |all: &mut Vec<Wanted>, directory: Option<&str>| {
            let small_file = self.place(None).join(DIRECTORY_FILE);
            want(all, small_file, directory.map(kept_form::directory_text));
        };
        match step {
            KeepStep::NewSettings {
                directory,
                shack_settings,
            } => {
                let place = self.place(directory.as_deref());
                // A file that comes there after the look for settings is not lost.
                want_aside(&mut all, &place, &[KeptPartKind::ShackSettings]);
                want_parts(
                    &mut all,
                    &place,
                    &[KeptPart::ShackSettings(shack_settings.clone())],
                );
            }
            KeepStep::DirectoryName { directory } => {
                want_directory(&mut all, directory.as_deref());
            }
            KeepStep::Parts {
                directory,
                set_aside,
                removed,
                parts,
            } => {
                let place = self.place(directory.as_deref());
                want_aside(&mut all, &place, set_aside);
                for &kind in removed {
                    want(&mut all, place.join(file_name(kind)), None);
                }
                want_parts(&mut all, &place, parts);
            }
            KeepStep::SettingsDirectory {
                directory,
                current_directory,
                set_aside,
                current_parts,
                ..
            } => {
                let current = self.place(current_directory.as_deref());
                want_aside(&mut all, &current, set_aside);
                want_parts(&mut all, &current, current_parts);
                if let Some((new, parts)) = new {
                    want_parts(&mut all, new, parts);
                }
                want_directory(&mut all, directory.as_deref());
            }
        }
        all
    }

    /// Names the changes in the open journal, makes them, and ends the journal.
    fn carry_out(&self, changes: &[Change]) -> io::Result<()> {
        let data = self.place(None);
        let (open, ended) = (data.join(OPEN_JOURNAL), data.join(ENDED_JOURNAL));
        self.write_journal(OPEN_JOURNAL, changes)?;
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

    /// Puts back the files of the steps not kept, those in the directory `alone` excepted, and
    /// gives those left.
    fn put_earlier_back(&mut self, alone: Option<&Path>) -> io::Result<Vec<Change>> {
        let recorded = self.journal(LEFT_JOURNAL)?.unwrap_or_default();
        let open = self.journal(OPEN_JOURNAL)?.unwrap_or_default();
        let earlier = unfinished(&recorded, open);
        let (left, _) = self.put_back(&earlier, alone);
        if left != recorded {
            if left.is_empty() {
                remove(&self.place(None).join(LEFT_JOURNAL))?;
            } else {
                self.write_journal(LEFT_JOURNAL, &left)?;
            }
        }
        remove(&self.place(None).join(OPEN_JOURNAL))?;
        Ok(left)
    }

    /// Puts each file back as it was before its step, however far the step came, and gives the
    /// changes of those that cannot be put back or lie in the directory `alone`, and where the
    /// steps' own content is now kept aside. The small file is put back there too.
    fn put_back(
        &mut self,
        changes: &[Change],
        alone: Option<&Path>,
    ) -> (Vec<Change>, Vec<PathBuf>) {
        let small_file = self.place(None).join(DIRECTORY_FILE);
        let (mut left, mut taken_out) = (Vec::new(), Vec::new());
        for change in changes {
            let file = Path::new(&change.file);
            if lies_in(file, alone) && !same_path(file, &small_file) {
                left.push(change.clone());
                continue;
            }
            match put_change_back(change) {
                Ok(put_back) => {
                    taken_out.extend(put_back.taken_out);
                    if put_back.as_before {
                        self.unread.retain(|of| !same_path(of, file));
                    }
                }
                Err(_) => left.push(change.clone()),
            }
        }
        (left, taken_out)
    }

    /// Clears away what the last step kept has replaced, but in the directory `alone`, and its
    /// journal; what cannot be cleared away now is at the next keeping.
    fn clear_away(&self, alone: Option<&Path>) {
        let Ok(Some(changes)) = self.journal(ENDED_JOURNAL) else {
            return;
        };
        let cleared = changes
            .iter()
            .filter(|change| !change.aside)
            .filter_map(|change| change.before.as_deref().map(Path::new))
            .filter(|before| !lies_in(before, alone))
            .try_for_each(remove);
        if cleared.is_ok() {
            let _ = remove(&self.place(None).join(ENDED_JOURNAL));
        }
    }
}

/// The files an earlier version kept in its program's directory, as they are to stand in the
/// dataDirectory ('CL-005-20'): each file of the settings as it was before an unfinished change,
/// and the record of what such a change left elsewhere. Nothing outside `program_directory` is
/// looked at, and nothing is changed.
pub fn settings_to_take_over(
    program_directory: &Path,
    data_directory: &Path,
) -> Result<Vec<FileToTakeOver>, FileFailure> {
    let files = Files::of(program_directory.to_owned());
    let program = files.place(None);
    let journal = |name: &str| {
        let changes = files.journal(name);
        changes.map_err(FileFailure::at(&program.join(name)))
    };
    let left = journal(LEFT_JOURNAL)?.unwrap_or_default();
    let changes = unfinished(&left, journal(OPEN_JOURNAL)?.unwrap_or_default());

    let mut all = Vec::new();
    for file_name in kept_files() {
        let file = program.join(file_name);
        let standing = standing_by(&changes, &file).map_err(FileFailure::at(&file))?;
        let Some(standing) = standing else { continue };
        if standing.try_exists().map_err(FileFailure::at(&standing))? {
            all.push(FileToTakeOver {
                file_name: file_name.to_owned(),
                content: ContentToTakeOver::Of(standing),
            });
        }
    }
    for entry in fs::read_dir(&program).map_err(FileFailure::at(&program))? {
        let entry = entry.map_err(FileFailure::at(&program))?;
        let file_name = entry.file_name().to_string_lossy().into_owned();
        // What an unfinished change has put under such a name is the file itself.
        let taken = all.iter().any(|file| {
            matches!(&file.content, ContentToTakeOver::Of(of) if same_path(of, &entry.path()))
        });
        if is_aside_or_copy(&file_name.to_lowercase()) && !taken {
            all.push(FileToTakeOver {
                file_name,
                content: ContentToTakeOver::Of(entry.path()),
            });
        }
    }

    // The small file as it was before the change; one that cannot be read cannot be taken over.
    let small_file = standing_by(&changes, &program.join(DIRECTORY_FILE)).ok();
    let small_file = small_file.flatten().and_then(|file| fs::read(file).ok());
    let names_program = small_file
        .and_then(directory_in)
        .is_some_and(|named| same_path(&files.place(Some(&named.value)), &program));
    let data = written_place(data_directory);
    let elsewhere: Vec<Change> = changes
        .into_iter()
        .filter(|change| {
            let file = Path::new(&change.file);
            !lies_in(file, Some(&data)) && (names_program || !lies_in(file, Some(&program)))
        })
        .collect();
    if !elsewhere.is_empty() {
        all.push(FileToTakeOver {
            file_name: LEFT_JOURNAL.to_owned(),
            content: ContentToTakeOver::Text(journal_text(&elsewhere)),
        });
    }
    Ok(all)
}

/// A file for the dataDirectory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileToTakeOver {
    /// Its name there.
    pub file_name: String,
    /// What it holds.
    pub content: ContentToTakeOver,
}

/// What a FileToTakeOver holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentToTakeOver {
    /// The bytes of this file.
    Of(PathBuf),
    /// This text.
    Text(String),
}

/// A file or directory that could not be used as needed.
#[derive(Debug)]
pub struct FileFailure {
    /// Its path.
    pub path: PathBuf,
    /// Why.
    pub error: io::Error,
}

impl FileFailure {
    /// The failure at a path, for `map_err`.
    pub fn at(path: &Path) -> impl Fn(io::Error) -> FileFailure + '_ {
        |error| FileFailure {
            path: path.to_owned(),
            error,
        }
    }
}

/// Whether a file of this name in the dataDirectory is one of the settings there, or a record of an
/// unfinished change of them: then no file of an earlier version is taken over ('CL-005-20').
pub fn is_settings_file(file_name: &str) -> bool {
    let name = file_name.to_lowercase();
    kept_files().any(|kept| kept == name)
        || [OPEN_JOURNAL, LEFT_JOURNAL].contains(&name.as_str())
        || is_aside_or_copy(&name)
}

/// The names of the files of the settings, the small file first.
fn kept_files() -> impl Iterator<Item = &'static str> {
    let parts = SAVED_PARTS.into_iter().map(file_name);
    let names = file_name(KeptPartKind::AudioLastNames);
    [DIRECTORY_FILE].into_iter().chain(parts).chain([names])
}

/// Whether a name, in small letters, is that of a part kept aside or of a copy of a file of an
/// earlier form.
fn is_aside_or_copy(name: &str) -> bool {
    let mut kept = kept_files().filter_map(|kept| kept.rsplit_once('.'));
    kept.any(|(stem, ending)| {
        let between = name
            .strip_prefix(stem)
            .and_then(|rest| rest.strip_prefix('.'))
            .and_then(|rest| rest.strip_suffix(ending))
            .and_then(|rest| rest.strip_suffix('.'));
        between.is_some_and(|between| {
            let mut words = between.split('-');
            let numbers = match words.next() {
                Some(ASIDE) => 1,
                Some(FORM) => 2,
                _ => return false,
            };
            let is_number =
                |word: &str| !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit());
            words.clone().count() == numbers && words.all(is_number)
        })
    })
}

/// The word in the name of a part kept aside.
const ASIDE: &str = "aside";
/// The word in the name of a copy, before the number of its form.
const FORM: &str = "form";

/// The changes of the steps not kept: those left of earlier ones and those of the open journal.
fn unfinished(left: &[Change], open: Vec<Change>) -> Vec<Change> {
    let mut all = left.to_vec();
    for change in open {
        // A run that ended while a change went over to the journal of those left has it in both.
        if !all.contains(&change) {
            all.push(change);
        }
    }
    all
}

/// Where the content of a file stands that counts while the steps of `changes` are not kept; `None`
/// where there is none.
fn standing_by(changes: &[Change], file: &Path) -> io::Result<Option<PathBuf>> {
    let mut changes = changes.iter();
    let Some(change) = changes.find(|change| same_path(Path::new(&change.file), file)) else {
        return Ok(Some(file.to_owned()));
    };
    Ok(match change.counts(&there(fs::read(file)))? {
        Counts::AsItStands => Some(file.to_owned()),
        Counts::AsBefore(before) => before,
    })
}

fn journal_text(changes: &[Change]) -> String {
    let changes = changes.iter().map(ToJson::to_json).collect();
    Json::Object(vec![("changes".to_owned(), Json::Array(changes))]).text()
}

/// The directory the small file's bytes name; `None` where it cannot be used.
fn directory_in(bytes: Vec<u8>) -> Option<InForm<String>> {
    kept_form::directory_of(bytes).filter(|named| rules::settings_directory_ok(&named.value))
}

/// The path of a directory by its written text, with `\` for `/` and without `.`, `..` and a
/// closing separator.
fn written_place(written: &Path) -> PathBuf {
    let mut place = PathBuf::new();
    for component in written.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                place.pop();
            }
            other => place.push(other),
        }
    }
    place
}

/// Whether two paths are one by their written text, without regard to letter case.
fn same_path(one: &Path, other: &Path) -> bool {
    let [one, other] = [one, other].map(|path| {
        let text = path.to_string_lossy();
        text.chars()
            .flat_map(char::to_lowercase)
            .collect::<String>()
    });
    one == other
}

fn lies_in(file: &Path, directory: Option<&Path>) -> bool {
    match (file.parent(), directory) {
        (Some(parent), Some(directory)) => same_path(parent, directory),
        _ => false,
    }
}

/// Names the change of each file a step wants changed, and writes its new text where it waits.
/// Each text is written before the next name is chosen, so that two paths that lead to one file
/// get two names. A file that `earlier` names with its form number gets the name of its copy.
fn prepare(
    all: Vec<Wanted>,
    earlier: &[(PathBuf, i64)],
    changes: &mut Vec<Change>,
) -> io::Result<()> {
    for Wanted { file, text, aside } in all {
        let form = earlier.iter().find(|(of, _)| same_path(of, &file));
        let form = form.filter(|_| !aside).map(|(_, form)| form);
        let before = match (file.try_exists()?, aside, form) {
            (false, ..) => None,
            (true, true, _) => Some(free_name(&file, ASIDE)?),
            (true, false, Some(form)) => Some(free_name(&file, &format!("{FORM}-{form}"))?),
            (true, false, None) => Some(free_name(&file, "before")?),
        };
        let after = match &text {
            Some(_) => Some(free_name(&file, "after")?),
            None => None,
        };
        if before.is_none() && after.is_none() {
            continue;
        }
        changes.push(Change {
            file: path_text(&file)?,
            before,
            aside: aside || form.is_some(),
            after: after.clone(),
            written: text.clone(),
        });
        if let (Some(text), Some(after)) = (text, after) {
            write_durably(Path::new(&after), &text)?;
        }
    }
    Ok(())
}

/// Puts the file of one change back, and deletes no content but the last known names of the
/// AudioEndpoints. It fails where the file cannot be read, and where its directory is not there,
/// since what it held before may still stand there.
fn put_change_back(change: &Change) -> io::Result<PutBack> {
    let file = Path::new(&change.file);
    if !file.parent().is_some_and(Path::is_dir) {
        return Err(ErrorKind::NotFound.into());
    }
    let in_place = there(fs::read(file));
    let counts = change.counts(&in_place)?;
    let as_before = matches!(counts, Counts::AsBefore(_));
    let mut taken_out = None;
    match counts {
        Counts::AsItStands => {
            // What it held before, where no copy of it and no part kept aside is that already.
            let before = change.before.as_deref().filter(|_| !change.aside);
            if let Some(before) = before.map(Path::new) {
                if let Some(content) = there(fs::read(before))? {
                    let stands = matches!(&in_place, Ok(Some(now)) if *now == content);
                    put_out(file, before, !stands)?;
                }
            }
        }
        Counts::AsBefore(before) => {
            if in_place?.is_some() {
                taken_out = put_out(file, file, true)?;
            }
            if let Some(before) = before {
                fs::rename(before, file)?;
                settle(file)?;
            }
        }
    }
    if let Some(after) = &change.after {
        remove(Path::new(after))?;
    }
    Ok(PutBack {
        as_before,
        taken_out,
    })
}

/// Keeps the content that stands at `from` aside, as a file of the settings that stood in the place
/// `file`, and gives where; it is deleted where that is not wanted or such a file is never kept
/// aside.
fn put_out(file: &Path, from: &Path, wanted: bool) -> io::Result<Option<PathBuf>> {
    if !wanted || !is_kept_aside(file) {
        return remove(from).map(|()| None);
    }
    let aside = PathBuf::from(free_name(file, ASIDE)?);
    fs::rename(from, &aside)?;
    settle(&aside)?;
    Ok(Some(aside))
}

/// Whether a file of the settings is ever kept aside: every one but that of audioLastNames
/// ('CL-044-07').
fn is_kept_aside(file: &Path) -> bool {
    let names = file.with_file_name(file_name(KeptPartKind::AudioLastNames));
    !same_path(file, &names)
}

/// Adds what is wanted of a file; a text wanted later for the same file stands.
fn want(all: &mut Vec<Wanted>, file: PathBuf, text: Option<String>) {
    match all.iter_mut().find(|wanted| same_path(&wanted.file, &file)) {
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
