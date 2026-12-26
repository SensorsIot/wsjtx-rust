//! TC-216-001 'A built-in changed, and set back by its Factory reset', verifying CL-216-01.
//!
//! Base run: the operator changes the values of a built-in operating strategy (an UpdateEntry
//! with the built-in's name as its key).

mod common;

use common::*;
use wsjt_rust_settings::*;

use SettingsCollection as Coll;

fn names(v: &SettingsValues) -> Vec<String> {
    v.operating_strategies
        .iter()
        .map(|s| s.name.clone())
        .collect()
}

fn builtin_names() -> Vec<String> {
    builtin_operating_strategies()
        .into_iter()
        .map(|s| s.name)
        .collect()
}

// Proves: TC-216-001-P
#[test]
fn changed_builtin_stands_in_its_place_with_the_values_given_and_is_kept() {
    let mut bench = Bench::new();
    assert_eq!(
        bench.values().operating_strategies,
        builtin_operating_strategies()
    );
    assert_eq!(
        builtin_name(0),
        builtin_operating_strategies::DEFAULT_NAME,
        "Default first"
    );
    let name = builtin_name(4);
    let mine = changed(builtin(&name));
    let rev = bench.values().strategies_revision;
    assert_taken(&bench.update_strategy(&name, mine.clone()));
    let v = bench.values();
    assert_eq!(
        names(&v),
        builtin_names(),
        "no strategy of its own, every built-in in its order"
    );
    assert_eq!(v.operating_strategies[4], mine);
    assert_eq!(v.strategies_revision, rev + 1);
    assert_eq!(
        bench.restart().values().operating_strategies[4],
        mine,
        "after a halt"
    );
}

// Factor: builtinChange=valuesChanged of Default
// Proves: TC-216-001-E
#[test]
fn default_is_changed_like_every_other_builtin() {
    let mut bench = Bench::new();
    let default = builtin_operating_strategies::DEFAULT_NAME;
    let mine = changed(builtin(default));
    assert_taken(&bench.update_strategy(default, mine.clone()));
    assert_eq!(bench.values().operating_strategies[0], mine);
}

// Factor: builtinChange=factoryReset
// Proves: TC-216-001-P
#[test]
fn factory_reset_gives_the_shipped_values_back_and_keeps_the_builtin() {
    let mut bench = Bench::new();
    let name = builtin_name(2);
    assert_taken(&bench.update_strategy(&name, changed(builtin(&name))));
    // A station has it selected: nothing refuses the reset.
    bench.shack(ShackAttribute::SelectedStrategies, |s| {
        s.selected_strategies = vec![changed(builtin(&name))]
    });
    assert_taken(&bench.delete_strategy(&name));
    let v = bench.values();
    assert_eq!(v.operating_strategies, builtin_operating_strategies());
    assert_eq!(
        bench.restart().values().operating_strategies,
        builtin_operating_strategies()
    );
}

// Factor: builtinChange=factoryReset of a built-in without saved values
// Proves: TC-216-001-E
#[test]
fn factory_reset_of_an_unchanged_builtin_raises_only_strategies_revision() {
    let mut bench = Bench::new();
    let before = bench.values();
    assert_taken(&bench.delete_strategy(&builtin_name(1)));
    let mut expected = before.clone();
    expected.strategies_revision += 1;
    assert_eq!(bench.values(), expected);
}

// Proves: TC-216-001-N
#[test]
fn builtins_name_is_neither_created_nor_given_another_name() {
    let mut bench = Bench::new();
    let name = builtin_name(4);
    let other_case = own_strategy(&name.to_uppercase());
    assert_eq!(
        refusal(&bench.create_strategy(other_case)),
        (SettingsRefusal::EntryExists, None)
    );
    let renamed = changed(own_strategy(&name.to_lowercase()));
    assert_eq!(
        refusal(&bench.update_strategy(&name, renamed)),
        invalid("name")
    );
    assert_eq!(
        bench.values().operating_strategies,
        builtin_operating_strategies()
    );
}

// Proves: TC-216-001-N
#[test]
fn own_strategy_has_no_factory_reset() {
    let mut bench = Bench::new();
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    assert_taken(&bench.delete_strategy("Mine"));
    assert_eq!(
        bench.values().operating_strategies,
        builtin_operating_strategies(),
        "deleted, not set back"
    );
}

