//! TC-022-001 'A change of the settings' ('CL-005-02'): a change that ended in its middle, or that
//! failed while one of its files could not be put back, counts as not made. Its files and its
//! record are built here as the run left them (common/json.rs), in a folder of the test's own.

mod common;

use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use common::files::*;
use common::json::{beside, quoted, write_record, Changed, Json, LEFT_RECORD, OPEN_RECORD};
use common::*;
use wsjt_rust_settings::*;

fn theme(theme: Theme) -> SettingChange {
    SettingChange::DisplaySetting(DisplaySettingChange::Theme(theme))
}

fn small_file_naming(directory: &Path) -> String {
    let directory = quoted(&text_of(directory));
    in_present_form(&format!("{{\"settings_directory\":{directory}}}"))
}

/// The settings stand whole in E, which the small file names, and hold these values.
struct Shack {
    data: PathBuf,
    e: PathBuf,
    f: PathBuf,
    values: SettingsValues,
    _folder: TestFolder,
}

/// A shack whose settings stand in E, every part among them.
fn settings_in_e() -> Shack {
    let folder = TestFolder::new();
    let (data, e, f) = (folder.join("data"), folder.join("E"), folder.join("F"));
    fs::create_dir(&data).unwrap();
    fs::write(data.join(SMALL_FILE), small_file_naming(&e)).unwrap();
    drop(run_that_keeps_every_part(&e));
    let values = start(&data).values();
    assert_eq!(values.settings_directory, Some(text_of(&e)));
    Shack {
        data,
        e,
        f,
        values,
        _folder: folder,
    }
}

impl Shack {
    /// A change of settingsDirectory from E to F, with another wanted list, ended before its record
    /// did: the small file names F, F holds a file, and E's wanted list is the new one.
    fn change_to_f_ended_in_the_middle(&self) {
        fs::create_dir(&self.f).unwrap();
        let small = Changed::replaced(&self.data.join(SMALL_FILE));
        let in_f = Changed::added(&self.f.join(SHACK_SETTINGS));
        let in_e = Changed::replaced(&self.e.join(WANTED_LIST));
        write_record(&self.data, &[in_e.clone(), in_f.clone(), small.clone()]);
        let other_list = r#"{"wanted_list":[],"wanted_list_revision":9}"#;
        in_e.done_with(&in_present_form(other_list));
        in_f.done_with("the settings of the change");
        small.done_with(&small_file_naming(&self.f));
    }

    fn start(&self) -> Bench {
        start(&self.data)
    }
}

// Factor: changedValue=directoryAndShackValue, unfinished, and the new directory away since
// Proves: TC-022-001-E
#[test]
fn unfinished_change_to_a_directory_that_is_away_counts_as_not_made_and_the_next_is_kept() {
    let shack = settings_in_e();
    shack.change_to_f_ended_in_the_middle();
    let away = shack.f.with_file_name("away");
    fs::rename(&shack.f, &away).unwrap();

    let mut bench = shack.start();
    assert_eq!(bench.values(), shack.values, "as before the change");
    assert_taken(&bench.save(vec![theme(Theme::Night)]));
    let mut kept = read_json(&shack.e.join(SHACK_SETTINGS));
    let in_file = kept.at(&["display_settings", "theme"]);
    assert_eq!(in_file, &Json::text("night"));
    assert!(!shack.f.exists());
    let small = fs::read_to_string(shack.data.join(SMALL_FILE)).unwrap();
    assert_eq!(small, small_file_naming(&shack.e), "put back");
    let mut now = bench.values();
    // Also at every later start, and once F is back with what the change wrote there.
    let bench = bench.next_start();
    now.revision = bench.values().revision;
    assert_eq!(bench.values(), now);
    fs::rename(&away, &shack.f).unwrap();
    let mut bench = bench.next_start();
    assert_eq!(bench.values(), now);
    // F holds no settings, so this change writes them there, in the place of the unfinished one's.
    assert_taken(&bench.save(vec![to_directory(&shack.f)]));
    let next = bench.next_start().values();
    assert_eq!(next.settings_directory, Some(text_of(&shack.f)));
    assert_eq!(next.wanted_list, now.wanted_list);
    assert_eq!(next.unusable_saved, vec![]);
}

