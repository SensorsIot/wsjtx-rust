//! TC-022-015 'A start without settings, asked and answered' ('CL-005-24'). The product's own
//! FileStorage keeps in a folder of the test's own; where the moment of the answer counts, the
//! FakeStorage does. The run of a missing directory: settings_missing_directory.rs.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::files::*;
use common::json::{beside, write_record, Changed, ENDED_RECORD, OPEN_RECORD};
use common::*;
use wsjt_rust_settings::*;

/// A start over this directory, which asks for the settings of it.
#[track_caller]
fn asking_in(data: &Path) -> Bench {
    let bench = start(data);
    assert_asks_for(&bench, data);
    bench
}

/// The settings ask, and name this directory as the one they looked in.
#[track_caller]
fn assert_asks_for(bench: &Bench, directory: &Path) {
    let v = bench.values();
    assert_eq!(v.settings_question, SettingsQuestion::Open);
    assert_eq!(v.question_directory, Some(text_of(directory)));
    assert_eq!(v.revision, ShackSettings::REVISION);
}

#[track_caller]
fn assert_asks_nothing(v: &SettingsValues) {
    assert_eq!(v.settings_question, SettingsQuestion::None);
    assert_eq!(v.question_directory, None);
}

/// The values once new settings were created: as they were, and the settings are there.
fn once_created(before: &SettingsValues) -> SettingsValues {
    let mut v = before.clone();
    v.settings_question = SettingsQuestion::None;
    v.question_directory = None;
    v.revision = 1;
    v
}

/// The values once the operator has named the directory of the next start.
fn once_named(before: &SettingsValues, named: Option<&Path>, next: &Path) -> SettingsValues {
    let mut v = before.clone();
    v.settings_directory = named.map(text_of);
    v.settings_question = SettingsQuestion::OtherDirectoryNamed;
    v.question_directory = Some(text_of(next));
    v.revision += 1;
    v
}

#[track_caller]
fn assert_fails(answer: &SettingsAnswer, reason: SettingsFailure, row: &str) {
    assert_eq!(failed(answer).reason, reason, "{row}");
}

fn names(files: &Files) -> Vec<&str> {
    files.iter().map(|(name, _)| name.as_str()).collect()
}

fn absent() -> SettingChange {
    SettingChange::SettingsDirectory(None)
}

/// A directory with settings of the operator's: shackSettings with a callsign, a wanted list.
fn operators_settings(directory: &Path) -> SettingsValues {
    let mut bench = start_new(directory);
    assert_taken(&bench.save(vec![callsign("HB9BLA")]));
    assert_taken(&bench.create_wanted("K9ABC"));
    bench.values()
}

/// The text of the file a CreateSettings writes, in a directory of its own.
fn text_of_a_create(directory: &Path) -> String {
    drop(start_new(directory));
    fs::read_to_string(directory.join(SHACK_SETTINGS)).unwrap()
}

/// The record of a CreateSettings in this directory that ended in its middle, and what it wrote.
fn unfinished_create(folder: &TestFolder, data: &Path) -> (Changed, String) {
    let written = text_of_a_create(&folder.join("of another run"));
    let create = Changed::added(&data.join(SHACK_SETTINGS)).writing(&written);
    write_record(data, std::slice::from_ref(&create));
    (create, written)
}

/// A dataDirectory that holds nothing, in a folder of the test's own.
fn empty_directory() -> (TestFolder, PathBuf) {
    let folder = TestFolder::new();
    let data = folder.join("data");
    fs::create_dir(&data).unwrap();
    (folder, data)
}

// ---------------------------------------------------------------------------------------------
// New settings.

// Proves: TC-022-015-P
#[test]
fn start_without_settings_asks_and_the_operators_word_creates_them() {
    let folder = TestFolder::new();
    // The first start of the program: its directory is not there yet.
    let data = folder.join("data");
    let mut bench = asking_in(&data);
    let before = bench.values();
    assert!(!data.exists(), "nothing is written before the answer");

    assert_taken(&create_settings(&mut bench));
    let created = once_created(&before);
    assert_eq!(
        bench.values(),
        created,
        "every value as it was, shackId too"
    );
    assert_eq!(names(&settings_files(&data)), [SHACK_SETTINGS]);

    let bench = bench.next_start();
    assert_eq!(bench.values(), created, "the next start asks nothing");
}

// Factor: answer=created, the moment of the answer
// Proves: TC-022-015-E
#[test]
fn new_settings_are_answered_only_once_they_are_kept() {
    let mut bench = Bench::asking();
    let before = bench.values();
    assert_eq!(
        before.question_directory.as_deref(),
        Some(FAKE_DATA_DIRECTORY)
    );
    let answers = bench.answer_count();
    let request = SettingsRequest::CreateSettings(CreateSettings);
    bench.send(op(), request.clone());
    assert_eq!(bench.answer_count(), answers, "not before it is kept");
    assert_eq!(bench.values().settings_question, SettingsQuestion::Open);
    assert_eq!(bench.values().revision, before.revision);
    bench.finish_keepings();
    assert_taken(&bench.answer_since(answers, op(), &request));
    assert_eq!(bench.values(), once_created(&before));
}

