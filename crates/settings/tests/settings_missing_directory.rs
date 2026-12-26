//! TC-022-003 'One run of the shack for its settings' ('CL-005-01'): a run whose settings
//! directory, named by the small file, was missing at the start; and TC-022-013 for the
//! UseShippedContests of such a run ('CL-005-18'), TC-063-014 for its SelectContest
//! ('CL-063-10'). The product's own FileStorage keeps in a folder of the test's own.

mod common;

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use common::files::*;
use common::json::{quoted, write_record, Changed, Json, OPEN_RECORD};
use common::*;
use wsjt_rust_settings::*;

/// How a named directory is missing at a start.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Missing {
    Gone,
    FileInItsPlace,
    /// It is there and cannot be read.
    Held,
}

const EACH_WAY: [Missing; 3] = [Missing::Gone, Missing::FileInItsPlace, Missing::Held];
const FILE_IN_ITS_PLACE: &str = "a file, no directory";

/// The dataDirectory `program` with settings of its own, and the named one, missing until it is back.
struct Directories {
    missing: Missing,
    is_back: bool,
    held: Option<File>,
    /// Where the missing directory stands meanwhile.
    away: PathBuf,
    program: PathBuf,
    named: PathBuf,
    /// The settings the named directory holds, as a start takes them, and its files.
    there: SettingsValues,
    files: Files,
    /// The program's files but the small one.
    program_files: Files,
    folder: TestFolder,
}

/// A run over a directory missing at its start that holds every part and a last known name.
fn run_with_missing(missing: Missing) -> (Directories, Bench) {
    let folder = TestFolder::new();
    let (program, named) = (folder.join("program"), folder.join("named"));
    let mut theirs = run_that_keeps_every_part(&named);
    name_input_seen_as(&mut theirs, "Mic A");
    let mut there = theirs.next_start().values();
    assert_eq!(audio_labels(there.clone()), ["Mic A · not present"]);
    there.settings_directory = Some(text_of(&named));
    there.run_directory = run_in(Some(text_of(&named)), false);
    let files = settings_files(&named);

    let mut bench = start_new(&program);
    assert_taken(&bench.save(vec![callsign("DL1ABC")]));
    assert_taken(&bench.save(vec![to_directory(&named)]));

    let away = folder.join("away");
    let held = (missing == Missing::Held).then(|| hold_directory(&named));
    if missing != Missing::Held {
        fs::rename(&named, &away).unwrap();
    }
    if missing == Missing::FileInItsPlace {
        fs::write(&named, FILE_IN_ITS_PLACE).unwrap();
    }
    let directories = Directories {
        missing,
        is_back: false,
        held,
        away,
        there,
        files,
        program_files: files_but_the_small_one(&program),
        program,
        named,
        folder,
    };
    let bench = bench.next_start();
    let found = bench.values().unusable_saved;
    assert_eq!(found, vec![SavedPart::SettingsDirectory]);
    (directories, bench)
}

impl Directories {
    /// The directory is there again, with its good settings.
    fn back(&mut self) {
        self.held = None;
        if self.missing == Missing::FileInItsPlace {
            fs::remove_file(&self.named).unwrap();
        }
        if self.missing != Missing::Held {
            fs::rename(&self.away, &self.named).unwrap();
        }
        self.is_back = true;
        self.assert_untouched("back");
    }

    /// The directory is there again, and it holds nothing.
    fn back_empty(&mut self) {
        self.back();
        for (name, _) in std::mem::take(&mut self.files) {
            fs::remove_file(self.named.join(name)).unwrap();
        }
    }

    /// The missing directory is as it was, and the program's but for the small file. While
    /// another program holds the missing one, nobody can tell: it is seen once it is back.
    #[track_caller]
    fn assert_untouched(&self, row: &str) {
        let row = format!("{:?}, back: {}, {row}", self.missing, self.is_back);
        if self.is_back {
            assert_eq!(settings_files(&self.named), self.files, "{row}");
        } else if self.missing == Missing::Gone {
            assert!(!self.named.exists(), "{row}");
        } else if self.missing == Missing::FileInItsPlace {
            let text = fs::read_to_string(&self.named).unwrap();
            assert_eq!(text, FILE_IN_ITS_PLACE, "{row}");
        }
        let program = files_but_the_small_one(&self.program);
        assert_eq!(program, self.program_files, "{row}");
    }

