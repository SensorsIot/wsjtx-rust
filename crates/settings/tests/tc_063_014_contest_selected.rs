//! TC-063-014 'The contest of the shack selected, ended and taken up', verifying CL-063-10.
//!
//! Base run: the operator selects a contest of the shipped ContestFile at station A
//! (SelectContest over settingsUI) while none is selected; Auto is off at every station, and the
//! settings can keep the request.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::*;
use wsjt_rust_settings::*;

/// The moment of T0, and of one hour later.
const AT_T0: &str = "2026-12-14T12:00:00Z";
const HOUR_MS: i64 = 3_600_000;
const AT_LATER: &str = "2026-12-14T13:00:00Z";

/// A contest only the operator's file holds.
const OWN: &str = "alpha_test";

fn shipped(i: usize) -> Contest {
    contest_table()[i].clone()
}

/// selectedContest by its id, contestSelectedAt and selectionEnd.
type Selection = (Option<String>, Option<String>, Option<SelectionEnd>);

fn selection(bench: &Bench) -> Selection {
    let v = bench.values();
    let id = v.selected_contest.map(|c| c.id);
    (id, v.contest_selected_at, v.selection_end)
}

fn selected(id: &str, at: &str) -> Selection {
    (Some(id.into()), Some(at.into()), None)
}

const NONE: Selection = (None, None, None);
const LEFT_OUT: Selection = (None, None, Some(SelectionEnd::ContestLeftOut));

/// The contest and the moment the files hold, both absent where none is kept.
fn kept(storage: &Rc<RefCell<StorageState>>) -> (Option<String>, Option<String>) {
    match storage.borrow().get(None, KeptPartKind::ShackSettings) {
        KeptRead::Read(KeptPart::ShackSettings(k)) => {
            (k.selected_contest.clone(), k.contest_selected_at.clone())
        }
        other => panic!("shackSettings: {other:?}"),
    }
}

/// A run with the operator's file in use and its contest OWN selected at T0.
fn own_contest_selected() -> Bench {
    let mut bench = Bench::new();
    assert_taken(&bench.replace_contests(vec![own_contest(OWN, "Alpha Test"), shipped(1)]));
    assert_taken(&bench.select_contest(Some(OWN)));
    bench
}

/// Files that keep this contest selected at T0, with this ContestFile.
fn files_with(id: &str, contest_file: KeptRead) -> Rc<RefCell<StorageState>> {
    let storage = storage_with_shack(|k| {
        k.selected_contest = Some(id.into());
        k.contest_selected_at = Some(AT_T0.into());
    });
    storage
        .borrow_mut()
        .put_read(None, KeptPartKind::ContestFile, contest_file);
    storage
}

fn auto_on(bench: &mut Bench, at_stations: Vec<bool>) {
    bench.shack(ShackAttribute::AutoOnAtStations, |s| {
        s.auto_on_at_stations = at_stations
    });
}

#[track_caller]
fn assert_refused_by_auto(answer: &SettingsAnswer) {
    let r = refused(answer);
    assert_eq!(
        (r.reason, r.what_runs, r.field),
        (SettingsRefusal::InUse, Some(WhatRuns::Auto), None)
    );
}

// Proves: TC-063-014-P
#[test]
fn contest_is_selected_with_its_moment_kept_and_only_then_answered() {
    let mut bench = Bench::new();
    let before = bench.values();
    let contest = shipped(1);
    let request = select_contest(Some(&contest.id));
    let over = SettingsConnection::SettingsUI(StationLetter::A);
    bench.send(over, request.clone());
    assert_eq!(bench.answer_count(), 0, "answered only once kept");
    bench.finish_keepings();
    assert_taken(&bench.answer_since(0, over, &request));

    let mut expected = before;
    expected.selected_contest = Some(contest.clone());
    expected.contest_selected_at = Some(AT_T0.into());
    assert_eq!(
        bench.values(),
        expected,
        "nothing else changes, not revision"
    );
    assert_eq!(kept(&bench.storage), (Some(contest.id), Some(AT_T0.into())));
}