// Factor: answer=createdTwice
// Proves: TC-022-015-E
#[test]
fn second_create_is_taken_and_changes_nothing() {
    let (_folder, data) = empty_directory();
    let mut bench = asking_in(&data);
    assert_taken(&create_settings(&mut bench));
    let (created, files) = (bench.values(), settings_files(&data));
    assert_eq!(created.revision, 1);
    assert_taken(&create_settings(&mut bench));
    assert_eq!(bench.values(), created);
    assert_eq!(settings_files(&data), files);
}

// Factor: answer=created, asked over a connection that does not carry it
// Proves: TC-022-015-N
#[test]
fn create_over_another_connection_is_refused_whatever_the_settings_ask() {
    use SettingsConnection as C;
    let a = StationLetter::A;
    let others = [
        C::SettingsUI(a),
        C::RadioControllerSettings,
        C::StationSettings(a),
        C::RankingSettings(a),
        C::QsoSettings(a),
        C::AutoSettings(a),
        C::ReceiveSettings(a),
        C::BandPictureSettings(a),
        C::ShackLogSettings,
    ];
    for created in [false, true] {
        let mut bench = Bench::asking();
        if created {
            assert_taken(&create_settings(&mut bench));
        }
        let (before, steps) = (bench.values(), bench.steps().len());
        for connection in others {
            let request = SettingsRequest::CreateSettings(CreateSettings);
            let answer = bench.ask(connection, request);
            let refused = (SettingsRefusal::InvalidSettings, None);
            assert_eq!(refusal(&answer), refused, "{connection:?}");
            assert_eq!(bench.values(), before, "{connection:?}");
        }
        assert_eq!(bench.steps().len(), steps, "nothing kept");
    }
}

// Factor: answer=noneGiven
// Proves: TC-022-015-E
#[test]
fn run_that_ends_without_an_answer_keeps_nothing_and_the_next_start_asks_again() {
    let (folder, data) = empty_directory();
    let bench = asking_in(&data);
    let bench = bench.next_start();
    assert_asks_for(&bench, &data);
    assert_eq!(settings_files(&data), vec![]);

    // Not where the directory holds settings by then.
    let theirs = folder.join("theirs");
    operators_settings(&theirs);
    fs::copy(theirs.join(WANTED_LIST), data.join(WANTED_LIST)).unwrap();
    let v = bench.next_start().values();
    assert_asks_nothing(&v);
    assert_eq!(v.wanted_list[0].pattern, "K9ABC");
}

// ---------------------------------------------------------------------------------------------
// A CreateSettings that fails.

// Factor: answer=createFails
// Proves: TC-022-015-N
#[test]
fn create_that_cannot_be_kept_fails_and_the_question_stays() {
    let (_folder, data) = empty_directory();
    let mut bench = asking_in(&data);
    let before = bench.values();
    deny_writing(&data);
    assert_not_kept(&create_settings(&mut bench));
    assert_eq!(bench.values(), before);
    assert_eq!(settings_files(&data), vec![]);
    assert_asks_for(&bench.next_start(), &data);
}

// Factor: answer=createFails, nobody can tell whether the directory holds settings
// Proves: TC-022-015-N
#[test]
fn create_fails_while_it_cannot_be_told_whether_there_are_settings() {
    let (folder, data) = empty_directory();
    let mut bench = asking_in(&data);
    let before = bench.values();
    let elsewhere = Changed::added(&folder.join("elsewhere").join(CONTEST_FILE));
    write_record(&data, &[elsewhere]);
    let held = hold(&data.join(OPEN_RECORD));
    assert_not_kept(&create_settings(&mut bench));
    assert_eq!(bench.values(), before);
    drop(held);
    assert_eq!(settings_files(&data), vec![]);
    assert_taken(&create_settings(&mut bench));
    assert_eq!(bench.values(), once_created(&before));
}

// Factor: answer=createFailsFileLeft
// Proves: TC-022-015-N
#[test]
fn create_whose_file_cannot_be_taken_away_again_fails_and_a_further_one_is_taken_later() {
    let (_folder, data) = empty_directory();
    let mut bench = asking_in(&data);
    let before = bench.values();
    let file = data.join(SHACK_SETTINGS);
    // It fails the CreateSettings after its file is written.
    let obstacle = data.join(ENDED_RECORD);
    fs::create_dir(&obstacle).unwrap();
    assert_not_kept(&create_settings(&mut bench));
    assert_eq!(bench.values(), before);
    assert!(!file.exists(), "taken away where nothing prevents it");

    let blocked = BlockedAside::of(&file);
    assert_not_kept(&create_settings(&mut bench));
    assert_eq!(bench.values(), before);
    let left = fs::read_to_string(&file).expect("it stands there still");
    fs::remove_dir(&obstacle).unwrap();
    assert_not_kept(&create_settings(&mut bench));
    assert_eq!(bench.values(), before, "the question stays");
    assert_eq!(fs::read_to_string(&file).unwrap(), left);

    blocked.free();
    assert_taken(&create_settings(&mut bench));
    let created = once_created(&before);
    assert_eq!(bench.values(), created);
    let aside = beside(&file, "aside-1");
    assert_eq!(fs::read_to_string(aside).unwrap(), left, "out of its place");
    assert_eq!(bench.next_start().values(), created);
}

