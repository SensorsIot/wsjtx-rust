//! What only real files show of the settings' VerificationCases: the product's own FileStorage
//! keeps in a folder of the test's own, and the next start of the shack reads what stands there.
//! The names of the files are those of WsjtRustSettings::SettingsFiles.

mod common;

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::files::*;
use common::json::{beside, quoted, Json, OPEN_RECORD};
use common::*;
use wsjt_rust_settings::*;

fn own_contests() -> Vec<Contest> {
    vec![
        own_contest("alpha_test", "Alpha Test"),
        own_contest("bravo_test", "Bravo Test"),
    ]
}

// ---------------------------------------------------------------------------------------------
// TC-022-003 'One run of the shack for its settings' ('CL-005-01'). The files' form and what a
// start takes from them, and files of another form: settings_files_form. A run with a missing
// directory: settings_missing_directory.rs. A change that ended in the middle:
// settings_unfinished_change.rs.

// Factor: kept=false, the dataDirectory not there yet
// Proves: TC-022-003-P
#[test]
fn shack_id_is_drawn_at_the_first_start_and_stays_once_kept() {
    let folder = TestFolder::new();
    let program = folder.join("program").join("settings");
    let mut bench = start(&program);
    let first = bench.values();
    assert_eq!(first.unusable_saved, vec![]);
    assert_eq!(first.revision, ShackSettings::REVISION);
    let hexadecimal = |c: char| matches!(c, '0'..='9' | 'a'..='f');
    assert!(
        first.shack_id.len() == 7 && first.shack_id.chars().all(hexadecimal),
        "{}",
        first.shack_id
    );
    let other = start(&folder.join("other")).values();
    assert_ne!(other.shack_id, first.shack_id, "each shack draws its own");

    assert_taken(&bench.save(vec![callsign("HB9BLA")]));
    let next = bench.next_start().values();
    assert_eq!(next.shack_id, first.shack_id);
    assert_eq!(next.callsign, "HB9BLA");
}

// Factor: kept=false, every part but shackSettings kept, then the first keeping of shackSettings
// Proves: TC-022-003-E
#[test]
fn shack_id_is_drawn_at_each_start_until_shack_settings_is_first_kept() {
    for by_new_directory in [false, true] {
        let folder = TestFolder::new();
        let program = folder.join("program");
        let mut bench = start(&program);
        let first = bench.values().shack_id;
        for (part, file) in PARTS {
            if part != SavedPart::ShackSettings {
                assert_taken(&change(&mut bench, part, 1));
                assert!(program.join(file).is_file(), "{file}");
            }
        }
        assert_eq!(bench.values().shack_id, first, "one id for the run");

        let bench = bench.next_start();
        let second = bench.values();
        assert_eq!(second.wanted_list[0].pattern, "K1ABC", "the others kept");
        assert_ne!(second.shack_id, first, "drawn with the other parts kept");
        let mut bench = bench.next_start();
        let third = bench.values().shack_id;
        assert_ne!(third, second.shack_id, "drawn after a run without a change");

        // The first keeping: a view change, which raises no revision, or the settings written
        // to a new directory.
        let answer = if by_new_directory {
            bench.save(vec![to_directory(&folder.join("new"))])
        } else {
            bench.save_view(vec![SettingChange::StationUIShown(Some("B".into()))])
        };
        assert_taken(&answer);
        let bench = bench.next_start();
        assert_eq!(bench.values().shack_id, third, "{by_new_directory}");
        assert_eq!(bench.next_start().values().shack_id, third);
    }
}

// Factor: unusablePart=each of the six parts a directory holds, changedAfter=ofUnusablePart
// Proves: TC-022-003-N
#[test]
fn damaged_part_is_left_until_its_next_change_and_then_kept_aside_with_its_bytes() {
    for (part, file) in PARTS {
        let folder = TestFolder::new();
        let directory = folder.path();
        let kept = run_that_keeps_every_part(directory);
        let path = directory.join(file);
        let mut damaged = fs::read(&path).unwrap();
        // Broken off in its first entry.
        damaged.truncate(20);
        fs::write(&path, &damaged).unwrap();

        let mut bench = kept.next_start();
        assert_eq!(bench.values().unusable_saved, vec![part]);
        let another = match part {
            SavedPart::WantedList => SavedPart::ShackSettings,
            _ => SavedPart::WantedList,
        };
        assert_taken(&change(&mut bench, another, 2));
        assert_eq!(fs::read(&path).unwrap(), damaged, "{file} left as it is");

        assert_taken(&change(&mut bench, part, 2));
        assert_eq!(bench.values().unusable_saved, vec![part], "for the run");
        let (stem, ending) = file.split_once('.').unwrap();
        let aside = directory.join(format!("{stem}.aside-1.{ending}"));
        assert_eq!(fs::read(&aside).unwrap(), damaged, "kept aside");

        let now = bench.values();
        let next = bench.next_start().values();
        let mut expected = now;
        expected.unusable_saved = vec![];
        assert_eq!(next, expected, "{file}: the change kept in its place");
        assert_eq!(fs::read(&aside).unwrap(), damaged, "never deleted");
    }
}