// Proves: TC-063-014-E
#[test]
fn moment_is_the_shack_time_to_the_second() {
    for (ms, at) in [
        (T0 - 1, "2026-12-14T11:59:59Z"),
        (T0, AT_T0),
        (T0 + 999, AT_T0),
        (T0 + 1000, "2026-12-14T12:00:01Z"),
    ] {
        let mut bench = Bench::new();
        bench.set_time(ms);
        let id = shipped(0).id;
        assert_taken(&bench.select_contest(Some(&id)));
        assert_eq!(selection(&bench), selected(&id, at), "{ms}");
    }
}

// Proves: TC-063-014-E
#[test]
fn another_contest_takes_the_place_of_the_selected_one_with_its_own_moment() {
    let mut bench = Bench::new();
    assert_taken(&bench.select_contest(Some(&shipped(0).id)));
    bench.set_time(T0 + HOUR_MS);
    let other = shipped(1).id;
    // From another station: one contest for the whole shack.
    let over = SettingsConnection::SettingsUI(StationLetter::B);
    assert_taken(&bench.ask(over, select_contest(Some(&other))));
    assert_eq!(selection(&bench), selected(&other, AT_LATER));
}

// Proves: TC-063-014-E
#[test]
fn selected_contest_is_as_the_contests_hold_it_now() {
    let mut bench = Bench::new();
    let contest = shipped(1);
    assert_taken(&bench.select_contest(Some(&contest.id)));
    let keys = changed_keys(&contest);
    assert_taken(&bench.update_contest_keys(&contest.id, keys.clone()));
    let v = bench.values();
    assert_eq!(v.selected_contest.as_ref().map(keys_of), Some(keys));
    assert_eq!(v.contest_selected_at.as_deref(), Some(AT_T0));
    assert_taken(&bench.delete_contest_keys(&contest.id));
    assert_eq!(bench.values().selected_contest, Some(contest));
}

// Factor: contestEvent=sameAgain
// Proves: TC-063-014-P
#[test]
fn contest_already_selected_named_again_is_taken_and_its_moment_stays() {
    let mut bench = Bench::new();
    let id = shipped(0).id;
    assert_taken(&bench.select_contest(Some(&id)));
    let before = bench.values();
    bench.set_time(T0 + HOUR_MS);
    assert_taken(&bench.select_contest(Some(&id)));
    assert_eq!(bench.values(), before);
    assert_eq!(selection(&bench.restart()), selected(&id, AT_T0));
}

// Factor: contestEvent=selectedAfterItsEnd
// Proves: TC-063-014-P
#[test]
fn contest_selected_again_after_its_end_has_the_later_moment() {
    let mut bench = Bench::new();
    let id = shipped(0).id;
    assert_taken(&bench.select_contest(Some(&id)));
    assert_taken(&bench.select_contest(None));
    bench.set_time(T0 + HOUR_MS);
    assert_taken(&bench.select_contest(Some(&id)));
    assert_eq!(selection(&bench), selected(&id, AT_LATER));
    assert_eq!(selection(&bench.restart()), selected(&id, AT_LATER));
}

// Factor: contestEvent=ended
// Proves: TC-063-014-P
#[test]
fn selection_ended_by_the_operator_is_kept_as_ended_without_a_selection_end() {
    let mut bench = Bench::new();
    let before = bench.values();
    assert_taken(&bench.select_contest(Some(&shipped(0).id)));
    assert_taken(&bench.select_contest(None));
    assert_eq!(bench.values(), before, "as before the selection");
    assert_eq!(kept(&bench.storage), (None, None));
    assert_eq!(selection(&bench.restart()), NONE);
}

// Factor: contestEvent=ended, none selected
// Proves: TC-063-014-E
#[test]
fn end_asked_while_no_contest_is_selected_is_taken_and_changes_nothing() {
    let mut bench = Bench::new();
    let before = bench.values();
    assert_taken(&bench.select_contest(None));
    assert_eq!(bench.values(), before);
}

// Factor: contestEvent=leftOut
// Proves: TC-063-014-P
#[test]
fn selection_ends_when_the_shipped_file_in_use_again_lacks_the_contest() {
    let mut bench = own_contest_selected();
    assert_taken(&bench.use_shipped());
    assert_eq!(selection(&bench), LEFT_OUT);
    assert_eq!(kept(&bench.storage), (None, None), "kept as one asked for");
    assert_eq!(
        selection(&bench.restart()),
        NONE,
        "selectionEnd is not kept"
    );

    bench.set_time(T0 + HOUR_MS);
    let next = shipped(0).id;
    assert_taken(&bench.select_contest(Some(&next)));
    assert_eq!(
        selection(&bench),
        selected(&next, AT_LATER),
        "selectionEnd is absent from the next selection on"
    );
}