// Factor: answer=settingsFoundMeanwhile, the file of each part, also one that cannot be used
// Proves: TC-022-015-N
#[test]
fn settings_copied_in_meanwhile_are_not_overwritten_and_the_next_start_takes_them() {
    let folder = TestFolder::new();
    let theirs = folder.join("theirs");
    drop(run_that_keeps_every_part(&theirs));
    for (n, (part, file)) in PARTS.into_iter().enumerate() {
        for damaged in [false, true] {
            let row = format!("{file}, damaged: {damaged}");
            let data = folder.join(&format!("data {n} {damaged}"));
            fs::create_dir(&data).unwrap();
            let mut bench = asking_in(&data);
            let before = bench.values();
            let bytes = fs::read(theirs.join(file)).unwrap();
            let bytes = if damaged { b"{".to_vec() } else { bytes };
            fs::write(data.join(file), bytes).unwrap();
            let files = settings_files(&data);

            let found = SettingsFailure::SettingsFound;
            assert_fails(&create_settings(&mut bench), found, &row);
            assert_eq!(bench.values(), before, "{row}");
            assert_eq!(settings_files(&data), files, "{row}");

            let v = bench.next_start().values();
            assert_asks_nothing(&v);
            let unusable = if damaged { vec![part] } else { vec![] };
            assert_eq!(v.unusable_saved, unusable, "{row}");
            assert_eq!(settings_files(&data), files, "{row}");
        }
    }
}

// Factor: answer=settingsFoundMeanwhile, and nothing can be kept there either
// Proves: TC-022-015-E
#[test]
fn settings_found_come_before_settings_that_cannot_be_kept() {
    let (_folder, data) = empty_directory();
    let mut bench = asking_in(&data);
    fs::write(data.join(WANTED_LIST), "{").unwrap();
    deny_writing(&data);
    let answer = create_settings(&mut bench);
    assert_fails(&answer, SettingsFailure::SettingsFound, "both apply");
}

// Factor: answer=settingsFoundMeanwhile, files that are no settings
// Proves: TC-022-015-E
#[test]
fn files_that_are_no_settings_copied_in_meanwhile_stand_in_no_create_s_way() {
    for file in [
        SMALL_FILE,
        AUDIO_LAST_NAMES,
        "wanted_list.aside-1.json",
        "shack_settings.form-1-1.json",
        "notes.txt",
    ] {
        let (_folder, data) = empty_directory();
        let mut bench = asking_in(&data);
        fs::write(data.join(file), "of the operator").unwrap();
        assert_taken(&create_settings(&mut bench));
        assert!(data.join(SHACK_SETTINGS).is_file(), "{file}");
        let text = fs::read_to_string(data.join(file)).unwrap();
        assert_eq!(text, "of the operator", "{file}");
    }
}

// ---------------------------------------------------------------------------------------------
// What the directory holds at the start.

// Factor: directoryHolds=settingsKept, answer=noneGiven
// Proves: TC-022-015-E
#[test]
fn start_with_settings_asks_nothing() {
    let (_folder, data) = empty_directory();
    let kept = operators_settings(&data);
    let files = settings_files(&data);
    let bench = start(&data);
    assert_asks_nothing(&bench.values());
    assert_eq!(bench.values(), kept);
    assert_eq!(settings_files(&data), files);
}

// Factor: directoryHolds=unusablePartOnly, answer=noneGiven
// Proves: TC-022-015-E
#[test]
fn start_with_one_part_that_cannot_be_used_asks_nothing() {
    for (part, file) in PARTS {
        let (_folder, data) = empty_directory();
        fs::write(data.join(file), "{").unwrap();
        let v = start(&data).values();
        assert_asks_nothing(&v);
        assert_eq!(v.unusable_saved, vec![part], "{file}");
        assert_eq!(fs::read_to_string(data.join(file)).unwrap(), "{");
    }
}