// Factor: unusablePart=wantedList, changedAfter=ofUnusablePart, others kept aside before
// Proves: TC-022-003-E
#[test]
fn part_kept_aside_takes_the_first_free_number_and_no_others_place() {
    let aside = |n: u32| format!("wanted_list.aside-{n}.json");
    for (taken, free) in [(vec![1], 2), (vec![2], 1), (vec![1, 2, 4], 3)] {
        let folder = TestFolder::new();
        for n in &taken {
            fs::write(folder.join(&aside(*n)), format!("the {n}. one")).unwrap();
        }
        fs::write(folder.join(WANTED_LIST), "damaged").unwrap();
        let mut bench = start(folder.path());
        assert_eq!(bench.values().unusable_saved, vec![SavedPart::WantedList]);
        assert_taken(&bench.create_wanted("K1ABC"));
        let text = |n: u32| fs::read_to_string(folder.join(&aside(n))).unwrap();
        assert_eq!(text(free), "damaged");
        for n in taken {
            assert_eq!(text(n), format!("the {n}. one"));
        }
    }
}

// Factor: unusablePart=shackSettings, changedAfter=ofUnusablePart, its keeping aside fails
// Proves: TC-022-003-N
#[test]
fn part_another_program_holds_cannot_be_used_nor_kept_aside_and_stays() {
    let folder = TestFolder::new();
    let path = folder.join(SHACK_SETTINGS);
    let mut bench = start(folder.path());
    assert_taken(&bench.save(vec![callsign("HB9BLA")]));
    let files = settings_files(folder.path());

    let held = hold(&path);
    let mut bench = bench.next_start();
    let before = bench.values();
    assert_eq!(before.unusable_saved, vec![SavedPart::ShackSettings]);
    assert_not_kept(&bench.save(vec![callsign("DL1ABC")]));
    assert_eq!(bench.values(), before);
    drop(held);
    assert_eq!(settings_files(folder.path()), files);
    assert_eq!(bench.next_start().values().callsign, "HB9BLA");
}

// Factor: unusablePart=each of the six parts a directory holds, the only one there
// Proves: TC-022-003-E
#[test]
fn part_alone_in_its_directory_whose_file_cannot_be_read_is_named() {
    for (part, file) in PARTS {
        let folder = TestFolder::new();
        let mut bench = start(folder.path());
        assert_taken(&change(&mut bench, part, 1));
        let names: Vec<String> = settings_files(folder.path())
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, [file], "the only one");
        let held = hold(&folder.join(file));
        let bench = bench.next_start();
        assert_eq!(bench.values().unusable_saved, vec![part], "{file}");
        drop(held);
        assert_eq!(bench.next_start().values().unusable_saved, vec![], "{file}");
    }
}

// Factor: unusablePart=wantedList, the dataDirectory cannot be read
// Proves: TC-022-003-E
#[test]
fn each_part_counts_by_itself_in_a_data_directory_that_cannot_be_read() {
    let folder = TestFolder::new();
    let bench = run_that_keeps_every_part(folder.path());
    let mut expected = bench.values();
    let held = (
        hold_directory(folder.path()),
        hold(&folder.join(WANTED_LIST)),
    );
    let v = bench.next_start().values();
    drop(held);
    expected.wanted_list = vec![];
    expected.wanted_list_revision = ShackSettings::WANTED_LIST_REVISION;
    expected.unusable_saved = vec![SavedPart::WantedList];
    assert_eq!(v, expected);
}

// Factor: kept=false, the directory holds last known names only
// Proves: TC-022-003-E
#[test]
fn last_known_names_are_taken_from_a_directory_without_any_part() {
    let folder = TestFolder::new();
    let names = r#"{"audio_last_names":[{"direction":"input","id":"in-1","name":"Mic A"}]}"#;
    fs::write(folder.join(AUDIO_LAST_NAMES), names).unwrap();
    let setup = Setup {
        start_endpoints: None,
        ..Setup::default()
    };
    let mut bench = Bench::start_on_files(setup, folder.path());
    // The list at the start fails, which renews no name.
    let read = bench.last_read();
    bench.reading(read, vec![], true);
    assert_eq!(bench.values().unusable_saved, vec![]);
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    assert_taken(&bench.list(vec![]));
    assert_eq!(audio_labels(bench.values()), ["Mic A · not present"]);
}

