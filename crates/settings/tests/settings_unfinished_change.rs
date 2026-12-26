//! TC-022-001 'A change of the settings' ('CL-005-02'): a change that ended in its middle, or that
//! failed while one of its files could not be put back, counts as not made. Its files and its
//! record are built here as the run left them (common/json.rs), in a folder of the test's own.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::slice::from_ref;

use common::files::*;
use common::json::{beside, write_record, Changed, Json, LEFT_RECORD, OPEN_RECORD};
use common::*;
use wsjt_rust_settings::*;

fn theme(theme: Theme) -> SettingChange {
    SettingChange::DisplaySetting(DisplaySettingChange::Theme(theme))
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
    fs::write(data.join(SMALL_FILE), small_file_text(&e)).unwrap();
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
<<<<<<< HEAD
        let other_list = r#"{"wanted_list":[],"wanted_list_revision":9}"#;
        in_e.done_with(&in_present_form(other_list));
=======
        let list = in_present_form(r#"{"wanted_list":[],"wanted_list_revision":9}"#);
        in_e.done_with(&list);
>>>>>>> 926c7a42ac00d908b8203a4894ed799c2d161a44
        in_f.done_with("the settings of the change");
        small.done_with(&small_file_text(&self.f));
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
    assert_eq!(small, small_file_text(&shack.e), "put back");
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
    let mut bench = start_new(&data);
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

// ---------------------------------------------------------------------------------------------
// Whose the file is that stands in its place.

/// A dataDirectory with settings, a wanted list among them, in a folder of the test's own; and
/// two other texts of a wanted list: what the unfinished change writes, and what the operator puts.
struct WantedLists {
    data: PathBuf,
    path: PathBuf,
    before: String,
    changed: String,
    operators: String,
    _folder: TestFolder,
}

fn wanted_lists() -> WantedLists {
    let folder = TestFolder::new();
    let data = folder.join("data");
    let text = |name: &str, pattern: &str| {
        let directory = folder.join(name);
        assert_taken(&start_new(&directory).create_wanted(pattern));
        fs::read_to_string(directory.join(WANTED_LIST)).unwrap()
    };
    let changed = text("changed", "K2ABC");
    let operators = text("operators", "K3ABC");
    let before = text("data", "K1ABC");
    WantedLists {
        path: data.join(WANTED_LIST),
        data,
        before,
        changed,
        operators,
        _folder: folder,
    }
}

impl WantedLists {
    fn start(&self) -> Bench {
        start(&self.data)
    }

    /// The texts of the wanted lists kept aside here, in any order.
    fn aside(&self) -> Vec<String> {
        aside_in(&self.data, "wanted_list")
    }

    fn standing(&self) -> String {
        fs::read_to_string(&self.path).unwrap()
    }
}

/// The texts of the files of this stem kept aside in the directory, in any order.
fn aside_in(directory: &Path, stem: &str) -> Vec<String> {
    let start = format!("{stem}.aside-");
    let files = settings_files(directory).into_iter();
    let mut texts: Vec<String> = files
        .filter(|(name, _)| name.starts_with(&start))
        .map(|(_, bytes)| String::from_utf8(bytes).unwrap())
        .collect();
    texts.sort();
    texts
}

fn sorted(texts: &[&String]) -> Vec<String> {
    let mut texts: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
    texts.sort();
    texts
}

fn patterns(bench: &Bench) -> Vec<String> {
    let wanted = bench.values().wanted_list.into_iter();
    wanted.map(|entry| entry.pattern).collect()
}

/// A change of another part, so that what is unfinished is put back.
#[track_caller]
fn put_back_by_another_change(bench: &mut Bench) {
    assert_taken(&change(bench, SavedPart::CountryFile, 1));
}

// Factor: an unfinished change that wrote its file, which stands there with its content
// Proves: TC-022-001-E
#[test]
fn content_of_the_unfinished_change_is_kept_aside_when_the_file_is_put_back() {
    let lists = wanted_lists();
    let change = Changed::replaced(&lists.path).writing(&lists.changed);
    write_record(&lists.data, from_ref(&change));
    change.done();
    let mut bench = lists.start();
    assert_eq!(patterns(&bench), ["K1ABC"], "not made");
    put_back_by_another_change(&mut bench);
    assert_eq!(lists.standing(), lists.before);
    assert_eq!(lists.aside(), from_ref(&lists.changed), "nothing is lost");
    assert_eq!(patterns(&bench.next_start()), ["K1ABC"]);
}

// Factor: an unfinished change, and the operator's file since then where one stood before
// Proves: TC-022-001-E
#[test]
fn operators_file_in_the_place_of_an_unfinished_change_stays_and_the_earlier_is_kept_aside() {
    let lists = wanted_lists();
    let change = Changed::replaced(&lists.path).writing(&lists.changed);
    write_record(&lists.data, from_ref(&change));
    change.done_with(&lists.operators);
    let mut bench = lists.start();
    assert_eq!(patterns(&bench), ["K3ABC"], "it counts as it stands");
    assert_eq!(bench.values().unusable_saved, vec![]);
    put_back_by_another_change(&mut bench);
    assert_eq!(lists.standing(), lists.operators);
    assert_eq!(lists.aside(), from_ref(&lists.before));

    assert_eq!(patterns(&bench.next_start()), ["K3ABC"]);
    assert_eq!(lists.standing(), lists.operators);
    assert_eq!(lists.aside(), from_ref(&lists.before));
}

// Factor: an unfinished change that differs from the file in its place by one byte
// Proves: TC-022-001-E
#[test]
fn file_that_differs_from_what_the_change_wrote_by_a_blank_is_not_the_changes() {
    let lists = wanted_lists();
    let change = Changed::replaced(&lists.path).writing(&lists.changed);
    write_record(&lists.data, from_ref(&change));
    let with_a_blank = format!("{} ", lists.changed);
    change.done_with(&with_a_blank);
    let mut bench = lists.start();
    assert_eq!(patterns(&bench), ["K2ABC"], "it counts as it stands");
    put_back_by_another_change(&mut bench);
    assert_eq!(lists.standing(), with_a_blank);
    assert_eq!(lists.aside(), from_ref(&lists.before));
}

// Factor: an unfinished change that took a file away, and the operator's since then
// Proves: TC-022-001-E
#[test]
fn operators_file_where_the_change_wrote_none_stays() {
    let lists = wanted_lists();
    let change = Changed {
        after: None,
        ..Changed::replaced(&lists.path)
    };
    write_record(&lists.data, from_ref(&change));
    change.done_with(&lists.operators);
    let mut bench = lists.start();
    assert_eq!(patterns(&bench), ["K3ABC"]);
    put_back_by_another_change(&mut bench);
    assert_eq!(lists.standing(), lists.operators);
    assert_eq!(lists.aside(), from_ref(&lists.before));
}

// Factor: an unfinished change of a file of form 1, whose copy is kept, and the operator's file
// since then
// Proves: TC-022-001-E
#[test]
fn earlier_file_is_not_kept_aside_where_its_form_copy_is_kept() {
    let lists = wanted_lists();
    let number = format!("\"{FORM_NUMBER_MEMBER}\":{FORM_NUMBER},");
    let of_form_1 = lists.before.replacen(&number, "", 1);
    assert_ne!(
        of_form_1, lists.before,
        "inconclusive: no form number found"
    );
    fs::write(&lists.path, &of_form_1).unwrap();
    let copy = beside(&lists.path, "form-1-1");
    let change = Changed {
        before: Some(copy.clone()),
        aside: true,
        ..Changed::added(&lists.path).writing(&lists.changed)
    };
    write_record(&lists.data, from_ref(&change));
    change.done_with(&lists.operators);
    let mut bench = lists.start();
    assert_eq!(patterns(&bench), ["K3ABC"]);
    put_back_by_another_change(&mut bench);
    assert_eq!(lists.standing(), lists.operators);
    assert_eq!(lists.aside(), Vec::<String>::new());
    assert_eq!(fs::read_to_string(copy).unwrap(), of_form_1);
}

// Factor: an unfinished change of the last known names, with and without other names since then
// Proves: TC-022-001-E
#[test]
fn of_the_last_known_names_nothing_is_kept_aside() {
    let names = |name: &str| {
        let entry = format!(r#"{{"direction":"input","id":"in-1","name":"{name}"}}"#);
        in_present_form(&format!(r#"{{"audio_last_names":[{entry}]}}"#))
    };
    for others in [false, true] {
        let lists = wanted_lists();
        let path = lists.data.join(AUDIO_LAST_NAMES);
        // The settings name the input, so that a renewal keeps its name.
        name_input_seen_as(&mut lists.start(), "Mic A");
        fs::write(&path, names("Mic A")).unwrap();
        let change = Changed::replaced(&path).writing(&names("Mic B"));
        write_record(&lists.data, from_ref(&change));
        let (standing, counts) = if others {
            ("Mic C", "Mic C")
        } else {
            ("Mic B", "Mic A")
        };
        change.done_with(&names(standing));
        let mut bench = lists.start();
        put_back_by_another_change(&mut bench);
        assert_eq!(fs::read_to_string(&path).unwrap(), names(counts));
        assert_eq!(aside_in(&lists.data, "audio_last_names"), [""; 0]);
    }
}

// ---------------------------------------------------------------------------------------------
// The same for the small file.

// Factor: changedValue=directory, unfinished, and the operator's small file since then
// Proves: TC-022-001-E
#[test]
fn operators_small_file_after_an_unfinished_change_names_the_directory_and_stays() {
    let shack = settings_in_e();
    let g = shack.f.with_file_name("G");
    assert_taken(&start_new(&g).save(vec![callsign("DL1ABC")]));
    let small = shack.data.join(SMALL_FILE);
    let change = Changed::replaced(&small).writing(&small_file_text(&shack.f));
    write_record(&shack.data, from_ref(&change));
    change.done_with(&small_file_text(&g));

    let mut bench = shack.start();
    let v = bench.values();
    assert_eq!(v.settings_directory, Some(text_of(&g)));
    assert_eq!(v.callsign, "DL1ABC");
    put_back_by_another_change(&mut bench);
    assert_eq!(fs::read_to_string(&small).unwrap(), small_file_text(&g));
    let aside = aside_in(&shack.data, "settings_directory");
    assert_eq!(aside, [small_file_text(&shack.e)]);
    let next = bench.next_start().values();
    assert_eq!(next.settings_directory, Some(text_of(&g)));
}

// Factor: changedValue=directory, unfinished, and the small file as the change wrote it
// Proves: TC-022-001-E
#[test]
fn small_file_of_the_unfinished_change_is_kept_aside_and_the_earlier_put_back() {
    let shack = settings_in_e();
    let small = shack.data.join(SMALL_FILE);
    let change = Changed::replaced(&small).writing(&small_file_text(&shack.f));
    write_record(&shack.data, from_ref(&change));
    change.done();
    let mut bench = shack.start();
    assert_eq!(bench.values(), shack.values);
    put_back_by_another_change(&mut bench);
    let text = fs::read_to_string(&small).unwrap();
    assert_eq!(text, small_file_text(&shack.e));
    let aside = aside_in(&shack.data, "settings_directory");
    assert_eq!(aside, [small_file_text(&shack.f)]);
}

// ---------------------------------------------------------------------------------------------
// A file that cannot be read at the start.

// Factor: an unfinished change, and its file held by another program at the start: the operator's,
// or the change's
// Proves: TC-022-001-E
#[test]
fn file_unreadable_at_the_start_is_found_later_whose_it_is_and_no_content_is_lost() {
    for is_operators in [true, false] {
        let lists = wanted_lists();
        let change = Changed::replaced(&lists.path).writing(&lists.changed);
        write_record(&lists.data, from_ref(&change));
        let standing = if is_operators {
            &lists.operators
        } else {
            &lists.changed
        };
        change.done_with(standing);

        let held = hold(&lists.path);
        let mut bench = lists.start();
        assert_eq!(patterns(&bench), ["K1ABC"], "not made as ever");
        // Nothing takes its place, and another part is kept.
        assert_not_kept(&bench.create_wanted("K4ABC"));
        put_back_by_another_change(&mut bench);
        assert_eq!(patterns(&bench), ["K1ABC"]);
        drop(held);
        assert_eq!(&lists.standing(), standing);

        // Readable in the same run: the change of its part leaves what stood there aside.
        assert_taken(&bench.create_wanted("K4ABC"));
        assert_eq!(patterns(&bench), ["K1ABC", "K4ABC"]);
        let aside = lists.aside();
        if is_operators {
            let both = sorted(&[&lists.before, &lists.operators]);
            assert_eq!(aside, both, "the earlier one and his");
        } else {
            assert_eq!(aside, sorted(&[&lists.changed]));
        }
        assert_eq!(patterns(&bench.next_start()), ["K1ABC", "K4ABC"]);
        assert_eq!(lists.aside(), aside);
    }
}

// Factor: an unfinished change that added a file, the operator's in its place and unreadable at the
// start
// Proves: TC-022-001-E
#[test]
fn unreadable_file_that_a_change_added_counts_as_never_kept_and_is_kept_aside_later() {
    let lists = wanted_lists();
    let change = Changed::added(&lists.path).writing(&lists.changed);
    fs::write(&lists.path, &lists.operators).unwrap();
    write_record(&lists.data, &[change]);
    let held = hold(&lists.path);
    let mut bench = lists.start();
    assert_eq!(patterns(&bench), Vec::<String>::new());
    drop(held);
    assert_taken(&bench.create_wanted("K4ABC"));
    assert_eq!(lists.aside(), from_ref(&lists.operators));
    assert_eq!(patterns(&bench.next_start()), ["K4ABC"]);
}

// Factor: an unfinished change, its file unreadable at one start and readable at the next
// Proves: TC-022-001-E
#[test]
fn operators_file_unreadable_at_one_start_is_taken_at_the_next() {
    let lists = wanted_lists();
    let change = Changed::replaced(&lists.path).writing(&lists.changed);
    write_record(&lists.data, from_ref(&change));
    change.done_with(&lists.operators);
    let held = hold(&lists.path);
    let bench = lists.start();
    drop(held);
    assert_eq!(patterns(&bench.next_start()), ["K3ABC"]);
    assert_eq!(lists.standing(), lists.operators);
}

// Factor: changedValue=directory, unfinished, the operator's small file unreadable at the start
// Proves: TC-022-001-E
#[test]
fn small_file_unreadable_at_the_start_is_kept_aside_by_the_next_change_of_the_directory() {
    let shack = settings_in_e();
    let g = shack.f.with_file_name("G");
    let small = shack.data.join(SMALL_FILE);
    let change = Changed::replaced(&small).writing(&small_file_text(&shack.f));
    write_record(&shack.data, from_ref(&change));
    change.done_with(&small_file_text(&g));

    let held = hold(&small);
    let mut bench = shack.start();
    assert_eq!(
        bench.values(),
        shack.values,
        "the change counts as not made"
    );
    let new = shack.f.with_file_name("new");
    assert_not_kept(&bench.save(vec![to_directory(&new)]));
    drop(held);
    assert_eq!(fs::read_to_string(&small).unwrap(), small_file_text(&g));
    assert_taken(&bench.save(vec![to_directory(&new)]));
    assert_eq!(fs::read_to_string(&small).unwrap(), small_file_text(&new));
    let both = [small_file_text(&shack.e), small_file_text(&g)];
    let aside = aside_in(&shack.data, "settings_directory");
    assert_eq!(aside, sorted(&[&both[0], &both[1]]));
}

// ---------------------------------------------------------------------------------------------
// A record that does not say what the change wrote.

// Factor: an unfinished change of an earlier version, its file moved and another in its place
// Proves: TC-022-001-E
#[test]
fn file_in_its_place_is_the_changes_where_the_record_does_not_say_what_it_wrote() {
    let lists = wanted_lists();
    let change = Changed::replaced(&lists.path);
    write_record(&lists.data, from_ref(&change));
    change.done_with(&lists.operators);
    let mut bench = lists.start();
    assert_eq!(patterns(&bench), ["K1ABC"]);
    put_back_by_another_change(&mut bench);
    assert_eq!(lists.standing(), lists.before);
    assert_eq!(lists.aside(), from_ref(&lists.operators), "nothing is lost");
}

// Factor: an unfinished change of an earlier version that added a file
// Proves: TC-022-001-E
#[test]
fn added_file_is_the_changes_where_the_record_does_not_say_what_it_wrote() {
    let lists = wanted_lists();
    write_record(&lists.data, &[Changed::added(&lists.path)]);
    let mut bench = lists.start();
    assert_eq!(patterns(&bench), Vec::<String>::new());
    put_back_by_another_change(&mut bench);
    assert!(!lists.path.exists());
    assert_eq!(lists.aside(), from_ref(&lists.before));
}

// Factor: an unfinished change that has not moved its file yet, with and without what it wrote
// Proves: TC-022-001-E
#[test]
fn file_that_the_change_has_not_moved_yet_counts_as_it_stands() {
    for says_what in [false, true] {
        let lists = wanted_lists();
        let mut change = Changed::replaced(&lists.path);
        if says_what {
            change = change.writing(&lists.changed);
        }
        write_record(&lists.data, &[change]);
        let mut bench = lists.start();
        assert_eq!(patterns(&bench), ["K1ABC"], "says what: {says_what}");
        put_back_by_another_change(&mut bench);
        assert_eq!(lists.standing(), lists.before);
        assert_eq!(lists.aside(), [""; 0], "says what: {says_what}");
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
    fs::create_dir(&shack.f).unwrap();
    let blocked = BlockedAside::of(&in_f);
    assert_not_kept(&bench.save(changes()));
    assert_eq!(bench.values(), shack.values);
    drop(small);
    let left = fs::read_to_string(&in_f).expect("it stands there still");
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
    assert_eq!(fs::read_to_string(&in_f).unwrap(), left);

    blocked.free();
    assert_taken(&bench.save(changes()));
    assert_eq!(kept_callsign(&shack.f), Json::text("DL1ABC"), "replaced");
    let aside = aside_in(&shack.f, "shack_settings");
    assert_eq!(aside, [left], "out of its place");
    let next = bench.next_start().values();
    assert_eq!(next.settings_directory, Some(text_of(&shack.f)));
    assert_eq!(next.display_settings.theme, Theme::Night);
    assert_eq!(next.callsign, "DL1ABC");
    assert!(record.iter().all(|path| !path.exists()));
}
