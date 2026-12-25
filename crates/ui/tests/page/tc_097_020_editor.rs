//! TC-097-020 'An operating strategy copied, edited or deleted' (CL-097-12), in the editor of the
//! shack's Settings. An act is read back as the operator link reads it
//! (wsjt_rust_ui::ShackAct::read).

use crate::prelude::*;
use wsjt_rust_settings::{
    builtin_operating_strategies, contest_table, OperatingStrategy, SettingsCollection,
    SettingsRefusal, SettingsRefused, SettingsRequest, WhatRuns,
};
use wsjt_rust_ui::{AnswerItem, ShackAct};

/// The operator's own strategy beside the built-ins.
pub(super) const OWN: &str = "My DX";

/// The editor.
pub(super) fn editor() -> String {
    shack_at(&format!(
        "{} [data-section=\"strategies\"]",
        overlay("settings")
    ))
}

/// A control of the editor.
pub(super) fn editor_control(name: &str) -> String {
    format!("{} {}", editor(), control(name))
}

/// The built-ins and the operator's own strategy.
pub(super) fn strategies_with_own() -> ShackValue {
    let mut strategies = builtin_operating_strategies();
    let mut own = strategies[0].clone();
    own.name = OWN.into();
    strategies.push(own);
    ShackValue::OperatingStrategies(strategies)
}

/// The page with the editor open, the built-ins and the operator's own strategy given.
fn opened() -> Page {
    let mut page = open_shack(with_shack(shack_base(), strategies_with_own()));
    page.click(&shack_at(&control("settings")));
    page
}

/// The entry of the editor whose text is this name is chosen.
pub(super) fn choose_entry(page: &mut Page, name: &str) {
    let found = page.eval(&format!(
        "(() => {{ const e = [...__wsjtRust.one({}).querySelectorAll('*')].find(x => \
         x.children.length === 0 && x.textContent.trim() === {}); \
         if (!e) return false; e.setAttribute('data-test-entry', {}); return true; }})()",
        quoted(&editor()),
        quoted(name),
        quoted(name)
    ));
    assert_eq!(found, Json::Bool(true), "the editor lists {name}");
    page.click(&format!("[data-test-entry={}]", quoted(name)));
}

/// The one act the page gave, read.
fn act_given(page: &mut Page) -> ShackAct {
    page.one_post().shack_act()
}

/// No act the page gave selects a strategy or a contest.
#[track_caller]
fn assert_nothing_selected(page: &mut Page) {
    let posts = page.posts();
    assert!(
        posts
            .iter()
            .all(|p| p.name != "set_operating_strategy" && p.name != "select_contest"),
        "{posts:?}"
    );
}

/// The base run: the strategies listed, Default first, the built-ins, the own, then the contests;
/// a copy of Default is '<name> copy', and Save gives one CreateEntry and selects nothing.
// Proves: TC-097-020-P
#[test]
fn a_copy_saved_gives_one_create_entry_and_selects_nothing() {
    let mut page = opened();
    let text = page.shown_text(&editor());
    let mut at = 0;
    let mut names: Vec<String> = builtin_operating_strategies()
        .into_iter()
        .map(|s| s.name)
        .collect();
    names.push(OWN.into());
    names.extend(contest_table().into_iter().map(|c| c.name));
    assert_eq!(names[0], "Default");
    for name in &names {
        let found = text[at..]
            .find(name.as_str())
            .unwrap_or_else(|| panic!("{name} after the ones before: {text}"));
        at += found;
    }
    choose_entry(&mut page, "Default");
    page.click(&editor_control("copy"));
    assert_eq!(
        control_value(&mut page, &format!("{} [data-setting=\"name\"]", editor())).as_deref(),
        Some("Default copy")
    );
    page.click(&editor_control("save"));
    match act_given(&mut page) {
        ShackAct::CreateEntry(entry) => {
            assert_eq!(entry.collection, SettingsCollection::OperatingStrategies);
            assert_eq!(
                entry.operating_strategy.map(|s| s.name).as_deref(),
                Some("Default copy")
            );
        }
        other => panic!("a CreateEntry: {other:?}"),
    }
    page.settle();
    assert_eq!(page.posts().len(), 1);
    assert_nothing_selected(&mut page);
}