    fn small_file(&self) -> PathBuf {
        self.program.join(SMALL_FILE)
    }

    /// The small file names this directory, by this text.
    #[track_caller]
    fn assert_named(&self, directory: &str) {
        assert_eq!(read_json(&self.small_file()), small_file_naming(directory));
    }
}

fn small_file_naming(directory: &str) -> Json {
    let directory = quoted(directory);
    let small = format!("{{\"settings_directory\":{directory}}}");
    Json::read(&in_present_form(&small))
}

fn named_by(text: &str) -> Vec<SettingChange> {
    vec![SettingChange::SettingsDirectory(Some(text.into()))]
}

/// The values after a change of settingsDirectory alone was taken.
fn after_change(before: &SettingsValues, directory: Option<String>) -> SettingsValues {
    let mut v = before.clone();
    v.settings_directory = directory;
    v.revision += 1;
    v
}

/// The values at the start after a run that wrote its settings there, in the directory that run
/// named last.
fn at_next_start(now: &SettingsValues) -> SettingsValues {
    let mut v = now.clone();
    v.unusable_saved = vec![];
    v.run_directory = run_in(v.settings_directory.clone(), false);
    v
}

type Ask = (&'static str, fn(&mut Bench, &Directories) -> SettingsAnswer);

/// Each of these requests fails with storageUnavailable and changes nothing, while the directory
/// is missing and once it is back with good settings, which the next start has.
fn assert_each_fails(asks: &[Ask]) {
    for missing in EACH_WAY {
        let (mut directories, mut bench) = run_with_missing(missing);
        let before = bench.values();
        let named = text_of(&directories.named);
        for back in [false, true] {
            if back {
                directories.back();
            }
            for (name, ask) in asks {
                let row = format!("{missing:?}, back: {back}, {name}");
                let answer = ask(&mut bench, &directories);
                let reason = failed(&answer).reason;
                assert_eq!(reason, SettingsFailure::StorageUnavailable, "{row}");
                assert_eq!(bench.values(), before, "{row}");
                directories.assert_untouched(name);
                directories.assert_named(&named);
            }
        }
        let next = bench.next_start().values();
        assert_eq!(next, directories.there, "{missing:?}");
    }
}

// Factor: directoryNamed=namedAndMissing
// Proves: TC-022-003-N
#[test]
fn named_directory_that_is_missing_counts_as_never_kept_and_is_named_until_it_is_there_again() {
    for missing in EACH_WAY {
        let (mut directories, bench) = run_with_missing(missing);
        let v = bench.values();
        let first = directories.folder.join("first");
        let mut expected = start(&first).values();
        let there = directories.there.clone();
        assert_ne!(v.shack_id, there.shack_id, "{missing:?}: drawn anew");
        expected.shack_id = v.shack_id.clone();
        expected.settings_directory = Some(text_of(&directories.named));
        expected.unusable_saved = vec![SavedPart::SettingsDirectory];
        expected.run_directory = run_in(Some(text_of(&directories.named)), true);
        // Nobody can tell that it holds none, so nothing is asked ('CL-005-24').
        expected.settings_question = SettingsQuestion::None;
        expected.question_directory = None;
        assert_eq!(v, expected, "{missing:?}: not the dataDirectory");

        // A run without a change leaves what the directory holds.
        directories.back();
        assert_eq!(bench.next_start().values(), there, "{missing:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Every request but a change of settingsDirectory alone.

// Factor: directoryNamed=namedAndMissing, changedAfter=otherWhileMissing
// Proves: TC-022-003-N
#[test]
fn save_shack_fails_while_missing_and_once_back_also_with_the_value_held() {
    assert_each_fails(&[
        ("another value", |bench, _| {
            bench.save(vec![callsign("DL2ABC")])
        }),
        ("the value held", |bench, _| {
            let held = bench.values().callsign;
            bench.save(vec![SettingChange::Callsign(held)])
        }),
        ("a view change", |bench, _| {
            bench.save_view(vec![SettingChange::StationUIShown(Some("B".into()))])
        }),
    ]);
}

// Factor: directoryHolds=missing, answer=noneGiven, a CreateSettings all the same
// Proves: TC-022-015-N
#[test]
fn new_settings_are_not_created_in_a_run_whose_directory_is_missing() {
    assert_each_fails(&[("CreateSettings", |bench, _| {
        assert_eq!(bench.values().settings_question, SettingsQuestion::None);
        create_settings(bench)
    })]);
}

// Factor: directoryNamed=namedAndMissing, changedAfter=otherWhileMissing, the change refused
// Proves: TC-022-003-E
#[test]
fn request_that_is_refused_is_refused_also_while_the_directory_is_missing() {
    let (directories, mut bench) = run_with_missing(Missing::Gone);
    let before = bench.values();
    let answer = bench.save(vec![callsign("x")]);
    assert_eq!(refusal(&answer), invalid("callsign"));
    assert_eq!(bench.values(), before);
    directories.assert_untouched("refused");
}

// Factor: directoryNamed=namedAndMissing, changedAfter=otherWhileMissing, settingsDirectory too
// Proves: TC-022-003-E
#[test]
fn directory_named_with_another_value_fails_for_the_missing_and_for_another_one() {
    assert_each_fails(&[
        ("the missing one and another value", |bench, directories| {
            bench.save(vec![to_directory(&directories.named), callsign("DL2ABC")])
        }),
        ("another one and the value held", |bench, directories| {
            let other = directories.folder.join("other");
            let held = SettingChange::Callsign(bench.values().callsign);
            let answer = bench.save(vec![to_directory(&other), held]);
            assert!(!other.exists());
            answer
        }),
        ("absent and another value", |bench, _| {
            let absent = SettingChange::SettingsDirectory(None);
            bench.save(vec![absent, callsign("DL2ABC")])
        }),
    ]);
}

// A WantedWorked has no run here: the wanted list is empty, so it is refused ('CL-039-01').
// Factor: directoryNamed=namedAndMissing, changedAfter=otherWhileMissing, a part's own request
// Proves: TC-022-003-N
#[test]
fn part_s_own_request_fails_while_missing_and_once_back() {
    assert_each_fails(&[
        ("a StationRecord", |bench, _| {
            let request = update_record(None, "B", record("B"));
            bench.ask(station(StationLetter::B), request)
        }),
        ("the radio controller's, the value held", |bench, _| {
            let held = SettingChange::SliceCount(bench.values().slice_count);
            let connection = SettingsConnection::RadioControllerSettings;
            bench.ask(connection, save(None, vec![held]))
        }),
    ]);
}

// Factor: request=useShipped, in a run with a missing directory
// Proves: TC-022-013-N
#[test]
fn return_to_the_shipped_contests_fails_while_missing_and_once_back() {
    assert_each_fails(&[("UseShippedContests", |bench, _| bench.use_shipped())]);
}

// Factor: answer=notKept, in a run with a missing directory
// Proves: TC-063-014-N
#[test]
fn choice_of_a_contest_fails_while_missing_and_once_back_also_the_end_of_none() {
    assert_each_fails(&[
        ("a contest", |bench, _| {
            bench.select_contest(Some(&contest_table()[0].id))
        }),
        ("none while none is selected", |bench, _| {
            bench.select_contest(None)
        }),
    ]);
}

// Factor: directoryNamed=namedAndMissing, changedAfter=otherWhileMissing, a collection's request
// Proves: TC-022-003-N
#[test]
fn request_of_each_collection_fails_while_missing_and_once_back() {
    assert_each_fails(&[
        ("operating strategies", |bench, _| {
            bench.create_strategy(own_strategy("Mine"))
        }),
        ("wanted list", |bench, _| bench.create_wanted("K1ABC")),
        ("working frequencies", |bench, _| {
            let revision = Some(bench.values().revision);
            let row = frequency(OperatingMode::Ft8, "20m", 14_075_000);
            bench.ask(op(), create_frequency(revision, row))
        }),
        ("working frequencies reset", |bench, _| {
            let request = SettingsRequest::ResetFrequencies(ResetFrequencies {
                expected_revision: Some(bench.values().revision),
            });
            bench.ask(op(), request)
        }),
        ("contest keys", |bench, _| {
            let contest = contest_table()[0].clone();
            bench.update_contest_keys(&contest.id, changed_keys(&contest))
        }),
        ("contest keys never kept", |bench, _| {
            bench.delete_contest_keys(&contest_table()[0].id)
        }),
        ("the operator's contests", |bench, _| {
            bench.replace_contests(vec![own_contest("test_2", "Test 2")])
        }),
    ]);
}

// Factor: directoryNamed=namedAndMissing, changedAfter=otherWhileMissing, a download
// Proves: TC-022-003-N
#[test]
fn download_fails_while_missing_and_once_back() {
    assert_each_fails(&[
        ("MostWantedList", |bench, _| {
            change(bench, SavedPart::MostWantedList, 2)
        }),
        ("CountryFile", |bench, _| {
            change(bench, SavedPart::CountryFile, 2)
        }),
    ]);
}

// Factor: directoryNamed=namedAndMissing, changedAfter=otherWhileMissing, a download that fails
// Proves: TC-022-003-E
#[test]
fn what_fails_a_download_comes_before_the_missing_directory() {
    let (directories, mut bench) = run_with_missing(Missing::Gone);
    let before = bench.values();
    let answers = [
        bench.fetch_most_wanted(Some(200), Some(b"no list")),
        bench.fetch_country_file(Some(404), None),
        bench.fetch_country_file(Some(200), Some(b"no entity")),
    ];
    let reasons = answers.map(|answer| failed(&answer).reason);
    let expected = [
        SettingsFailure::DownloadFailed,
        SettingsFailure::DownloadFailed,
        SettingsFailure::InvalidCountryFile,
    ];
    assert_eq!(reasons, expected);
    assert_eq!(bench.values(), before);
    directories.assert_untouched("downloads");
}

// Factor: directoryNamed=namedAndMissing, a ListAudioEndpoints
// Proves: TC-022-003-E
#[test]
fn audio_endpoints_are_listed_and_no_last_known_name_is_written() {
    for missing in EACH_WAY {
        let (mut directories, mut bench) = run_with_missing(missing);
        for back in [false, true] {
            if back {
                directories.back();
            }
            let name = if back { "Mic C" } else { "Mic B" };
            assert_taken(&bench.list(vec![input("in-1", name)]));
            assert_eq!(audio_labels(bench.values()), [name]);
            directories.assert_untouched(name);
        }
        let next = bench.next_start().values();
        assert_eq!(next, directories.there, "{missing:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// The missing directory named again.

/// The text of this path written in each way that names the same directory; no PC is asked, so
/// "none" need not be there.
fn spellings(path: &Path) -> Vec<String> {
    let text = text_of(path);
    let (above, name) = text.rsplit_once('\\').expect("a path of Windows");
    let spellings = vec![
        text.clone(),
        text.to_ascii_uppercase(),
        text.to_ascii_lowercase(),
        text.replace('\\', "/"),
        format!("{text}\\"),
        format!("{above}\\.\\{name}"),
        format!("{above}\\none\\..\\{name}"),
        text.replace('\\', "\\\\"),
        format!("{above}\\/\\{name}//"),
        format!("{above}/None/../{}/./", name.to_ascii_uppercase()),
    ];
    assert!(spellings[1] != text && spellings[2] != text);
    spellings
}

// Factor: directoryNamed=namedAndMissing, changedAfter=sameDirectoryWhileMissing
// Proves: TC-022-003-P
#[test]
fn missing_directory_named_again_in_any_spelling_changes_the_small_file_alone() {
    for missing in EACH_WAY {
        let (mut directories, mut bench) = run_with_missing(missing);
        let spellings = spellings(&directories.named);
        for back in [false, true] {
            if back {
                directories.back();
            }
            for text in &spellings {
                let expected = after_change(&bench.values(), Some(text.clone()));
                assert_taken(&bench.save(named_by(text)));
                assert_eq!(bench.values(), expected, "{missing:?}, {text}");
                directories.assert_named(text);
                directories.assert_untouched(text);
            }
        }
        // The next start has the good settings, with their revision.
        let mut expected = directories.there.clone();
        expected.settings_directory = spellings.last().cloned();
        expected.run_directory = run_in(spellings.last().cloned(), false);
        assert_eq!(bench.next_start().values(), expected, "{missing:?}");
    }
}

// Factor: directoryNamed=namedAndMissing, changedAfter=sameDirectoryWhileMissing, the directory
// back and empty
// Proves: TC-022-003-E
#[test]
fn missing_directory_back_and_empty_gets_no_settings_when_named_again() {
    for missing in EACH_WAY {
        let (mut directories, mut bench) = run_with_missing(missing);
        directories.back_empty();
        for text in spellings(&directories.named) {
            let expected = after_change(&bench.values(), Some(text.clone()));
            assert_taken(&bench.save(named_by(&text)));
            assert_eq!(bench.values(), expected, "{missing:?}, {text}");
            directories.assert_named(&text);
            directories.assert_untouched(&text);
        }
        let next = bench.next_start().values();
        assert_eq!(next.unusable_saved, vec![], "{missing:?}: it is there");
        assert_eq!(next.settings_question, SettingsQuestion::Open);
        assert_eq!(next.revision, ShackSettings::REVISION, "none kept");
        assert_eq!(next.callsign, ShackSettings::CALLSIGN);
    }
}

// Factor: directoryNamed=namedAndMissing, changedAfter=sameDirectoryWhileMissing, the small file
// cannot be written
// Proves: TC-022-003-N
#[test]
fn missing_directory_named_again_fails_where_the_small_file_cannot_be_written() {
    let (mut directories, mut bench) = run_with_missing(Missing::Gone);
    let before = bench.values();
    let another_text = spellings(&directories.named)[1].clone();
    let held = hold(&directories.small_file());
    assert_not_kept(&bench.save(named_by(&another_text)));
    drop(held);
    assert_eq!(bench.values(), before);
    directories.assert_named(&text_of(&directories.named));
    directories.assert_untouched("the small file held");
    // The small file free again, the same change is taken.
    assert_taken(&bench.save(named_by(&another_text)));
    directories.assert_named(&another_text);
    directories.back();
}

// Factor: directoryNamed=namedAndMissing, changedAfter=sameDirectoryWhileMissing, the small file of
// form 1 cannot be given the name of its copy
// Proves: TC-022-003-N
#[test]
fn missing_directory_named_again_fails_where_the_copy_of_the_small_file_cannot_be_kept() {
    let (mut directories, bench) = run_with_missing(Missing::Gone);
    let small = directories.small_file();
    let named = text_of(&directories.named);
    let of_form_1 = format!("{{\"settings_directory\":{}}}", quoted(&named));
    fs::write(&small, &of_form_1).unwrap();
    let mut bench = bench.next_start();
    let before = bench.values();
    let another_text = spellings(&directories.named)[1].clone();
    let held = hold_against_renaming(&small);
    assert_not_kept(&bench.save(named_by(&another_text)));
    drop(held);
    assert_eq!(bench.values(), before);
    assert_eq!(fs::read_to_string(&small).unwrap(), of_form_1);
    assert_eq!(copies_in(&directories.program), vec![]);

    assert_taken(&bench.save(named_by(&another_text)));
    directories.assert_named(&another_text);
    let copy = (
        "settings_directory.form-1-1.json".into(),
        of_form_1.into_bytes(),
    );
    assert_eq!(copies_in(&directories.program), vec![copy]);
    directories.program_files = files_but_the_small_one(&directories.program);
    directories.back();
}

// Factor: directoryNamed=namedAndMissing, changedAfter=sameDirectoryWhileMissing, the record of an
// unfinished change cannot be read
// Proves: TC-022-003-N
#[test]
fn missing_directory_named_again_fails_while_the_record_cannot_be_read() {
    let (mut directories, bench) = run_with_missing(Missing::Gone);
    let named = text_of(&directories.named);
    // A change in the missing directory that ended before it touched a file.
    let unfinished = Changed::added(&directories.named.join(CONTEST_FILE));
    write_record(&directories.program, &[unfinished]);
    let held = hold(&directories.program.join(OPEN_RECORD));
    let mut bench = bench.next_start();
    let before = bench.values();
    assert_eq!(before.unusable_saved, vec![SavedPart::SettingsDirectory]);
    let another_text = spellings(&directories.named)[1].clone();
    assert_not_kept(&bench.save(named_by(&another_text)));
    assert_eq!(bench.values(), before);
    directories.assert_named(&named);
    directories.assert_untouched("the record held");
    drop(held);
    assert_taken(&bench.save(named_by(&another_text)));
    directories.assert_named(&another_text);
    directories.back();
}

// Factor: directoryNamed=namedAndMissing by the dataDirectory,
// changedAfter=sameDirectoryWhileMissing by a change to absent
// Proves: TC-022-003-E
#[test]
fn change_to_absent_names_the_missing_data_directory_and_takes_the_small_file_away() {
    let folder = TestFolder::new();
    let program = folder.join("program");
    let small = program.join(SMALL_FILE);
    let mut bench = start_new(&program);
    assert_taken(&bench.save(vec![callsign("DL1ABC")]));
    let kept = bench.values();
    fs::write(&small, small_file_naming(&text_of(&program)).write()).unwrap();
    let files = settings_files(&program);

    let held = hold_directory(&program);
    let mut bench = bench.next_start();
    drop(held);
    let before = bench.values();
    assert_eq!(before.unusable_saved, vec![SavedPart::SettingsDirectory]);
    assert_eq!(before.run_directory, run_in(Some(text_of(&program)), true));
    assert_eq!(before.callsign, ShackSettings::CALLSIGN);
    assert_not_kept(&bench.save(vec![callsign("DL2ABC")]));
    assert_eq!(settings_files(&program), files);

    let absent = || vec![SettingChange::SettingsDirectory(None)];
    let held = hold(&small);
    assert_not_kept(&bench.save(absent()));
    drop(held);
    assert_eq!(bench.values(), before, "it cannot be taken away");
    assert_eq!(settings_files(&program), files);

    assert_taken(&bench.save(absent()));
    assert_eq!(bench.values(), after_change(&before, None));
    assert!(!small.exists());
    assert_eq!(settings_files(&program), {
        let mut others = files;
        others.retain(|(name, _)| name != SMALL_FILE);
        others
    });
    assert_eq!(bench.next_start().values(), kept);
}

// ---------------------------------------------------------------------------------------------
// Another directory named.

/// Each way to be missing, and one directory that is back meanwhile.
const MISSING_OR_BACK: [(Missing, bool); 4] = [
    (Missing::Gone, false),
    (Missing::FileInItsPlace, false),
    (Missing::Held, false),
    (Missing::Gone, true),
];

// Factor: directoryNamed=namedAndMissing, changedAfter=otherDirectoryWhileMissing
// Proves: TC-022-003-P
#[test]
fn another_directory_without_settings_gets_those_of_the_run_and_the_missing_one_nothing() {
    for (missing, back) in MISSING_OR_BACK {
        let (mut directories, mut bench) = run_with_missing(missing);
        if back {
            directories.back();
        }
        let other = directories.folder.join("other");
        let expected = after_change(&bench.values(), Some(text_of(&other)));
        assert_taken(&bench.save(vec![to_directory(&other)]));
        assert_eq!(bench.values(), expected, "{missing:?}");
        // The run's directory stays the missing one for the whole run.
        let run = run_in(Some(text_of(&directories.named)), true);
        assert_eq!(bench.values().run_directory, run, "{missing:?}");
        directories.assert_named(&text_of(&other));
        directories.assert_untouched("another named");
        // With the raised revision, as this change wrote it.
        let next = bench.next_start().values();
        assert_eq!(next, at_next_start(&expected), "{missing:?}");
        assert_eq!(next.run_directory, run_in(Some(text_of(&other)), false));
        if !back {
            directories.back();
        }
    }
}

// Factor: directoryNamed=namedAndMissing, changedAfter=otherDirectoryWhileMissing, one that holds
// settings
// Proves: TC-022-003-E
#[test]
fn another_directory_with_settings_stays_as_it_is_and_the_next_start_takes_those() {
    for (missing, back) in MISSING_OR_BACK {
        let (mut directories, mut bench) = run_with_missing(missing);
        if back {
            directories.back();
        }
        let other = directories.folder.join("other");
        let mut theirs = start_new(&other);
        for of in ["HB9BLA", "DL3ABC", "DL4ABC"] {
            assert_taken(&theirs.save(vec![callsign(of)]));
        }
        let files = settings_files(&other);
        let expected = after_change(&bench.values(), Some(text_of(&other)));
        assert_taken(&bench.save(vec![to_directory(&other)]));
        assert_eq!(bench.values(), expected, "{missing:?}");
        assert_eq!(settings_files(&other), files);
        directories.assert_untouched("another named");
        // With the revision as it is kept there.
        let mut kept = theirs.values();
        kept.settings_directory = Some(text_of(&other));
        kept.run_directory = run_in(Some(text_of(&other)), false);
        assert_eq!(bench.next_start().values(), kept, "{missing:?}");
        if !back {
            directories.back();
        }
    }
}

// Factor: directoryNamed=namedAndMissing, changedAfter=otherDirectoryWhileMissing, one inside the
// missing one
// Proves: TC-022-003-E
#[test]
fn directory_inside_the_missing_one_is_another_one() {
    for back in [false, true] {
        let (mut directories, mut bench) = run_with_missing(Missing::Gone);
        if back {
            directories.back();
        }
        let inside = directories.named.join("inside");
        let expected = after_change(&bench.values(), Some(text_of(&inside)));
        assert_taken(&bench.save(vec![to_directory(&inside)]));
        assert_eq!(bench.values(), expected);
        // Created above the new one where it was gone, it has none of the settings' files.
        let files = if back {
            directories.files.clone()
        } else {
            vec![]
        };
        assert_eq!(settings_files(&directories.named), files, "back: {back}");
        let next = bench.next_start().values();
        assert_eq!(next, at_next_start(&expected), "back: {back}");
    }
}

// Factor: directoryNamed=namedAndMissing, changedAfter=otherDirectoryWhileMissing by a change to
// absent
// Proves: TC-022-003-E
#[test]
fn change_to_absent_names_the_data_directory_with_and_without_settings() {
    for holds_settings in [true, false] {
        let folder = TestFolder::new();
        let (program, gone) = (folder.join("program"), folder.join("gone"));
        let mut kept = None;
        if holds_settings {
            let mut bench = start_new(&program);
            assert_taken(&bench.save(vec![callsign("DL1ABC")]));
            kept = Some(bench.values());
        } else {
            fs::create_dir(&program).unwrap();
        }
        let files = settings_files(&program);
        let small = small_file_naming(&text_of(&gone)).write();
        fs::write(program.join(SMALL_FILE), small).unwrap();

        let mut bench = start(&program);
        let expected = after_change(&bench.values(), None);
        assert_eq!(expected.unusable_saved, vec![SavedPart::SettingsDirectory]);
        assert_taken(&bench.save(vec![SettingChange::SettingsDirectory(None)]));
        assert_eq!(bench.values(), expected);
        assert!(!program.join(SMALL_FILE).exists() && !gone.exists());
        if holds_settings {
            assert_eq!(settings_files(&program), files);
        }
        let next = bench.next_start().values();
        assert_eq!(next, kept.unwrap_or_else(|| at_next_start(&expected)));
    }
}

// Factor: directoryNamed=namedAndMissing, changedAfter=otherDirectoryWhileMissing, the new one
// cannot be created
// Proves: TC-022-003-N
#[test]
fn another_directory_that_cannot_be_created_fails_the_change_and_nothing_changes() {
    let (directories, mut bench) = run_with_missing(Missing::Gone);
    let before = bench.values();
    let file = directories.folder.join("file");
    fs::write(&file, FILE_IN_ITS_PLACE).unwrap();
    assert_not_kept(&bench.save(vec![to_directory(&file.join("new"))]));
    assert_eq!(bench.values(), before);
    directories.assert_named(&text_of(&directories.named));
    directories.assert_untouched("below a file");
}

// Factor: directoryNamed=namedAndMissing, changedAfter=otherDirectoryWhileMissing, then others
// Proves: TC-022-003-E
#[test]
fn after_a_change_of_the_directory_the_rest_of_the_run_goes_on_by_the_same_rule() {
    let (mut directories, mut bench) = run_with_missing(Missing::Gone);
    let (named, other, third) = (
        directories.named.clone(),
        directories.folder.join("other"),
        directories.folder.join("third"),
    );
    let mut written: Vec<(&Path, Files)> = Vec::new();
    for directory in [&other, &third, &named] {
        let expected = after_change(&bench.values(), Some(text_of(directory)));
        assert_taken(&bench.save(vec![to_directory(directory)]));
        assert_eq!(bench.values(), expected);
        if directory != &named {
            written.push((directory, settings_files(directory)));
        }
        // Another change still fails, and none of the directories has it.
        assert_not_kept(&bench.save(vec![callsign("DL2ABC")]));
        assert_not_kept(&bench.use_shipped());
        assert_eq!(bench.values(), expected);
        directories.assert_named(&text_of(directory));
        directories.assert_untouched("after a change");
        for (directory, files) in &written {
            assert_eq!(&settings_files(directory), files);
        }
    }
    // Each directory has the revision its own change wrote.
    for (directory, revision) in [(&other, 1), (&third, 2)] {
        assert_eq!(start(directory).values().revision, revision);
    }
    directories.back();
    assert_eq!(bench.next_start().values(), directories.there);
}
