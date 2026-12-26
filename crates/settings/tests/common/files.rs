//! What the tests over real files share: the names of the settings' files as
//! WsjtRustSettings::SettingsFiles gives them, starts over a folder, the changes of each part, and
//! another program that holds a file or a directory.

use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

use super::json::{beside, quoted, Json};
use super::*;

pub const SHACK_SETTINGS: &str = "shack_settings.json";
pub const OPERATING_STRATEGIES: &str = "operating_strategies.json";
pub const WANTED_LIST: &str = "wanted_list.json";
pub const MOST_WANTED_LIST: &str = "most_wanted_list.json";
pub const CONTEST_FILE: &str = "contest_file.json";
pub const COUNTRY_FILE: &str = "country_file.txt";
pub const AUDIO_LAST_NAMES: &str = "audio_last_names.json";
pub const SMALL_FILE: &str = "settings_directory.json";

/// The member of every JSON file of the settings that holds its form number (SettingsFiles).
pub const FORM_NUMBER_MEMBER: &str = "form_number";
/// The present form number (SettingsFiles).
pub const FORM_NUMBER: i64 = 3;

<<<<<<< HEAD
/// The text of a file of the present form, from its members of the present names.
=======
/// The members of a file, written without a form number, as a file of the present form.
>>>>>>> 926c7a42ac00d908b8203a4894ed799c2d161a44
#[track_caller]
pub fn in_present_form(text: &str) -> String {
    let members = text.strip_prefix('{').expect("an object with members");
    format!("{{\"{FORM_NUMBER_MEMBER}\":{FORM_NUMBER},{members}")
}

/// The copies of files of an earlier form this directory holds, by name with their bytes.
pub fn copies_in(directory: &Path) -> Files {
    let files = settings_files(directory).into_iter();
    files.filter(|(name, _)| name.contains(".form-")).collect()
}

/// The parts the settingsDirectory holds, each with its file.
pub const PARTS: [(SavedPart, &str); 6] = [
    (SavedPart::ShackSettings, SHACK_SETTINGS),
    (SavedPart::OperatingStrategies, OPERATING_STRATEGIES),
    (SavedPart::WantedList, WANTED_LIST),
    (SavedPart::MostWantedList, MOST_WANTED_LIST),
    (SavedPart::ContestFile, CONTEST_FILE),
    (SavedPart::CountryFile, COUNTRY_FILE),
];

pub fn start(directory: &Path) -> Bench {
    Bench::start_on_files(Setup::default(), directory)
}

/// The operator's word for new settings ('CL-005-24').
pub fn create_settings(bench: &mut Bench) -> SettingsAnswer {
    let request = SettingsRequest::CreateSettings(CreateSettings);
    bench.ask(op(), request)
}

/// A start over a directory without settings, whose question the operator has answered with new
/// settings, so that the changes after it are kept.
#[track_caller]
pub fn start_new(directory: &Path) -> Bench {
    let mut bench = start(directory);
    let asked = bench.values().settings_question;
    assert_eq!(asked, SettingsQuestion::Open, "it holds no settings");
    assert_taken(&create_settings(&mut bench));
    bench
}

pub fn text_of(path: &Path) -> String {
    path.to_str().expect("a path in Unicode").to_string()
}

/// The runDirectory of a run that took `directory` at its start ('CL-005-01').
pub fn run_in(directory: Option<String>, missing: bool) -> RunDirectory {
    RunDirectory {
        path: directory,
        missing,
    }
}

pub fn to_directory(path: &Path) -> SettingChange {
    SettingChange::SettingsDirectory(Some(text_of(path)))
}

pub fn callsign(of: &str) -> SettingChange {
    SettingChange::Callsign(of.into())
}

pub fn read_json(path: &Path) -> Json {
    Json::read(&fs::read_to_string(path).unwrap())
}

/// The callsign the file of shackSettings in this directory holds.
pub fn kept_callsign(directory: &Path) -> Json {
    read_json(&directory.join(SHACK_SETTINGS))
        .at(&["callsign"])
        .clone()
}

/// The settings' files of the dataDirectory without the small file.
pub fn files_but_the_small_one(data: &Path) -> Files {
    let files = settings_files(data).into_iter();
    files.filter(|(name, _)| name != SMALL_FILE).collect()
}