// Factor: contestEvent=leftOut, while Auto is on
// Proves: TC-063-014-E
#[test]
fn contest_left_out_ends_also_while_auto_is_on() {
    let mut bench = own_contest_selected();
    auto_on(&mut bench, vec![true, true]);
    assert_taken(&bench.use_shipped());
    assert_eq!(selection(&bench), LEFT_OUT);
}

// Factor: contestEvent=leftOut, the shipped file holds the contest
// Proves: TC-063-014-E
#[test]
fn contest_the_shipped_file_holds_stays_selected_with_its_moment() {
    let mut bench = own_contest_selected();
    let held = shipped(1).id;
    assert_taken(&bench.select_contest(Some(&held)));
    bench.set_time(T0 + HOUR_MS);
    assert_taken(&bench.use_shipped());
    assert_eq!(selection(&bench), selected(&held, AT_T0));
}

// Factor: contestEvent=leftOut, the UseShippedContests cannot be kept
// Proves: TC-063-014-N
#[test]
fn contest_stays_selected_when_the_return_to_the_shipped_file_fails() {
    let mut bench = own_contest_selected();
    let before = bench.values();
    bench.fail_keepings();
    let f = failed(&bench.use_shipped());
    assert_eq!(f.reason, SettingsFailure::StorageUnavailable);
    assert_eq!(bench.values(), before);
    bench.keep_keepings();
    assert_eq!(selection(&bench.restart()), selected(OWN, AT_T0));
}

// Factor: contestEvent=leftOutAtStart
// Proves: TC-063-014-P
#[test]
fn kept_contest_the_file_in_use_at_the_start_lacks_is_ended_and_its_end_kept() {
    let storage = files_with(OWN, KeptRead::Unreadable);
    let bench = Bench::start(Setup::default(), storage.clone());
    assert_eq!(bench.values().unusable_saved, vec![SavedPart::ContestFile]);
    assert_eq!(bench.values().contests, contest_table());
    assert_eq!(selection(&bench), LEFT_OUT);
    assert_eq!(kept(&storage), (None, None), "kept as one asked for");
    assert_eq!(bench.values().revision, 3, "revision as it was kept");
}

// Factor: contestEvent=leftOutAtStart, no ContestFile kept
// Proves: TC-063-014-E
#[test]
fn kept_contest_no_shipped_contest_has_is_ended_at_a_start_without_a_kept_file() {
    let bench = Bench::start(Setup::default(), files_with(OWN, KeptRead::Absent));
    assert_eq!(selection(&bench), LEFT_OUT);
}

// Factor: contestEvent=leftOutAtStart, the end cannot be kept
// Proves: TC-063-014-E
#[test]
fn end_that_cannot_be_kept_at_the_start_holds_for_the_run() {
    let storage = files_with(OWN, KeptRead::Unreadable);
    storage.borrow_mut().outcome = Some(KeepOutcome::Failed);
    let mut bench = Bench::start(Setup::default(), storage.clone());
    assert_eq!(selection(&bench), LEFT_OUT);
    assert_eq!(
        kept(&storage),
        (Some(OWN.into()), Some(AT_T0.into())),
        "it was not kept"
    );
    // Also while other changes are taken.
    bench.keep_keepings();
    assert_taken(&bench.save(vec![SettingChange::HoldTx(true)]));
    assert_eq!(selection(&bench), LEFT_OUT);
}

// Factor: contestEvent=takenUpAtStart
// Proves: TC-063-014-P
#[test]
fn kept_contest_is_taken_up_at_the_start_with_the_moment_it_had() {
    // A contest of the operator's file, and one of the shipped file.
    let shipped_one = shipped(1).id;
    let mut of_shipped = Bench::new();
    assert_taken(&of_shipped.select_contest(Some(&shipped_one)));
    for (mut bench, id) in [(own_contest_selected(), OWN), (of_shipped, &shipped_one)] {
        bench.set_time(T0 + HOUR_MS);
        let before = bench.values();
        let next = bench.restart().values();
        assert_eq!(next.selected_contest, before.selected_contest, "{id}");
        assert_eq!(next.contest_selected_at.as_deref(), Some(AT_T0), "{id}");
        assert_eq!(next.selection_end, None);
        assert_eq!(next.revision, before.revision);
    }
}