// Factor: directoryHolds=nothingWithUnusableSmallFile
// Proves: TC-022-015-E
#[test]
fn start_with_a_small_file_that_cannot_be_used_asks_for_the_data_directory() {
    let (_folder, data) = empty_directory();
    let small = data.join(SMALL_FILE);
    fs::write(&small, "{").unwrap();
    let mut bench = asking_in(&data);
    let before = bench.values();
    assert_eq!(before.unusable_saved, vec![SavedPart::SettingsDirectory]);
    assert_eq!(before.run_directory, run_in(None, false));

    assert_taken(&create_settings(&mut bench));
    let created = once_created(&before);
    assert_eq!(bench.values(), created);
    assert_eq!(fs::read_to_string(&small).unwrap(), "{", "left as it is");
    assert_eq!(bench.next_start().values(), created);
}

// Factor: directoryHolds=audioLastNamesOnly
// Proves: TC-022-015-E
#[test]
fn start_with_last_known_names_alone_asks_and_writes_none_until_there_are_settings() {
    let (_folder, data) = empty_directory();
    let file = data.join(AUDIO_LAST_NAMES);
    let kept = in_present_form(
        r#"{"audio_last_names":[{"direction":"input","id":"in-1","name":"Mic A"}]}"#,
    );
    fs::write(&file, &kept).unwrap();
    let mut bench = asking_in(&data);
    assert_eq!(bench.values().unusable_saved, vec![]);
    assert_taken(&bench.list(vec![input("in-1", "Mic B")]));
    let text = || fs::read_to_string(&file).unwrap();
    assert_eq!(text(), kept, "never written while the settings ask");
    assert_eq!(names(&settings_files(&data)), [AUDIO_LAST_NAMES]);

    assert_taken(&create_settings(&mut bench));
    name_input_seen_as(&mut bench, "Mic C");
    assert_ne!(text(), kept, "written once there are settings");
    let labels = audio_labels(bench.next_start().values());
    assert_eq!(labels, ["Mic C · not present"]);
}

// Factor: directoryHolds=nothingWithUnreadableRecord, answer=noneGiven
// Proves: TC-022-015-E
#[test]
fn start_with_a_record_that_cannot_be_read_asks_nothing_until_it_can_be() {
    let (folder, data) = empty_directory();
    let elsewhere = Changed::added(&folder.join("elsewhere").join(CONTEST_FILE));
    write_record(&data, &[elsewhere]);
    let held = hold(&data.join(OPEN_RECORD));
    let bench = start(&data);
    let v = bench.values();
    assert_asks_nothing(&v);
    assert_eq!(v.unusable_saved, PARTS.map(|(part, _)| part));
    let bench = bench.next_start();
    assert_eq!(bench.values().settings_question, SettingsQuestion::None);
    drop(held);
    assert_asks_for(&bench.next_start(), &data);
}

// ---------------------------------------------------------------------------------------------
// After an unfinished CreateSettings.

/// The files the operator put there after it are both in use at a start that asks nothing, and
/// still there after a change of another part and the next start.
#[track_caller]
fn assert_operators_files_stay(data: &Path, theirs: &SettingsValues, files: &Files) {
    let mut bench = start(data);
    let v = bench.values();
    assert_asks_nothing(&v);
    assert_eq!(v, *theirs);
    assert_taken(&change(&mut bench, SavedPart::CountryFile, 1));
    let now = bench.values();
    assert_eq!(bench.next_start().values(), now);
    let mut there = settings_files(data);
    there.retain(|(name, _)| name != COUNTRY_FILE);
    assert_eq!(there, *files, "as he put them, and none aside");
}

/// Puts the two files of these settings in the directory; its files then.
fn put_two_files(from: &Path, data: &Path) -> Files {
    for file in [SHACK_SETTINGS, WANTED_LIST] {
        fs::copy(from.join(file), data.join(file)).unwrap();
    }
    settings_files(data)
}

// Factor: directoryHolds=filesPutAfterUnfinishedCreate, answer=noneGiven
// Proves: TC-022-015-E
#[test]
fn files_the_operator_put_after_an_unfinished_create_are_taken_and_stay() {
    // The change ended before it wrote its file or after; his stands there now either way.
    let (folder, data) = empty_directory();
    let from = folder.join("theirs");
    let theirs = operators_settings(&from);
    unfinished_create(&folder, &data);
    let files = put_two_files(&from, &data);
    assert_operators_files_stay(&data, &theirs, &files);
}

// Factor: directoryHolds=fileOfUnfinishedCreate
// Proves: TC-022-015-E
#[test]
fn file_of_an_unfinished_create_is_no_settings_and_is_kept_aside() {
    let (folder, data) = empty_directory();
    let (create, written) = unfinished_create(&folder, &data);
    create.done();
    let mut bench = asking_in(&data);
    let before = bench.values();
    assert_eq!(before.unusable_saved, vec![]);

    assert_taken(&create_settings(&mut bench));
    let created = once_created(&before);
    assert_eq!(bench.values(), created);
    let aside = beside(&data.join(SHACK_SETTINGS), "aside-1");
    assert_eq!(fs::read_to_string(&aside).unwrap(), written);
    let own = fs::read(data.join(SHACK_SETTINGS)).unwrap();

    assert_taken(&change(&mut bench, SavedPart::WantedList, 1));
    let now = bench.values();
    assert_eq!(now.shack_id, created.shack_id);
    assert_eq!(bench.next_start().values(), now);
    assert_eq!(fs::read(data.join(SHACK_SETTINGS)).unwrap(), own);
    assert_eq!(fs::read_to_string(&aside).unwrap(), written);
}