// Factor: changedThing=contestKeys
// Proves: TC-216-001-P
#[test]
fn contest_keys_changed_in_place_are_kept_by_its_id() {
    let mut bench = Bench::new();
    let contest = contest_table()[2].clone();
    let keys = changed_keys(&contest);
    assert_taken(&bench.update_contest_keys(&contest.id, keys.clone()));
    let v = bench.values();
    let ids: Vec<&str> = v.contests.iter().map(|c| c.id.as_str()).collect();
    let shipped: Vec<String> = contest_table().into_iter().map(|c| c.id).collect();
    assert_eq!(ids, shipped, "every contest in its place");
    let now = contest_in(&v.contests, &contest.id).unwrap();
    assert_eq!(keys_of(now), keys);
    let mut expected = contest.clone();
    expected.ranking_keys = keys.ranking_keys.clone();
    expected.auto_keys = keys.auto_keys;
    expected.operator_alert_sound = keys.operator_alert_sound;
    expected.highlights = keys.highlights.clone();
    assert_eq!(now, &expected, "only its keys change");
    let next = bench.restart().values();
    assert_eq!(
        keys_of(contest_in(&next.contests, &contest.id).unwrap()),
        keys
    );
}

// Factor: changedThing=contestKeys, builtinChange=factoryReset
// Proves: TC-216-001-E
#[test]
fn contest_keys_reset_give_the_shipped_keys_back() {
    let mut bench = Bench::new();
    let contest = contest_table()[2].clone();
    assert_taken(&bench.update_contest_keys(&contest.id, changed_keys(&contest)));
    let rev = bench.values().revision;
    assert_taken(&bench.ask(op(), delete(Coll::ContestKeys, Some(rev), &contest.id)));
    assert_eq!(bench.values().contests, contest_table());
}

fn shipped_bool(owner: &str, member: &str) -> bool {
    let value = shipped_auto_key(owner, member);
    value
        .parse()
        .unwrap_or_else(|_| panic!("{member}: {value}"))
}

// Factor: shippedLeaveKeys=leaveKeysShipped, builtinChange=factoryReset
// Proves: TC-216-001-P
#[test]
fn after_the_factory_reset_every_builtin_and_contest_has_the_shipped_leave_keys() {
    let for_callers = shipped_bool(BUILTIN_BASE, "leaveForCallingStations");
    let contest_for_callers = shipped_bool(CONTEST_AUTO_KEYS, "leaveForCallingStations");
    let heard: i64 = shipped_auto_key(BUILTIN_BASE, "leaveCallsHeard")
        .parse()
        .expect("a number");
    let default = builtin_operating_strategies::DEFAULT_NAME;
    let mut bench = Bench::new();
    // Every built-in changed away from the shipped leave keys, then set back.
    for name in builtin_names() {
        let mut mine = changed(builtin(&name));
        mine.auto_keys.leave_for_calling_stations = !for_callers;
        if name == default {
            mine.auto_keys.leave_calls_heard = Some(heard + 1);
        }
        assert_taken(&bench.update_strategy(&name, mine.clone()));
        assert_eq!(
            bench
                .values()
                .operating_strategies
                .iter()
                .find(|s| s.name == name),
            Some(&mine)
        );
        assert_taken(&bench.delete_strategy(&name));
    }
    let contest = contest_table()[2].clone();
    let mut keys = changed_keys(&contest);
    keys.auto_keys.leave_for_calling_stations = !contest_for_callers;
    assert_taken(&bench.update_contest_keys(&contest.id, keys));
    let rev = bench.values().revision;
    assert_taken(&bench.ask(op(), delete(Coll::ContestKeys, Some(rev), &contest.id)));

    for v in [bench.values(), bench.restart().values()] {
        assert_eq!(names(&v), builtin_names());
        for s in &v.operating_strategies {
            assert_eq!(
                s.auto_keys.leave_for_calling_stations, for_callers,
                "{}",
                s.name
            );
        }
        let default_keys = v.operating_strategies[0].auto_keys;
        assert_eq!(v.operating_strategies[0].name, default);
        assert_eq!(default_keys.leave_calls_heard, Some(heard), "Default");
        assert_eq!(v.contests.len(), contest_table().len());
        for c in &v.contests {
            assert_eq!(
                c.auto_keys.leave_for_calling_stations, contest_for_callers,
                "{}",
                c.id
            );
        }
    }
}