// Factor: contestEvent=takenUpAtStart, the kept file cannot be used and the shipped one holds it
// Proves: TC-063-014-E
#[test]
fn kept_contest_is_taken_up_from_the_shipped_file_when_the_kept_one_cannot_be_used() {
    let id = shipped(1).id;
    let bench = Bench::start(Setup::default(), files_with(&id, KeptRead::Unreadable));
    assert_eq!(bench.values().unusable_saved, vec![SavedPart::ContestFile]);
    assert_eq!(bench.values().selected_contest, Some(shipped(1)));
    assert_eq!(selection(&bench), selected(&id, AT_T0));
}

// Factor: answer=autoAtOtherStation
// Proves: TC-063-014-N
#[test]
fn selection_is_refused_while_auto_is_on_at_any_station() {
    let first = shipped(0).id;
    // The request comes from station A: Auto is on at the other one, then at its own.
    for stations in [vec![false, true], vec![true, false]] {
        for contest in [None, Some(first.as_str())] {
            let mut bench = Bench::new();
            if let Some(id) = contest {
                assert_taken(&bench.select_contest(Some(id)));
            }
            auto_on(&mut bench, stations.clone());
            let before = bench.values();
            // Another contest, the end, and one that no contest of contests has.
            let other = shipped(1).id;
            for asked in [Some(other.as_str()), None, Some("no_such_contest")] {
                assert_refused_by_auto(&bench.select_contest(asked));
                assert_eq!(bench.values(), before, "{asked:?} at {stations:?}");
            }
            auto_on(&mut bench, vec![false, false]);
            assert_taken(&bench.select_contest(Some(&other)));
        }
    }
}

// Factor: answer=autoAtOtherStation, what else runs
// Proves: TC-063-014-E
#[test]
fn contest_is_selected_while_a_qso_a_transmission_and_a_tune_run() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::QsoActiveAtStations, |s| {
        s.qso_active_at_stations = vec![true]
    });
    bench.shack(ShackAttribute::OnAirAtStations, |s| {
        s.on_air_at_stations = vec![true]
    });
    bench.shack(ShackAttribute::TuneOnAtStations, |s| {
        s.tune_on_at_stations = vec![true]
    });
    assert_taken(&bench.select_contest(Some(&shipped(0).id)));
}

// Factor: answer=unknownId
// Proves: TC-063-014-N
#[test]
fn id_that_no_contest_of_the_file_in_use_has_is_refused() {
    let mut bench = own_contest_selected();
    let before = bench.values();
    // The shipped file holds it, the operator's file in use does not.
    let not_in_use = shipped(0).id;
    for id in [not_in_use.as_str(), "no_such_contest", ""] {
        assert_eq!(
            refusal(&bench.select_contest(Some(id))),
            (SettingsRefusal::EntryUnknown, None),
            "{id:?}"
        );
        assert_eq!(bench.values(), before);
    }
}

// Factor: answer=notKept
// Proves: TC-063-014-N
#[test]
fn contest_selection_that_cannot_be_kept_fails_and_changes_nothing() {
    let mut bench = Bench::new();
    let first = shipped(0).id;
    let other = shipped(1).id;
    for (held, asked) in [
        (None, Some(first.as_str())),
        (Some(first.as_str()), Some(other.as_str())),
        (Some(first.as_str()), None),
    ] {
        bench.keep_keepings();
        assert_taken(&bench.select_contest(held));
        let before = bench.values();
        bench.fail_keepings();
        let f = failed(&bench.select_contest(asked));
        assert_eq!(f.reason, SettingsFailure::StorageUnavailable, "{asked:?}");
        assert_eq!(bench.values(), before, "{held:?} to {asked:?}");
        bench.keep_keepings();
        assert_eq!(selection(&bench.restart()), selection(&bench));
    }
}

// Factor: answer=notKept, an unknown contestId
// Proves: TC-063-014-E
#[test]
fn unknown_id_comes_before_what_cannot_be_kept() {
    let mut bench = Bench::new();
    bench.fail_keepings();
    assert_eq!(
        refusal(&bench.select_contest(Some("no_such_contest"))).0,
        SettingsRefusal::EntryUnknown
    );
}
