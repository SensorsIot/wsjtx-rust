//! TC-098-021 'The contests of the ContestFile in use', verifying CL-098-02.
//!
//! Base run: the shipped ContestFile is in use and stays so.

mod common;

use common::*;
use wsjt_rust_settings::*;

// Proves: TC-098-021-P
#[test]
fn shipped_contest_file_is_in_use_with_its_shipped_keys_in_its_order() {
    let bench = Bench::new();
    let contests = bench.values().contests;
    assert_eq!(contests, contest_table());
    assert!(!contests.is_empty());
    assert_eq!(bench.restart().values().contests, contest_table());
}

// Factor: fileInUse=operatorsFile
// Proves: TC-098-021-P
#[test]
fn operators_file_is_in_use_in_its_order_with_the_keys_kept_for_its_ids() {
    let mut bench = Bench::new();
    let shipped = contest_table()[0].clone();
    let keys = changed_keys(&shipped);
    assert_taken(&bench.update_contest_keys(&shipped.id, keys.clone()));
    let b = own_contest("zz_contest", "Zulu Contest");
    let mut a = shipped.clone();
    a.name = "Same id, his own".into();
    assert_taken(&bench.replace_contests(vec![b.clone(), a.clone()]));
    let v = bench.values();
    let mut expected_a = a.clone();
    expected_a.ranking_keys = keys.ranking_keys.clone();
    expected_a.auto_keys = keys.auto_keys;
    expected_a.operator_alert_sound = keys.operator_alert_sound;
    expected_a.highlights = keys.highlights;
    assert_eq!(v.contests, vec![b.clone(), expected_a.clone()]);
    assert_eq!(bench.restart().values().contests, vec![b, expected_a]);
}

// Factor: fileInUse=operatorsFile
// Proves: TC-098-021-E
#[test]
fn operators_file_equal_to_the_shipped_one_stays_his_after_a_restart() {
    let his = KeptRead::Read(KeptPart::ContestFile(contest_table()));
    let kept_in = |bench: &Bench, directory: Option<&str>| {
        bench
            .storage
            .borrow()
            .get(directory, KeptPartKind::ContestFile)
    };
    let mut bench = Bench::new();
    assert_taken(&bench.replace_contests(contest_table()));
    assert_eq!(kept_in(&bench, None), his);
    let mut next = bench.restart();
    assert_eq!(next.values().contests, contest_table());
    assert_eq!(kept_in(&next, None), his);
    // His file is the one in use, so a new settingsDirectory gets it ('CL-005-02').
    let there = Some("D:/shack");
    assert_taken(&next.save(vec![SettingChange::SettingsDirectory(
        there.map(String::from),
    )]));
    assert_eq!(kept_in(&next, there), his);
    // A return to the shipped file takes it away ('CL-005-18').
    let mut last = next.restart();
    assert_taken(&last.use_shipped());
    assert_eq!(kept_in(&last, there), KeptRead::Absent);
}

// Factor: fileChange=leavesOutContestWithChangedKeys
// Proves: TC-098-021-E
#[test]
fn keys_of_a_contest_left_out_are_kept_and_its_own_again_once_it_is_back() {
    let mut bench = Bench::new();
    let contest = contest_table()[1].clone();
    let keys = changed_keys(&contest);
    assert_taken(&bench.update_contest_keys(&contest.id, keys.clone()));
    let others: Vec<Contest> = contest_table()
        .into_iter()
        .filter(|c| c.id != contest.id)
        .collect();
    assert_taken(&bench.replace_contests(others));
    assert!(contest_in(&bench.values().contests, &contest.id).is_none());
    // Kept also across a halt.
    let mut bench = bench.restart();
    assert_taken(&bench.use_shipped());
    let back = bench.values();
    assert_eq!(
        keys_of(contest_in(&back.contests, &contest.id).unwrap()),
        keys
    );
}

// Proves: TC-098-021-E
#[test]
fn shipped_file_returns_while_a_contest_is_selected() {
    let mut bench = Bench::new();
    assert_taken(&bench.replace_contests(vec![own_contest("zz_contest", "Zulu Contest")]));
    assert_taken(&bench.select_contest(Some("zz_contest")));
    assert_taken(&bench.use_shipped());
    let v = bench.values();
    assert_eq!(v.contests, contest_table());
    assert_eq!(v.selected_contest, None, "the shipped file lacks it");
    assert_eq!(v.selection_end, Some(SelectionEnd::ContestLeftOut));
}

// Proves: TC-098-021-N
#[test]
fn saved_contest_file_that_cannot_be_used_leaves_the_shipped_one_in_use() {
    let mut bench = Bench::new();
    assert_taken(&bench.replace_contests(vec![own_contest("zz_contest", "Zulu Contest")]));
    let mut broken = own_contest("Bad Id", "Broken");
    broken.bands = vec![];
    bench
        .storage
        .borrow_mut()
        .put(None, KeptPart::ContestFile(vec![broken]));
    let next = bench.restart().values();
    assert_eq!(next.contests, contest_table());
    assert!(next.unusable_saved.contains(&SavedPart::ContestFile));
}
