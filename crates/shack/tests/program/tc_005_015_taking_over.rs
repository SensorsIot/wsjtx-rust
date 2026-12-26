//! TC-005-015 'The files of an earlier version taken over or left' ('CL-005-20'), on the assembled
//! program.
//!
//! The dataDirectory, the program's directory and the directories elsewhere are folders of the
//! test. The moves of the files are the PC's own, until the test lets one fail or the program end
//! ('FileMoves'). What the taking over left is read while the shack's thread and the shack log's are
//! held before their first rounds: then the shack is ready, and nothing of its run has changed a file
//! yet, not even the shack log, which divides the file without a callsign at its start
//! ('CL-010-38').

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use wsjt_rust_settings::{
    CreateEntry, RunDirectory, SettingChange, SettingsCollection, WantedEntry,
};
use wsjt_rust_shack::{ShackLife, ShackStartRefusal, ShackThread};
use wsjt_rust_shacklog::log_limits::FILE_WAIT_SECONDS;
use wsjt_rust_shacklog::ExportLog;
use wsjt_rust_ui::{ActAnswer, AnswerItem, ShackAct, ShackValue, ShackValueName};

use crate::common::json::{beside, quoted, write_record, Changed, Json, LEFT_RECORD, OPEN_RECORD};
use crate::common::program::{
    first_settings, is_key, kept_settings, put_settings, taken, FileMoves, Happened, RadioSetup,
    Start, TestProgram, CALLSIGN,
};
use crate::common::{wait_for, wait_until, TestFolder, T0};

const SMALL_FILE: &str = "settings_directory.json";
const SHACK_SETTINGS: &str = "shack_settings.json";
const WANTED_LIST: &str = "wanted_list.json";
const CONTEST_FILE: &str = "contest_file.json";
/// The file of the shack log without a callsign, the only one an earlier version kept.
const LOG_FILE: &str = "wsjt-rust-shacklog.adi";
/// The file of a callsign log, that of the callsign the records of LOG_FILE name but one.
pub(super) const CALLSIGN_LOG: &str = "wsjt-rust-shacklog-Q0SHK.adi";
const CALLSIGN_LOG_COPY: &str = "wsjt-rust-shacklog-Q0SHK.form-2-1.adi";
const LOG_ASIDE: &str = "wsjt-rust-shacklog.aside-1.adi";
/// The next free name of a file kept aside ('CL-010-38').
const NEXT_LOG_ASIDE: &str = "wsjt-rust-shacklog.aside-2.adi";
const LINK_LOG: &str = "link-traffic.log";
const OLDER_LINK_LOG: &str = "link-traffic.1.log";
/// Where an unfinished taking over leaves its files and its record.
pub(super) const TAKING_OVER: &str = "taking_over";

/// The callsign of the settings of the earlier version, and that of an unfinished change.
const EARLIER: &str = "Q1ABC";
const UNFINISHED: &str = "Q2ABC";

// ---------------------------------------------------------------------------------------------
// The files.

/// The files below a directory by their paths in it, "/" between two names, with their bytes; a
/// directory ends with "/" and has none.
pub(super) type Tree = BTreeMap<String, Vec<u8>>;

pub(super) fn tree(directory: &Path) -> Tree {
    let mut tree = Tree::new();
    add_to(&mut tree, directory, "");
    tree
}

fn add_to(tree: &mut Tree, directory: &Path, before: &str) {
    for entry in fs::read_dir(directory).expect("a directory of the test") {
        let entry = entry.expect("an entry");
        let name = entry.file_name().into_string().expect("a name");
        let name = format!("{before}{name}");
        if entry.path().is_dir() {
            let name = format!("{name}/");
            add_to(tree, &entry.path(), &name);
            tree.insert(name, Vec::new());
        } else {
            let bytes = fs::read(entry.path()).unwrap_or_else(|e| panic!("{name}: {e}"));
            tree.insert(name, bytes);
        }
    }
}

/// The frozen files of the settings' or the shack log's tests, a directory for each form.
fn forms(of: &str) -> PathBuf {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    crates.join(of).join("tests/forms")
}