// Factor: unusablePart=settingsDirectory
// Proves: TC-022-003-N
#[test]
fn small_file_that_cannot_be_used_is_named_and_its_next_change_takes_its_place() {
    let absolute = quoted(&text_of(&std::env::temp_dir()));
    let twice = format!("{{\"settings_directory\":{absolute},\"settings_directory\":{absolute}}}");
    let usable = format!("{{\"settings_directory\":{absolute}}}");
    // Each with whether another program holds it at the start.
    let rows = [
        ("", false),
        ("{}", false),
        ("{\"settings_directory\":null}", false),
        ("{\"settings_directory\":1}", false),
        ("{\"settings_directory\":\"\"}", false),
        ("{\"settings_directory\":\"shack\"}", false),
        (twice.as_str(), false),
        (usable.as_str(), true),
    ];
    for (small, is_held) in rows {
        for to_absent in [false, true] {
            let folder = TestFolder::new();
            let (program, new) = (folder.join("program"), folder.join("new"));
            let path = program.join(SMALL_FILE);
            let mut bench = start(&program);
            assert_taken(&bench.save(vec![callsign("HB9BLA")]));
            let mut expected = bench.values();
            fs::write(&path, small).unwrap();

            let held = is_held.then(|| hold(&path));
            let mut bench = bench.next_start();
            drop(held);
            expected.unusable_saved = vec![SavedPart::SettingsDirectory];
            assert_eq!(bench.values(), expected, "{small}: the dataDirectory");

            // The change of another part leaves it as it is.
            assert_taken(&bench.save(vec![callsign("DL1ABC")]));
            assert_eq!(fs::read_to_string(&path).unwrap(), small);

            let (change, directory) = if to_absent {
                (SettingChange::SettingsDirectory(None), None)
            } else {
                (to_directory(&new), Some(text_of(&new)))
            };
            assert_taken(&bench.save(vec![change]));
            let v = bench.values();
            assert_eq!(v.settings_directory, directory, "{small}");
            let for_the_run = vec![SavedPart::SettingsDirectory];
            assert_eq!(v.unusable_saved, for_the_run, "{small}");
            let files = settings_files(&program);
            let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
            if to_absent {
                assert_eq!(names, [SHACK_SETTINGS], "{small}: none, none aside");
            } else {
                assert_eq!(names, [SMALL_FILE, SHACK_SETTINGS], "{small}: none aside");
            }

            let next = bench.next_start().values();
            assert_eq!(next.unusable_saved, vec![], "{small}");
            assert_eq!(
                (next.settings_directory, next.callsign.as_str()),
                (directory, "DL1ABC"),
                "{small}"
            );
        }
    }
}

// Factor: directoryNamed=namedAndThere, the small file with a member SettingsFiles does not name
// Proves: TC-022-003-E
#[test]
fn small_file_with_another_member_names_its_directory_and_loses_the_member_when_next_written() {
    let folder = TestFolder::new();
    let (program, named, new) = (
        folder.join("program"),
        folder.join("named"),
        folder.join("new"),
    );
    assert_taken(&start(&named).save(vec![callsign("HB9BLA")]));
    fs::create_dir(&program).unwrap();
    let only_member = |directory: &Path| {
        let directory = quoted(&text_of(directory));
        in_present_form(&format!("{{\"settings_directory\":{directory}}}"))
    };
    let small = only_member(&named).replacen('{', "{\"other\":{\"callsign\":[1]},", 1);
    fs::write(program.join(SMALL_FILE), small).unwrap();

    let mut bench = start(&program);
    let v = bench.values();
    assert_eq!(v.unusable_saved, vec![]);
    assert_eq!(
        (v.settings_directory, v.callsign.as_str()),
        (Some(text_of(&named)), "HB9BLA")
    );
    assert_taken(&bench.save(vec![to_directory(&new)]));
    assert_eq!(
        read_json(&program.join(SMALL_FILE)),
        Json::read(&only_member(&new))
    );
}

// ---------------------------------------------------------------------------------------------
// TC-022-001 'A change of the settings' ('CL-005-02').

// Factor: changedValue=directory
// Proves: TC-022-001-P
#[test]
fn next_start_takes_every_part_from_the_new_directory_and_a_return_those_of_the_old() {
    let folder = TestFolder::new();
    let program = folder.join("program");
    let new = folder.join("shack").join("settings");
    let mut bench = run_that_keeps_every_part(&program);
    assert_taken(&bench.save(vec![to_directory(&new)]));
    let small = format!("{{\"settings_directory\":{}}}", quoted(&text_of(&new)));
    assert_eq!(
        read_json(&program.join(SMALL_FILE)),
        Json::read(&in_present_form(&small))
    );
    let moved = bench.values();

    // Until the next start the settings stay where they are kept.
    let there = settings_files(&new);
    assert_taken(&bench.save(vec![callsign("DL1ABC")]));
    assert_eq!(settings_files(&new), there);
    assert_eq!(kept_callsign(&program), Json::text("DL1ABC"));

    let mut bench = bench.next_start();
    let mut moved = moved;
    moved.run_directory = run_in(Some(text_of(&new)), false);
    assert_eq!(bench.values(), moved, "as they were at the change");

    // Back to absent: the small file is taken away, and the dataDirectory holds settings.
    let before = files_but_the_small_one(&program);
    assert_taken(&bench.save(vec![SettingChange::SettingsDirectory(None)]));
    assert_eq!(bench.values().settings_directory, None);
    assert_eq!(settings_files(&program), before, "no small file, no more");
    let last = bench.next_start().values();
    assert_eq!(
        (last.settings_directory, last.callsign),
        (None, "DL1ABC".into())
    );
}