// Factor: an unfinished change, of whose files one is held against its putting back
// Proves: TC-022-001-N
#[test]
fn file_not_yet_put_back_fails_the_change_that_writes_it_alone() {
    let shack = settings_in_e();
    shack.change_to_f_ended_in_the_middle();
    let before = beside(&shack.e.join(WANTED_LIST), "before-1");
    let held = (
        hold_against_renaming(&before),
        hold_against_renaming(&shack.f.join(SHACK_SETTINGS)),
    );
    let mut bench = shack.start();
    assert_eq!(bench.values(), shack.values, "read as it was before it");
    // One file in the directory used now, and one in another directory.
    assert_not_kept(&bench.create_wanted("K7ABC"));
    assert_not_kept(&bench.save(vec![to_directory(&shack.f)]));
    assert_eq!(bench.values(), shack.values);
    for part in [
        SavedPart::ShackSettings,
        SavedPart::OperatingStrategies,
        SavedPart::ContestFile,
    ] {
        assert_taken(&change(&mut bench, part, 2));
    }
    let now = bench.values();
    let mut bench = bench.next_start();
    assert_eq!(bench.values(), now, "still not made at the next start");
    drop(held);
    assert_taken(&bench.create_wanted("K7ABC"));
    let patterns = |v: SettingsValues| -> Vec<String> {
        v.wanted_list.into_iter().map(|e| e.pattern).collect()
    };
    assert_eq!(patterns(bench.next_start().values()), ["K1ABC", "K7ABC"]);
    assert!(!before.exists() && !shack.f.join(SHACK_SETTINGS).exists());
}

// Factor: the record of an unfinished change cannot be read
// Proves: TC-022-001-N
#[test]
fn while_the_record_cannot_be_read_every_part_is_a_kept_one_that_cannot_be_and_no_change_is_kept() {
    let folder = TestFolder::new();
    let data = folder.join("data");
    let mut bench = start(&data);
    // Every part but the wanted list has a file.
    for (part, _) in PARTS {
        if part != SavedPart::WantedList {
            assert_taken(&change(&mut bench, part, 1));
        }
    }
    name_input_seen_as(&mut bench, "Mic A");
    let kept = bench.next_start().values();
    let unfinished = Changed::added(&folder.join("elsewhere").join(CONTEST_FILE));
    write_record(&data, &[unfinished]);
    let files = settings_files(&data);

    let held = hold(&data.join(OPEN_RECORD));
    let mut bench = start(&data);
    let before = bench.values();
    let every_part = PARTS.map(|(part, _)| part);
    assert_eq!(before.unusable_saved, every_part);
    assert_eq!(before.callsign, ShackSettings::CALLSIGN);
    for (part, file) in PARTS {
        assert_not_kept(&change(&mut bench, part, 2));
        assert_eq!(bench.values(), before, "{file}");
    }
    assert_not_kept(&bench.save(vec![to_directory(&folder.join("new"))]));
    assert_not_kept(&bench.use_shipped());
    assert_eq!(bench.values(), before);
    drop(held);
    assert_eq!(settings_files(&data), files, "nothing kept aside either");

    // It can be read again in this run: a part without a file has nothing to keep aside, and one
    // with a file has.
    assert_taken(&bench.create_wanted("K7ABC"));
    let names = |data: &Path| -> Vec<String> {
        let files = settings_files(data).into_iter();
        files.map(|(name, _)| name).collect()
    };
    let mut expected: Vec<String> = files.iter().map(|(name, _)| name.clone()).collect();
    expected.push(WANTED_LIST.into());
    expected.sort();
    assert_eq!(names(&data), expected, "nothing kept aside");
    let next = bench.next_start().values();
    assert_eq!(next.unusable_saved, vec![]);
    assert_eq!(next.wanted_list[0].pattern, "K7ABC");
    assert_eq!(next.callsign, kept.callsign);
    assert_eq!(audio_labels(next), ["Mic A · not present"]);
}