// Factor: shippedRankingKeys=rankingKeysShipped, builtinChange=factoryReset
// Proves: TC-216-001-P
#[test]
fn after_the_factory_reset_every_builtin_has_the_shipped_minimum_and_skip_worked_and_default_its_order(
) {
    let minimum = shipped_minimum_snr_db();
    assert_eq!(
        builtin_operating_strategies::MINIMUM_SNR_DB,
        minimum,
        "the code's constant is the SysmlModel's"
    );
    let skip_worked = shipped_skip_worked();
    assert_eq!(
        builtin_operating_strategies::SKIP_WORKED,
        skip_worked,
        "the code's constant is the SysmlModel's"
    );
    let default_order = shipped_order(BUILTIN_DEFAULT);
    let default = builtin_operating_strategies::DEFAULT_NAME;
    let mut bench = Bench::new();
    // Every built-in changed away from the shipped minimum and skipWorked, Default also from its
    // order, then set back.
    for name in builtin_names() {
        let mut mine = changed(builtin(&name));
        mine.ranking_keys.minimum_snr_db = Some(minimum + 1);
        mine.ranking_keys.skip_worked = Some(!skip_worked);
        if name == default {
            mine.ranking_keys.order = vec![QSOValueCriterion::Snr];
        }
        assert_taken(&bench.update_strategy(&name, mine.clone()));
        assert_eq!(
            bench
                .values()
                .operating_strategies
                .iter()
                .find(|s| s.name == name),
            Some(&mine)
        );
        assert_taken(&bench.delete_strategy(&name));
    }

    for v in [bench.values(), bench.restart().values()] {
        assert_eq!(names(&v), builtin_names());
        for s in &v.operating_strategies {
            assert_eq!(s.ranking_keys.minimum_snr_db, Some(minimum), "{}", s.name);
            assert_eq!(s.ranking_keys.skip_worked, Some(skip_worked), "{}", s.name);
        }
        assert_eq!(v.operating_strategies[0].name, default);
        assert_eq!(
            v.operating_strategies[0].ranking_keys.order, default_order,
            "Default"
        );
        assert_eq!(v.contests.len(), contest_table().len());
        for c in &v.contests {
            assert_eq!(c.ranking_keys.minimum_snr_db, None, "{}", c.id);
            assert_eq!(c.ranking_keys.skip_worked, None, "{}", c.id);
        }
    }
}

// Factor: highlightsLooked=highlightsShipped, builtinChange=factoryReset
// Proves: TC-216-001-P
#[test]
fn after_the_factory_reset_every_builtin_and_contest_has_the_shipped_highlights() {
    let of_a_strategy = shipped_strategy_highlights();
    let of_a_contest = shipped_contest_highlights();
    let mut bench = Bench::new();
    // The highlights alone of every built-in and of every contest edited, then set back.
    for name in builtin_names() {
        let mut mine = builtin(&name);
        mine.highlights = changed_highlights(mine.highlights);
        assert_taken(&bench.update_strategy(&name, mine.clone()));
        assert!(bench.values().operating_strategies.contains(&mine));
        assert_taken(&bench.delete_strategy(&name));
    }
    for contest in contest_table() {
        let mut keys = keys_of(&contest);
        keys.highlights = changed_highlights(keys.highlights);
        assert_taken(&bench.update_contest_keys(&contest.id, keys.clone()));
        let v = bench.values();
        let now = contest_in(&v.contests, &contest.id).expect("the contest");
        assert_eq!(keys_of(now), keys);
        assert_taken(&bench.delete_contest_keys(&contest.id));
    }

    for v in [bench.values(), bench.restart().values()] {
        assert_eq!(names(&v), builtin_names());
        for s in &v.operating_strategies {
            assert_eq!(s.highlights, of_a_strategy, "{}", s.name);
        }
        assert_eq!(v.contests.len(), contest_table().len());
        for c in &v.contests {
            assert_eq!(c.highlights, of_a_contest, "{}", c.id);
        }
    }
}

// Proves: TC-216-001-N
#[test]
fn contest_keys_outside_the_rule_of_contest_are_refused() {
    type Set = fn(&mut RankingKeys);
    // Each absent under a contest (contestRankingKeys), given alone.
    let rows: [(&str, Set); 2] = [
        ("rankingKeys.minimumSnrDb", |k| k.minimum_snr_db = Some(-10)),
        ("rankingKeys.skipWorked", |k| k.skip_worked = Some(true)),
    ];
    for (field, set) in rows {
        let mut bench = Bench::new();
        let contest = contest_table()[0].clone();
        let mut keys = changed_keys(&contest);
        set(&mut keys.ranking_keys);
        let answer = bench.update_contest_keys(&contest.id, keys);
        assert_eq!(refusal(&answer), invalid(field), "absent under a contest");
        assert_eq!(bench.values().contests, contest_table(), "{field}");
    }
}
