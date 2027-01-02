//! TC-022-014 'Kept settings of another version read and changed', verifying CL-005-21.
//!
//! crates/settings/tests/forms/ holds one set of files for each FormNumber, never changed: form-1
//! as the program wrote them before the FormNumbers (commit 15ba0585d), form-2 with the one
//! station location of the shack, form-3 with the list of station locations and the former names of
//! the kept AudioDrives, form-4 without the highlights, form-5 with a whole operating strategy in
//! each StationRecord, form-6 with an operating strategy that gives up by time, form-7 without the
//! setting to leave an OtherStation that works another one, form-8 with the former names of the
//! three "Move every" settings, form-9 without "Answer callers", form-10 with two criteria for a
//! new DXCCEntity on the band and without those that came with form 11, form-11 without the
//! ignoreList, form-12 with settings that left OtherStations out beside the order, form-13 the
//! present form. All hold the values of `json_files(0)`, a value for each a file of its form can
//! hold; forms 1 and 2 hold the station location of the callsign they keep, forms 1 to 6 give up by
//! time where the present form has a limit of 10 calls, and the order of forms 1 to 12 becomes that
//! of `Lacks::order_of_strategy`. All hold former members too (`BAND_LISTS`, and the present form
//! also `FORMER_MEMBERS`), which the form passes over, but for a `psk_spots_used` that is false: it
//! turns `psk_spots_read` off, which is off in all of them. Beside them stands the list an earlier
//! version kept (`LIST_OF_AN_EARLIER_VERSION`), which is no part of the settings and stays as it
//! is.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::channel;

use super::common::files::{
    change, copies_in, hold, hold_against_renaming, text_of, to_directory, FORM_NUMBER,
    FORM_NUMBER_MEMBER, SMALL_FILE,
};
use super::common::json::{beside, write_record, Changed};
use super::*;

/// The directory the small file of each set names; a test puts its own in its place.
const NAMED_IN_THE_SETS: &str = "D:\\Shack\\settings";

/// Every file of a set: the JSON ones, the small file among them, then that of countryFile.
const JSON_FILES: [&str; 6] = [
    SHACK_SETTINGS,
    OPERATING_STRATEGIES,
    MOST_WANTED_LIST,
    CONTEST_FILE,
    AUDIO_LAST_NAMES,
    SMALL_FILE,
];

/// The file of the callsigns the operator wanted to work, which an earlier version kept.
const LIST_OF_AN_EARLIER_VERSION: &str = "wanted_list.json";