// Factor: the record of an unfinished change cannot be read, the small file and audioLastNames
// Proves: TC-022-001-E
#[test]
fn while_the_record_cannot_be_read_the_small_file_counts_and_the_last_known_names_do_not() {
    let shack = settings_in_e();
    let mut bench = shack.start();
    name_input_seen_as(&mut bench, "Mic A");
    drop(bench);
    let names = fs::read(shack.e.join(AUDIO_LAST_NAMES)).unwrap();
    write_record(
        &shack.data,
        &[Changed::added(&shack.f.join(SHACK_SETTINGS))],
    );
    let held = hold(&shack.data.join(OPEN_RECORD));
    let mut bench = shack.start();
    let v = bench.values();
    assert_eq!(v.settings_directory, Some(text_of(&shack.e)));
    assert_eq!(v.run_directory, run_in(Some(text_of(&shack.e)), false));
    assert_eq!(v.unusable_saved, PARTS.map(|(part, _)| part));
    assert_eq!(audio_labels(v), Vec::<String>::new());
    assert_not_kept(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    assert_eq!(fs::read(shack.e.join(AUDIO_LAST_NAMES)).unwrap(), names);
    drop(held);
    let next = bench.next_start().values();
    assert_eq!(next.unusable_saved, vec![]);
    assert_eq!(audio_labels(next), ["Mic A · not present"]);
}

// Factor: the record of an unfinished change is not of its form
// Proves: TC-022-001-E
#[test]
fn record_that_is_not_of_its_form_names_no_file() {
    let file = r#""file":"D:\\none\\wanted_list.json""#;
    let without_aside = format!(r#"{{"changes":[{{{file}}}]}}"#);
    let changes_no_list = format!(r#"{{"changes":{{{file},"aside":false}}}}"#);
    let rows = ["", "{", "[]", "{}", &without_aside, &changes_no_list];
    for name in [OPEN_RECORD, LEFT_RECORD] {
        for text in rows {
            let shack = settings_in_e();
            fs::write(shack.data.join(name), text).unwrap();
            let mut bench = shack.start();
            assert_eq!(bench.values(), shack.values, "{name}: {text}");
            assert_taken(&bench.create_wanted("K7ABC"));
            let now = bench.values();
            assert_eq!(bench.next_start().values(), now, "{name}: {text}");
        }
    }
}

/// Another program that opens a file as soon as it stands there and then lets nobody remove it,
/// until `let_go`.
struct Catcher {
    go_on: Arc<AtomicBool>,
    thread: thread::JoinHandle<Option<File>>,
}

impl Catcher {
    fn of(path: PathBuf) -> Self {
        let go_on = Arc::new(AtomicBool::new(true));
        let goes_on = go_on.clone();
        let thread = thread::spawn(move || {
            const FILE_SHARE_READ: u32 = 1;
            while goes_on.load(Ordering::SeqCst) {
                let mut open = OpenOptions::new();
                let open = open.read(true).share_mode(FILE_SHARE_READ);
                if let Ok(file) = open.open(&path) {
                    return Some(file);
                }
            }
            None
        });
        Catcher { go_on, thread }
    }

    /// What it has caught.
    fn end(self) -> Option<File> {
        self.go_on.store(false, Ordering::SeqCst);
        self.thread.join().unwrap()
    }
}

// Factor: changedValue=directoryAndShackValue, the change fails and one of its files cannot be put
// back at once
// Proves: TC-022-001-N
#[test]
fn change_that_fails_and_cannot_be_put_back_whole_counts_as_not_made_in_the_run_and_after_it() {
    let shack = settings_in_e();
    let mut bench = shack.start();
    // The small file is changed last; held, it fails the change after F's files were written.
    let small = hold_against_renaming(&shack.data.join(SMALL_FILE));
    let in_f = shack.f.join(SHACK_SETTINGS);
    let changes = || vec![to_directory(&shack.f), theme(Theme::Night)];
    // Whether the other program is quick enough is chance; a change it misses fails whole.
    let caught = (0..2000).find_map(|_| {
        let catcher = Catcher::of(in_f.clone());
        assert_not_kept(&bench.save(changes()));
        assert_eq!(bench.values(), shack.values);
        catcher.end()
    });
    let caught = caught.expect("inconclusive: no file of the change was caught");
    drop(small);
    assert!(in_f.is_file(), "it stands there still");
    let record = [OPEN_RECORD, LEFT_RECORD].map(|name| shack.data.join(name));
    assert!(
        record.iter().any(|path| path.is_file()),
        "in the dataDirectory"
    );
    assert_eq!(bench.values(), shack.values, "in the run");
    let mut bench = bench.next_start();
    assert_eq!(bench.values(), shack.values, "at the next start");
    assert_not_kept(&bench.save(changes()));
    assert_taken(&bench.save(vec![callsign("DL1ABC")]));

    drop(caught);
    assert_taken(&bench.save(changes()));
    let next = bench.next_start().values();
    assert_eq!(next.settings_directory, Some(text_of(&shack.f)));
    assert_eq!(next.display_settings.theme, Theme::Night);
    assert_eq!(next.callsign, "DL1ABC");
    assert!(record.iter().all(|path| !path.exists()));
}