// Factor: directoryHolds=nothingAfterUnfinishedCreate, answer=settingsFoundMeanwhile
// Proves: TC-022-015-E
#[test]
fn files_put_while_the_settings_ask_after_an_unfinished_create_stay() {
    let (folder, data) = empty_directory();
    let from = folder.join("theirs");
    let theirs = operators_settings(&from);
    unfinished_create(&folder, &data);
    let mut bench = asking_in(&data);
    let files = put_two_files(&from, &data);
    let found = SettingsFailure::SettingsFound;
    assert_fails(&create_settings(&mut bench), found, "his files");
    assert_asks_for(&bench, &data);
    assert_eq!(settings_files(&data), files);
    drop(bench);
    assert_operators_files_stay(&data, &theirs, &files);
}

// ---------------------------------------------------------------------------------------------
// Another directory.

// Factor: answer=otherDirectory
// Proves: TC-022-015-P
#[test]
fn directory_named_instead_is_kept_alone_and_the_next_start_takes_its_settings() {
    let (folder, data) = empty_directory();
    let other = folder.join("other");
    let mut theirs = operators_settings(&other);
    let files = settings_files(&other);
    let mut bench = asking_in(&data);
    let before = bench.values();

    assert_taken(&bench.save(vec![to_directory(&other)]));
    assert_eq!(bench.values(), once_named(&before, Some(&other), &other));
    let small = (SMALL_FILE.to_string(), small_file_text(&other).into_bytes());
    assert_eq!(settings_files(&data), vec![small], "nothing else");
    assert_eq!(settings_files(&other), files);

    theirs.settings_directory = Some(text_of(&other));
    theirs.run_directory = run_in(Some(text_of(&other)), false);
    assert_eq!(bench.next_start().values(), theirs);
}

// Factor: answer=otherDirectory, named again and again, this run's own among them, and to absent
// Proves: TC-022-015-E
#[test]
fn directory_named_last_is_the_one_of_the_next_start() {
    let (folder, data) = empty_directory();
    let other = folder.join("other");
    fs::create_dir(&other).unwrap();
    let mut bench = asking_in(&data);
    for named in [Some(&other), Some(&data), None, Some(&other), None] {
        let expected = once_named(
            &bench.values(),
            named.map(PathBuf::as_path),
            named.unwrap_or(&data),
        );
        assert_taken(&bench.save(vec![SettingChange::SettingsDirectory(
            named.map(|directory| text_of(directory)),
        )]));
        assert_eq!(bench.values(), expected, "{named:?}");
        let small = named.map(|directory| {
            let text = small_file_text(directory);
            (SMALL_FILE.to_string(), text.into_bytes())
        });
        let small: Files = small.into_iter().collect();
        assert_eq!(settings_files(&data), small, "{named:?}: alone");
        assert_eq!(settings_files(&other), vec![], "{named:?}");
    }
    assert_asks_for(&bench.next_start(), &data);
}

// Factor: answer=otherDirectory, by a change to absent from a named directory without settings
// Proves: TC-022-015-E
#[test]
fn change_to_absent_names_the_data_directory_and_its_settings_are_taken() {
    let (folder, data) = empty_directory();
    let named = folder.join("named");
    fs::create_dir(&named).unwrap();
    let kept = operators_settings(&data);
    fs::write(data.join(SMALL_FILE), small_file_text(&named)).unwrap();

    let mut bench = start(&data);
    assert_asks_for(&bench, &named);
    let before = bench.values();
    assert_eq!(before.run_directory, run_in(Some(text_of(&named)), false));
    assert_taken(&bench.save(vec![absent()]));
    assert_eq!(bench.values(), once_named(&before, None, &data));
    assert!(!data.join(SMALL_FILE).exists());
    assert_eq!(settings_files(&named), vec![]);
    assert_eq!(bench.next_start().values(), kept);
}

