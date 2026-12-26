//! TC-022-013 'The ContestFile replaced or refused, and the shipped one in use again',
//! verifying CL-005-18.
//!
//! Base run: the operator puts a ContestFile in place of the one in use (ReplaceContestFile).

mod common;

use common::*;
use wsjt_rust_settings::*;

/// The ContestFile the dataDirectory holds.
fn kept_file(bench: &Bench) -> KeptRead {
    bench.storage.borrow().get(None, KeptPartKind::ContestFile)
}

fn file() -> Vec<Contest> {
    vec![
        own_contest("alpha_test", "Alpha Test"),
        own_contest("bravo_test", "Bravo Test"),
        own_contest("charlie_test", "Charlie Test"),
    ]
}

/// Auto switched on or off at the shack's one station.
fn set_auto(bench: &mut Bench, on: bool) {
    bench.shack(ShackAttribute::AutoOnAtStations, |s| {
        s.auto_on_at_stations = vec![on]
    });
}

// Proves: TC-022-013-P
#[test]
fn replaced_file_is_kept_answered_and_in_use_in_its_order() {
    let mut bench = Bench::new();
    let request = SettingsRequest::ReplaceContestFile(ReplaceContestFile { contests: file() });
    bench.send(op(), request.clone());
    assert_eq!(bench.answer_count(), 0, "answered only once kept");
    bench.finish_keepings();
    assert_taken(&bench.answer_since(0, op(), &request));
    assert_eq!(bench.values().contests, file());
    assert_eq!(bench.restart().values().contests, file());
}

// Factor: request=useShipped
// Proves: TC-022-013-P
#[test]
fn shipped_contests_are_in_use_again_and_the_operators_file_is_taken_away() {
    let mut bench = Bench::new();
    assert_taken(&bench.replace_contests(file()));
    assert_eq!(
        kept_file(&bench),
        KeptRead::Read(KeptPart::ContestFile(file()))
    );
    let request = SettingsRequest::UseShippedContests(UseShippedContests);
    let before = bench.answer_count();
    bench.send(op(), request.clone());
    assert_eq!(
        bench.answer_count(),
        before,
        "answered only once taken away"
    );
    assert_eq!(bench.pending_keepings(), 1, "in one step");
    bench.finish_keepings();
    assert_taken(&bench.answer_since(before, op(), &request));
    assert_eq!(kept_file(&bench), KeptRead::Absent);
    assert!(
        bench.storage.borrow().set_aside.is_empty(),
        "a file that could be used is not kept aside"
    );
    assert_eq!(bench.values().contests, contest_table());
    assert_eq!(bench.restart().values().contests, contest_table());
}

// Factor: request=useShipped
// Proves: TC-022-013-E
#[test]
fn shipped_contests_asked_with_no_file_kept_are_taken() {
    let mut bench = Bench::new();
    assert_taken(&bench.use_shipped());
    assert_eq!(bench.values().contests, contest_table());
    assert_eq!(kept_file(&bench), KeptRead::Absent);
}

/// The two ways a kept ContestFile cannot be used: not read, and a value outside its rule.
fn unusable_files() -> [KeptRead; 2] {
    let mut broken = file();
    broken[1].bands = vec![];
    [
        KeptRead::Unreadable,
        KeptRead::Read(KeptPart::ContestFile(broken)),
    ]
}

/// A start of the shack over this kept ContestFile, which cannot be used.
fn start_with_unusable(file: &KeptRead) -> Bench {
    let first = Bench::new();
    first
        .storage
        .borrow_mut()
        .put_read(None, KeptPartKind::ContestFile, file.clone());
    let bench = first.restart();
    assert_eq!(bench.values().unusable_saved, vec![SavedPart::ContestFile]);
    bench
}