// Factor: changedValue=directoryAndShackValue
// Proves: TC-022-001-P
#[test]
fn directory_and_another_value_stand_in_both_directories() {
    let folder = TestFolder::new();
    let (program, new) = (folder.join("program"), folder.join("new"));
    let mut bench = start(&program);
    assert_taken(&bench.save(vec![callsign("HB9BLA")]));
    assert_taken(&bench.save(vec![to_directory(&new), callsign("DL1ABC")]));
    assert_eq!(kept_callsign(&program), Json::text("DL1ABC"));
    assert_eq!(kept_callsign(&new), Json::text("DL1ABC"));
    assert!(
        !new.join(CONTEST_FILE).exists(),
        "the shipped file is in use"
    );
    let mut now = bench.values();
    now.run_directory = run_in(Some(text_of(&new)), false);
    assert_eq!(bench.next_start().values(), now);
}

// Factor: changedValue=directory
// Proves: TC-022-001-P
#[test]
fn last_known_names_go_along_to_the_new_directory_for_the_next_start() {
    let folder = TestFolder::new();
    let (program, new) = (folder.join("program"), folder.join("new"));
    let mut bench = start(&program);
    name_input_seen_as(&mut bench, "Mic A");
    assert_taken(&bench.save(vec![to_directory(&new)]));
    // Until the next start a renewed name, too, is kept where the settings are kept.
    let there = settings_files(&new);
    assert_taken(&bench.list(vec![input("in-1", "Mic B")]));
    assert_eq!(settings_files(&new), there);

    let next = bench.next_start().values();
    assert_eq!(next.settings_directory, Some(text_of(&new)));
    assert_eq!(audio_labels(next), ["Mic A · not present"]);
}

// Factor: changedValue=directory, the new directory holds last known names and no settings
// Proves: TC-022-001-E
#[test]
fn last_known_names_take_the_place_of_those_in_a_directory_without_settings() {
    let folder = TestFolder::new();
    let new = folder.join("new");
    fs::create_dir(&new).unwrap();
    let theirs = r#"{"audio_last_names":[{"direction":"input","id":"in-1","name":"Old Mic"}]}"#;
    fs::write(new.join(AUDIO_LAST_NAMES), theirs).unwrap();
    let mut bench = start(&folder.join("program"));
    name_input_seen_as(&mut bench, "Mic A");
    assert_taken(&bench.save(vec![to_directory(&new)]));
    let next = bench.next_start().values();
    assert_eq!(audio_labels(next), ["Mic A · not present"]);
}

// Factor: changedValue=directory or directoryAndShackValue, newDirectory=holdingSettings
// Proves: TC-022-001-E
#[test]
fn nothing_is_written_where_settings_stand_and_the_next_start_takes_those() {
    for with_another_value in [false, true] {
        let folder = TestFolder::new();
        let (program, theirs) = (folder.join("program"), folder.join("theirs"));
        let their_values = run_that_keeps_every_part(&theirs).values();
        let files = settings_files(&theirs);
        let mut bench = start(&program);
        assert_taken(&bench.save(vec![callsign("DL1ABC")]));
        // The last known name of mine is not written there either.
        name_input_seen_as(&mut bench, "Mic A");
        assert!(program.join(AUDIO_LAST_NAMES).is_file());

        let mut changes = vec![to_directory(&theirs)];
        if with_another_value {
            changes.push(callsign("DL2ABC"));
        }
        let mine = if with_another_value {
            "DL2ABC"
        } else {
            "DL1ABC"
        };
        assert_taken(&bench.save(changes));
        assert_eq!(settings_files(&theirs), files);
        assert_eq!(kept_callsign(&program), Json::text(mine));
        assert_eq!(bench.values().callsign, mine, "until the next start");

        let mut expected = their_values;
        expected.settings_directory = Some(text_of(&theirs));
        expected.run_directory = run_in(Some(text_of(&theirs)), false);
        assert_eq!(bench.next_start().values(), expected);
    }
}

// Factor: changedValue=directory, newDirectory=holdingSettings by one file, and by none
// Proves: TC-022-001-E
#[test]
fn directory_holds_settings_by_the_file_of_one_saved_part_only() {
    let rows = [
        // Also one that cannot be used.
        (WANTED_LIST, true),
        (COUNTRY_FILE, true),
        (AUDIO_LAST_NAMES, false),
        (SMALL_FILE, false),
        ("shack_settings.aside-1.json", false),
        ("shack_settings.form-1-1.json", false),
        ("notes.json", false),
    ];
    for (file, holds) in rows {
        let folder = TestFolder::new();
        let new = folder.join("new");
        fs::create_dir(&new).unwrap();
        fs::write(new.join(file), "damaged").unwrap();
        let mut bench = start(&folder.join("program"));
        assert_taken(&bench.save(vec![callsign("HB9BLA")]));
        assert_taken(&bench.save(vec![to_directory(&new)]));
        assert_eq!(new.join(SHACK_SETTINGS).exists(), !holds, "{file}");
        if file != AUDIO_LAST_NAMES {
            let text = fs::read_to_string(new.join(file)).unwrap();
            assert_eq!(text, "damaged", "{file} left as it is");
        }
        let next = bench.next_start().values().callsign;
        let expected = if holds {
            ShackSettings::CALLSIGN
        } else {
            "HB9BLA"
        };
        assert_eq!(next, expected, "{file}");
    }
}