// Factor: answer=otherDirectoryAfterUnfinishedChange
// Proves: TC-022-015-E
#[test]
fn directory_named_after_an_unfinished_change_to_it_gives_what_the_operator_put_there() {
    let (folder, data) = empty_directory();
    let (other, from) = (folder.join("other"), folder.join("theirs"));
    fs::create_dir(&other).unwrap();
    let theirs = operators_settings(&from);
    let (_, shack_written) = unfinished_create(&folder, &data);
    let wanted_written = fs::read_to_string(from.join(WANTED_LIST)).unwrap();
    write_record(
        &data,
        &[
            Changed::added(&other.join(SHACK_SETTINGS)).writing(&shack_written),
            Changed::added(&other.join(WANTED_LIST)).writing(&wanted_written),
            Changed::added(&data.join(SMALL_FILE)).writing(&small_file_text(&other)),
        ],
    );
    put_two_files(&from, &other);

    let mut bench = asking_in(&data);
    assert_taken(&bench.save(vec![to_directory(&other)]));
    let mut bench = bench.next_start();
    let v = bench.values();
    assert_asks_nothing(&v);
    assert_eq!(v.callsign, theirs.callsign);
    assert_eq!(v.shack_id, theirs.shack_id);
    assert_eq!(v.wanted_list, vec![], "it counts as never kept");
    let never_kept = ShackSettings::WANTED_LIST_REVISION;
    assert_eq!(v.wanted_list_revision, never_kept);
    assert_eq!(v.unusable_saved, vec![]);

    // By now at the latest it is put back.
    assert_taken(&change(&mut bench, SavedPart::CountryFile, 1));
    let read = |file: PathBuf| fs::read_to_string(file).unwrap();
    let wanted = other.join(WANTED_LIST);
    assert!(!wanted.exists());
    assert_eq!(read(beside(&wanted, "aside-1")), wanted_written);
    let shack = SHACK_SETTINGS;
    assert_eq!(read(other.join(shack)), read(from.join(shack)));
    let now = bench.values();
    assert_eq!(bench.next_start().values(), now);
}

// Factor: answer=otherDirectoryWithoutSettings
// Proves: TC-022-015-E
#[test]
fn directory_without_settings_gets_none_and_the_next_start_asks_for_it() {
    let (folder, data) = empty_directory();
    let other = folder.join("other");
    fs::create_dir(&other).unwrap();
    let mut bench = asking_in(&data);
    assert_taken(&bench.save(vec![to_directory(&other)]));
    assert_eq!(settings_files(&other), vec![]);

    let mut bench = bench.next_start();
    assert_asks_for(&bench, &other);
    assert_taken(&create_settings(&mut bench));
    assert_eq!(names(&settings_files(&other)), [SHACK_SETTINGS]);
    assert_eq!(names(&settings_files(&data)), [SMALL_FILE]);
}

// Factor: answer=smallFileFails
// Proves: TC-022-015-N
#[test]
fn directory_that_cannot_be_kept_fails_the_change_and_the_question_stays_open() {
    let (folder, data) = empty_directory();
    let other = folder.join("other");
    fs::create_dir(&other).unwrap();
    let mut bench = asking_in(&data);
    let before = bench.values();
    deny_writing(&data);
    assert_not_kept(&bench.save(vec![to_directory(&other)]));
    assert_eq!(bench.values(), before);
    assert_eq!(settings_files(&data), vec![]);
}

// Factor: answer=smallFileFails, the small file cannot be taken away
// Proves: TC-022-015-N
#[test]
fn small_file_that_cannot_be_taken_away_fails_the_change_to_absent() {
    let (folder, data) = empty_directory();
    let (named, small) = (folder.join("named"), data.join(SMALL_FILE));
    fs::create_dir(&named).unwrap();
    fs::write(&small, small_file_text(&named)).unwrap();
    let mut bench = start(&data);
    assert_asks_for(&bench, &named);
    let before = bench.values();
    let held = hold_against_renaming(&small);
    assert_not_kept(&bench.save(vec![absent()]));
    assert_eq!(bench.values(), before);
    drop(held);
    assert_eq!(fs::read_to_string(&small).unwrap(), small_file_text(&named));
    assert_taken(&bench.save(vec![absent()]));
    assert!(!small.exists());
}

// Factor: answer=directoryWithAnotherValue
// Proves: TC-022-015-N
#[test]
fn directory_named_with_another_value_fails_and_nothing_is_kept() {
    let (folder, data) = empty_directory();
    let other = folder.join("other");
    fs::create_dir(&other).unwrap();
    let mut bench = asking_in(&data);
    let before = bench.values();
    let gone = folder.join("gone");
    for changes in [
        vec![to_directory(&other), callsign("DL1ABC")],
        vec![callsign("DL1ABC"), to_directory(&other)],
        // The value held, and a directory that is not there.
        vec![to_directory(&other), callsign(&before.callsign)],
        vec![to_directory(&gone), callsign("DL1ABC")],
    ] {
        let row = format!("{changes:?}");
        let not_created = SettingsFailure::SettingsNotCreated;
        assert_fails(&bench.save(changes), not_created, &row);
        assert_eq!(bench.values(), before, "{row}");
        assert_eq!(settings_files(&data), vec![], "{row}");
    }
    assert_eq!(settings_files(&other), vec![]);
}

