//! TC-022-013 'The ContestFile replaced or refused, and the shipped one in use again',
//! verifying CL-005-18.
//!
//! Base run: the operator puts a ContestFile in place of the one in use (ReplaceContestFile).

mod common;

use common::*;
use wstx_settings::*;

fn file() -> Vec<Contest> {
    vec![
        own_contest("alpha_test", "Alpha Test"),
        own_contest("bravo_test", "Bravo Test"),
        own_contest("charlie_test", "Charlie Test"),
    ]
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
fn shipped_contests_are_in_use_again_and_kept() {
    let mut bench = Bench::new();
    assert_taken(&bench.replace_contests(file()));
    assert_taken(&bench.use_shipped());
    assert_eq!(bench.values().contests, contest_table());
    assert_eq!(bench.restart().values().contests, contest_table());
}

// Factor: request=useShipped while the shipped file is in use
// Proves: TC-022-013-E
#[test]
fn shipped_contests_asked_while_in_use_are_taken() {
    let mut bench = Bench::new();
    assert_taken(&bench.use_shipped());
    assert_eq!(bench.values().contests, contest_table());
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

// Proves: TC-022-013-N
#[test]
fn replacement_while_a_contest_is_selected_is_refused() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::ContestInForce, |s| {
        s.contest_in_force = true
    });
    let r = refused(&bench.replace_contests(file()));
    assert_eq!((r.reason, r.field), (SettingsRefusal::ContestInForce, None));
    assert_eq!(bench.values().contests, contest_table());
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

// Proves: TC-022-013-N
#[test]
fn contest_values_outside_their_rules_are_refused_by_their_path() {
    let mut bench = Bench::new();
    let with = |f: fn(&mut Contest)| {
        let mut contests = file();
        f(&mut contests[1]);
        contests
    };
    let max_words = strategy_limits::CQ_DIRECTIVES_MAX;
    let rows: Vec<(Vec<Contest>, String)> = vec![
        (
            with(|c| c.adif_contest_id = Some("NOT-A-CONTEST".into())),
            "contests[2].adifContestId".into(),
        ),
        (
            with(|c| c.adif_contest_id = Some(String::new())),
            "contests[2].adifContestId".into(),
        ),
        (
            with(|c| c.cq_words = vec!["test".into()]),
            "contests[2].cqWords[1]".into(),
        ),
        (
            with(|c| c.cq_words = vec!["TEST".into(), "ABCDEFGH9".into()]),
            "contests[2].cqWords[2]".into(),
        ),
        (
            with(|c| c.cq_words = vec!["TEST".into(), "TEST".into()]),
            "contests[2].cqWords[2]".into(),
        ),
        (
            {
                let mut contests = file();
                contests[1].cq_words = (0..=max_words).map(|i| format!("W{i}")).collect();
                contests
            },
            "contests[2].cqWords".into(),
        ),
        (
            with(|c| c.bands = vec!["20m".into(), "40m".into(), "20m".into()]),
            "contests[2].bands[3]".into(),
        ),
    ];
    for (contests, field) in rows {
        assert_eq!(
            refusal(&bench.replace_contests(contests)),
            invalid(&field),
            "{field}"
        );
        assert_eq!(bench.values().contests, contest_table());
    }
}

// Proves: TC-022-013-E
#[test]
fn contest_values_at_the_edges_of_their_rules_are_taken_as_written() {
    let mut bench = Bench::new();
    let mut contests = file();
    // An ADIF Contest ID compares letter case aside and is kept as the file writes it.
    contests[0].adif_contest_id = Some("cq-ww-cw".into());
    contests[1].adif_contest_id = None;
    contests[1].automation_text = String::new();
    contests[1].notes = vec![String::new(), "any <text>\nof two lines".into()];
    contests[1].cq_words = (0..strategy_limits::CQ_DIRECTIVES_MAX)
        .map(|i| format!("W{i}"))
        .collect();
    contests[2].automation_text = "Auto may call CQ; ½ any text".into();
    contests[2].cq_words = vec!["A".into(), "ABCDEFG8".into()];
    assert_taken(&bench.replace_contests(contests.clone()));
    assert_eq!(bench.values().contests, contests);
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
fn contest_in_force_comes_before_an_invalid_contest() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::ContestInForce, |s| {
        s.contest_in_force = true
    });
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
}