// Factor: request=useShipped
// Proves: TC-022-013-E
#[test]
fn kept_file_that_could_not_be_used_is_kept_aside_and_the_next_start_names_nothing() {
    for file in unusable_files() {
        let mut bench = start_with_unusable(&file);
        assert_taken(&bench.use_shipped());
        assert_eq!(kept_file(&bench), KeptRead::Absent, "nothing in its place");
        assert_eq!(
            bench.storage.borrow().set_aside,
            vec![(None, KeptPartKind::ContestFile, file)],
            "kept aside, never deleted"
        );
        let next = bench.restart().values();
        assert_eq!(next.unusable_saved, vec![]);
        assert_eq!(next.contests, contest_table());
    }
}

// Factor: request=useShipped
// Proves: TC-022-013-N
#[test]
fn return_whose_keeping_aside_fails_fails_and_leaves_the_file_as_it_is() {
    let file = KeptRead::Unreadable;
    let mut bench = start_with_unusable(&file);
    bench.fail_keepings();
    let f = failed(&bench.use_shipped());
    assert_eq!(f.reason, SettingsFailure::StorageUnavailable);
    assert_eq!(kept_file(&bench), file);
    assert!(bench.storage.borrow().set_aside.is_empty());
}

// Factor: request=useShipped
// Proves: TC-022-013-N
#[test]
fn return_while_a_contest_is_selected_is_refused_with_auto_on_and_off_until_it_has_ended() {
    let mut own = file();
    let shared = contest_table()[0].clone();
    own.push(shared.clone());
    // A contest the shipped file lacks, and one it holds.
    for id in ["alpha_test", shared.id.as_str()] {
        let mut bench = Bench::new();
        assert_taken(&bench.replace_contests(own.clone()));
        assert_taken(&bench.select_contest(Some(id)));
        let (before, steps) = (bench.values(), bench.steps().len());
        for auto_on in [true, false] {
            set_auto(&mut bench, auto_on);
            let r = refused(&bench.use_shipped());
            assert_eq!(
                (r.reason, r.field),
                (SettingsRefusal::ContestInForce, None),
                "{id}, Auto on: {auto_on}"
            );
            assert_eq!(bench.values(), before, "{id}, Auto on: {auto_on}");
            assert_eq!(
                kept_file(&bench),
                KeptRead::Read(KeptPart::ContestFile(own.clone())),
                "{id}, Auto on: {auto_on}"
            );
            assert_eq!(bench.steps().len(), steps, "{id}: nothing kept anew");
        }
        assert_taken(&bench.select_contest(None));
        assert_taken(&bench.use_shipped());
        assert_eq!(bench.values().contests, contest_table(), "{id}");
    }
}

// Proves: TC-022-013-E
#[test]
fn of_two_replacements_the_later_stands() {
    let mut bench = Bench::new();
    assert_taken(&bench.replace_contests(file()));
    let later = vec![own_contest("delta_test", "Delta Test")];
    assert_taken(&bench.replace_contests(later.clone()));
    assert_eq!(bench.values().contests, later);
}

// Factor: request=replace; a contest selected, from the requirement
// Proves: TC-022-013-N
#[test]
fn replacement_while_a_contest_is_selected_is_refused_with_auto_on_and_off() {
    let mut bench = Bench::new();
    assert_taken(&bench.select_contest(Some(&contest_table()[0].id)));
    for auto_on in [true, false] {
        set_auto(&mut bench, auto_on);
        let r = refused(&bench.replace_contests(file()));
        assert_eq!((r.reason, r.field), (SettingsRefusal::ContestInForce, None));
        assert_eq!(bench.values().contests, contest_table());
    }
}

// Proves: TC-022-013-N
#[test]
fn contest_outside_its_rule_or_repeating_an_earlier_one_is_refused_by_its_path() {
    let mut bench = Bench::new();
    let mut bad_id = file();
    bad_id[1].id = "Bravo-Test".into();
    let mut empty_id = file();
    empty_id[0].id = String::new();
    let mut long_id = file();
    long_id[0].id = "a".repeat(strategy_limits::NAME_MAX + 1);
    let mut same_id = file();
    same_id[2].id = "alpha_test".into();
    let mut same_name = file();
    same_name[2].name = "ALPHA test".into();
    let mut builtin_name_case = file();
    builtin_name_case[0].name = builtin_name(4).to_lowercase();
    let rows = [
        (bad_id, "contests[2].id"),
        (empty_id, "contests[1].id"),
        (long_id, "contests[1].id"),
        (same_id, "contests[3].id"),
        (same_name, "contests[3].name"),
        (builtin_name_case, "contests[1].name"),
    ];
    for (contests, field) in rows {
        assert_eq!(
            refusal(&bench.replace_contests(contests)),
            invalid(field),
            "{field}"
        );
        assert_eq!(bench.values().contests, contest_table());
    }
    let mut at_limit = file();
    at_limit[0].id = "a".repeat(strategy_limits::NAME_MAX);
    assert_taken(&bench.replace_contests(at_limit));
}