// Factor: answer=directoryNotFound, also where the small file cannot be kept either
// Proves: TC-022-015-N
#[test]
fn directory_that_is_not_there_or_cannot_be_read_is_not_found() {
    for small_file_fails in [false, true] {
        let (folder, data) = empty_directory();
        let (gone, file, unread) = (
            folder.join("gone"),
            folder.join("file"),
            folder.join("unread"),
        );
        fs::write(&file, "a file, no directory").unwrap();
        fs::create_dir(&unread).unwrap();
        let mut bench = asking_in(&data);
        let before = bench.values();
        if small_file_fails {
            deny_writing(&data);
        }
        let held = hold_directory(&unread);
        for named in [&gone, &file, &unread] {
            let row = format!("{named:?}, small file fails: {small_file_fails}");
            let answer = bench.save(vec![to_directory(named)]);
            assert_fails(&answer, SettingsFailure::DirectoryNotFound, &row);
            assert_eq!(bench.values(), before, "{row}");
            assert_eq!(settings_files(&data), vec![], "{row}");
        }
        drop(held);
        assert!(!gone.exists(), "no directory is created");
    }
}

// Factor: answer=directoryNotFound, a change to absent while the dataDirectory is not there
// Proves: TC-022-015-N
#[test]
fn change_to_absent_without_the_data_directory_finds_none() {
    let folder = TestFolder::new();
    let data = folder.join("data");
    let mut bench = asking_in(&data);
    let before = bench.values();
    let answer = bench.save(vec![absent()]);
    assert_fails(&answer, SettingsFailure::DirectoryNotFound, "absent");
    assert_eq!(bench.values(), before);
    assert!(!data.exists());
}

// Factor: answer=createAfterOtherDirectory
// Proves: TC-022-015-N
#[test]
fn create_after_another_directory_was_named_fails() {
    let (folder, data) = empty_directory();
    let other = folder.join("other");
    fs::create_dir(&other).unwrap();
    // Also where this run's directory was named, and where it holds settings by then.
    for (named, settings_there) in [(&other, false), (&data, false), (&other, true)] {
        let row = format!("{named:?}, settings there: {settings_there}");
        let mut bench = start(&data);
        assert_taken(&bench.save(vec![to_directory(named)]));
        // Named for the next start, not for this one.
        let before = bench.values();
        if settings_there {
            fs::write(other.join(WANTED_LIST), "{").unwrap();
            fs::write(data.join(WANTED_LIST), "{").unwrap();
        }
        let files = settings_files(&data);
        let not_created = SettingsFailure::SettingsNotCreated;
        assert_fails(&create_settings(&mut bench), not_created, &row);
        assert_eq!(bench.values(), before, "{row}");
        assert_eq!(settings_files(&data), files, "{row}");
        fs::remove_file(data.join(SMALL_FILE)).unwrap();
    }
}

// ---------------------------------------------------------------------------------------------
// Another request while the settings ask.