/// Another program reads the file: until it is dropped everybody reads it, and nobody writes,
/// renames or removes it.
pub fn hold_against_renaming(path: &Path) -> File {
    const FILE_SHARE_READ: u32 = 1;
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .unwrap()
}

/// Another program holds the file: until it is dropped nobody reads, replaces or removes it.
pub fn hold(path: &Path) -> File {
    OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap()
}

/// Another program holds the directory: until it is dropped nobody lists what it holds.
pub fn hold_directory(path: &Path) -> File {
    // Windows opens a directory only with this flag.
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let held = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .unwrap();
    assert!(path.is_dir() && fs::read_dir(path).is_err());
    held
}

/// Nobody creates anything in the directory from now on; reading and removing it stay allowed.
pub fn deny_writing(directory: &Path) {
    // S-1-1-0 is everyone; WD and AD are the rights to add a file and a directory.
    let done = Command::new("icacls")
        .arg(directory)
        .args(["/deny", "*S-1-1-0:(WD,AD)"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(done.success());
    assert!(fs::read_dir(directory).is_ok());
    assert!(fs::write(directory.join("probe"), "x").is_err());
}

/// The first name under which a file is kept aside (SettingsFiles), blocked: a directory junction
/// whose target is not there has it, so that the name looks free; and the junction itself is held
/// open, since Windows would replace it, so that no file can be renamed to it. What a failed change
/// wrote at the file's place can thus not be taken away.
pub struct BlockedAside {
    junction: PathBuf,
    held: File,
}

impl BlockedAside {
    /// The directory of the file must be there, the file need not.
    pub fn of(file: &Path) -> Self {
        let junction = beside(file, "aside-1");
        let done = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&junction)
            .arg(file.with_file_name("no target of a junction"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(done.success(), "inconclusive: no junction could be made");
        // Windows opens a directory only with the first flag, and with the second the junction in
        // place of its target.
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let held = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&junction)
            .unwrap();
        BlockedAside { junction, held }
    }

    /// The name is free from now on.
    pub fn free(self) {
        drop(self.held);
        fs::remove_dir(self.junction).unwrap();
    }
}

/// The text the small file has that names this directory.
pub fn small_file_text(directory: &Path) -> String {
    let directory = quoted(&text_of(directory));
    in_present_form(&format!("{{\"settings_directory\":{directory}}}"))
}

#[track_caller]
pub fn assert_not_kept(answer: &SettingsAnswer) {
    assert_eq!(failed(answer).reason, SettingsFailure::StorageUnavailable);
}

/// The operator's change of one part; 1 and 2 are two changes.
pub fn change(bench: &mut Bench, part: SavedPart, n: i64) -> SettingsAnswer {
    match part {
        SavedPart::ShackSettings => bench.save(vec![callsign(&format!("HB9BL{n}"))]),
        SavedPart::OperatingStrategies => bench.create_strategy(own_strategy(&format!("Mine {n}"))),
        SavedPart::WantedList => bench.create_wanted(&format!("K{n}ABC")),
        SavedPart::MostWantedList => {
            let reply = most_wanted_json(&[(n, 246), (n + 1, 518)]);
            bench.fetch_most_wanted(Some(200), Some(reply.as_bytes()))
        }
        SavedPart::ContestFile => {
            let contests = vec![own_contest(&format!("test_{n}"), &format!("Test {n}"))];
            bench.replace_contests(contests)
        }
        SavedPart::CountryFile => {
            let text = CTY_TEXT.replace(CTY_VERSION, &format!("VER2026120{n}"));
            bench.fetch_country_file(Some(200), Some(text.as_bytes()))
        }
        SavedPart::SettingsDirectory => unreachable!("the small file is none of PARTS"),
    }
}

/// A run that changes every part and has kept each.
pub fn run_that_keeps_every_part(directory: &Path) -> Bench {
    let mut bench = start_new(directory);
    for (part, file) in PARTS {
        assert_taken(&change(&mut bench, part, 1));
        assert!(directory.join(file).is_file(), "{file}");
    }
    bench
}

/// The operator names the input in-1, and a list then finds it under this name.
pub fn name_input_seen_as(bench: &mut Bench, name: &str) {
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    assert_taken(&bench.list(vec![input("in-1", name)]));
}

pub fn audio_labels(v: SettingsValues) -> Vec<String> {
    v.audio_endpoints.into_iter().map(|e| e.label).collect()
}