/// A frozen file of form 1.
fn of_form_1(of: &str, name: &str) -> Vec<u8> {
    let file = forms(of).join("form-1").join(name);
    fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// The header of a callsign log in the present form, the newest one frozen, up to its form number.
fn present_log_header() -> String {
    let entries = fs::read_dir(forms("shacklog")).expect("the frozen forms");
    let numbers = entries.filter_map(|entry| {
        let name = entry.expect("an entry").file_name();
        name.to_str()?.strip_prefix("form-")?.parse::<u32>().ok()
    });
    let newest = numbers.max().expect("a frozen form");
    let file = forms("shacklog")
        .join(format!("form-{newest}"))
        .join(CALLSIGN_LOG);
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let number = format!(">{newest}\n");
    let start = text
        .find("<app_wsjtrust_form_number:")
        .expect("its form number");
    let length = text[start..].find(&number).expect("the number of its form") + number.len();
    text[..start + length].to_owned()
}

/// The settings with this callsign, in the place of the directory's own, in form 1.
fn put_settings_of(directory: &Path, callsign: &str) {
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.callsign = callsign.into();
    put_settings(directory, settings);
    let file = directory.join(SHACK_SETTINGS);
    let text = fs::read_to_string(&file).expect("the settings of the test");
<<<<<<< HEAD
    let mut form_1 = Json::read(&text);
    let members = form_1.members();
    members.remove("form_number").expect("the form number");
    for (present, former) in [
        ("kept_audio_drives", "kept_tx_levels"),
        ("kept_common_audio_drive", "kept_common_tx_level"),
    ] {
        let value = members.remove(present).expect("a kept audio drive");
        members.insert(former.into(), value);
    }
    fs::write(&file, form_1.write()).expect("a file of the test");
=======
    // Form 1 has no form number, and no list of station locations but one of them, absent here
    // ('CL-005-21').
    let mut json = Json::read(&text);
    let number = json.members().remove("form_number");
    assert!(matches!(number, Some(Json::Number(_))), "{number:?}");
    let locations = json.members().remove("lotw_station_locations");
    assert_eq!(locations, Some(Json::Array(Vec::new())));
    fs::write(&file, json.write()).expect("a file of the test");
}

/// A callsign log of Q0SHK with one record, of Q7ABC: the last record of LOG_FILE under another call
/// and another contact id.
pub(super) fn callsign_log() -> Vec<u8> {
    let earlier = String::from_utf8(of_form_1("shacklog", LOG_FILE)).expect("a text");
    let last = earlier.lines().last().expect("its last record");
    let record = last.replace("Q6ABC", "Q7ABC").replace("0006 ", "0007 ");
    assert!(record.contains("<call:5>Q7ABC") && !record.contains("0006 "));
    format!("{}<eoh>\n{record}\n", present_log_header()).into_bytes()
>>>>>>> 926c7a42ac00d908b8203a4894ed799c2d161a44
}

/// The text of a file of the settings with this callsign.
fn settings_text(callsign: &str) -> String {
    let folder = TestFolder::new();
    put_settings_of(folder.path(), callsign);
    fs::read_to_string(folder.join(SHACK_SETTINGS)).expect("the settings of the test")
}

/// The small file that names this directory.
fn small_file(directory: &Path) -> String {
    let directory = quoted(directory.to_str().expect("a path in Unicode"));
    format!("{{\"settings_directory\":{directory}}}")
}

/// Puts every file an earlier version kept into the program's directory, the small file naming the
/// dataDirectory, and beside them files of nobody's concern.
fn put_every_file(start: &Start) {
    let program = &start.program_directory;
    put_settings_of(program, EARLIER);
    let put = |name: &str, bytes: &[u8]| {
        fs::write(program.join(name), bytes).expect("a file of the test");
    };
    put(SMALL_FILE, small_file(&start.data_directory).as_bytes());
    for name in [
        "operating_strategies.json",
        WANTED_LIST,
        "most_wanted_list.json",
        CONTEST_FILE,
        "country_file.txt",
        "audio_last_names.json",
    ] {
        put(name, &of_form_1("settings", name));
    }
    put(LOG_FILE, &of_form_1("shacklog", LOG_FILE));
    put(CALLSIGN_LOG, &callsign_log());
    // Files that are never read again, each with bytes of its own that are no text.
    put("wanted_list.aside-1.json", b"\xff\x00 kept aside\r\n");
    put("shack_settings.form-1-1.json", b"\xfe a copy");
    put("wsjt-rust-shacklog.form-1-1.adi", b"\xfd a copy of the log");
    put(CALLSIGN_LOG_COPY, b"\xfc a copy of a callsign log");
    put(LOG_ASIDE, b"\xfb a log kept aside");
    put(LINK_LOG, b"1797249600000 1 300\n");
    put(OLDER_LINK_LOG, b"1797249500000 1 20\n");
    put("cert.pem", b"a TLS file");
    put("notes.txt", b"the operator's own");
}

const NOT_TAKEN_OVER: [&str; 2] = ["cert.pem", "notes.txt"];

/// What the dataDirectory holds after everything of `program` was taken over.
fn taken_over(program: &Tree) -> Tree {
    let mut all = Tree::from([("Logs/".to_string(), Vec::new())]);
    for (name, bytes) in program {
        if NOT_TAKEN_OVER.contains(&name.as_str()) {
            continue;
        }
        let place = match name.starts_with("link-traffic.") {
            true => format!("Logs/{name}"),
            false => name.clone(),
        };
        all.insert(place, bytes.clone());
    }
    all
}

fn only_logs() -> Tree {
    Tree::from([("Logs/".to_string(), Vec::new())])
}

/// Another program holds the file or the directory: until it is dropped nobody reads, renames or
/// removes it.
pub(super) fn hold(path: &Path) -> File {
    // Windows opens a directory only with this flag.
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    OpenOptions::new()
        .read(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .expect("held by the test")
}

/// Another program reads the file: everybody reads it, and nobody renames or removes it.
pub(super) fn hold_against_renaming(path: &Path) -> File {
    const FILE_SHARE_READ: u32 = 1;
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .expect("held by the test")
}

// ---------------------------------------------------------------------------------------------
// The starts.

/// A start in the folder, with an empty program's directory and no dataDirectory yet.
fn new_start(folder: &TestFolder) -> Start {
    Start::in_folder(folder, RadioSetup::Cat)
}

/// A start with everything of an earlier version in the program's directory.
pub(super) fn start_with_every_file(folder: &TestFolder) -> Start {
    let start = new_start(folder);
    put_every_file(&start);
    start
}

/// The program started, the shack's thread and the shack log's held before their first rounds: the
/// dataDirectory is ready and the settings are read.
#[track_caller]
fn started_and_held(start: &mut Start) -> TestProgram {
    start.hold_at_start = vec![ShackThread::Shack, ShackThread::Log];
    let program = TestProgram::start(start);
    wait_for("the shack ready", || {
        assert_ne!(
            program.life(),
            ShackLife::Ended,
            "the start ended: {:?}, {:?}",
            program.start_refusal(),
            program.record.all()
        );
        program.program().origin()
    });
    program.pace.wait_held(ShackThread::Shack);
    program.pace.wait_held(ShackThread::Log);
    program
}

/// The held program goes on until it is in service; where the settings ask, for want of any
/// ('CL-005-24'), the operator creates them.
#[track_caller]
fn goes_on(program: &TestProgram) {
    program.pace.release_all();
    program.run_until("the start over", |p| p.life() != ShackLife::Startup);
    if program.life() == ShackLife::AwaitingSettings {
        program.wait_asking();
        let answer = program.create_settings();
        assert!(taken(&answer), "the settings created: {answer:?}");
    }
    program.wait_in_service();
}

/// Starts the program, reads what the dataDirectory then holds, and lets it go into service.
#[track_caller]
fn in_service(start: &mut Start) -> (TestProgram, Tree) {
    let program = started_and_held(start);
    let data = tree(&start.data_directory);
    goes_on(&program);
    (program, data)
}

/// The start ends as not ready: its text on the PC, no station and nothing keyed. The path told.
/// The clock stands still meanwhile, so a start that waits on the passed time does not end.
#[track_caller]
pub(super) fn not_ready(start: &Start) -> PathBuf {
    let mut program = TestProgram::start(start);
    wait_until("the start ended", || program.life() == ShackLife::Ended);
    let waited_ms = program.clock.now() - T0;
    assert_eq!(
        program.start_refusal(),
        Some(ShackStartRefusal::DataDirectoryNotReady)
    );
    assert!(program.stations().is_empty(), "no station started");
    assert!(
        waited_ms < FILE_WAIT_SECONDS * 1000,
        "it waits for no file: {waited_ms} ms"
    );
    assert_eq!(program.run_to_end(), ExitCode::FAILURE);
    let all = program.record.all();
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
    let ended = program.record.first(|h| *h == Happened::PcReleased);
    let mut told = all.iter().enumerate().filter_map(|(at, h)| match h {
        Happened::Told(text) => Some((at, text.clone())),
        _ => None,
    });
    let (at, text) = told.next().expect("the operator is told");
    assert!(told.next().is_none(), "told once: {all:?}");
    let ended = ended.expect("the PC released at the end");
    assert!(at < ended, "told before the end: {all:?}");
    let path = text.strip_prefix("Data folder not ready \u{b7} ");
    path.unwrap_or_else(|| panic!("{text}")).into()
}

/// The program ends in the middle of the taking over, once `after` files are moved.
#[track_caller]
pub(super) fn ends_in_the_middle(start: &mut Start, after: usize) {
    start.file_moves = FileMoves::ProgramEnds { after };
    let mut program = TestProgram::start(start);
    // A program that does not end there runs on, so its end is waited for only once it has come.
    wait_for("the end in the middle of the taking over", || {
        let origin = program.program().origin();
        assert_eq!(origin, None, "the shack is ready without that end");
        program
            .record
            .first(|h| *h == Happened::ProgramEndsInMiddle)
    });
    let ended = program.program.take().expect("the program").wait();
    assert_eq!(ended, ExitCode::FAILURE, "it ended by the test's panic");
    start.file_moves = FileMoves::Made;
}

/// The names of the files put into the dataDirectory so far, those of its folders not counted.
fn put_so_far(start: &Start) -> Vec<String> {
    let names = tree(&start.data_directory).into_keys();
    names.filter(|name| !name.contains('/')).collect()
}

// ---------------------------------------------------------------------------------------------
// What the shack works on.

fn callsign(program: &TestProgram) -> String {
    match program.shack_value(ShackValueName::Callsign) {
        Some(ShackValue::Callsign(callsign)) => callsign,
        other => panic!("the callsign: {other:?}"),
    }
}

fn run_directory(program: &TestProgram) -> RunDirectory {
    match program.shack_value(ShackValueName::RunDirectory) {
        Some(ShackValue::RunDirectory(directory)) => directory,
        other => panic!("the runDirectory: {other:?}"),
    }
}

fn wanted(program: &TestProgram) -> Vec<String> {
    match program.shack_value(ShackValueName::WantedList) {
        Some(ShackValue::WantedList(list)) => list.into_iter().map(|e| e.pattern).collect(),
        other => panic!("the wanted list: {other:?}"),
    }
}

/// The operator adds a callsign to the wanted list: a change of that file alone.
#[track_caller]
fn want_callsign(program: &TestProgram, pattern: &str) {
    let create = CreateEntry {
        collection: SettingsCollection::WantedList,
        expected_revision: program.wanted_list_revision(),
        operating_strategy: None,
        wanted: Some(WantedEntry {
            pattern: pattern.into(),
            added_utc_ms: T0,
        }),
        frequency: None,
    };
    let answer = program.shack_act(ShackAct::CreateEntry(Box::new(create)));
    assert!(taken(&answer), "the entry added: {answer:?}");
}

/// The other callsigns of the QSOs in the text of a log.
fn calls_in(text: &str) -> Vec<String> {
    let lines = text.lines().filter(|l| l.starts_with("<call:"));
    lines
        .map(|line| {
            let value = line.split_once('>').expect("a field").1;
            value.split([' ', '<']).next().expect("a call").to_owned()
        })
        .collect()
}

/// The callsigns of the QSOs of the present callsign log, by its export.
pub(super) fn calls(program: &TestProgram) -> Vec<String> {
    let answer = program.shack_act(ShackAct::ExportLog(ExportLog));
    let ActAnswer::Item(item) = &answer else {
        panic!("the export: {answer:?}");
    };
    let AnswerItem::AdifFile(file) = &**item else {
        panic!("the export: {item:?}");
    };
    calls_in(&file.text)
}

/// The shack works on with the settings and the QSOs of the earlier version, in the dataDirectory.
#[track_caller]
pub(super) fn works_on_with_every_file(program: &TestProgram) {
    assert_eq!(callsign(program), EARLIER);
    assert_eq!(wanted(program), ["Q3ABC", "Q4*"]);
    let strategies = program.strategies();
    assert!(strategies.iter().any(|s| s.name == "Mine 1"));
    let contests = program.contests();
    assert!(contests.iter().any(|c| c.id == "contest_0"));
    assert_eq!(
        program.shack_value(ShackValueName::UnusableSaved),
        Some(ShackValue::UnusableSaved(Vec::new()))
    );
    // Of the file without a callsign each record is in the log of the callsign it names, the one that
    // names none in that of the shack's callsign; the file is kept aside as it was ('CL-010-38').
    assert_eq!(calls(program), ["Q2ABC"]);
    let read = |name: &str| {
        let file = program.data_directory.join(name);
        fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
    };
    let other = String::from_utf8(read(CALLSIGN_LOG)).expect("a text");
    assert_eq!(
        calls_in(&other),
        ["Q7ABC", "Q1ABC", "Q3ABC", "Q4ABC", "Q5ABC", "Q6ABC"]
    );
    assert!(!program.data_directory.join(LOG_FILE).exists());
    assert_eq!(read(NEXT_LOG_ASIDE), of_form_1("shacklog", LOG_FILE));
    assert_eq!(
        program.shack_value(ShackValueName::UnreadableCallsignLogs),
        Some(ShackValue::UnreadableCallsignLogs(Vec::new()))
    );
}

/// The shack works with the settings it has in a first start of the tests.
#[track_caller]
fn started_empty(program: &TestProgram) {
    assert_eq!(callsign(program), CALLSIGN);
    assert!(calls(program).is_empty());
}

/// A start that takes everything over, and nothing of a taking over is left.
#[track_caller]
fn takes_everything_over(start: &mut Start, more: &[(&str, &str)]) {
    let earlier = tree(&start.program_directory);
    let mut expected = taken_over(&earlier);
    for (name, text) in more {
        expected.insert((*name).into(), (*text).into());
    }
    let (program, data) = in_service(start);
    assert_eq!(data, expected);
    works_on_with_every_file(&program);
    drop(program);
    assert_eq!(tree(&start.program_directory), earlier, "unchanged");
}

// ---------------------------------------------------------------------------------------------
// The runs.

// Proves: TC-005-015-P
#[test]
fn without_a_file_anywhere_the_shack_starts_empty() {
    let folder = TestFolder::new();
    let mut start = new_start(&folder);
    let program = started_and_held(&mut start);
    assert_eq!(tree(&start.data_directory), only_logs());
    program.pace.release_all();
    let asked = program.wait_asking();
    assert_eq!(Some(asked.as_str()), start.data_directory.to_str());
    let answer = program.create_settings();
    assert!(taken(&answer), "{answer:?}");
    program.wait_in_service();
    started_empty(&program);
    assert!(tree(&start.program_directory).is_empty());
}

// Factor: programDirectory=everyFile
// Proves: TC-005-015-P
#[test]
fn every_file_of_an_earlier_version_is_taken_over_once_byte_for_byte() {
    let folder = TestFolder::new();
    let mut start = start_with_every_file(&folder);
    takes_everything_over(&mut start, &[]);

    // The next start takes over nothing more, whatever the program's directory holds then.
    let later = start.program_directory.join(WANTED_LIST);
    fs::write(&later, "a later one").expect("a file of the test");
    let before = tree(&start.data_directory);
    let (program, data) = in_service(&mut start);
    assert_eq!(data, before);
    works_on_with_every_file(&program);
}

/// Another change of the settings in this directory, ended in the middle: other settings, and a
/// ContestFile where none was. The files as they were stay in what it gives.
fn change_ended_in_the_middle(directory: &Path) -> [Changed; 2] {
    let settings = Changed::replaced(&directory.join(SHACK_SETTINGS));
    settings.done_with(&settings_text(UNFINISHED));
    let contests = Changed::added(&directory.join(CONTEST_FILE));
    contests.done_with("contests of the change");
    [settings, contests]
}

// Factor: programDirectory=unfinishedChangeThere
// Proves: TC-005-015-P
#[test]
fn files_of_an_unfinished_change_are_taken_over_as_before_it() {
    let folder = TestFolder::new();
    let mut start = new_start(&folder);
    let program_directory = start.program_directory.clone();
    put_settings_of(&program_directory, EARLIER);
    fs::write(
        program_directory.join(WANTED_LIST),
        of_form_1("settings", WANTED_LIST),
    )
    .expect("a file of the test");
    let expected = taken_over(&tree(&program_directory));
    let changes = change_ended_in_the_middle(&program_directory);
    write_record(&program_directory, &changes);
    let earlier = tree(&program_directory);

    let (program, data) = in_service(&mut start);
    assert_eq!(data, expected, "neither the change nor its record");
    assert_eq!(callsign(&program), EARLIER);
    assert_eq!(wanted(&program), ["Q3ABC", "Q4*"]);
    assert_eq!(tree(&program_directory), earlier, "unchanged");
}

/// The settings before the change are not in their place yet, and what the change wrote is lost
/// nowhere: it stands there still or is kept aside ('CL-005-02').
#[track_caller]
fn assert_not_put_back(settings: &Path) {
    let before = fs::read(beside(settings, "before-1")).expect("the settings before the change");
    assert_ne!(fs::read(settings).ok(), Some(before), "not put back yet");
    let there = tree(settings.parent().expect("its directory"));
    let unfinished = settings_text(UNFINISHED);
    assert!(
        there.values().any(|bytes| bytes == unfinished.as_bytes()),
        "what the change wrote is kept: {:?}",
        there.keys()
    );
}

/// The settings stand in a directory elsewhere, which the small file of this directory names, and
/// a change there ended in the middle, its record in this directory. The directory elsewhere.
fn unfinished_elsewhere(directory: &Path) -> PathBuf {
    let elsewhere = directory.with_file_name("E");
    fs::create_dir_all(directory).expect("a directory of the test");
    put_settings_of(&elsewhere, EARLIER);
    fs::write(directory.join(SMALL_FILE), small_file(&elsewhere)).expect("a file of the test");
    let changes = change_ended_in_the_middle(&elsewhere);
    write_record(directory, &changes);
    elsewhere
}

/// The file of E that holds the settings before the change is read all the while and cannot be put
/// back in the first run, so that the second has them only by the record carried over.
// Factor: programDirectory=unfinishedChangeElsewhere
// Proves: TC-005-015-P
#[test]
fn settings_elsewhere_count_as_before_an_unfinished_change_at_this_start_and_the_next() {
    let folder = TestFolder::new();
    let mut start = new_start(&folder);
    let elsewhere = unfinished_elsewhere(&start.program_directory);
    let earlier = tree(&start.program_directory);
    let settings = elsewhere.join(SHACK_SETTINGS);
    let held = hold_against_renaming(&beside(&settings, "before-1"));

    let (mut program, data) = in_service(&mut start);
    assert_eq!(data[SMALL_FILE], earlier[SMALL_FILE]);
    assert_eq!(callsign(&program), EARLIER);
    program.close();
    assert_not_put_back(&settings);
    assert!(!elsewhere.join(LEFT_RECORD).exists() && !elsewhere.join(OPEN_RECORD).exists());

    let (program, _) = in_service(&mut start);
    assert_eq!(callsign(&program), EARLIER, "at the next start too");
    assert_eq!(
        run_directory(&program).path.as_deref(),
        elsewhere.to_str(),
        "in the settingsDirectory"
    );
    drop(held);
    let answer = program.save(vec![SettingChange::CallFirst(false)]);
    assert!(taken(&answer), "{answer:?}");
    let kept = kept_settings_of(&program, &elsewhere);
    assert_eq!((kept.0.as_str(), kept.1), (EARLIER, false));
    assert_eq!(tree(&start.program_directory), earlier, "unchanged");
}

/// The callsign and callFirst the directory keeps once the shack has kept them.
fn kept_settings_of(program: &TestProgram, directory: &Path) -> (String, bool) {
    let mut found = None;
    program.run_until("the settings files readable", |_| {
        found = kept_settings(directory);
        found.is_some()
    });
    let kept = found.expect("the settings read");
    (kept.callsign, kept.call_first)
}

/// Each of the files the dataDirectory can hold is one of its own, usable or not.
// Factor: dataDirectory=fileOfItsOwn, programDirectory=everyFile
// Proves: TC-005-015-N
#[test]
fn with_a_file_of_its_own_in_the_data_directory_nothing_is_taken_over() {
    let log = of_form_1("shacklog", LOG_FILE);
    let of_a_callsign = callsign_log();
    let rows: [(&str, &[u8]); 17] = [
        (SMALL_FILE, b"unusable"),
        (SHACK_SETTINGS, b"unusable"),
        ("operating_strategies.json", b"unusable"),
        (WANTED_LIST, b"unusable"),
        ("most_wanted_list.json", b"unusable"),
        (CONTEST_FILE, b"unusable"),
        ("country_file.txt", b"unusable"),
        ("audio_last_names.json", b"unusable"),
        ("wanted_list.aside-2.json", b"kept aside"),
        ("shack_settings.form-1-1.json", b"a copy"),
        (LOG_FILE, &log),
        ("wsjt-rust-shacklog.form-1-3.adi", b"a copy"),
        (CALLSIGN_LOG, &of_a_callsign),
        (CALLSIGN_LOG, b"unusable"),
        (CALLSIGN_LOG_COPY, b"a copy"),
        (LOG_ASIDE, b"kept aside"),
        // A name without regard to letter case, as Windows takes it.
        ("Wanted_List.JSON", b"unusable"),
    ];
    for (name, bytes) in rows {
        println!("{name}");
        let folder = TestFolder::new();
        let mut start = start_with_every_file(&folder);
        let earlier = tree(&start.program_directory);
        fs::create_dir(&start.data_directory).expect("the dataDirectory");
        fs::write(start.data_directory.join(name), bytes).expect("a file of the test");
        let mut expected = only_logs();
        expected.insert(name.into(), bytes.into());
        let (program, data) = in_service(&mut start);
        assert_eq!(data, expected, "{name}");
        assert_eq!(callsign(&program), CALLSIGN, "{name}");
        // Of its own QSOs those of the shack's callsign: the one of LOG_FILE that names none.
        let own: &[&str] = if name == LOG_FILE { &["Q2ABC"] } else { &[] };
        assert_eq!(calls(&program), own, "{name}");
        assert_eq!(tree(&start.program_directory), earlier, "{name}");
    }
}

/// The record alone, which can be read or not and is of its form or not.
// Factor: dataDirectory=fileOfItsOwn, programDirectory=everyFile
// Proves: TC-005-015-E
#[test]
fn with_a_record_of_an_unfinished_change_alone_in_the_data_directory_nothing_is_taken_over() {
    for (name, of_its_form, readable) in [
        (OPEN_RECORD, true, true),
        (LEFT_RECORD, true, true),
        (OPEN_RECORD, false, true),
        (OPEN_RECORD, true, false),
    ] {
        println!("{name}, of its form: {of_its_form}, readable: {readable}");
        let folder = TestFolder::new();
        let mut start = start_with_every_file(&folder);
        fs::create_dir(&start.data_directory).expect("the dataDirectory");
        let record = start.data_directory.join(name);
        if of_its_form {
            let gone = Changed::added(&folder.join("F").join(WANTED_LIST));
            write_record(&start.data_directory, &[gone]);
            fs::rename(start.data_directory.join(OPEN_RECORD), &record).expect("its name");
        } else {
            fs::write(&record, "no record").expect("a file of the test");
        }
        let before = fs::read(&record).expect("the record");
        let held = (!readable).then(|| hold(&record));
        let program = started_and_held(&mut start);
        drop(held);
        let mut expected = only_logs();
        expected.insert(name.into(), before);
        assert_eq!(tree(&start.data_directory), expected);
        goes_on(&program);
        started_empty(&program);
    }
}

// Factor: programDirectory=everyFile
// Proves: TC-005-015-E
#[test]
fn a_data_directory_with_its_folder_logs_alone_takes_everything_over() {
    let folder = TestFolder::new();
    let mut start = start_with_every_file(&folder);
    let logs = start.data_directory.join("Logs");
    fs::create_dir_all(&logs).expect("the folder Logs");
    // A link byte log that stands there already is no failure, and stays.
    fs::write(logs.join(LINK_LOG), "its own\n").expect("a file of the test");
    takes_everything_over(&mut start, &[("Logs/link-traffic.log", "its own\n")]);
}

// Factor: dataDirectory=cannotBeRead
// Proves: TC-005-015-N
#[test]
fn a_data_directory_that_cannot_be_read_ends_the_start() {
    let folder = TestFolder::new();
    let mut start = new_start(&folder);
    fs::create_dir(&start.data_directory).expect("the dataDirectory");
    let held = hold(&start.data_directory);
    assert!(fs::read_dir(&start.data_directory).is_err());
    assert_eq!(not_ready(&start), start.data_directory);
    drop(held);
    assert!(put_so_far(&start).is_empty());
    // It takes the steps anew at the next start.
    put_every_file(&start);
    takes_everything_over(&mut start, &[]);
}

// Factor: takingOver=fails, programDirectory=everyFile
// Proves: TC-005-015-N
#[test]
fn a_taking_over_that_fails_leaves_no_file_and_the_next_start_takes_over() {
    for after in [0, 1, 6, 12] {
        println!("after {after} files");
        let folder = TestFolder::new();
        let mut start = start_with_every_file(&folder);
        let earlier = tree(&start.program_directory);
        start.file_moves = FileMoves::OneFails { after };
        not_ready(&start);
        assert_eq!(tree(&start.data_directory), only_logs());
        assert_eq!(tree(&start.program_directory), earlier);
        start.file_moves = FileMoves::Made;
        takes_everything_over(&mut start, &[]);
    }
}

/// The files it had put could not be removed either: the next start does it.
// Factor: takingOver=fails, programDirectory=everyFile
// Proves: TC-005-015-E
#[test]
fn a_taking_over_that_fails_and_cannot_be_undone_is_undone_by_the_next_start() {
    let folder = TestFolder::new();
    let mut start = start_with_every_file(&folder);
    start.file_moves = FileMoves::AllFail { after: 3 };
    not_ready(&start);
    start.file_moves = FileMoves::Made;
    // What the earlier version had is another by now: nothing of the first try is left.
    let changed = settings_text("Q1ABC").replace("FN42", "JN47");
    fs::write(start.program_directory.join(SHACK_SETTINGS), changed).expect("a file of the test");
    takes_everything_over(&mut start, &[]);
}

/// The operator's own files in the dataDirectory stay, whenever the program ended.
// Factor: takingOver=programEndsInMiddle, programDirectory=everyFile
// Proves: TC-005-015-P
#[test]
fn a_taking_over_the_program_ended_in_is_undone_and_made_anew() {
    let own = [("notes.txt", "own"), ("Logs/notes.txt", "own")];
    for after in [0, 1, 7, 13] {
        println!("after {after} files");
        let folder = TestFolder::new();
        let mut start = start_with_every_file(&folder);
        ends_in_the_middle(&mut start, after);
        let all = tree(&start.data_directory);
        let places = all.keys().filter(|name| !name.starts_with(TAKING_OVER));
        // Every place but the folder Logs itself.
        assert_eq!(places.count() - 1, after, "{:?}", all.keys());
        for (name, text) in own {
            fs::write(start.data_directory.join(name), text).expect("a file of the test");
        }
        let changed = settings_text(EARLIER).replace("FN42", "JN47");
        fs::write(start.program_directory.join(SHACK_SETTINGS), changed).expect("a file");
        takes_everything_over(&mut start, &own);
    }
}

// ---------------------------------------------------------------------------------------------
// An unfinished taking over.

/// It counts as unfinished until each of its files is removed.
// Factor: takingOver=programEndsInMiddle, programDirectory=everyFile
// Proves: TC-005-015-N
#[test]
fn a_file_of_an_unfinished_taking_over_that_cannot_be_removed_ends_the_start() {
    let folder = TestFolder::new();
    let mut start = start_with_every_file(&folder);
    ends_in_the_middle(&mut start, 5);
    let put = put_so_far(&start);
    let file = start.data_directory.join(put.last().expect("a file put"));
    let held = hold(&file);
    for time in ["first", "second"] {
        assert_eq!(not_ready(&start), file, "the {time} time");
    }
    drop(held);
    takes_everything_over(&mut start, &[]);
}

// Factor: takingOver=programEndsInMiddle, programDirectory=everyFile
// Proves: TC-005-015-N
#[test]
fn a_start_that_cannot_tell_whether_a_taking_over_is_unfinished_ends() {
    let folder = TestFolder::new();
    let mut start = start_with_every_file(&folder);
    ends_in_the_middle(&mut start, 5);
    let before = tree(&start.data_directory);
    let record = start.data_directory.join(TAKING_OVER).join("files.txt");
    let held = hold(&record);
    assert_eq!(not_ready(&start), record);
    drop(held);
    assert_eq!(tree(&start.data_directory), before, "no file is touched");
    takes_everything_over(&mut start, &[]);
}

/// Somebody put one of these files there meanwhile: it is not one of the taking over, and with it
/// the dataDirectory holds a file of its own.
// Factor: takingOver=programEndsInMiddle, dataDirectory=fileOfItsOwn
// Proves: TC-005-015-E
#[test]
fn a_file_the_unfinished_taking_over_did_not_put_there_stays_and_nothing_is_taken_over() {
    let folder = TestFolder::new();
    let mut start = start_with_every_file(&folder);
    ends_in_the_middle(&mut start, 2);
    let put = put_so_far(&start);
    let candidates = [WANTED_LIST, CONTEST_FILE, "country_file.txt"];
    let not_put = candidates
        .iter()
        .find(|name| !put.iter().any(|p| p == *name));
    let name = not_put.expect("one of three is not among two");
    fs::write(start.data_directory.join(name), "somebody's").expect("a file of the test");
    let (program, data) = in_service(&mut start);
    let mut expected = only_logs();
    expected.insert((*name).into(), "somebody's".into());
    assert_eq!(data, expected);
    started_empty(&program);
}

// ---------------------------------------------------------------------------------------------
// The program's directory.

// Factor: takingOver=fails, programDirectory=everyFile
// Proves: TC-005-015-N
#[test]
fn a_program_directory_that_cannot_be_read_ends_the_start_only_where_it_is_looked_at() {
    let folder = TestFolder::new();
    let mut start = start_with_every_file(&folder);
    let held = hold(&start.program_directory);
    assert!(fs::read_dir(&start.program_directory).is_err());
    assert_eq!(not_ready(&start), start.program_directory);
    assert_eq!(tree(&start.data_directory), only_logs());

    // With a file of its own the dataDirectory is ready without it.
    fs::write(start.data_directory.join("wanted_list.aside-1.json"), "x").expect("a file");
    let (program, _) = in_service(&mut start);
    started_empty(&program);
    drop(held);
}

/// A file another program holds is not waited for: the start ends at once.
// Factor: takingOver=fails, programDirectory=everyFile
// Proves: TC-005-015-N
#[test]
fn a_file_of_the_program_directory_that_is_held_ends_the_start_at_once() {
    for name in [
        LOG_FILE,
        SMALL_FILE,
        WANTED_LIST,
        "wanted_list.aside-1.json",
    ] {
        println!("{name}");
        let folder = TestFolder::new();
        let mut start = start_with_every_file(&folder);
        let file = start.program_directory.join(name);
        let held = hold(&file);
        assert_eq!(not_ready(&start), file);
        assert_eq!(tree(&start.data_directory), only_logs());
        drop(held);
        takes_everything_over(&mut start, &[]);
    }
}

// Factor: programDirectory=everyFile
// Proves: TC-005-015-E
#[test]
fn a_link_byte_log_that_cannot_be_taken_over_is_left_out() {
    let folder = TestFolder::new();
    let mut start = start_with_every_file(&folder);
    let mut expected = taken_over(&tree(&start.program_directory));
    expected
        .remove("Logs/link-traffic.log")
        .expect("one of them");
    let held = hold(&start.program_directory.join(LINK_LOG));
    let (program, data) = in_service(&mut start);
    assert_eq!(data, expected);
    works_on_with_every_file(&program);
    drop(held);
}

// Factor: programDirectory=unfinishedChangeThere, takingOver=fails
// Proves: TC-005-015-N
#[test]
fn a_record_in_the_program_directory_that_cannot_be_read_ends_the_start() {
    let folder = TestFolder::new();
    let mut start = new_start(&folder);
    put_settings_of(&start.program_directory, EARLIER);
    let changes = change_ended_in_the_middle(&start.program_directory);
    write_record(&start.program_directory, &changes);
    let record = start.program_directory.join(OPEN_RECORD);
    let held = hold(&record);
    assert_eq!(not_ready(&start), record);
    assert_eq!(tree(&start.data_directory), only_logs());
    drop(held);
    let (program, _) = in_service(&mut start);
    assert_eq!(callsign(&program), EARLIER);
}

// Factor: programDirectory=unfinishedChangeThere
// Proves: TC-005-015-E
#[test]
fn with_a_record_not_of_its_form_the_files_go_as_they_stand() {
    let folder = TestFolder::new();
    let mut start = new_start(&folder);
    put_settings_of(&start.program_directory, EARLIER);
    let expected = taken_over(&tree(&start.program_directory));
    fs::write(start.program_directory.join(OPEN_RECORD), "no record").expect("a file");
    let (program, data) = in_service(&mut start);
    assert_eq!(data, expected);
    assert_eq!(callsign(&program), EARLIER);
}

/// The small file names the program's directory itself, so the shack works on there, as a directory
/// the operator named, and the record of the unfinished change there goes along.
// Factor: programDirectory=unfinishedChangeThere
// Proves: TC-005-015-E
#[test]
fn an_unfinished_change_in_a_program_directory_the_small_file_names_is_put_back_by_the_next() {
    let folder = TestFolder::new();
    let mut start = new_start(&folder);
    let directory = start.program_directory.clone();
    put_settings_of(&directory, EARLIER);
    fs::write(directory.join(SMALL_FILE), small_file(&directory)).expect("a file of the test");
    let changes = change_ended_in_the_middle(&directory);
    write_record(&directory, &changes);
    let settings = directory.join(SHACK_SETTINGS);
    // One of its two files cannot be put back in the first run and in the first change.
    let held = hold_against_renaming(&beside(&settings, "before-1"));

    for time in ["this start", "the next"] {
        let (mut program, _) = in_service(&mut start);
        assert_eq!(callsign(&program), EARLIER, "{time}");
        assert_eq!(run_directory(&program).path.as_deref(), directory.to_str());
        program.close();
    }
    let (program, _) = in_service(&mut start);
    // This change writes the wanted list alone.
    want_callsign(&program, "Q7ABC");
    assert!(directory.join(WANTED_LIST).is_file(), "kept there");
    assert!(!directory.join(CONTEST_FILE).exists(), "this one put back");
    assert_not_put_back(&settings);
    drop(held);
    let answer = program.save(vec![SettingChange::CallFirst(false)]);
    assert!(taken(&answer), "{answer:?}");
    let kept = kept_settings_of(&program, &directory);
    assert_eq!((kept.0.as_str(), kept.1), (EARLIER, false));
}

/// Nothing elsewhere is looked at: a directory that is missing or a file that is held there ends no
/// start.
// Factor: programDirectory=unfinishedChangeElsewhere
// Proves: TC-005-015-E
#[test]
fn an_unfinished_change_elsewhere_that_cannot_be_reached_ends_no_start() {
    for missing in [true, false] {
        println!("missing: {missing}");
        let folder = TestFolder::new();
        let mut start = new_start(&folder);
        let elsewhere = unfinished_elsewhere(&start.program_directory);
        let away = folder.join("away");
        let held = if missing {
            fs::rename(&elsewhere, &away).expect("the directory away");
            None
        } else {
            Some(hold(&beside(&elsewhere.join(SHACK_SETTINGS), "before-1")))
        };
        let (mut program, data) = in_service(&mut start);
        assert!(
            data.contains_key(SMALL_FILE),
            "taken over: {:?}",
            data.keys()
        );
        assert_eq!(run_directory(&program).missing, missing);
        program.close();
        drop(held);
        if missing {
            fs::rename(&away, &elsewhere).expect("the directory back");
        }
        let (program, _) = in_service(&mut start);
        assert_eq!(callsign(&program), EARLIER, "as before the change");
    }
}

/// The change moved the settings to the dataDirectory's own path. The settings taken over stand
/// there, so what the record says of its files there would take them away again.
// Factor: programDirectory=unfinishedChangeThere
// Proves: TC-005-015-E
#[test]
fn an_unfinished_move_to_the_data_directory_leaves_the_files_taken_over_in_use() {
    let folder = TestFolder::new();
    let mut start = new_start(&folder);
    let (program_directory, data) = (&start.program_directory, &start.data_directory);
    put_settings_of(program_directory, EARLIER);
    let expected = taken_over(&tree(program_directory));
    let small = Changed::added(&program_directory.join(SMALL_FILE));
    let there = Changed::added(&data.join(SHACK_SETTINGS));
    write_record(program_directory, &[there, small.clone()]);
    small.done_with(&small_file(data));
    let (mut program, data) = in_service(&mut start);
    assert_eq!(data, expected, "nor a record");
    assert_eq!(callsign(&program), EARLIER);
    program.close();
    let (program, _) = in_service(&mut start);
    assert_eq!(callsign(&program), EARLIER);
}

// ---------------------------------------------------------------------------------------------
// An unfinished change of the present version, its record in the dataDirectory.

/// Where the files of a change of settingsDirectory from E to F stand at the start.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Elsewhere {
    FMissing,
    FileInFHeld,
    /// It can be read, and not be put back.
    FileInEHeld,
    EMissing,
}

/// The dataDirectory holds only the small file, its record and Logs; the settings stand in E. The
/// shack starts and takes nothing over.
// Factor: dataDirectory=fileOfItsOwn, programDirectory=everyFile
// Proves: TC-005-015-E
#[test]
fn an_unfinished_change_from_one_directory_to_another_ends_no_start_and_takes_nothing_over() {
    for elsewhere in [
        Elsewhere::FMissing,
        Elsewhere::FileInFHeld,
        Elsewhere::FileInEHeld,
        Elsewhere::EMissing,
    ] {
        println!("{elsewhere:?}");
        let folder = TestFolder::new();
        let mut start = start_with_every_file(&folder);
        let (data, f) = (start.data_directory.clone(), folder.join("F"));
        let e = folder.join("E");
        fs::create_dir_all(data.join("Logs")).expect("the dataDirectory");
        put_settings_of(&e, UNFINISHED_BEFORE);
        fs::write(data.join(SMALL_FILE), small_file(&e)).expect("a file of the test");
        fs::create_dir(&f).expect("F");
        let in_e = Changed::replaced(&e.join(SHACK_SETTINGS));
        let in_f = Changed::added(&f.join(SHACK_SETTINGS));
        let small = Changed::replaced(&data.join(SMALL_FILE));
        write_record(&data, &[in_e.clone(), in_f.clone(), small.clone()]);
        in_e.done_with(&settings_text(UNFINISHED));
        in_f.done_with(&settings_text(UNFINISHED));
        small.done_with(&small_file(&f));
        let held = match elsewhere {
            Elsewhere::FMissing => {
                fs::remove_dir_all(&f).expect("F away");
                None
            }
            Elsewhere::EMissing => {
                fs::remove_dir_all(&e).expect("E away");
                None
            }
            Elsewhere::FileInFHeld => Some(hold(&f.join(SHACK_SETTINGS))),
            Elsewhere::FileInEHeld => Some(hold_against_renaming(&beside(
                &e.join(SHACK_SETTINGS),
                "before-1",
            ))),
        };
        let before = tree(&data);
        let (program, now) = in_service(&mut start);
        assert_eq!(now, before, "nothing taken over");
        let run = run_directory(&program);
        assert_eq!(run.path.as_deref(), e.to_str(), "as before the change");
        assert_eq!(run.missing, elsewhere == Elsewhere::EMissing);
        if !run.missing {
            assert_eq!(callsign(&program), UNFINISHED_BEFORE);
        }
        drop(held);
    }
}

/// The callsign of the settings in E before the change, another than that of the earlier version.
const UNFINISHED_BEFORE: &str = "Q3ABC";