/// The strategy of an UpdateEntry of operatingStrategies with this key.
#[track_caller]
pub(super) fn updated(act: ShackAct, key: &str) -> OperatingStrategy {
    match act {
        ShackAct::UpdateEntry(entry) => {
            assert_eq!(entry.collection, SettingsCollection::OperatingStrategies);
            assert_eq!(entry.key, key);
            entry.operating_strategy.expect("the strategy")
        }
        other => panic!("an UpdateEntry: {other:?}"),
    }
}

// Proves: TC-097-020-P
// Factor: edit=editSaved
#[test]
fn an_own_strategy_edited_and_saved_gives_one_update_entry() {
    let mut page = opened();
    choose_entry(&mut page, OWN);
    page.fill(
        &format!("{} [data-setting=\"name\"]", editor()),
        "My DX hunt",
    );
    page.click(&editor_control("save"));
    let strategy = updated(act_given(&mut page), OWN);
    assert_eq!(strategy.name, "My DX hunt");
    assert_nothing_selected(&mut page);
}

// Proves: TC-097-020-P
// Factor: edit=deleted
#[test]
fn delete_of_an_own_strategy_gives_its_delete_entry() {
    let mut page = opened();
    choose_entry(&mut page, OWN);
    page.click(&editor_control("delete"));
    match act_given(&mut page) {
        ShackAct::DeleteEntry(entry) => {
            assert_eq!(entry.collection, SettingsCollection::OperatingStrategies);
            assert_eq!(entry.key, OWN);
        }
        other => panic!("a DeleteEntry: {other:?}"),
    }
}

// Proves: TC-097-020-N
// Factor: edit=selectedDeleted
#[test]
fn the_refusal_to_delete_a_selected_strategy_shows() {
    let mut page = opened();
    let refused = AnswerItem::SettingsRefused(SettingsRefused {
        request: SettingsRequest::DeleteEntry(wsjt_rust_settings::DeleteEntry {
            collection: SettingsCollection::OperatingStrategies,
            expected_revision: None,
            key: OWN.into(),
        }),
        reason: SettingsRefusal::InvalidSettings,
        field: None,
        what_runs: Some(WhatRuns::Selection),
    });
    answer_with(&mut page, "delete_entry", &refused);
    choose_entry(&mut page, OWN);
    let before = page.shown_text(&editor());
    page.click(&editor_control("delete"));
    page.one_post();
    page.settle();
    let runs = in_words(&mut page, "what_runs", "selection");
    let after = page.shown_text(&editor());
    assert_ne!(after, before, "the refusal shows");
    assert!(after.contains(&runs), "{runs} in {after}");
}

// Proves: TC-097-020-P
// Factor: edit=operatorAlertChosen
#[test]
fn an_operator_alert_sound_chosen_is_heard() {
    let mut page = opened();
    choose_entry(&mut page, OWN);
    let select = format!("{} [data-setting=\"operator_alert_sound\"]", editor());
    let offered = option_texts(&mut page, &select);
    let sound = offered
        .iter()
        .find(|o| o.as_str() != "Off")
        .cloned()
        .expect("a sound offered beside Off");
    pick(&mut page, &select, &sound);
    assert_eq!(sounds(&mut page).len(), 1, "heard once when chosen");
}

// Proves: TC-097-020-N
// Factor: edit=builtinEdited
#[test]
fn a_built_in_keeps_its_name_and_has_no_delete() {
    let mut page = opened();
    choose_entry(&mut page, "Default");
    let name = format!("{} [data-setting=\"name\"]", editor());
    let fixed = page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({}); return !e || e.disabled || e.readOnly; }})()",
        quoted(&name)
    ));
    assert_eq!(fixed, Json::Bool(true), "its name is not edited");
    assert!(!page.visible(&editor_control("delete")), "no Delete");
}