// Proves: TC-022-013-E
#[test]
fn contest_cq_words_and_bands_take_their_rule_at_each_edge() {
    let mut bench = Bench::new();
    let max = strategy_limits::CQ_DIRECTIVES_MAX;
    let mut too_many = file();
    too_many[1].cq_words = cq_words(max + 1);
    let mut bad_word = file();
    bad_word[0].cq_words = vec!["DX".into(), "ABCDEFGHI".into()];
    assert_eq!(
        refusal(&bench.replace_contests(too_many)),
        invalid("contests[2].cqWords")
    );
    assert_eq!(
        refusal(&bench.replace_contests(bad_word)),
        invalid("contests[1].cqWords[2]")
    );
    let mut word_twice = file();
    word_twice[0].cq_words = vec!["DX".into(), "EU".into(), "DX".into()];
    assert_eq!(
        refusal(&bench.replace_contests(word_twice)),
        invalid("contests[1].cqWords[3]")
    );
    let max_bands = strategy_limits::BANDS_MAX;
    let rows: [(Vec<String>, &str); 4] = [
        (
            vec!["20m".into(), "40m".into(), "20m".into()],
            "contests[2].bands[3]",
        ),
        (vec!["20m".into(), "40M".into()], "contests[2].bands[2]"),
        (vec![], "contests[2].bands"),
        (adif_bands()[..=max_bands].to_vec(), "contests[2].bands"),
    ];
    for (bands, field) in rows {
        let mut contests = file();
        contests[1].bands = bands.clone();
        assert_eq!(
            refusal(&bench.replace_contests(contests)),
            invalid(field),
            "{bands:?}"
        );
    }
    assert_eq!(bench.values().contests, contest_table());
    let mut at_max = file();
    at_max[0].cq_words = cq_words(max);
    at_max[0].bands = adif_bands()[..max_bands].to_vec();
    assert_taken(&bench.replace_contests(at_max.clone()));
    assert_eq!(bench.values().contests, at_max);
}

// Proves: TC-022-013-E
#[test]
fn automation_text_and_notes_take_any_text() {
    let mut bench = Bench::new();
    let mut contests = file();
    contests[0].automation_text = String::new();
    contests[0].notes = vec![];
    contests[1].automation_text = "Fully automatic <QSOs> are\nnot allowed.".into();
    contests[1].notes = vec![String::new(), "Bänder: 20m & 40m".into()];
    assert_taken(&bench.replace_contests(contests.clone()));
    assert_eq!(bench.restart().values().contests, contests);
}

// Proves: TC-022-013-E
#[test]
fn adif_contest_id_is_taken_letter_case_aside_and_kept_as_written() {
    // CQ-WW-CW of ADIF's enumeration, a contest the shack does not ship.
    let lower_case = "cq-ww-cw";
    assert!(contest_table().iter().all(|c| !c
        .adif_contest_id
        .as_deref()
        .is_some_and(|id| id.eq_ignore_ascii_case(lower_case))));
    let mut bench = Bench::new();
    let mut contests = file();
    contests[0].adif_contest_id = Some(lower_case.into());
    contests[1].adif_contest_id = None;
    assert_taken(&bench.replace_contests(contests.clone()));
    assert_eq!(
        bench.restart().values().contests,
        contests,
        "kept as the file writes it"
    );
    for outside in ["NO-SUCH-CONTEST-ID", ""] {
        let mut unknown = file();
        unknown[2].adif_contest_id = Some(outside.into());
        assert_eq!(
            refusal(&bench.replace_contests(unknown)),
            invalid("contests[3].adifContestId"),
            "{outside:?}"
        );
    }
}