/// The former members in the set of the present form, each as its files write it, with the files that
/// hold it.
const FORMER_MEMBERS: [(&str, &[&str]); 10] = [
    (
        r#""skip_worked":true,"worked_before_thing":["dxcc"],"worked_before_scope":"ever","worked_before_basis":"not_worked","#,
        &[SHACK_SETTINGS, OPERATING_STRATEGIES, CONTEST_FILE],
    ),
    (
        r#","excluded":["CA"]"#,
        &[SHACK_SETTINGS, OPERATING_STRATEGIES, CONTEST_FILE],
    ),
    (
        r#""retry_minutes":5,"#,
        &[SHACK_SETTINGS, OPERATING_STRATEGIES, CONTEST_FILE],
    ),
    (r#""call_first":false,"#, &[SHACK_SETTINGS]),
    (r#""hold_tx":true,"#, &[SHACK_SETTINGS]),
    (r#""repetition_limit":9,"#, &[SHACK_SETTINGS]),
    (r#""psk_spots_used":false,"#, &[SHACK_SETTINGS]),
    (
        r#","calling_stations_first":false"#,
        &[SHACK_SETTINGS, OPERATING_STRATEGIES, CONTEST_FILE],
    ),
    // Another number than that of leave_calls beside it.
    (r#","leave_calls_heard":9"#, &[OPERATING_STRATEGIES]),
    (
        r#","leave_for_calling_stations":false"#,
        &[SHACK_SETTINGS, OPERATING_STRATEGIES, CONTEST_FILE],
    ),
];

/// The lists of bands, which the sets of every form hold: that of an operating strategy, of its entry
/// of a country, and of the ranking keys of a contest.
const BAND_LISTS: [(&str, &[&str]); 3] = [
    (
        r#""bands":{"bands":["20m","1.25m"]},"#,
        &[OPERATING_STRATEGIES],
    ),
    (r#","bands":{"bands":["20m"]}"#, &[OPERATING_STRATEGIES]),
    (
        r#""bands":{"bands":["40m"]},"#,
        &[SHACK_SETTINGS, CONTEST_FILE],
    ),
];

/// The forms before the present one.
const EARLIER_FORMS: [i64; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

/// The forms without the setting to leave an OtherStation that works another one.
const FORMS_WITHOUT_LEAVING_AT_ANOTHER: [i64; 7] = [1, 2, 3, 4, 5, 6, 7];

/// The forms whose StationRecords hold a whole operating strategy.
const FORMS_WITH_COPIES: [i64; 5] = [1, 2, 3, 4, LAST_FORM_WITH_COPIES];

/// The last form that may give up by time.
const LAST_FORM_BY_TIME: i64 = 6;

/// The forms that hold one station location, that of the callsign they keep.
const FORMS_OF_ONE_LOCATION: [i64; 2] = [1, 2];

/// Highlights first appear in the form-5 fixtures.
const FIRST_FORM_WITH_HIGHLIGHTS: i64 = 5;

/// The first form that says when a waiting caller is answered with Auto off.
const FIRST_FORM_WITH_ANSWER_CALLERS: i64 = 10;

/// The first form with one name for a new DXCCEntity on the band and with every present criterion.
const FIRST_FORM_WITH_EVERY_CRITERION: i64 = 11;

/// The first form that keeps the ignoreList of an OwnStation.
const FIRST_FORM_WITH_IGNORE_LIST: i64 = 12;

/// The last form that leaves OtherStations out by settings beside the order.
const LAST_FORM_BEFORE_THE_CLASSES: i64 = 12;

/// What the set of this form lacks.
fn lacks_of(form: i64) -> Lacks {
    if form < FIRST_FORM_WITH_HIGHLIGHTS {
        Lacks::Highlights
    } else if form < FIRST_FORM_WITH_ANSWER_CALLERS {
        Lacks::AnswerCallers
    } else if form < FIRST_FORM_WITH_EVERY_CRITERION {
        Lacks::Criteria
    } else if form < FIRST_FORM_WITH_IGNORE_LIST {
        Lacks::IgnoreList
    } else if form <= LAST_FORM_BEFORE_THE_CLASSES {
        Lacks::Classes
    } else {
        Lacks::Nothing
    }
}

/// A file of the set of this form, as it stands in forms/.
fn frozen(form: i64, file: &str) -> String {
    let path = format!(
        "{}/tests/forms/form-{form}/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A dataDirectory with the small file of a set, and the settingsDirectory it names with the
/// others.
struct Set {
    form: i64,
    folder: TestFolder,
    data: PathBuf,
    settings: PathBuf,
}

impl Set {
    /// The place of a set of this form, without its files.
    fn empty(form: i64) -> Self {
        let folder = TestFolder::new();
        let (data, settings) = (folder.join("data"), folder.join("settings"));
        Set {
            form,
            folder,
            data,
            settings,
        }
    }

    fn of_form(form: i64) -> Self {
        let set = Set::empty(form);
        fs::create_dir(&set.data).unwrap();
        fs::create_dir(&set.settings).unwrap();
        let others = [COUNTRY_FILE, LIST_OF_AN_EARLIER_VERSION];
        for file in JSON_FILES.into_iter().chain(others) {
            set.put(form, file);
        }
        set
    }

    /// Writes this file as the set of this form has it.
    fn put(&self, form: i64, file: &str) {
        let text = frozen(form, file);
        let text = text.replace(
            &quoted(NAMED_IN_THE_SETS),
            &quoted(&text_of(&self.settings)),
        );
        fs::write(self.path(file), text).unwrap();
    }

    /// The directory a file of the set stands in.
    fn directory_of(&self, file: &str) -> &Path {
        match file {
            SMALL_FILE => &self.data,
            _ => &self.settings,
        }
    }

    fn path(&self, file: &str) -> PathBuf {
        self.directory_of(file).join(file)
    }

    fn text(&self, file: &str) -> String {
        fs::read_to_string(self.path(file)).unwrap()
    }

    /// Every file of the settings in both directories.
    fn files(&self) -> [Files; 2] {
        [settings_files(&self.data), settings_files(&self.settings)]
    }

    fn copies(&self) -> [Files; 2] {
        [copies_in(&self.data), copies_in(&self.settings)]
    }

    fn start(&self) -> Bench {
        start(&self.data)
    }

    /// The change n of the part this file holds.
    fn change(&self, bench: &mut Bench, file: &str, n: i64) -> SettingsAnswer {
        let part = match file {
            SMALL_FILE => {
                // It is there: a small file that cannot be used leaves the dataDirectory without
                // settings, and then a directory that is not there fails the change ('CL-005-24').
                let other = self.folder.join(&format!("other-{n}"));
                fs::create_dir_all(&other).unwrap();
                return bench.save(vec![to_directory(&other)]);
            }
            AUDIO_LAST_NAMES => return bench.list(vec![output("out-1", &format!("Boxen {n}"))]),
            SHACK_SETTINGS => SavedPart::ShackSettings,
            OPERATING_STRATEGIES => SavedPart::OperatingStrategies,
            MOST_WANTED_LIST => SavedPart::MostWantedList,
            CONTEST_FILE => SavedPart::ContestFile,
            other => panic!("no JSON file of the settings: {other}"),
        };
        change(bench, part, n)
    }

    /// Whether this start could use the file, as the values of settingsPort say.
    fn is_used(&self, bench: &Bench, file: &str) -> bool {
        let v = bench.values();
        let part = match file {
            SMALL_FILE => SavedPart::SettingsDirectory,
            AUDIO_LAST_NAMES => {
                let labels: Vec<String> = v.audio_endpoints.into_iter().map(|e| e.label).collect();
                let unknown = ["Unknown device · not present"; 2];
                assert!(labels == LABELS || labels == unknown, "{labels:?}");
                return labels == LABELS;
            }
            SHACK_SETTINGS => SavedPart::ShackSettings,
            OPERATING_STRATEGIES => SavedPart::OperatingStrategies,
            MOST_WANTED_LIST => SavedPart::MostWantedList,
            CONTEST_FILE => SavedPart::ContestFile,
            other => panic!("no JSON file of the settings: {other}"),
        };
        assert!(v.unusable_saved.is_empty() || v.unusable_saved == [part]);
        v.unusable_saved.is_empty()
    }

    /// Every value of the set is taken, whatever its form, and what its form lacks as shipped.
    #[track_caller]
    fn assert_taken_whole(&self, bench: &Bench) {
        let v = bench.values();
        assert_eq!(v.settings_directory, Some(text_of(&self.settings)));
        assert_files_taken(&v, 0, lacks_of(self.form));
    }

    /// The name of the n-th copy of a file of the set.
    fn copy_name(&self, file: &str, n: u32) -> String {
        let (stem, ending) = file.split_once('.').unwrap();
        format!("{stem}.form-{}-{n}.{ending}", self.form)
    }
}

/// The contest file in use is changed only while no contest is selected.
fn select_none_for(bench: &mut Bench, file: &str) {
    if file == CONTEST_FILE {
        assert_taken(&bench.select_contest(None));
    }
}

/// The set holds these former members in the files named for each.
#[track_caller]
fn assert_held(set: &Set, members: &[(&str, &[&str])]) {
    for (member, holders) in members {
        for file in *holders {
            let is_held = set.text(file).contains(member);
            let form = set.form;
            assert!(
                is_held,
                "inconclusive: form {form}: {file} without {member}"
            );
        }
    }
}

// Obsolete fields in a current file must not cost the operator any recognized setting.
// Proves: TC-022-014
#[test]
fn files_of_the_present_form_are_taken_with_each_value_they_hold() {
    let set = Set::of_form(FORM_NUMBER);
    assert_held(&set, &FORMER_MEMBERS);
    assert_held(&set, &BAND_LISTS);
    let files = set.files();
    set.assert_taken_whole(&set.start());
    assert_eq!(set.files(), files, "reading writes nothing");
}

// Opening an earlier setup must recover its values without changing the original files. The operator
// who had chosen bands for a strategy, a country or a contest must lose nothing else by it.
// Proves: TC-022-014
#[test]
fn files_of_each_earlier_form_are_taken_with_each_value_they_hold_and_stay_as_they_are() {
    for form in EARLIER_FORMS {
        println!("form {form}");
        let set = Set::of_form(form);
        assert_held(&set, &BAND_LISTS);
        let files = set.files();
        // The one station location of forms 1 and 2 is that of the callsign they keep.
        set.assert_taken_whole(&set.start());
        assert_eq!(set.files(), files, "form {form}: reading writes nothing");
    }
}

/// Keys that gave up by time have a limit of 10 calls, and else what they had.
fn by_ten_calls(before: &AutoKeys) -> AutoKeys {
    AutoKeys {
        leave_mode: LeaveMode::Calls,
        leave_calls: Some(10),
        tx_changes: None,
        ..*before
    }
}

// A strategy, contest keys or a contest kept with giving up by time must be read as ten calls, else
// the operator loses his callsign, his radio, his strategies or his contests.
// Proves: TC-022-014
#[test]
fn giving_up_by_time_in_a_strategy_contest_keys_and_a_contest_becomes_ten_calls_and_all_else_stays()
{
    let set = Set::of_form(LAST_FORM_BY_TIME);
    let by_time = r#""leave_mode":"until_logged","gone_minutes":11"#;
    assert!(set.text(OPERATING_STRATEGIES).contains(by_time));
    // The contest keys kept for one contest, and the first contest alone of the contest file.
    for file in [SHACK_SETTINGS, CONTEST_FILE] {
        let text = set.text(file);
        let by_contest = r#""leave_mode":"contest","tx_changes":3"#;
        assert!(text.contains(by_contest), "inconclusive: {file}");
        fs::write(set.path(file), text.replacen(by_contest, by_time, 1)).unwrap();
    }
    let files = set.files();

    let mut bench = set.start();
    let mut v = bench.values();
    assert_eq!(v.unusable_saved, vec![], "every file is used");
    let saved = strategies().1;
    let own = v.operating_strategies.iter().find(|s| s.name == "Mine 1");
    let own = own.expect("the operating strategy that gave up by time");
    assert_eq!(own.auto_keys, by_ten_calls(&saved[1].auto_keys));
    // With the former keys put back in the contest, every value is as the files hold it.
    let former = contests().1.swap_remove(0).auto_keys;
    let taken = std::mem::replace(&mut v.contests[0].auto_keys, former);
    assert_eq!(taken, by_ten_calls(&former), "the contest");
    assert_files_taken(&v, 0, lacks_of(set.form));
    assert_eq!(set.files(), files, "reading writes nothing");

    // contestKeys is no value of settingsPort: the next change writes them.
    assert_taken(&bench.save(vec![SettingChange::EnableAp(false)]));
    let [(_, mut expected), ..] = lacks_of(set.form).json_files(0);
    *expected.at(&["enable_ap"]) = Json::Bool(false);
    *expected.at(&["revision"]) = Json::Number("42".into());
    let Json::Array(kept) = expected.at(&["contest_keys"]) else {
        panic!("an array")
    };
    let keys = kept[0].at(&["keys", "auto_keys"]).members();
    keys.remove("tx_changes").expect("a member");
    keys.insert("leave_mode".into(), Json::text("calls"));
    keys.insert("leave_calls".into(), Json::Number("10".into()));
    assert_eq!(read_json(&set.settings, SHACK_SETTINGS), expected);
}

/// The member that says whether an OtherStation is left as soon as it works another one.
const LEAVE_WHEN_WORKING_ANOTHER: &str = "leave_when_working_another";

/// The entry of the array under this member of a file of the set, changed.
fn with_entry(set: &Set, file: &str, array: &str, at: usize, change: impl FnOnce(&mut Json)) {
    let mut json = Json::read(&set.text(file));
    let Json::Array(entries) = json.at(&[array]) else {
        panic!("an array")
    };
    change(&mut entries[at]);
    fs::write(set.path(file), json.write()).unwrap();
}

// After the update the operator must find a busy OtherStation left in Default and nowhere else, or
// a rare one is lost under his DXCC strategies and in his contests; what he saves from then on must
// stay.
// Proves: TC-022-014
#[test]
fn leaving_a_station_that_works_another_is_on_in_default_alone_in_each_form_without_it_and_then_as_saved(
) {
    let default = builtin_operating_strategies::DEFAULT_NAME;
    let is_on = |keys: &AutoKeys| keys.leave_when_working_another;
    for form in FORMS_WITHOUT_LEAVING_AT_ANOTHER {
        println!("form {form}");
        let set = Set::of_form(form);
        let mut expected = set.start().values();
        assert_eq!(expected.unusable_saved, vec![], "form {form}");
        // The operator had changed Default in place of another one.
        let named_default = |entry: &mut Json| *entry.at(&["name"]) = Json::text(default);
        with_entry(
            &set,
            OPERATING_STRATEGIES,
            "operating_strategies",
            0,
            named_default,
        );
        assert_eq!(expected.operating_strategies[0].name, default);
        let of_the_set = &mut expected.operating_strategies;
        let at = of_the_set
            .iter()
            .position(|s| s.name == CHANGED_FORMER_BUILTIN);
        let changed = of_the_set.remove(at.expect("a strategy of the set"));
        of_the_set[0] = OperatingStrategy {
            name: default.into(),
            auto_keys: AutoKeys {
                leave_when_working_another: true,
                ..changed.auto_keys
            },
            ..changed
        };

        let files = set.files();
        let mut bench = set.start();
        let v = bench.values();
        for strategy in &v.operating_strategies {
            let expected = strategy.name == default;
            assert_eq!(is_on(&strategy.auto_keys), expected, "{}", strategy.name);
        }
        let contests = v.contests.iter();
        let on_in: Vec<&str> = contests
            .filter(|c| is_on(&c.auto_keys))
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(on_in, [""; 0], "form {form}: off in every contest");
        let (shown, held) = (format!("{v:#?}"), format!("{expected:#?}"));
        let changed = shown.lines().zip(held.lines()).find(|(is, was)| is != was);
        assert_eq!(changed, None, "form {form}: a value has changed");
        assert!(v == expected, "form {form}: every other value stays");
        assert_eq!(set.files(), files, "form {form}: reading writes nothing");

        // The keys kept for a contest are no value of settingsPort: the next change writes them.
        assert_taken(&bench.save(vec![SettingChange::EnableAp(false)]));
        let mut written = read_json(&set.settings, SHACK_SETTINGS);
        let Json::Array(kept) = written.at(&["contest_keys"]) else {
            panic!("an array")
        };
        let kept = kept[0].at(&["keys", "auto_keys", LEAVE_WHEN_WORKING_ANOTHER]);
        assert_eq!(*kept, Json::Bool(false), "form {form}: a contest's keys");
    }

    // In the forms with the member it counts: on in one of his own and a contest, off in Default.
    for form in [8, FORM_NUMBER] {
        let set = Set::of_form(form);
        let on = |entry: &mut Json| {
            *entry.at(&["auto_keys", LEAVE_WHEN_WORKING_ANOTHER]) = Json::Bool(true);
        };
        with_entry(
            &set,
            OPERATING_STRATEGIES,
            "operating_strategies",
            0,
            |entry| *entry.at(&["name"]) = Json::text(default),
        );
        with_entry(&set, OPERATING_STRATEGIES, "operating_strategies", 1, on);
        with_entry(&set, CONTEST_FILE, "contests", 0, on);
        let v = set.start().values();
        assert_eq!(v.unusable_saved, vec![], "form {form}");
        let strategies = v.operating_strategies.iter();
        let on_in: Vec<&str> = strategies
            .filter(|s| is_on(&s.auto_keys))
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(on_in, ["Mine 1"], "form {form}: as he saved it");
        let contests = v.contests.iter().map(|c| is_on(&c.auto_keys));
        let expected = (0..v.contests.len()).map(|at| at == 0);
        assert!(
            contests.eq(expected),
            "form {form}: the contests as he saved them"
        );
    }
}

// The operator who ranked by a new DXCCEntity on the band must find it at its place after the update:
// with an order that cannot be read he would lose every strategy of his own.
// Proves: TC-022-014
#[test]
fn a_new_dxcc_entity_on_the_band_has_one_name_at_its_first_place_and_the_original_file_is_kept() {
    const FORMER: &str = "not_worked_before_dxcc_entity_band_operating_mode";
    const PRESENT: &str = "not_worked_before_dxcc_entity_band";
    // What its other settings put before the order: he had skipped none and asked for nothing new.
    const BEFORE: [&str; 1] = ["not_worked_before_callsign_band"];
    for form in [1, FIRST_FORM_WITH_EVERY_CRITERION - 1] {
        for (kept, expected) in [
            (
                &["distance", FORMER, "snr"][..],
                ["distance", PRESENT, "snr"],
            ),
            (
                &[FORMER, "distance", PRESENT, "snr"],
                [PRESENT, "distance", "snr"],
            ),
            (
                &[PRESENT, "distance", FORMER, "snr"],
                [PRESENT, "distance", "snr"],
            ),
        ] {
            let row = format!("form {form}, order {kept:?}");
            let set = Set::of_form(form);
            let expected = [&BEFORE[..], FROM_LISTS, &expected].concat();
            // The operator's own "Mine 1".
            let order = |entry: &mut Json| {
                let keys = entry.at(&["ranking_keys"]).members();
                keys.insert("order".into(), order_json(kept));
                keys.insert("skip_worked".into(), Json::Bool(false));
                keys.insert("worked_before_thing".into(), Json::Array(vec![]));
            };
            with_entry(&set, OPERATING_STRATEGIES, "operating_strategies", 1, order);
            let original = fs::read(set.path(OPERATING_STRATEGIES)).unwrap();

            let mut bench = set.start();
            let mut v = bench.values();
            let mut strategies = v.operating_strategies.iter_mut();
            let own = strategies.find(|s| s.name == "Mine 1");
            let own = own.unwrap_or_else(|| panic!("{row}: his strategy is lost"));
            let earlier = criteria(&lacks_of(form).order_of_strategy(1));
            let taken = std::mem::replace(&mut own.ranking_keys.order, earlier);
            assert_eq!(taken, criteria(&expected), "{row}");
            // With the order of the set put back, every value is as the files hold it.
            assert_files_taken(&v, 0, lacks_of(form));
            let now = fs::read(set.path(OPERATING_STRATEGIES)).unwrap();
            assert_eq!(now, original, "{row}: reading writes nothing");

            assert_taken(&set.change(&mut bench, OPERATING_STRATEGIES, 4));
            let copy = set.settings.join(set.copy_name(OPERATING_STRATEGIES, 1));
            assert_eq!(fs::read(copy).unwrap(), original, "{row}: the original");
            let mut written = read_json(&set.settings, OPERATING_STRATEGIES);
            let Json::Array(strategies) = written.at(&["operating_strategies"]) else {
                panic!("an array")
            };
            let order = strategies[1].at(&["ranking_keys", "order"]);
            assert_eq!(*order, order_json(&expected), "{row}: as it is written");
        }
    }
}

/// What an operating strategy of form 12 asked for: "Skip stations worked", absent where it was never
/// kept, the things and the scope of "Not worked before", and its order.
type Asked<'a> = (Option<bool>, &'a [&'a str], &'a str, &'a [&'a str]);

/// The RankingKeys the operator's own "Mine 1" has after a start over form 12, which then asked for
/// this and had no list and no region.
#[track_caller]
fn converted_from(asked: Asked, change: fn(&mut Json)) -> RankingKeys {
    strategy_converted_from("Mine 1", asked, change).ranking_keys
}

/// The same with the strategy kept under this name, as a whole.
#[track_caller]
fn strategy_converted_from(
    name: &str,
    (skip, things, scope, order): Asked,
    change: fn(&mut Json),
) -> OperatingStrategy {
    let set = Set::of_form(LAST_FORM_BEFORE_THE_CLASSES);
    with_entry(&set, OPERATING_STRATEGIES, "operating_strategies", 1, |s| {
        *s.at(&["name"]) = Json::text(name);
        let keys = s.at(&["ranking_keys"]);
        for list in FROM_LISTS {
            *keys.at(&[list, "included"]) = Json::Array(vec![]);
        }
        assert_eq!(*keys.at(&["region"]), Json::text("all"));
        let members = keys.members();
        members.remove("skip_worked").expect("a member");
        members.extend(skip.map(|skip| ("skip_worked".into(), Json::Bool(skip))));
        members.insert("worked_before_thing".into(), order_json(things));
        members.insert("worked_before_scope".into(), Json::text(scope));
        members.insert("order".into(), order_json(order));
        change(keys);
    });
    let v = set.start().values();
    assert_eq!(v.unusable_saved, vec![]);
    let mut strategies = v.operating_strategies.into_iter();
    strategies.find(|s| s.name == name).expect("as he kept it")
}

// Who left the order of Default as it came gets the new one, or he goes on missing new DXCC entities
// and is not told; an order he made himself, in Default or a strategy of his own, stays his. Whatever
// else he had set in Default stays.
// Proves: TC-022-014
#[test]
fn a_kept_default_gets_the_new_order_only_where_he_had_left_the_former_one_and_keeps_all_else() {
    const DEFAULT: &str = builtin_operating_strategies::DEFAULT_NAME;
    const FORMER: &[&str] = &["cq", "distance", "snr"];
    const DXCC: &str = "not_worked_before_dxcc_entity";
    const DXCC_BAND: &str = "not_worked_before_dxcc_entity_band";
    const CALL: &str = "not_worked_before_callsign_band";
    const DELIVERED: &[&str] = &[DXCC, DXCC_BAND, CALL, "distance", "snr"];
    let (on, off) = (Some(true), Some(false));
    let no_list: fn(&mut Json) = |_| ();
    let with_states: fn(&mut Json) =
        |keys| *keys.at(&["states", "included"]) = order_json(&["NY", "TX"]);

    type Row = (
        &'static str,
        Asked<'static>,
        fn(&mut Json),
        &'static [&'static str],
    );
    let rows: [Row; 6] = [
        (DEFAULT, (on, &[], "this_band", FORMER), no_list, DELIVERED),
        (DEFAULT, (off, &[], "this_band", FORMER), no_list, DELIVERED),
        (
            DEFAULT,
            (on, &[], "this_band", FORMER),
            with_states,
            &[DXCC, DXCC_BAND, CALL, "states", "distance", "snr"],
        ),
        // A new callsign would bring back the DXCC entities he had left out.
        (
            DEFAULT,
            (on, &["dxcc"], "this_band", FORMER),
            no_list,
            &[DXCC, DXCC_BAND, "distance", "snr"],
        ),
        (
            DEFAULT,
            (on, &[], "this_band", &["cq", "snr"]),
            no_list,
            &[CALL, "snr"],
        ),
        (
            "Mine 1",
            (on, &[], "this_band", FORMER),
            no_list,
            &[CALL, "distance", "snr"],
        ),
    ];
    for (name, asked, change, expected) in rows {
        let has_states = expected.contains(&"states");
        let row = format!("{name}: {asked:?}, States chosen: {has_states}");
        let taken = strategy_converted_from(name, asked, change);
        assert_eq!(taken.ranking_keys.order, criteria(expected), "{row}");

        let mut as_kept = lacks_of(LAST_FORM_BEFORE_THE_CLASSES)
            .strategies()
            .swap_remove(1);
        as_kept.name = name.into();
        let keys = &mut as_kept.ranking_keys;
        keys.order = criteria(expected);
        keys.dxcc_entities.included.clear();
        keys.cq_directives.included.clear();
        keys.states.included = match has_states {
            true => vec!["NY".into(), "TX".into()],
            false => vec![],
        };
        assert_eq!(taken, as_kept, "{row}: every other value as he left it");
    }
}

// What "Skip stations worked" and "Not worked before" left out must stay uncalled after the update, and
// a criterion that only sorted must not become one that decides: else Auto transmits to
// OtherStations the operator had excluded, or falls silent without telling him why.
// Proves: TC-022-014
#[test]
fn what_left_worked_stations_out_becomes_the_first_criteria_and_one_that_would_call_them_goes() {
    const CALL: &str = "not_worked_before_callsign_band";
    const DXCC: &str = "not_worked_before_dxcc_entity";
    const DXCC_BAND: &str = "not_worked_before_dxcc_entity_band";
    const CONTINENT_BAND: &str = "not_worked_before_continent_band";
    const GRID_BAND: &str = "not_worked_before_grid_band";
    const FIELD: &str = "not_worked_before_grid_field";
    const FIELD_BAND: &str = "not_worked_before_grid_field_band";
    const ZONE_BAND: &str = "not_worked_before_cq_zone_band";
    let (on, off) = (Some(true), Some(false));
    let rows: [(Asked, &[&str]); 15] = [
        // Nothing asked for: the callsign stays as "Skip stations worked" judged it.
        ((on, &[], "this_band", &["snr"]), &[CALL, "snr"]),
        ((None, &[], "this_band", &["snr"]), &[CALL, "snr"]),
        ((on, &[], "ever", &["snr", CALL]), &[CALL, "snr"]),
        ((off, &[], "this_band", &["snr"]), &["snr"]),
        // One that only sorted would else decide alone whom Auto calls.
        (
            (off, &[], "this_band", &[DXCC_BAND, "snr"]),
            &[CALL, DXCC_BAND, "snr"],
        ),
        // What was asked for decides, and "New Call on Band" would bring every callsign back.
        (
            (
                on,
                &["dxcc"],
                "this_band",
                &["most_wanted", CALL, "cq", "snr_bucket", "snr"],
            ),
            &[DXCC_BAND, "most_wanted", "snr"],
        ),
        (
            (on, &["callsign_key"], "this_band", &[DXCC_BAND, "snr"]),
            &[CALL, DXCC_BAND, "snr"],
        ),
        (
            (on, &["dxcc"], "band_operating_mode", &["snr"]),
            &[DXCC_BAND, "snr"],
        ),
        // A new continent is a new DXCCEntity too.
        (
            (
                off,
                &["dxcc"],
                "this_band",
                &[CONTINENT_BAND, DXCC, GRID_BAND],
            ),
            &[DXCC_BAND, CONTINENT_BAND, DXCC],
        ),
        // Ever: what is new on this band alone was worked before.
        (
            (on, &["dxcc"], "ever", &[DXCC_BAND, "snr", DXCC]),
            &[DXCC, "snr"],
        ),
        (
            (on, &["grid_key"], "this_band", &[FIELD, DXCC, FIELD_BAND]),
            &[GRID_BAND, FIELD, FIELD_BAND],
        ),
        (
            (on, &["cq_zone"], "this_band", &[CONTINENT_BAND, "distance"]),
            &[ZONE_BAND, "distance"],
        ),
        // Of several things each leads, and a criterion stays that one of them lets stay.
        (
            (
                on,
                &["cq_zone", "grid_key"],
                "this_band",
                &[FIELD_BAND, CALL, "snr", ZONE_BAND],
            ),
            &[ZONE_BAND, GRID_BAND, FIELD_BAND, "snr"],
        ),
        ((on, &["continent"], "this_band", &[]), &[CONTINENT_BAND]),
        ((off, &[], "ever", &["cq", "snr_bucket"]), &[]),
    ];
    for (asked, expected) in rows {
        let keys = converted_from(asked, |_| ());
        assert_eq!(keys.order, criteria(expected), "{asked:?}");
    }
}

// The countries, states, CQ words and continents the operator had chosen must still come first, behind
// what is new and before what he had sorted by; a list of what to leave out puts nothing into the order.
// Proves: TC-022-014
#[test]
fn a_chosen_list_and_region_stay_and_stand_in_the_order_behind_what_is_new() {
    let asked: Asked = (Some(true), &[], "this_band", &["distance"]);
    let order = |names: &[&str]| criteria(&[&["not_worked_before_callsign_band"], names].concat());
    let keys = converted_from(asked, |keys| {
        *keys.at(&["states", "included"]) = order_json(&["NY", "TX"]);
        *keys.at(&["region"]) = Json::text("selected");
        *keys.at(&["region_continents"]) = order_json(&["as", "oc"]);
    });
    assert_eq!(keys.order, order(&["states", "region", "distance"]));
    assert_eq!(keys.states.included, ["NY", "TX"]);
    assert_eq!(keys.region, Some(RegionKind::Selected));
    assert_eq!(keys.region_continents, [Continent::As, Continent::Oc]);

    // The set leaves out countries, states and CQ words.
    let keys = converted_from(asked, |keys| {
        for list in FROM_LISTS {
            let excluded = keys.at(&[list, "excluded"]);
            assert_ne!(*excluded, Json::Array(vec![]), "inconclusive: {list}");
        }
    });
    assert_eq!(keys.order, order(&["distance"]), "excluded alone");
}

// With no order of his own the operator's contest sorted by its multiplier, its points and the signal;
// it must do so after the update, by the rules of the contest he means, and only where he had none.
// Proves: TC-022-014
#[test]
fn an_empty_contest_order_is_filled_from_the_rules_of_that_contest_and_one_of_his_own_stays() {
    let own_keys = |order: &'static [&'static str]| {
        move |entry: &mut Json, keys: &[&str]| {
            let keys = entry.at(keys);
            *keys.at(&["cq_directives", "included"]) = Json::Array(vec![]);
            *keys.at(&["order"]) = order_json(order);
        }
    };
    let order_of = |v: &SettingsValues, id: &str| {
        let contest = v.contests.iter().find(|c| c.id == id);
        let contest = contest.unwrap_or_else(|| panic!("no contest {id}"));
        contest.ranking_keys.order.clone()
    };
    let form = LAST_FORM_BEFORE_THE_CLASSES;
    // The contest file, and the keys kept for one of its contests, by its own rules.
    let set = Set::of_form(form);
    let sorted = own_keys(&["cq", "snr_bucket", "hears_us"]);
    with_entry(&set, CONTEST_FILE, "contests", 0, |c| {
        sorted(c, &["ranking_keys"])
    });
    let kept_for = |set: &Set, id: &str, order: &'static [&'static str]| {
        with_entry(set, SHACK_SETTINGS, "contest_keys", 0, |kept| {
            *kept.at(&["contest_id"]) = Json::text(id);
            own_keys(order)(kept, &["keys", "ranking_keys"]);
        });
    };
    kept_for(&set, "contest_5", &[]);
    let v = set.start().values();
    assert_eq!(v.unusable_saved, vec![]);
    assert_eq!(order_of(&v, "contest_0"), criteria(&["hears_us"]), "his");
    let by_rules = ["not_worked_before_grid_band", "distance", "snr"];
    assert_eq!(order_of(&v, "contest_5"), criteria(&by_rules));

    // Without a contest file of his own, the contest as it is delivered.
    for shipped in contest_table() {
        let set = Set::of_form(form);
        fs::remove_file(set.path(CONTEST_FILE)).unwrap();
        kept_for(&set, &shipped.id, &[]);
        let v = set.start().values();
        assert_eq!(v.unusable_saved, vec![], "{}", shipped.id);
        let contest = v.contests.iter().find(|c| c.id == shipped.id);
        let contest = contest.expect("a shipped contest");
        assert_ne!(*contest, shipped, "inconclusive: the kept keys apply");
        assert_eq!(
            contest.ranking_keys.order, shipped.ranking_keys.order,
            "{}",
            shipped.id
        );
    }

    // In the present form an empty order is his wish.
    let set = Set::of_form(FORM_NUMBER);
    with_entry(&set, CONTEST_FILE, "contests", 0, |c| {
        *c.at(&["ranking_keys", "order"]) = Json::Array(vec![]);
    });
    assert_eq!(order_of(&set.start().values(), "contest_0"), []);
}

// The update takes operating strategies away. What the operator had changed in one must not go with it,
// not even where he then has more than can be added, and his own one must not stand beside a delivered
// one of the same name.
// Proves: TC-022-014
#[test]
fn changed_strategies_that_are_no_longer_delivered_stay_and_unchanged_ones_are_gone() {
    let former = ["DXCC all", "New DXCC on band", "New DXCC", "Casual"];
    let set = Set::of_form(LAST_FORM_BEFORE_THE_CLASSES);
    let delivered: Vec<String> = builtin_operating_strategies()
        .into_iter()
        .map(|s| s.name)
        .collect();
    let names = |v: &SettingsValues| -> Vec<String> {
        let all = v.operating_strategies.iter();
        all.map(|s| s.name.clone()).collect()
    };
    let offered = |own: &[String]| [&delivered[..], own].concat();
    // Of the four the operator had changed the last alone.
    let of_the_set: Vec<String> = strategies().1.into_iter().map(|s| s.name).collect();
    assert_eq!(names(&set.start().values()), offered(&of_the_set));

    // He had changed all four and has as many of his own as can be added, one by the name of a new one.
    let taken_name = delivered[1].to_ascii_lowercase();
    let own = (2..=strategy_limits::OPERATING_STRATEGIES_MAX).map(|n| format!("Own {n}"));
    let stay: Vec<String> = former.map(String::from).into_iter().chain(own).collect();
    let mut json = Json::read(&set.text(OPERATING_STRATEGIES));
    let Json::Array(entries) = json.at(&["operating_strategies"]) else {
        panic!("an array")
    };
    let of = entries[1].clone();
    let named = |name: &String| {
        let mut entry = of.clone();
        *entry.at(&["name"]) = Json::text(name);
        entry
    };
    *entries = stay.iter().chain([&taken_name]).map(named).collect();
    fs::write(set.path(OPERATING_STRATEGIES), json.write()).unwrap();

    let v = set.start().values();
    assert_eq!(v.unusable_saved, vec![]);
    assert_eq!(names(&v), offered(&stay));
    let as_kept = &lacks_of(set.form).strategies()[1];
    for strategy in &v.operating_strategies[1..] {
        if strategy.name == delivered[2] {
            continue;
        }
        let expected = OperatingStrategy {
            name: strategy.name.clone(),
            ..as_kept.clone()
        };
        assert_eq!(*strategy, expected, "as he had changed it");
    }
}

/// A set of this form whose file of shackSettings has these members too, or in place of its own;
/// the station locations a start over it gives.
#[track_caller]
fn station_locations_of(form: i64, members: &[(&str, &str)]) -> Vec<(String, String)> {
    let set = with_members(form, |all| {
        for (member, text) in members {
            all.insert(member.to_string(), Json::text(text));
        }
    });
    let v = set.start().values();
    assert_eq!(v.unusable_saved, vec![], "form {form}, {members:?}");
    let locations = v.lotw_station_locations.into_iter();
    locations.map(|l| (l.callsign, l.name)).collect()
}

// An old LoTW location must follow its saved callsign so another call cannot inherit it.
// Proves: TC-022-014
#[test]
fn earlier_station_location_is_that_of_the_kept_callsign_and_passed_over_while_either_is_empty() {
    let old = "lotw_station_location";
    for form in FORMS_OF_ONE_LOCATION {
        let of = |members: &[(&str, &str)]| station_locations_of(form, members);
        let club = ("Q9CLUB/P".to_string(), "Club".to_string());
        assert_eq!(of(&[("callsign", "Q9CLUB/P"), (old, "Club")]), [club]);
        assert_eq!(of(&[("callsign", "")]), [], "form {form}: no callsign");
        assert_eq!(of(&[(old, "")]), [], "form {form}: an empty location");
    }
}

// An older program must leave files from a newer version intact for recovery.
// Proves: TC-022-014
#[test]
fn files_of_a_newer_form_cannot_be_used_and_are_left_as_they_are() {
    let set = Set::of_form(FORM_NUMBER);
    let present = format!("\"{FORM_NUMBER_MEMBER}\":{FORM_NUMBER}");
    let newer = format!("\"{FORM_NUMBER_MEMBER}\":{}", FORM_NUMBER + 1);
    for file in JSON_FILES {
        if file != SMALL_FILE {
            let text = set.text(file);
            assert!(text.contains(&present), "{file}: {text:.80}");
            fs::write(set.path(file), text.replacen(&present, &newer, 1)).unwrap();
        }
    }
    let files = set.files();
    let v = set.start().values();
    let every_part_but_the_country_file = [
        SavedPart::ShackSettings,
        SavedPart::OperatingStrategies,
        SavedPart::MostWantedList,
        SavedPart::ContestFile,
    ];
    assert_eq!(v.unusable_saved, every_part_but_the_country_file);
    assert_eq!(v.settings_directory, Some(text_of(&set.settings)));
    assert_eq!(v.callsign, ShackSettings::CALLSIGN);
    assert_eq!(v.operating_strategies, builtin_operating_strategies());
    assert_eq!(v.contests, contest_table());
    assert_eq!(v.most_wanted_list_in_use, None);
    assert_eq!(v.country_file_status.source, CountryFileSource::Fetched);
    assert_eq!(set.files(), files, "left as they are");
}

// The entries of the list stand nowhere else: the operator who goes back to the earlier version must
// find them again, whatever he has changed meanwhile, and hear of no damaged file.
// Proves: TC-022-014
#[test]
fn the_list_of_an_earlier_version_stays_byte_for_byte_whatever_is_changed_and_is_not_reported() {
    let list = LIST_OF_AN_EARLIER_VERSION;
    for form in EARLIER_FORMS.into_iter().chain([FORM_NUMBER]) {
        println!("form {form}");
        let set = Set::of_form(form);
        let original = fs::read(set.path(list)).unwrap();
        // Of every file by this name or kept from it.
        let found = |directory: &Path| -> Files {
            let files = settings_files(directory).into_iter();
            files
                .filter(|(name, _)| name.starts_with("wanted_list."))
                .collect()
        };
        let alone = vec![(list.to_string(), original)];

        let bench = set.start();
        assert_eq!(bench.values().unusable_saved, vec![], "form {form}");
        assert_eq!(found(&set.settings), alone, "form {form}: after the start");
        change_every_part(bench, &set.settings, 0, lacks_of(form));
        assert_eq!(found(&set.settings), alone, "form {form}: all changed");

        let other = set.folder.join("other");
        assert_taken(&set.start().save(vec![to_directory(&other)]));
        assert_eq!(
            found(&set.settings),
            alone,
            "form {form}: another directory"
        );
        assert_eq!(found(&other), vec![], "form {form}: it does not go along");
        assert_eq!(set.start().values().unusable_saved, vec![], "form {form}");
    }
}

// An upgrade must preserve each original beside the first edit in the current format.
// Proves: TC-022-014
#[test]
fn first_change_of_each_file_leaves_its_copy_beside_it_and_writes_the_present_form() {
    for form in EARLIER_FORMS {
        println!("form {form}");
        let set = Set::of_form(form);
        let originals = set.files();
        // Each file then holds the members of the present form and no other, with the change and
        // the other values.
        change_every_part(set.start(), &set.settings, 0, lacks_of(form));
        let copies_of = |files: &Files| {
            let json = files
                .iter()
                .filter(|(file, _)| JSON_FILES.contains(&file.as_str()));
            let mut copies: Files = json
                .map(|(file, bytes)| (set.copy_name(file, 1), bytes.clone()))
                .collect();
            copies.sort();
            copies
        };
        assert_eq!(set.copies(), [vec![], copies_of(&originals[1])]);

        let other = set.folder.join("other");
        assert_taken(&set.start().save(vec![to_directory(&other)]));
        let small = format!("{{\"settings_directory\":{}}}", quoted(&text_of(&other)));
        let small = Json::read(&in_present_form(&small));
        assert_eq!(read_json(&set.data, SMALL_FILE), small);
        assert_eq!(set.copies(), originals.each_ref().map(copies_of));
    }
}

// Later edits and restarts must leave the first upgrade copy intact.
// Proves: TC-022-014
#[test]
fn second_change_of_each_file_makes_no_further_copy_in_the_run_and_after_it() {
    for file in JSON_FILES {
        let set = Set::of_form(1);
        let original = fs::read(set.path(file)).unwrap();
        let mut bench = set.start();
        select_none_for(&mut bench, file);
        assert_taken(&set.change(&mut bench, file, 4));
        let copies = set.copies();
        let copy = fs::read(set.directory_of(file).join(set.copy_name(file, 1))).unwrap();
        assert_eq!(copy, original, "{file}");

        let changed = set.text(file);
        assert_taken(&set.change(&mut bench, file, 5));
        assert_eq!(set.copies(), copies, "{file}: the second change");
        assert_ne!(set.text(file), changed, "{file}");
        assert_taken(&set.change(&mut set.start(), file, 6));
        assert_eq!(set.copies(), copies, "{file}: after the next start");
    }
}

// If the original cannot be backed up the upgrade must stop before any file changes.
// Proves: TC-022-014
#[test]
fn change_whose_copy_cannot_be_kept_fails_and_leaves_the_file_and_no_copy() {
    for file in JSON_FILES {
        let set = Set::of_form(1);
        let mut bench = set.start();
        select_none_for(&mut bench, file);
        let (files, before) = (set.files(), bench.values());
        // The file can be read and not be given the copy's name.
        let held = hold_against_renaming(&set.path(file));
        let answer = set.change(&mut bench, file, 4);
        if file == AUDIO_LAST_NAMES {
            // The list is answered as ever; its names are not kept.
            assert_taken(&answer);
        } else {
            let reason = failed(&answer).reason;
            assert_eq!(reason, SettingsFailure::StorageUnavailable, "{file}");
            assert_eq!(bench.values(), before, "{file}");
        }
        assert_eq!(set.files(), files, "{file}");
        drop(held);

        assert_taken(&set.change(&mut bench, file, 5));
        let copy = set.directory_of(file).join(set.copy_name(file, 1));
        assert!(copy.is_file(), "{file}: the next change keeps it");
    }
}

/// This start cannot use the file; its next change succeeds and leaves no copy: a part's file is
/// kept aside, that of audioLastNames and the small file are not.
#[track_caller]
fn assert_changed_without_a_copy(set: &Set, bench: &mut Bench, file: &str, row: &str) {
    assert!(!set.is_used(bench, file), "{file}, {row}: used");
    let bytes = fs::read(set.path(file)).unwrap();
    select_none_for(bench, file);
    assert_taken(&set.change(bench, file, 4));
    let (stem, _) = file.split_once('.').unwrap();
    let beside: Files = settings_files(set.directory_of(file))
        .into_iter()
        .filter(|(name, _)| name != file && name.starts_with(&format!("{stem}.")))
        .collect();
    let expected = match file {
        AUDIO_LAST_NAMES | SMALL_FILE => vec![],
        _ => vec![(format!("{stem}.aside-1.json"), bytes.clone())],
    };
    assert_eq!(beside, expected, "{file}, {row}");
    assert_ne!(fs::read(set.path(file)).unwrap(), bytes, "{file}, {row}");
}

/// The member without which each file is not of its form.
const NEEDED: [(&str, &str); 6] = [
    (SHACK_SETTINGS, "shack_id"),
    (OPERATING_STRATEGIES, "operating_strategies"),
    (MOST_WANTED_LIST, "rows"),
    (CONTEST_FILE, "contests"),
    (AUDIO_LAST_NAMES, "audio_last_names"),
    (SMALL_FILE, "settings_directory"),
];

// An unconvertible file must be rejected before its bad values can enter the working setup.
// Proves: TC-022-014
#[test]
fn earlier_file_that_cannot_be_converted_cannot_be_used_and_its_next_change_leaves_no_copy() {
    // Required members are checked after conversion, at both ends of the earlier forms.
    for form in [1, FORM_NUMBER - 1] {
        for (file, member) in NEEDED {
            let set = Set::of_form(form);
            let mut json = Json::read(&set.text(file));
            json.members().remove(member).expect("a member");
            fs::write(set.path(file), json.write()).unwrap();
            let mut bench = set.start();
            assert_eq!(set.text(file), json.write(), "{file}: left as it is");
            let row = format!("form {form} without {member}");
            assert_changed_without_a_copy(&set, &mut bench, file, &row);
        }
    }
    for form in FORMS_OF_ONE_LOCATION {
        // The location of the shack is one text: a list is a value of another kind.
        let set = with_members(form, |members| {
            let before = members.insert("lotw_station_location".into(), Json::Array(vec![]));
            assert!(before.is_some(), "form {form}");
        });
        let row = format!("form {form}, a list");
        assert_changed_without_a_copy(&set, &mut set.start(), SHACK_SETTINGS, &row);
    }
}

// A lock at startup must not turn unread data into a trusted upgrade copy when the lock clears.
// Proves: TC-022-014
#[test]
fn file_of_form_1_that_could_not_be_read_at_the_start_gets_no_copy_once_it_can() {
    for file in JSON_FILES {
        let set = Set::of_form(1);
        let held = hold(&set.path(file));
        let mut bench = set.start();
        drop(held);
        assert_changed_without_a_copy(&set, &mut bench, file, "held at the start");
    }
}

/// Gives a file of a set this FormNumber.
fn number(set: &Set, file: &str, number: &str) {
    let mut json = Json::read(&set.text(file));
    let member = FORM_NUMBER_MEMBER.to_string();
    json.members().insert(member, Json::Null);
    // The number as it is written here, also one that is none.
    let text = json.write().replacen(
        &format!("\"{FORM_NUMBER_MEMBER}\":null"),
        &format!("\"{FORM_NUMBER_MEMBER}\":{number}"),
        1,
    );
    assert!(text.contains(&format!(":{number}")));
    fs::write(set.path(file), text).unwrap();
}

// A bad version number must prevent the operator's data being read under the wrong rules.
// Proves: TC-022-014
#[test]
fn form_number_above_the_present_or_no_integer_from_1_makes_each_file_unusable() {
    let above = (FORM_NUMBER + 1).to_string();
    // The present number, written as no Integer.
    let present = [
        format!("{FORM_NUMBER}.0"),
        format!("{FORM_NUMBER}e0"),
        format!("\"{FORM_NUMBER}\""),
    ];
    let none = ["0", "-1", "null", "true"];
    let numbers = present.iter().chain([&above]).map(String::as_str);
    let numbers: Vec<&str> = none.into_iter().chain(numbers).collect();
    // The files share a version reader. Exercise its grammar once and reject a future
    // version independently for each file, including the directory pointer.
    for file in JSON_FILES {
        let cases = if file == SHACK_SETTINGS {
            numbers.as_slice()
        } else {
            &[above.as_str()]
        };
        for form in cases.iter().copied() {
            let set = Set::of_form(FORM_NUMBER);
            number(&set, file, form);
            assert_changed_without_a_copy(&set, &mut set.start(), file, form);
        }
    }
}

// An explicit version must protect earlier originals without misidentifying current files.
// Proves: TC-022-014
#[test]
fn form_numbers_from_1_are_of_an_earlier_form_and_the_present_one_leaves_no_copy() {
    for file in JSON_FILES {
        for (form, copies) in [(1, 1), (FORM_NUMBER - 1, 1), (FORM_NUMBER, 0)] {
            let set = Set::of_form(form);
            number(&set, file, &form.to_string());
            let mut bench = set.start();
            set.assert_taken_whole(&bench);
            select_none_for(&mut bench, file);
            assert_taken(&set.change(&mut bench, file, 4));
            // Some of these change shackSettings too, whose file then has a copy of its own.
            let (stem, _) = file.split_once('.').unwrap();
            let names = set.copies().concat().into_iter().map(|(name, _)| name);
            let found: Vec<String> = names
                .filter(|name| name.starts_with(&format!("{stem}.")))
                .collect();
            let expected: Vec<String> = (1..=copies).map(|n| set.copy_name(file, n)).collect();
            assert_eq!(found, expected, "{file} of form {form}");
        }
    }
}

// Removing an old file must leave the operator its original contents.
// Proves: TC-022-014
#[test]
fn taking_a_file_of_form_1_away_leaves_its_copy() {
    let set = Set::of_form(1);
    let contests = fs::read(set.path(CONTEST_FILE)).unwrap();
    let small = fs::read(set.path(SMALL_FILE)).unwrap();
    let mut bench = set.start();
    // The set keeps a contest selected, and the return is refused while one is. Its end is the
    // first change of shackSettings alone: the two files taken away have no copy yet.
    assert_taken(&bench.select_contest(None));
    let copies: Vec<String> = set.copies().concat().into_iter().map(|(n, _)| n).collect();
    assert_eq!(copies, [set.copy_name(SHACK_SETTINGS, 1)]);
    assert_taken(&bench.use_shipped());
    assert!(!set.path(CONTEST_FILE).exists());
    let copy = fs::read(set.settings.join(set.copy_name(CONTEST_FILE, 1))).unwrap();
    assert_eq!(copy, contests);

    assert_taken(&bench.save(vec![SettingChange::SettingsDirectory(None)]));
    assert!(!set.path(SMALL_FILE).exists());
    let copy = fs::read(set.data.join(set.copy_name(SMALL_FILE, 1))).unwrap();
    assert_eq!(copy, small);
}

// An upgrade must not overwrite a backup the operator already has.
// Proves: TC-022-014
#[test]
fn copy_takes_the_first_free_number_and_no_others_place() {
    for (taken, free) in [(vec![1], 2), (vec![2], 1), (vec![1, 2, 4], 3)] {
        let set = Set::of_form(1);
        let original = set.text(OPERATING_STRATEGIES);
        let copy = |n: u32| set.settings.join(set.copy_name(OPERATING_STRATEGIES, n));
        for n in &taken {
            fs::write(copy(*n), format!("the {n}. one")).unwrap();
        }
        assert_taken(&set.change(&mut set.start(), OPERATING_STRATEGIES, 4));
        assert_eq!(fs::read_to_string(copy(free)).unwrap(), original);
        for n in taken {
            let text = fs::read_to_string(copy(n)).unwrap();
            assert_eq!(text, format!("the {n}. one"));
        }
    }
}

// Stale device names in a new directory must not create a spurious backup of the old setup.
// Proves: TC-022-014
#[test]
fn last_known_names_of_form_1_in_a_new_directory_get_no_copy() {
    let set = Set::of_form(FORM_NUMBER);
    let new = set.folder.join("new");
    fs::create_dir(&new).unwrap();
    let theirs = LAST_NAMES.replace("Lautsprecher", "Kopfhörer");
    fs::write(new.join(AUDIO_LAST_NAMES), theirs).unwrap();
    assert_taken(&set.start().save(vec![to_directory(&new)]));
    assert_eq!(copies_in(&new), vec![]);
    let names = Json::read(&in_present_form(LAST_NAMES));
    assert_eq!(
        read_json(&new, AUDIO_LAST_NAMES),
        names,
        "their place taken"
    );
}

// A failed multi-file upgrade must not leave a copy that suggests the change succeeded.
// Proves: TC-022-014
#[test]
fn change_that_fails_after_a_copy_was_made_leaves_none() {
    let set = Set::of_form(1);
    let mut bench = set.start();
    let (files, before) = (set.files(), bench.values());
    let held = hold_against_renaming(&set.path(SMALL_FILE));
    let new = set.folder.join("new");
    let changes = vec![to_directory(&new), SettingChange::EnableAp(false)];
    let answer = bench.save(changes.clone());
    assert_eq!(failed(&answer).reason, SettingsFailure::StorageUnavailable);
    assert_eq!(bench.values(), before);
    assert_eq!(set.files(), files, "no copy, every file as it was");
    drop(held);
    assert_taken(&bench.save(changes));
    let found: Vec<String> = set.copies().concat().into_iter().map(|(n, _)| n).collect();
    let expected = [SMALL_FILE, SHACK_SETTINGS].map(|file| set.copy_name(file, 1));
    assert_eq!(found, expected, "the next change still owes them");
}

// Recovery must restore the original before discarding an interrupted upgrade's copy.
// Proves: TC-022-014
#[test]
fn copy_of_an_unfinished_change_goes_when_its_files_are_put_back() {
    let set = Set::of_form(1);
    let strategies = set.path(OPERATING_STRATEGIES);
    let original = set.text(OPERATING_STRATEGIES);
    let unfinished = Changed {
        before: Some(set.settings.join(set.copy_name(OPERATING_STRATEGIES, 1))),
        aside: true,
        ..Changed::added(&strategies)
    };
    write_record(&set.data, std::slice::from_ref(&unfinished));
    let after = in_present_form(r#"{"operating_strategies":[],"strategies_revision":7}"#);
    unfinished.done_with(&after);
    assert_eq!(unfinished.after, Some(beside(&strategies, "after-1")));

    let mut bench = set.start();
    set.assert_taken_whole(&bench);
    assert_taken(&set.change(&mut bench, SHACK_SETTINGS, 4));
    assert_eq!(set.text(OPERATING_STRATEGIES), original, "put back");
    let names = |set: &Set| -> Vec<String> {
        let copies = set.copies().concat();
        copies.into_iter().map(|(name, _)| name).collect()
    };
    assert_eq!(names(&set), [set.copy_name(SHACK_SETTINGS, 1)]);

    assert_taken(&set.change(&mut bench, OPERATING_STRATEGIES, 4));
    let both = [OPERATING_STRATEGIES, SHACK_SETTINGS].map(|file| set.copy_name(file, 1));
    assert_eq!(names(&set), both, "its own first change makes it");
    let copy = fs::read_to_string(set.settings.join(&both[0])).unwrap();
    assert_eq!(copy, original);
}

/// A setting that earlier forms name otherwise than the present one.
struct Renamed {
    former: &'static str,
    present: &'static str,
    /// The last form with the former name.
    former_to: i64,
    /// A value within the rule of each name, neither that of the sets nor that of the first start.
    others: Vec<String>,
    /// Values that neither name can have: out of its range or of another kind.
    faulty: Vec<String>,
    /// Gives the setting the value it has when it was never kept.
    never_kept: fn(&mut KeptShackSettings),
}

impl Renamed {
    /// Its name in this form, and the one of the other forms.
    fn names(&self, form: i64) -> [&'static str; 2] {
        if form <= self.former_to {
            [self.former, self.present]
        } else {
            [self.present, self.former]
        }
    }

    /// The other values and each faulty one.
    fn any_value(&self) -> impl Iterator<Item = &String> {
        self.others.iter().chain(&self.faulty)
    }
}

/// The two kept AudioDrives and the station location.
fn renamed_settings() -> [Renamed; 3] {
    let (lowest, above) = (audio_drive::LEVEL_MIN_DB, audio_drive::LEVEL_MAX_DB + 1);
    let list = |drive_db: &str| format!(r#"[{{"band":"40m","drive_db":{drive_db}}}]"#);
    [
        Renamed {
            former: "kept_tx_levels",
            present: "kept_audio_drives",
            former_to: 3,
            others: vec![list(&lowest.to_string())],
            faulty: vec![list(&above.to_string()), list("\"-3\""), "null".into()],
            never_kept: |shack| shack.kept_audio_drives = Vec::new(),
        },
        Renamed {
            former: "kept_common_tx_level",
            present: "kept_common_audio_drive",
            former_to: 3,
            others: vec![lowest.to_string()],
            faulty: vec![above.to_string(), "\"-12\"".into(), "null".into()],
            never_kept: |shack| {
                shack.kept_common_audio_drive = ShackSettings::KEPT_COMMON_AUDIO_DRIVE
            },
        },
        Renamed {
            former: "lotw_station_location",
            present: "lotw_station_locations",
            former_to: 2,
            others: vec![
                quoted("Club"),
                r#"[{"callsign":"Q9CLUB/P","name":"Club"}]"#.into(),
            ],
            faulty: vec!["7".into(), "null".into()],
            never_kept: |shack| shack.lotw_station_locations = Vec::new(),
        },
    ]
}

/// A set of this form whose file of shackSettings has its members so changed.
fn with_members(form: i64, change: impl FnOnce(&mut BTreeMap<String, Json>)) -> Set {
    let set = Set::of_form(form);
    let mut json = Json::read(&set.text(SHACK_SETTINGS));
    change(json.members());
    fs::write(set.path(SHACK_SETTINGS), json.write()).unwrap();
    set
}

/// The next change of shackSettings writes the renamed settings in use, and no former name.
#[track_caller]
fn assert_written_under_the_present_names(set: &Set, bench: &mut Bench, row: &str) {
    assert_taken(&set.change(bench, SHACK_SETTINGS, 4));
    let mut written = read_json(&set.settings, SHACK_SETTINGS);
    for setting in renamed_settings() {
        let members = written.members();
        assert!(members.contains_key(setting.present), "{row}");
        assert!(!members.contains_key(setting.former), "{row}");
    }
    let (next, now) = (set.start().values(), bench.values());
    assert_eq!(kept_from(&next), kept_from(&now), "{row}: the next start");
}

/// In a file of this form the name of the other forms counts for nothing beside its own.
#[track_caller]
fn assert_passed_over_beside_its_own(form: i64) {
    for setting in renamed_settings() {
        let [_, strange] = setting.names(form);
        for value in setting.any_value() {
            let row = format!("form {form}, {strange}: {value}");
            println!("{row}");
            let set = with_members(form, |members| {
                let before = members.insert(strange.into(), Json::read(value));
                assert_eq!(before, None, "{row}");
            });
            let mut bench = set.start();
            set.assert_taken_whole(&bench);
            assert_written_under_the_present_names(&set, &mut bench, &row);
        }
    }
}

/// In a file of this form the setting without its own name counts as never kept, by itself,
/// whether the file has the name of the other forms or neither.
#[track_caller]
fn assert_never_kept_without_its_own(form: i64) {
    for setting in renamed_settings() {
        let [own, strange] = setting.names(form);
        let mut expected = lacks_of(form).shack_settings(0);
        // contestKeys is no value of settingsPort.
        expected.contest_keys = Vec::new();
        (setting.never_kept)(&mut expected);
        for value in [None].into_iter().chain(setting.any_value().map(Some)) {
            let row = format!("form {form} without {own}, {strange}: {value:?}");
            println!("{row}");
            let set = with_members(form, |members| {
                members.remove(own).expect("its own name");
                if let Some(value) = value {
                    members.insert(strange.into(), Json::read(value));
                }
            });
            let mut bench = set.start();
            let v = bench.values();
            assert_eq!(v.unusable_saved, vec![], "{row}");
            assert_eq!(kept_from(&v), expected, "{row}");
            assert_written_under_the_present_names(&set, &mut bench, &row);
        }
    }
}

// An obsolete spelling must not override a valid setting in a current file.
// Proves: TC-022-014
#[test]
fn former_name_beside_the_present_one_in_the_present_form_is_passed_over_whatever_its_value() {
    assert_passed_over_beside_its_own(FORM_NUMBER);
}

// An obsolete field alone must not inject a value into the current setup.
// Proves: TC-022-014
#[test]
fn setting_under_its_former_name_alone_in_the_present_form_counts_as_never_kept() {
    assert_never_kept_without_its_own(FORM_NUMBER);
}

// A field from a different version must not override the saved value during upgrade.
// Proves: TC-022-014
#[test]
fn name_of_another_form_beside_its_own_in_an_earlier_form_is_passed_over_whatever_its_value() {
    // Forms 2 and 4 straddle both renames.
    for form in [2, 4] {
        assert_passed_over_beside_its_own(form);
    }
}

// A missing field in an older setup must not pick up a value from another format.
// Proves: TC-022-014
#[test]
fn setting_without_the_name_of_its_earlier_form_alone_counts_as_never_kept() {
    // Check both sides of the location and drive renames.
    for form in [2, 4] {
        assert_never_kept_without_its_own(form);
    }
}

// A malformed value under the correct name must stop a damaged setup taking effect.
// Proves: TC-022-014
#[test]
fn faulty_setting_under_the_name_of_its_form_makes_the_shack_settings_unusable() {
    for form in [2, 3, 4, FORM_NUMBER] {
        for setting in renamed_settings() {
            let [own, _] = setting.names(form);
            for value in &setting.faulty {
                let row = format!("form {form}, {own}: {value}");
                let set = with_members(form, |members| {
                    let before = members.insert(own.into(), Json::read(value));
                    assert!(before.is_some(), "{row}");
                });
                let mut bench = set.start();
                let v = bench.values();
                assert_eq!(v.unusable_saved, [SavedPart::ShackSettings], "{row}");
                assert_eq!(v.callsign, ShackSettings::CALLSIGN, "{row}");
                assert_changed_without_a_copy(&set, &mut bench, SHACK_SETTINGS, &row);
            }
        }
    }
}

// An upgrade must respect either way the operator switched off PSK spots.
// Proves: TC-022-014
#[test]
fn spots_are_on_only_where_both_former_switches_were_and_the_second_goes_with_the_next_change() {
    for form in EARLIER_FORMS.into_iter().chain([FORM_NUMBER]) {
        for (read, used) in [(false, false), (false, true), (true, false), (true, true)] {
            let row = format!("form {form}, psk_spots_read {read}, psk_spots_used {used}");
            println!("{row}");
            let is_on = read && used;
            let set = with_members(form, |members| {
                for (member, value) in [("psk_spots_read", read), ("psk_spots_used", used)] {
                    let before = members.insert(member.into(), Json::Bool(value));
                    assert!(before.is_some(), "inconclusive: {row}: no {member}");
                }
            });
            let files = set.files();
            let mut bench = set.start();
            let v = bench.values();
            assert_eq!(v.unusable_saved, vec![], "{row}");
            assert_eq!(v.psk_spots_read, is_on, "{row}: the one switch");
            let mut expected = lacks_of(form).shack_settings(0);
            expected.psk_spots_read = is_on;
            // contestKeys is no value of settingsPort; the file written below shows them.
            expected.contest_keys = Vec::new();
            assert_eq!(
                kept_from(&v),
                expected,
                "{row}: every other setting as saved"
            );
            assert_eq!(set.files(), files, "{row}: reading writes nothing");

            assert_taken(&bench.save(vec![SettingChange::EnableAp(false)]));
            let [(file, mut expected), ..] = lacks_of(form).json_files(0);
            assert_eq!(file, SHACK_SETTINGS);
            *expected.at(&["psk_spots_read"]) = Json::Bool(is_on);
            *expected.at(&["enable_ap"]) = Json::Bool(false);
            *expected.at(&["revision"]) = Json::Number("42".into());
            let written = read_json(&set.settings, SHACK_SETTINGS);
            assert_eq!(
                written, expected,
                "{row}: written without the former members"
            );
            let next = set.start().values();
            assert_eq!(next.psk_spots_read, is_on, "{row}: after the next start");
        }
    }
}

/// Values of a member highlights: a list within the rule of an operating strategy and one within
/// that of a contest, neither the shipped one, then an empty list and values of another kind.
fn any_highlights() -> [String; 5] {
    [
        highlights(&HIGHLIGHT_CLASSES[..15], 3).0,
        highlights(&HIGHLIGHT_CLASSES, 3).0,
        "[]".into(),
        "7".into(),
        "null".into(),
    ]
}

// An unrelated field in an early file must not change the operator's highlighting.
// Proves: TC-022-014
#[test]
fn highlights_in_a_form_without_them_are_passed_over_whatever_their_value_and_gone_when_next_written(
) {
    // Each pre-highlight form gets an unexpected member, including valid strategy
    // and contest lists at the boundary where the field acquires meaning.
    for (form, value) in [4, 4, 3, 2, 1].into_iter().zip(any_highlights()) {
        println!("form {form}, highlights: {value}");
        let added = Json::Object([("highlights".to_string(), Json::read(&value))].into());
        let set = Set::of_form(form);
        for file in JSON_FILES {
            let mut json = Json::read(&set.text(file));
            add_to_every_object(&mut json, &added);
            fs::write(set.path(file), json.write()).unwrap();
        }
        let files = set.files();
        let bench = set.start();
        set.assert_taken_whole(&bench);
        assert_eq!(set.files(), files, "reading writes nothing");
        // Each file then holds the shipped ones of each object's kind, contestKeys too, which
        // are no value of settingsPort, and no other member highlights.
        change_every_part(bench, &set.settings, 0, lacks_of(form));
    }
}

/// The form-5 fixtures still hold the entire strategy in each StationRecord.
const LAST_FORM_WITH_COPIES: i64 = 5;
/// The member that holds it, in the place of STRATEGY_NAME.
const STRATEGY_COPY: &str = "selected_strategy";

/// The member of a StationRecord that holds its strategy or the name of it in this form, and the
/// one of the other forms.
fn strategy_members(form: i64) -> [&'static str; 2] {
    if form <= LAST_FORM_WITH_COPIES {
        [STRATEGY_COPY, STRATEGY_NAME]
    } else {
        [STRATEGY_NAME, STRATEGY_COPY]
    }
}

/// A set of this form whose first StationRecord has its members so changed.
fn with_first_record(form: i64, change: impl FnOnce(&mut Json)) -> Set {
    with_members(form, |members| {
        let Some(Json::Array(records)) = members.get_mut("station_records") else {
            panic!("an array")
        };
        change(&mut records[0]);
    })
}

/// A set of this form whose first StationRecord has this value where its form keeps the name of
/// the operating strategy.
fn with_name(form: i64, name: Json) -> Set {
    with_first_record(form, |record| {
        let path: &[&str] = match form <= LAST_FORM_WITH_COPIES {
            true => &[STRATEGY_COPY, "name"],
            false => &[STRATEGY_NAME],
        };
        *record.at(path) = name;
    })
}

/// A start over the set takes this strategy name in the first StationRecord and every other value
/// as kept, and the next change writes the name and no strategy.
#[track_caller]
fn assert_taken_with_the_name(set: &Set, name: &str, row: &str) {
    println!("{row}");
    let mut bench = set.start();
    let mut v = bench.values();
    assert_eq!(v.unusable_saved, vec![], "{row}");
    let first = &mut v.station_records[0].selected_strategy_name;
    let taken = std::mem::replace(first, SELECTED.into());
    assert_eq!(taken, name, "{row}");
    assert_files_taken(&v, 0, lacks_of(set.form));

    assert_taken(&set.change(&mut bench, SHACK_SETTINGS, 4));
    let mut written = read_json(&set.settings, SHACK_SETTINGS);
    let Json::Array(records) = written.at(&["station_records"]) else {
        panic!("an array")
    };
    let record = records[0].members();
    assert_eq!(record.get(STRATEGY_NAME), Some(&Json::text(name)), "{row}");
    assert!(!record.contains_key(STRATEGY_COPY), "{row}");
}

// Invalid stale strategy details must not cost an OwnStation its selection or other settings.
// Proves: TC-022-014
#[test]
fn kept_strategy_outside_its_rules_gives_the_record_its_name_and_every_other_value_stays() {
    for form in FORMS_WITH_COPIES {
        let set = with_first_record(form, |record| {
            let copy = record.at(&[STRATEGY_COPY]);
            // One beyond its range (1 to 99), one of another kind, and one missing.
            *copy.at(&["auto_keys", "cq_calls"]) = Json::Number("100".into());
            *copy.at(&["ranking_keys", "order"]) = Json::Number("7".into());
            let ranking_keys = copy.at(&["ranking_keys"]).members();
            ranking_keys.remove("states").expect("a member");
        });
        assert_taken_with_the_name(&set, SELECTED, &format!("form {form}, outside its rules"));
    }
}

// A saved strategy name alone must be enough to restore the OwnStation's selection.
// Proves: TC-022-014
#[test]
fn kept_strategy_of_its_name_alone_gives_the_record_that_name() {
    for form in FORMS_WITH_COPIES {
        let set = with_first_record(form, |record| {
            let copy = record.at(&[STRATEGY_COPY]).members();
            copy.retain(|member, _| member == "name");
            assert_eq!(copy.len(), 1, "form {form}: the name");
        });
        assert_taken_with_the_name(&set, SELECTED, &format!("form {form}, the name alone"));
    }
}

// An OwnStation with no saved strategy name must have a usable default after upgrade.
// Proves: TC-022-014
#[test]
fn kept_strategy_without_a_name_gives_the_record_that_of_default() {
    let default = builtin_operating_strategies::DEFAULT_NAME;
    for form in FORMS_WITH_COPIES {
        let set = with_first_record(form, |record| {
            let copy = record.at(&[STRATEGY_COPY]).members();
            copy.remove("name").expect("a member");
        });
        assert_taken_with_the_name(&set, default, &format!("form {form}, no name"));
        let set = with_first_record(form, |record| {
            *record.at(&[STRATEGY_COPY]) = Json::Object(BTreeMap::new());
        });
        assert_taken_with_the_name(&set, default, &format!("form {form}, an empty object"));
    }
}

/// In a StationRecord of this form the strategy member of the other forms counts for nothing:
/// beside its own the record has its own name, and without its own that of Default, whether the
/// other one is there or not.
#[track_caller]
fn assert_other_strategy_member_passed_over(form: i64) {
    let [own, strange] = strategy_members(form);
    let default = builtin_operating_strategies::DEFAULT_NAME;
    for value in [r#""Other""#, r#"{"name":"Other"}"#, "7", "null"] {
        for (keeps_own, name) in [(true, SELECTED), (false, default)] {
            let set = with_first_record(form, |record| {
                let members = record.members();
                let before = members.insert(strange.into(), Json::read(value));
                assert_eq!(before, None, "form {form}");
                if !keeps_own {
                    members.remove(own).expect("its own member");
                }
            });
            let row = format!("form {form}, {strange}: {value}, its own: {keeps_own}");
            assert_taken_with_the_name(&set, name, &row);
        }
    }
    let set = with_first_record(form, |record| {
        record.members().remove(own).expect("its own member");
    });
    assert_taken_with_the_name(&set, default, &format!("form {form} without {own}"));
}

// An obsolete strategy object must not change a current OwnStation's selection.
// Proves: TC-022-014
#[test]
fn whole_strategy_in_a_record_of_the_present_form_is_passed_over_whatever_its_value() {
    assert_other_strategy_member_passed_over(FORM_NUMBER);
}

// An OwnStation of an older version must take its strategy from the field that version saved.
// Proves: TC-022-014
#[test]
fn strategy_name_beside_or_without_the_whole_one_in_an_earlier_form_is_passed_over() {
    for form in [1, LAST_FORM_WITH_COPIES] {
        assert_other_strategy_member_passed_over(form);
    }
}

// An unusual name of an operating strategy must survive so the OwnStation can resolve it.
// Proves: TC-022-014
#[test]
fn strategy_name_outside_the_rule_of_a_strategys_name_is_taken_as_it_is() {
    let long = "x".repeat(strategy_limits::NAME_MAX + 1);
    for form in EARLIER_FORMS.into_iter().chain([FORM_NUMBER]) {
        for name in ["", &long, " Zürich\n"] {
            let set = with_name(form, Json::text(name));
            assert_taken_with_the_name(&set, name, &format!("form {form}, name {name:?}"));
        }
    }
}

// A strategy of the wrong type must not silently change an OwnStation's selection.
// Proves: TC-022-014
#[test]
fn strategy_or_its_name_of_another_kind_makes_the_shack_settings_unusable() {
    let refused = |set: Set, row: &str| {
        println!("{row}");
        let mut bench = set.start();
        let v = bench.values();
        assert_eq!(v.unusable_saved, [SavedPart::ShackSettings], "{row}");
        assert_changed_without_a_copy(&set, &mut bench, SHACK_SETTINGS, row);
    };
    for form in [1, LAST_FORM_WITH_COPIES] {
        for value in [r#""Selected""#, "7", "null", "[]"] {
            let set = with_first_record(form, |record| {
                *record.at(&[STRATEGY_COPY]) = Json::read(value);
            });
            refused(set, &format!("form {form}, {STRATEGY_COPY}: {value}"));
        }
    }
    for form in [1, LAST_FORM_WITH_COPIES, FORM_NUMBER] {
        for value in [r#"{"name":"Selected"}"#, "7", "null", "[]"] {
            let set = with_name(form, Json::read(value));
            refused(set, &format!("form {form}, the name: {value}"));
        }
    }
}

// Duplicate strategy fields must not let an ambiguous StationRecord take effect.
// Proves: TC-022-014
#[test]
fn member_twice_in_or_beside_the_strategy_of_a_record_makes_the_shack_settings_unusable() {
    let twice_in = |form: i64, once: &str, twice: &str| {
        let row = format!("form {form}: {twice}");
        println!("{row}");
        let set = Set::of_form(form);
        let text = set.text(SHACK_SETTINGS);
        assert!(text.contains(once), "inconclusive: {row}");
        fs::write(set.path(SHACK_SETTINGS), text.replacen(once, twice, 1)).unwrap();
        let mut bench = set.start();
        let v = bench.values();
        assert_eq!(v.unusable_saved, [SavedPart::ShackSettings], "{row}");
        assert_changed_without_a_copy(&set, &mut bench, SHACK_SETTINGS, &row);
    };
    for form in FORMS_WITH_COPIES {
        for (once, twice) in [
            (
                r#""selected_strategy":{"#,
                r#""selected_strategy":{},"selected_strategy":{"#,
            ),
            (
                r#""selected_strategy":{"#,
                r#""selected_strategy":{"name":"Selected","#,
            ),
            // No other object of the file has seven calls.
            (r#""cq_calls":7"#, r#""cq_calls":7,"cq_calls":7"#),
        ] {
            twice_in(form, once, twice);
        }
    }
    let once = r#""selected_strategy_name":"Selected""#;
    twice_in(FORM_NUMBER, once, &format!("{once},{once}"));
    let passed_over = r#""selected_strategy":{"name":"Selected","name":"Selected"}"#;
    twice_in(FORM_NUMBER, once, &format!("{once},{passed_over}"));
}

/// The country file of the sets, with the line ends git's whitespace check takes.
fn country_text() -> String {
    CTY_TEXT.replace("HB9BLA", "Q1ABC").replace("\r\n", "\n")
}

/// Keeps the values of the sets by the product's own FileStorage, in the place of a run's files.
fn keep_the_values(set: &Set) {
    let named = |direction, id: &str, name: &str| NamedAudioEndpoint {
        direction,
        id: id.into(),
        name: name.into(),
    };
    let parts = vec![
        KeptPart::ShackSettings(Box::new(shack_settings(0).1)),
        KeptPart::OperatingStrategies {
            strategies: strategies().1,
            strategies_revision: 6,
        },
        KeptPart::MostWantedList(most_wanted_list()),
        KeptPart::ContestFile(contests().1),
        KeptPart::CountryFile(country_text()),
        KeptPart::AudioLastNames(vec![
            named(AudioDirection::Input, "in-1", "Mic \"A\""),
            named(AudioDirection::Output, "out-1", "Lautsprecher für CW"),
        ]),
    ];
    let (ends, ended) = channel();
    let mut storage = FileStorage::new(set.data.clone(), ends);
    let step = KeepStep::SettingsDirectory {
        directory: Some(text_of(&set.settings)),
        parts,
        current_directory: None,
        set_aside: vec![],
        current_parts: vec![],
    };
    storage.keep(KeepingId(1), step);
    // A protection against hanging.
    let end = ended.recv_timeout(std::time::Duration::from_secs(60));
    assert_eq!(end, Ok((KeepingId(1), KeepOutcome::Kept)));
}

// A change to the saved bytes must be detected before an incompatible format ships.
// Proves: TC-022-014
#[test]
fn newest_set_written_again_is_the_same_byte_for_byte() {
    let set = Set::empty(FORM_NUMBER);
    keep_the_values(&set);
    for file in JSON_FILES.into_iter().chain([COUNTRY_FILE]) {
        let written = set.text(file);
        let written = written.replace(&quoted(&text_of(&set.settings)), &quoted(NAMED_IN_THE_SETS));
        let mut expected = frozen(FORM_NUMBER, file);
        for (member, _) in FORMER_MEMBERS.into_iter().chain(BAND_LISTS) {
            expected = expected.replace(member, "");
        }
        assert!(
            written == expected,
            "{file} has another form: it needs a new form number and a new set in forms/"
        );
    }
}