/// The Factory reset of the chosen entry, asked and confirmed.
fn factory_reset(page: &mut Page, name: &str) {
    choose_entry(page, name);
    page.click(&editor_control("factory_reset"));
    let question = shack_at(&overlay("factory_reset"));
    let text = page.shown_text(&question);
    assert!(
        text.contains(&format!(
            "Set {name} back to the values it ships with? Your changes to it are lost."
        )),
        "{text}"
    );
    page.assert_no_post();
    page.click(&format!("{question} {}", control("factory_reset")));
}

// Proves: TC-097-020-P
// Factor: edit=factoryReset
#[test]
fn factory_reset_asks_first_then_gives_the_delete_entry_of_the_built_in() {
    let mut page = opened();
    factory_reset(&mut page, "Default");
    match act_given(&mut page) {
        ShackAct::DeleteEntry(entry) => {
            assert_eq!(entry.collection, SettingsCollection::OperatingStrategies);
            assert_eq!(entry.key, "Default");
        }
        other => panic!("a DeleteEntry: {other:?}"),
    }
}

// Proves: TC-097-020-N
// Factor: edit=refusedValue
#[test]
fn a_refused_value_shows_at_its_control_with_its_reason() {
    let mut page = opened();
    let refused = AnswerItem::SettingsRefused(SettingsRefused {
        request: SettingsRequest::UpdateEntry(Box::new(wsjt_rust_settings::UpdateEntry {
            collection: SettingsCollection::OperatingStrategies,
            expected_revision: None,
            key: OWN.into(),
            operating_strategy: None,
            frequency: None,
            station_record: None,
            contest_keys: None,
        })),
        reason: SettingsRefusal::InvalidSettings,
        field: Some("name".into()),
        what_runs: None,
    });
    answer_with(&mut page, "update_entry", &refused);
    choose_entry(&mut page, OWN);
    page.fill(&format!("{} [data-setting=\"name\"]", editor()), " ");
    page.click(&editor_control("save"));
    page.one_post();
    page.settle();
    let reason = page.shown_text(&format!("{} [data-refusal=\"name\"]", editor()));
    assert!(!reason.is_empty(), "the reason at its control");
}

/// The first contest of the file in use.
fn contest_name_and_id() -> (String, String) {
    let contest = contest_table().into_iter().next().expect("a contest");
    (contest.name, contest.id)
}

// Proves: TC-097-020-P
// Factor: edit=contestKeysEdited
#[test]
fn a_contests_keys_edited_give_an_update_entry_of_contest_keys() {
    let mut page = opened();
    let (name, id) = contest_name_and_id();
    choose_entry(&mut page, &name);
    assert!(
        !page.visible(&editor_control("delete")),
        "a contest has no Delete"
    );
    assert!(!page.visible(&editor_control("copy")), "and is not copied");
    let switched = page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({}); if (!e) return false; e.click(); return true; }})()",
        quoted(&format!(
            "{0} input[type=\"checkbox\"][data-setting], {0} [data-setting] input[type=\"checkbox\"]",
            editor()
        ))
    ));
    assert_eq!(switched, Json::Bool(true), "a key of the contest switched");
    page.click(&editor_control("save"));
    match act_given(&mut page) {
        ShackAct::UpdateEntry(entry) => {
            assert_eq!(entry.collection, SettingsCollection::ContestKeys);
            assert_eq!(entry.key, id);
            assert!(entry.contest_keys.is_some());
        }
        other => panic!("an UpdateEntry of contestKeys: {other:?}"),
    }
}

// Proves: TC-097-020-P
// Factor: edit=contestKeysReset
#[test]
fn a_contests_keys_reset_give_a_delete_entry_of_contest_keys() {
    let mut page = opened();
    let (name, id) = contest_name_and_id();
    factory_reset(&mut page, &name);
    match act_given(&mut page) {
        ShackAct::DeleteEntry(entry) => {
            assert_eq!(entry.collection, SettingsCollection::ContestKeys);
            assert_eq!(entry.key, id);
        }
        other => panic!("a DeleteEntry of contestKeys: {other:?}"),
    }
}
