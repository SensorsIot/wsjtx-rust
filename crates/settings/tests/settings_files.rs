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

// ---------------------------------------------------------------------------------------------
// TC-022-001 'A change of the settings' ('CL-005-02').

// Switching directories and returning must recover the settings saved in each place.
// Proves: TC-022-001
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

// A callsign changed during a move must survive a restart in either directory.
// Proves: TC-022-001
#[test]
fn directory_and_another_value_stand_in_both_directories() {
    let folder = TestFolder::new();
    let (program, new) = (folder.join("program"), folder.join("new"));
    let mut bench = start_new(&program);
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

// The operator must still recognize an unplugged device after moving the settings.
// Proves: TC-022-001
#[test]
fn last_known_names_go_along_to_the_new_directory_for_the_next_start() {
    let folder = TestFolder::new();
    let (program, new) = (folder.join("program"), folder.join("new"));
    let mut bench = start_new(&program);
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

// Stale device names at the destination must not hide the names the operator knows.
// Proves: TC-022-001
#[test]
fn last_known_names_take_the_place_of_those_in_a_directory_without_settings() {
    let folder = TestFolder::new();
    let new = folder.join("new");
    fs::create_dir(&new).unwrap();
    let theirs = r#"{"audio_last_names":[{"direction":"input","id":"in-1","name":"Old Mic"}]}"#;
    fs::write(new.join(AUDIO_LAST_NAMES), theirs).unwrap();
    let mut bench = start_new(&folder.join("program"));
    name_input_seen_as(&mut bench, "Mic A");
    assert_taken(&bench.save(vec![to_directory(&new)]));
    let next = bench.next_start().values();
    assert_eq!(audio_labels(next), ["Mic A · not present"]);
}

// Choosing an existing setup must leave its files intact for the next start.
// Proves: TC-022-001
#[test]
fn nothing_is_written_where_settings_stand_and_the_next_start_takes_those() {
    for with_another_value in [false, true] {
        let folder = TestFolder::new();
        let (program, theirs) = (folder.join("program"), folder.join("theirs"));
        let their_values = run_that_keeps_every_part(&theirs).values();
        let files = settings_files(&theirs);
        let mut bench = start_new(&program);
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

// Even one saved part must protect a destination from being overwritten.
// Proves: TC-022-001
#[test]
fn directory_holds_settings_by_the_file_of_one_saved_part_only() {
    let rows = [
        // Also one that cannot be used.
        (OPERATING_STRATEGIES, true),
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
        let mut bench = start_new(&folder.join("program"));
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

// A failed directory creation must leave the operator on the working setup.
// Proves: TC-022-001
#[test]
fn directory_that_cannot_be_created_fails_the_change_and_nothing_changes() {
    let folder = TestFolder::new();
    let program = folder.join("program");
    fs::write(folder.join("file"), "a file, no directory").unwrap();
    let mut bench = start_new(&program);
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

// A disk error during a move must leave both locations safe to use.
// Proves: TC-022-001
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
        let mut bench = start_new(&program);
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

// A locked settings file must prevent a move from separating a callsign from its other settings.
// Proves: TC-022-001
#[test]
fn directory_is_not_changed_where_the_other_value_cannot_be_kept() {
    let folder = TestFolder::new();
    let (program, new) = (folder.join("program"), folder.join("new"));
    let mut bench = start_new(&program);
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

// A failed directory pointer write must leave the next start on the original setup.
// Proves: TC-022-001
#[test]
fn change_fails_where_the_data_directory_cannot_be_written() {
    let folder = TestFolder::new();
    let program = folder.join("program");
    let mut bench = start_new(&program);
    let (before, files) = (bench.values(), settings_files(&program));
    deny_writing(&program);
    assert_not_kept(&bench.save(vec![callsign("HB9BLA")]));
    assert_eq!(bench.values(), before);
    assert_eq!(settings_files(&program), files);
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
    let mut bench = start_new(&folder.join("program"));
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

// An abrupt stop during a move must leave one complete setup for the next start.
// Proves: TC-022-001
#[test]
fn run_stopped_during_a_change_leaves_the_settings_as_before_or_as_the_change_leaves_them() {
    if let Some(folder) = std::env::var_os(STOPPED_RUN) {
        return change_until_stopped(Path::new(&folder));
    }
    let name =
        "run_stopped_during_a_change_leaves_the_settings_as_before_or_as_the_change_leaves_them";
    for stopped_after in [1, 2, 5] {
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
        assert_taken(&bench.create_strategy(own_strategy("Mine")));
        assert_eq!(kept_callsign(&program), Json::text(&found.1));
    }
}