type Ask = (&'static str, fn(&mut Bench) -> SettingsAnswer);

/// Each of these fails with settingsNotCreated and keeps nothing, while the question is open and
/// once another directory is named; with the question open the settings are then created.
fn assert_each_is_not_created(asks: &[Ask]) {
    for other_named in [false, true] {
        let (folder, data) = empty_directory();
        let other = folder.join("other");
        fs::create_dir(&other).unwrap();
        let mut bench = asking_in(&data);
        if other_named {
            assert_taken(&bench.save(vec![to_directory(&other)]));
        }
        let (before, files) = (bench.values(), settings_files(&data));
        for (name, ask) in asks {
            let row = format!("{name}, other named: {other_named}");
            let answer = ask(&mut bench);
            assert_fails(&answer, SettingsFailure::SettingsNotCreated, &row);
            assert_eq!(bench.values(), before, "{row}");
            assert_eq!(settings_files(&data), files, "{row}");
            assert_eq!(settings_files(&other), vec![], "{row}");
        }
        if !other_named {
            assert_taken(&create_settings(&mut bench));
            assert_eq!(bench.values(), once_created(&before));
            for (name, ask) in asks {
                assert_taken_now(&ask(&mut bench), name);
            }
        }
    }
}

/// Once the settings are created, the same request does not fail.
#[track_caller]
fn assert_taken_now(answer: &SettingsAnswer, name: &str) {
    let SettingsAnswer::Failed(failed) = answer else {
        return;
    };
    panic!("{name} fails with {:?} once created", failed.reason);
}

// Factor: otherRequest=asked, each request of the operator
// Proves: TC-022-015-N
#[test]
fn request_of_the_operator_fails_while_there_are_no_settings() {
    assert_each_is_not_created(&[
        ("a value", |bench| bench.save(vec![callsign("DL1ABC")])),
        ("the value held", |bench| {
            let held = bench.values().callsign;
            bench.save(vec![SettingChange::Callsign(held)])
        }),
        ("a view change", |bench| {
            bench.save_view(vec![SettingChange::StationUIShown(Some("B".into()))])
        }),
        ("the waterfall at a station", |bench| {
            let gain = SettingChange::DisplaySetting(DisplaySettingChange::GainDb(70));
            let station_ui = SettingsConnection::SettingsUI(StationLetter::A);
            bench.ask(station_ui, save(None, vec![gain]))
        }),
        ("an operating strategy", |bench| {
            bench.create_strategy(own_strategy("Mine"))
        }),
        ("a wanted entry", |bench| bench.create_wanted("K1ABC")),
        ("a working frequency", |bench| {
            let revision = Some(bench.values().revision);
            let row = frequency(OperatingMode::Ft8, "20m", 14_075_000);
            bench.ask(op(), create_frequency(revision, row))
        }),
        ("the frequencies reset", |bench| {
            let request = SettingsRequest::ResetFrequencies(ResetFrequencies {
                expected_revision: Some(bench.values().revision),
            });
            bench.ask(op(), request)
        }),
        ("contest keys", |bench| {
            let contest = contest_table()[0].clone();
            bench.update_contest_keys(&contest.id, changed_keys(&contest))
        }),
        ("a contest selected", |bench| {
            bench.select_contest(Some(&contest_table()[0].id))
        }),
        ("no contest selected, as it is", |bench| {
            bench.select_contest(None)
        }),
        ("the operator's contests", |bench| {
            bench.replace_contests(vec![own_contest("test_1", "Test 1")])
        }),
        ("a MostWantedList", |bench| {
            change(bench, SavedPart::MostWantedList, 1)
        }),
        ("a CountryFile", |bench| {
            change(bench, SavedPart::CountryFile, 1)
        }),
    ]);
}

// Factor: otherRequest=asked, a UseShippedContests
// Proves: TC-022-015-N
#[test]
fn return_to_the_shipped_contests_fails_while_there_are_no_settings() {
    assert_each_is_not_created(&[("UseShippedContests", |bench| bench.use_shipped())]);
}

// A WantedWorked has no run here: the wanted list is empty, so it is refused ('CL-039-01').
// Factor: otherRequest=partsOwn
// Proves: TC-022-015-N
#[test]
fn part_s_own_request_fails_while_there_are_no_settings() {
    assert_each_is_not_created(&[
        ("a StationRecord", |bench| {
            let request = update_record(None, "B", record("B"));
            bench.ask(station(StationLetter::B), request)
        }),
        ("the radio controller's, the value held", |bench| {
            let held = SettingChange::SliceCount(bench.values().slice_count);
            let connection = SettingsConnection::RadioControllerSettings;
            bench.ask(connection, save(None, vec![held]))
        }),
    ]);
}

// Factor: otherRequest=asked, one that is refused
// Proves: TC-022-015-E
#[test]
fn request_that_is_refused_is_refused_also_while_there_are_no_settings() {
    let (_folder, data) = empty_directory();
    let mut bench = asking_in(&data);
    let before = bench.values();
    let value = bench.save(vec![callsign("x")]);
    assert_eq!(refusal(&value), invalid("callsign"));
    let relative = SettingChange::SettingsDirectory(Some("shack".into()));
    let directory = bench.save(vec![relative]);
    assert_eq!(refusal(&directory), invalid("settingsDirectory"));
    let old = save(Some(before.revision + 1), vec![callsign("DL1ABC")]);
    let old = refused(&bench.ask(op(), old)).reason;
    assert_eq!(old, SettingsRefusal::RevisionConflict);
    assert_eq!(bench.values(), before);
    assert_eq!(settings_files(&data), vec![]);
}

// Factor: otherRequest=asked, a download that fails
// Proves: TC-022-015-E
#[test]
fn what_fails_a_download_comes_before_the_want_of_settings() {
    let (_folder, data) = empty_directory();
    let mut bench = asking_in(&data);
    let answers = [
        bench.fetch_most_wanted(Some(200), Some(b"no list")),
        bench.fetch_country_file(Some(404), None),
        bench.fetch_country_file(Some(200), Some(b"no entity")),
    ];
    let expected = [
        SettingsFailure::DownloadFailed,
        SettingsFailure::DownloadFailed,
        SettingsFailure::InvalidCountryFile,
    ];
    assert_eq!(answers.map(|answer| failed(&answer).reason), expected);
    assert_eq!(settings_files(&data), vec![]);
}

// Factor: otherRequest=asked, a ListAudioEndpoints
// Proves: TC-022-015-E
#[test]
fn audio_endpoints_are_listed_as_ever_and_no_name_is_written() {
    let (_folder, data) = empty_directory();
    let mut bench = asking_in(&data);
    assert_taken(&bench.list(vec![input("in-1", "Mic A")]));
    assert_eq!(audio_labels(bench.values()), ["Mic A"]);
    assert_eq!(settings_files(&data), vec![]);
    assert_asks_for(&bench, &data);
}