// Factor: changedValue=directoryAndShackValue, the new directory cannot be created
// Proves: TC-022-001-N
#[test]
fn directory_that_cannot_be_created_fails_the_change_and_nothing_changes() {
    let folder = TestFolder::new();
    let program = folder.join("program");
    fs::write(folder.join("file"), "a file, no directory").unwrap();
    let mut bench = start(&program);
    assert_taken(&bench.save(vec![callsign("HB9BLA")]));
    let (before, files) = (bench.values(), settings_files(&program));
    let below_a_file = folder.join("file").join("new");
    assert_not_kept(&bench.save(vec![to_directory(&below_a_file), callsign("DL1ABC")]));
    assert_eq!(bench.values(), before);
    assert_eq!(settings_files(&program), files);
    let mut bench = bench.next_start();
    assert_eq!(bench.values(), before);
    // The next change is taken.
    assert_taken(&bench.save(vec![callsign("DL1ABC")]));
    assert_eq!(bench.next_start().values().callsign, "DL1ABC");
}

/// What stands at the path of a new directory, so that the PC gives an error.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stands {
    /// A directory another program holds: its files are found by name, and it cannot be read.
    Held,
    File,
    /// A directory that can be read, and in which nothing can be created.
    ReadOnly,
}

/// Nobody creates anything in the directory from now on; reading and removing it stay allowed.
fn deny_writing(directory: &Path) {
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

// Factor: changedValue=directoryAndShackValue, an error of the PC at the new directory; with
// newDirectory=holdingSettings where it is held
// Proves: TC-022-001-N
#[test]
fn error_of_the_pc_at_the_new_directory_fails_the_change_and_every_file_stays() {
    let rows = [
        (Stands::Held, true),
        (Stands::Held, false),
        (Stands::File, false),
        (Stands::ReadOnly, false),
    ];
    for (stands, holds_settings) in rows {
        let row = format!("{stands:?}, settings there: {holds_settings}");
        let folder = TestFolder::new();
        let (program, new) = (folder.join("program"), folder.join("new"));
        if holds_settings {
            run_that_keeps_every_part(&new);
        } else if stands == Stands::File {
            fs::write(&new, "a file, no directory").unwrap();
        } else {
            fs::create_dir(&new).unwrap();
        }
        let there = settings_files(&new);
        let mut bench = start(&program);
        assert_taken(&bench.save(vec![callsign("HB9BLA")]));
        let (before, files) = (bench.values(), settings_files(&program));

        let held = (stands == Stands::Held).then(|| hold_directory(&new));
        if stands == Stands::ReadOnly {
            deny_writing(&new);
        }
        // Alone, and with another value kept in the directory used now.
        for changes in [
            vec![to_directory(&new)],
            vec![to_directory(&new), callsign("DL1ABC")],
        ] {
            assert_not_kept(&bench.save(changes));
            assert_eq!(bench.values(), before, "{row}");
            assert_eq!(settings_files(&program), files, "{row}");
        }
        drop(held);
        assert_eq!(settings_files(&new), there, "{row}");
        if stands == Stands::File {
            let text = fs::read_to_string(&new).unwrap();
            assert_eq!(text, "a file, no directory");
        }
        assert_eq!(bench.next_start().values(), before, "{row}");
    }
}

// Factor: changedValue=directoryAndShackValue, the other value cannot be kept
// Proves: TC-022-001-N
#[test]
fn directory_is_not_changed_where_the_other_value_cannot_be_kept() {
    let folder = TestFolder::new();
    let (program, new) = (folder.join("program"), folder.join("new"));
    let mut bench = start(&program);
    assert_taken(&bench.save(vec![callsign("HB9BLA")]));
    let (before, files) = (bench.values(), settings_files(&program));
    let held = hold(&program.join(SHACK_SETTINGS));
    assert_not_kept(&bench.save(vec![to_directory(&new), callsign("DL1ABC")]));
    assert_eq!(bench.values(), before);
    drop(held);
    assert_eq!(settings_files(&program), files, "no small file");
    assert_eq!(settings_files(&new), vec![]);
    assert_eq!(bench.next_start().values(), before);
}

// Proves: TC-022-001-N
#[test]
fn change_fails_where_the_data_directory_cannot_be_written() {
    let folder = TestFolder::new();
    fs::write(folder.join("file"), "a file, no directory").unwrap();
    let mut bench = start(&folder.join("file").join("program"));
    let before = bench.values();
    assert_eq!(before.unusable_saved, vec![], "never kept");
    assert_not_kept(&bench.save(vec![callsign("HB9BLA")]));
    assert_eq!(bench.values(), before);
}

/// Names the folder to the process whose run the next test ends during a change.
const STOPPED_RUN: &str = "WSJT_RUST_SETTINGS_TEST_STOPPED_RUN";

/// The change number n of the run that is stopped: another settingsDirectory, and a callsign
/// that says which.
fn numbered_change(folder: &Path, n: u32) -> (String, String) {
    let directory = folder.join(format!("directory-{n}"));
    (text_of(&directory), format!("HB9N{n}"))
}

/// A run that makes one change after the other and says each that is answered, until its process
/// is stopped.
fn change_until_stopped(folder: &Path) {
    let mut bench = start(&folder.join("program"));
    for n in 1..10_000 {
        let (directory, of) = numbered_change(folder, n);
        let changes = vec![
            SettingChange::SettingsDirectory(Some(directory)),
            callsign(&of),
        ];
        assert_taken(&bench.save(changes));
        println!("kept {n}.");
    }
}

/// Waits until a change has moved the file of shackSettings away and its record is still open, and
/// says whether one did. It looks without a pause, so that the kill still meets the change.
fn change_begins(program: &Path) -> bool {
    const HANGS: Duration = Duration::from_secs(60);
    let moved_away = beside(&program.join(SHACK_SETTINGS), "before-1");
    let record = program.join(OPEN_RECORD);
    let begun = Instant::now();
    while begun.elapsed() < HANGS {
        if moved_away.exists() && record.exists() {
            return true;
        }
    }
    false
}

// Factor: changedValue=directoryAndShackValue, the run ends during the change
// Proves: TC-022-001-E
#[test]
fn run_stopped_during_a_change_leaves_the_settings_as_before_or_as_the_change_leaves_them() {
    if let Some(folder) = std::env::var_os(STOPPED_RUN) {
        return change_until_stopped(Path::new(&folder));
    }
    let name =
        "run_stopped_during_a_change_leaves_the_settings_as_before_or_as_the_change_leaves_them";
    for stopped_after in [1, 2, 3, 5, 8, 13, 21, 34] {
        let folder = TestFolder::new();
        let program = folder.join("program");
        let mut is_met = false;
        let mut run = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env(STOPPED_RUN, folder.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut answered = 0;
        for line in BufReader::new(run.stdout.take().unwrap()).lines() {
            let line = line.unwrap();
            let Some((_, n)) = line.split_once("kept ") else {
                continue;
            };
            answered = n.strip_suffix('.').unwrap().parse().unwrap();
            if answered == stopped_after {
                is_met = change_begins(&program);
                run.kill().unwrap();
            }
        }
        run.wait().unwrap();
        assert!(answered >= stopped_after, "stopped, not ended by itself");
        assert!(is_met, "no change begun after {stopped_after}");

        let mut bench = start(&program);
        let v = bench.values();
        assert_eq!(v.unusable_saved, vec![]);
        let as_left_by = |n: u32| {
            let (directory, of) = numbered_change(folder.path(), n);
            (Some(directory), of)
        };
        let found = (v.settings_directory, v.callsign);
        assert!(
            found == as_left_by(answered) || found == as_left_by(answered + 1),
            "answered {answered}: {found:?}"
        );
        // The same change stands where the settings were kept in that run, once the next keeping
        // has put an unfinished one back.
        assert_taken(&bench.create_wanted("K1ABC"));
        assert_eq!(kept_callsign(&program), Json::text(&found.1));
    }
}

// ---------------------------------------------------------------------------------------------
// TC-022-013 'The ContestFile replaced or refused, and the shipped one in use again'
// ('CL-005-18').

// Factor: request=useShipped
// Proves: TC-022-013-P
#[test]
fn return_to_the_shipped_contests_takes_the_kept_file_away_for_the_next_start_too() {
    let folder = TestFolder::new();
    let mut bench = start(folder.path());
    assert_taken(&bench.replace_contests(own_contests()));
    let mut bench = bench.next_start();
    assert_eq!(bench.values().contests, own_contests());
    assert_taken(&bench.use_shipped());
    assert_eq!(settings_files(folder.path()), vec![], "none, none aside");
    let next = bench.next_start().values();
    assert_eq!(next.contests, contest_table());
}

// Factor: request=useShipped, the kept file could not be used
// Proves: TC-022-013-E
#[test]
fn return_keeps_a_damaged_file_aside_with_its_bytes_and_nothing_in_its_place() {
    let folder = TestFolder::new();
    fs::write(folder.join(CONTEST_FILE), "damaged").unwrap();
    let mut bench = start(folder.path());
    assert_eq!(bench.values().unusable_saved, vec![SavedPart::ContestFile]);
    assert_taken(&bench.use_shipped());
    let aside = ("contest_file.aside-1.json".into(), b"damaged".to_vec());
    assert_eq!(settings_files(folder.path()), vec![aside]);
    let next = bench.next_start().values();
    assert_eq!(next.unusable_saved, vec![]);
    assert_eq!(next.contests, contest_table());
}

// Factor: request=useShipped, the kept file cannot be taken away
// Proves: TC-022-013-N
#[test]
fn return_fails_while_another_program_holds_the_file_and_his_stays_in_use() {
    let folder = TestFolder::new();
    let mut bench = start(folder.path());
    assert_taken(&bench.replace_contests(own_contests()));
    let held = hold(&folder.join(CONTEST_FILE));
    assert_not_kept(&bench.use_shipped());
    assert_eq!(bench.values().contests, own_contests());
    drop(held);
    assert_eq!(bench.next_start().values().contests, own_contests());
}

// ---------------------------------------------------------------------------------------------
// TC-098-021 'The contests of the ContestFile in use' ('CL-098-02').

// Factor: fileInUse=operatorsFile
// Proves: TC-098-021-E
#[test]
fn operators_file_equal_to_the_shipped_one_is_kept_and_the_shipped_one_never() {
    let folder = TestFolder::new();
    let mut bench = start(folder.path());
    assert_taken(&bench.save(vec![callsign("HB9BLA")]));
    let file = folder.join(CONTEST_FILE);
    assert!(!file.exists(), "the shipped file is never kept");
    assert_taken(&bench.replace_contests(contest_table()));
    let mut bench = bench.next_start();
    assert_eq!(bench.values().contests, contest_table());
    assert!(file.is_file(), "his stays his");
    // In use, it goes to a new directory with the settings.
    let new = folder.join("new");
    assert_taken(&bench.save(vec![to_directory(&new)]));
    assert!(new.join(CONTEST_FILE).is_file());
}

// Factor: fileChange=leavesOutContestWithChangedKeys
// Proves: TC-098-021-E
#[test]
fn keys_of_a_contest_his_file_leaves_out_outlast_starts_and_are_its_own_again() {
    let folder = TestFolder::new();
    let mut bench = start(folder.path());
    let contest = contest_table()[1].clone();
    let keys = changed_keys(&contest);
    assert_taken(&bench.update_contest_keys(&contest.id, keys.clone()));
    assert_taken(&bench.replace_contests(own_contests()));
    let mut bench = bench.next_start();
    assert_eq!(bench.values().contests, own_contests());
    assert_taken(&bench.save(vec![callsign("HB9BLA")]));
    let mut bench = bench.next_start();
    assert_taken(&bench.use_shipped());
    let contests = bench.next_start().values().contests;
    let back = contest_in(&contests, &contest.id).unwrap();
    assert_eq!(keys_of(back), keys);
}

// ---------------------------------------------------------------------------------------------
// TC-216-001 'A built-in changed, and set back by its Factory reset' ('CL-216-01').

// Factor: builtinChange=factoryReset
// Proves: TC-216-001-P
#[test]
fn changed_builtin_and_its_reset_each_outlast_a_start() {
    let folder = TestFolder::new();
    let mut bench = start(folder.path());
    let name = builtin_name(0);
    let mine = changed(builtin(&name));
    assert_taken(&bench.update_strategy(&name, mine.clone()));
    let mut bench = bench.next_start();
    let mut expected = builtin_operating_strategies();
    expected[0] = mine;
    assert_eq!(bench.values().operating_strategies, expected);
    assert_taken(&bench.delete_strategy(&name));
    let revision = bench.values().strategies_revision;
    let next = bench.next_start().values();
    assert_eq!(next.operating_strategies, builtin_operating_strategies());
    assert_eq!(next.strategies_revision, revision);
}

// Factor: changedThing=contestKeys, builtinChange=factoryReset
// Proves: TC-216-001-E
#[test]
fn changed_contest_keys_and_their_reset_each_outlast_a_start() {
    let folder = TestFolder::new();
    let mut bench = start(folder.path());
    let contest = contest_table()[2].clone();
    let keys = changed_keys(&contest);
    assert_taken(&bench.update_contest_keys(&contest.id, keys.clone()));
    let mut bench = bench.next_start();
    let contests = bench.values().contests;
    assert_eq!(keys_of(contest_in(&contests, &contest.id).unwrap()), keys);
    assert_taken(&bench.delete_contest_keys(&contest.id));
    assert_eq!(bench.next_start().values().contests, contest_table());
}

// ---------------------------------------------------------------------------------------------
// TC-039-001 'A member of a collection created, changed and deleted' ('CL-039-01').

// Factor: request=delete, reset and takenOffAsWorked
// Proves: TC-039-001-E
#[test]
fn collections_emptied_or_reset_stay_so_at_the_next_start() {
    let folder = TestFolder::new();
    let mut bench = start(folder.path());
    let defaults = bench.values().working_frequencies;
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    assert_taken(&bench.create_wanted("K1ABC"));
    let row = frequency(OperatingMode::Ft8, "20m", 14_075_000);
    let revision = bench.values().revision;
    assert_taken(&bench.ask(op(), create_frequency(Some(revision), row.clone())));
    let of_b = update_record(None, "B", record("B"));
    assert_taken(&bench.ask(station(StationLetter::B), of_b));

    let mut bench = bench.next_start();
    let v = bench.values();
    assert_eq!(v.operating_strategies.last(), Some(&own_strategy("Mine")));
    assert_eq!(v.wanted_list[0].pattern, "K1ABC");
    assert_eq!(v.working_frequencies.last(), Some(&row));
    assert_eq!(v.station_records, vec![record("B")]);

    assert_taken(&bench.delete_strategy("Mine"));
    assert_taken(&bench.ask(ranking(StationLetter::A), wanted_worked("K1ABC")));
    let reset = SettingsRequest::ResetFrequencies(ResetFrequencies {
        expected_revision: Some(v.revision),
    });
    assert_taken(&bench.ask(op(), reset));
    let now = bench.values();
    let next = bench.next_start().values();
    assert_eq!(next, now, "with the revision of each collection");
    assert_eq!(next.operating_strategies, builtin_operating_strategies());
    assert!(next.wanted_list.is_empty());
    assert_eq!(next.working_frequencies, defaults);
}

// ---------------------------------------------------------------------------------------------
// TC-044-006 'The names, labels and remembered names of the AudioEndpoints' ('CL-044-07').

// Factor: named=absentNamed
// Proves: TC-044-006-P
#[test]
fn last_known_name_is_kept_in_a_file_of_its_own_and_shown_at_the_next_start() {
    let folder = TestFolder::new();
    let mut bench = start(folder.path());
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    let shack = fs::read(folder.join(SHACK_SETTINGS)).unwrap();
    assert_taken(&bench.list(vec![input("in-1", "Mic A")]));
    assert!(folder.join(AUDIO_LAST_NAMES).is_file());
    assert_eq!(fs::read(folder.join(SHACK_SETTINGS)).unwrap(), shack);
    assert_taken(&bench.save(vec![callsign("HB9BLA")]));
    let next = bench.next_start().values();
    assert_eq!(next.callsign, "HB9BLA");
    let labels: Vec<String> = next.audio_endpoints.into_iter().map(|e| e.label).collect();
    assert_eq!(labels, ["Mic A · not present"]);
}

// Factor: named=absentUnnamed, the kept names cannot be used
// Proves: TC-044-006-N
#[test]
fn damaged_names_count_as_none_unnamed_and_the_next_renewal_keeps_them_again() {
    let folder = TestFolder::new();
    let mut bench = start(folder.path());
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    fs::write(folder.join(AUDIO_LAST_NAMES), "damaged").unwrap();
    let mut bench = bench.next_start();
    let label = |v: SettingsValues| v.audio_endpoints.last().unwrap().label.clone();
    assert_eq!(bench.values().unusable_saved, vec![]);
    assert_eq!(label(bench.values()), "Unknown device · not present");
    assert_taken(&bench.list(vec![input("in-1", "Mic A")]));
    assert_eq!(label(bench.next_start().values()), "Mic A · not present");
}

// ---------------------------------------------------------------------------------------------
// TC-055-010 'The CountryFile taken or refused from its download' ('CL-055-06').

// Proves: TC-055-010-N
#[test]
fn file_fetched_is_kept_byte_for_byte_and_outlasts_a_fetch_that_fails_or_cannot_be_kept() {
    let folder = TestFolder::new();
    let file = folder.join(COUNTRY_FILE);
    let mut bench = start(folder.path());
    assert_taken(&bench.fetch_country_file(Some(200), Some(CTY_TEXT.as_bytes())));
    assert_eq!(fs::read(&file).unwrap(), CTY_TEXT.as_bytes());
    let mut bench = bench.next_start();
    let kept = bench.values();
    assert_eq!(kept.country_file_status.source, CountryFileSource::Fetched);
    assert_eq!(
        kept.country_file_status.version.as_deref(),
        Some(CTY_VERSION)
    );

    let answer = bench.fetch_country_file(Some(200), Some(b"no entity"));
    assert_eq!(failed(&answer).reason, SettingsFailure::InvalidCountryFile);
    let held = hold(&file);
    let newer = CTY_TEXT.replace(CTY_VERSION, "VER20261202");
    assert_not_kept(&bench.fetch_country_file(Some(200), Some(newer.as_bytes())));
    drop(held);
    assert_eq!(bench.values(), kept);
    let next = bench.next_start().values();
    let mut expected = kept;
    // Drawn anew, since shackSettings was never kept.
    expected.shack_id = next.shack_id.clone();
    assert_eq!(next, expected);
}

// ---------------------------------------------------------------------------------------------
// TC-039-061'The MostWantedList taken or refused from its download' ('CL-039-30').

// Proves: TC-039-061-P
#[test]
fn list_taken_is_kept_with_its_date_and_each_number_as_text() {
    let folder = TestFolder::new();
    let mut bench = start(folder.path());
    let reply = br#"{"2":518,"1":"246"}"#;
    assert_taken(&bench.fetch_most_wanted(Some(200), Some(reply)));
    let rows = r#"[{"most_wanted_rank":"1","adif_number":"246"},
        {"most_wanted_rank":"2","adif_number":"518"}]"#;
    let expected = in_present_form(&format!(r#"{{"date":"{T0_DATE}","rows":{rows}}}"#));
    assert_eq!(
        read_json(&folder.join(MOST_WANTED_LIST)),
        Json::read(&expected)
    );
    let taken = bench.values().most_wanted_list_in_use;
    // A start on a later day leaves the date of the list as it is.
    bench.set_time(T0 + DAY_MS);
    let mut bench = bench.next_start();
    assert_eq!(bench.values().most_wanted_list_in_use, taken);
    failed(&bench.fetch_most_wanted(Some(404), None));
    assert_eq!(bench.next_start().values().most_wanted_list_in_use, taken);
}