// Proves: TC-022-013-E
#[test]
fn first_contest_outside_its_rule_decides() {
    let mut bench = Bench::new();
    let mut two_bad = file();
    two_bad[1].id = "Bravo-Test".into();
    two_bad[2].id = "Charlie-Test".into();
    assert_eq!(
        refusal(&bench.replace_contests(two_bad)),
        invalid("contests[2].id")
    );
}

// Proves: TC-022-013-E
#[test]
fn values_of_one_contest_are_checked_in_the_order_of_its_features() {
    let mut bench = Bench::new();
    let mut contests = file();
    contests[2].bands = vec!["no band".into()];
    contests[2].cq_words = vec!["no word".into()];
    assert_eq!(
        refusal(&bench.replace_contests(contests.clone())),
        invalid("contests[3].cqWords[1]")
    );
    contests[2].cq_words = vec![];
    contests[2].name = contests[0].name.clone();
    assert_eq!(
        refusal(&bench.replace_contests(contests.clone())),
        invalid("contests[3].name"),
        "a repeated name stands at the place of name, before bands"
    );
    contests[2].id = contests[0].id.clone();
    assert_eq!(
        refusal(&bench.replace_contests(contests)),
        invalid("contests[3].id")
    );
}

// Proves: TC-022-013-N
#[test]
fn list_a_contest_must_leave_empty_is_refused_by_the_lists_path() {
    let mut bench = Bench::new();
    let mut ordered = file();
    ordered[1].ranking_keys.order = vec![QSOValueCriterion::Snr];
    let mut continents = file();
    continents[1].ranking_keys.region_continents = vec![Continent::Eu];
    let rows = [
        (ordered, "contests[2].rankingKeys.order"),
        (continents, "contests[2].rankingKeys.regionContinents"),
    ];
    for (contests, field) in rows {
        assert_eq!(refusal(&bench.replace_contests(contests)), invalid(field));
    }
    assert_eq!(bench.values().contests, contest_table());
}

// Factor: contestHighlights=classLacking
// Proves: TC-022-013-N
#[test]
fn contest_whose_highlights_lack_new_multiplier_is_refused_by_the_lists_path() {
    let mut bench = Bench::new();
    let mut contests = file();
    contests[1]
        .highlights
        .retain(|e| e.highlight_class != HighlightClass::NewMultiplier);
    assert_eq!(contests[1].highlights.len(), 15);
    assert_eq!(
        refusal(&bench.replace_contests(contests)),
        invalid("contests[2].highlights")
    );
    assert_eq!(bench.values().contests, contest_table());
}

// Proves: TC-022-013-E
#[test]
fn contest_in_force_comes_before_an_invalid_contest() {
    let mut bench = Bench::new();
    assert_taken(&bench.select_contest(Some(&contest_table()[0].id)));
    let mut bad = file();
    bad[0].id = "Bad-Id".into();
    assert_eq!(
        refused(&bench.replace_contests(bad)).reason,
        SettingsRefusal::ContestInForce
    );
}

// Proves: TC-022-013-N
#[test]
fn replacement_or_return_that_cannot_be_kept_fails_and_changes_nothing() {
    let mut bench = Bench::new();
    bench.fail_keepings();
    let f = failed(&bench.replace_contests(file()));
    assert_eq!(f.reason, SettingsFailure::StorageUnavailable);
    assert_eq!(bench.values().contests, contest_table());
    bench.keep_keepings();
    assert_taken(&bench.replace_contests(file()));
    bench.fail_keepings();
    let f = failed(&bench.use_shipped());
    assert_eq!(f.reason, SettingsFailure::StorageUnavailable);
    assert_eq!(bench.values().contests, file());
    assert_eq!(
        kept_file(&bench),
        KeptRead::Read(KeptPart::ContestFile(file()))
    );
}
