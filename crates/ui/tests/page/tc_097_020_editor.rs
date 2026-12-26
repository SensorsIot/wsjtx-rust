//! TC-097-020 'An operating strategy copied, edited or deleted' (CL-097-12), in the editor of the
//! shack's Settings. An act is read back as the operator link reads it
//! (wsjt_rust_ui::ShackAct::read).

use crate::prelude::*;
use wsjt_rust_settings::{
    builtin_operating_strategies, contest_table, Contest, ContestKeys, HighlightClass,
    HighlightEntry, OperatingStrategy, SettingsCollection, SettingsRefusal, SettingsRefused,
    SettingsRequest, ToJson, WhatRuns,
};
use wsjt_rust_ui::{AnswerItem, ShackAct};

/// The operator's own strategy beside the built-ins.
pub const OWN: &str = "My DX";

/// The editor.
pub fn editor() -> String {
    shack_at(&format!(
        "{} [data-section=\"strategies\"]",
        overlay("settings")
    ))
}

/// A control of the editor.
pub fn editor_control(name: &str) -> String {
    format!("{} {}", editor(), control(name))
}

/// A list of highlights other than the shipped one: the last first, off and of another background.
fn changed(mut highlights: Vec<HighlightEntry>) -> Vec<HighlightEntry> {
    highlights.rotate_right(1);
    highlights[0].on = false;
    highlights[0].background = "#0a1b2c".into();
    highlights
}

/// The operator's own strategy: Default with a changed list of highlights.
fn own_strategy() -> OperatingStrategy {
    let mut own = builtin_operating_strategies().remove(0);
    own.name = OWN.into();
    own.highlights = changed(own.highlights);
    own
}

/// The page with the editor open and these operating strategies and contests given.
fn opened_with(strategies: Vec<OperatingStrategy>, contests: Vec<Contest>) -> Page {
    let shack = with_shack(shack_base(), ShackValue::OperatingStrategies(strategies));
    let mut page = open_shack(with_shack(shack, ShackValue::Contests(contests)));
    open_tab(&mut page, "strategies");
    page
}

/// The built-ins and the operator's own strategy.
pub fn strategies_with_own() -> ShackValue {
    let mut strategies = builtin_operating_strategies();
    strategies.push(own_strategy());
    ShackValue::OperatingStrategies(strategies)
}

/// The page with the editor open, the built-ins and the operator's own strategy given.
pub fn opened() -> Page {
    let mut page = open_shack(with_shack(shack_base(), strategies_with_own()));
    open_tab(&mut page, "strategies");
    page
}

/// A HighlightClass by its name on the link.
fn class_name(class: HighlightClass) -> String {
    match class.to_json() {
        Json::String(name) => name,
        other => panic!("a name: {}", other.text()),
    }
}

/// The line of a HighlightClass in the editor.
fn highlight_line(class: HighlightClass) -> String {
    format!(
        "{} [data-setting=\"highlights\"] [data-highlight-class=\"{}\"]",
        editor(),
        class_name(class)
    )
}

/// A control of that line.
fn highlight_control(class: HighlightClass, name: &str) -> String {
    format!("{} {}", highlight_line(class), control(name))
}

/// The lines of the highlights show this list: in its order, each by the name of its class, on or
/// off, on its background with black or white text, and only the ends cannot go further.
#[track_caller]
fn assert_lines(page: &mut Page, highlights: &[HighlightEntry]) {
    let lines = page.eval(&format!(
        "[...__wsjtRust.all({})].map(e => e.dataset.highlightClass)",
        quoted(&format!(
            "{} [data-setting=\"highlights\"] [data-highlight-class]",
            editor()
        ))
    ));
    let classes = highlights.iter().map(|entry| entry.highlight_class);
    let expected = classes.map(|class| string(&class_name(class))).collect();
    assert_eq!(lines, Json::Array(expected), "a line for each, in order");
    for (at, entry) in highlights.iter().enumerate() {
        let class = entry.highlight_class;
        let named = format!("{} [data-highlight]", highlight_line(class));
        let words = in_words(page, "highlight_class", &class_name(class));
        assert_eq!(page.shown_text(&named), words);
        let found = look(page, &named);
        assert_eq!(found.ground, rgb(&entry.background), "{words}");
        assert!(
            found.texts == [rgb(BLACK)] || found.texts == [rgb(WHITE)],
            "{words}: {found:?}"
        );
        let on = page.eval(&format!(
            "__wsjtRust.one({}).checked",
            quoted(&highlight_control(class, "highlight_on"))
        ));
        assert_eq!(on, Json::Bool(entry.on), "{words} on or off");
        let background = highlight_control(class, "highlight_background");
        let background = control_value(page, &background);
        assert_eq!(background.as_ref(), Some(&entry.background), "{words}");
        let up = page.disabled(&highlight_control(class, "highlight_up"));
        assert_eq!(up, Some(at == 0), "{words} up");
        let down = page.disabled(&highlight_control(class, "highlight_down"));
        assert_eq!(down, Some(at + 1 == highlights.len()), "{words} down");
    }
}

/// One line set off, one given a background that asks for white text and one moved up, each shown
/// at once and none given to the settings; the list as it is then.
#[track_caller]
fn edit_highlights(page: &mut Page, mut highlights: Vec<HighlightEntry>) -> Vec<HighlightEntry> {
    assert_lines(page, &highlights);
    let off = highlights
        .iter_mut()
        .find(|entry| entry.on)
        .expect("a class that is on");
    off.on = false;
    page.click(&highlight_control(off.highlight_class, "highlight_on"));
    assert_lines(page, &highlights);

    let last = highlights.last_mut().expect("a line");
    assert_ne!(last.background, WHITE_ON);
    last.background = WHITE_ON.into();
    let class = last.highlight_class;
    let background = highlight_control(class, "highlight_background");
    page.choose(&background, WHITE_ON);
    assert_lines(page, &highlights);
    let named = format!("{} [data-highlight]", highlight_line(class));
    assert_eq!(look(page, &named), Look::on(WHITE_ON, WHITE));

    let moved = highlights[2].highlight_class;
    page.click(&highlight_control(moved, "highlight_up"));
    highlights.swap(1, 2);
    assert_lines(page, &highlights);
    page.assert_no_post();
    highlights
}

/// The entry of the editor whose text is this name is chosen.
pub fn choose_entry(page: &mut Page, name: &str) {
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

/// The copy has the highlights of the strategy copied, not the shipped ones, in the editor and in
/// the request.
// Proves: TC-097-020-P
#[test]
fn a_copy_carries_the_highlights_of_its_strategy() {
    let mut page = opened();
    choose_entry(&mut page, OWN);
    page.click(&editor_control("copy"));
    let own = own_strategy();
    assert_lines(&mut page, &own.highlights);
    page.click(&editor_control("save"));
    let copy = OperatingStrategy {
        name: format!("{OWN} copy"),
        ..own
    };
    match act_given(&mut page) {
        ShackAct::CreateEntry(entry) => assert_eq!(entry.operating_strategy, Some(copy)),
        other => panic!("a CreateEntry: {other:?}"),
    }
}

// Proves: TC-097-020-P
// Factor: edit=highlightsEdited
#[test]
fn the_highlights_edited_show_at_once_and_go_whole_with_save() {
    let mut page = opened();
    choose_entry(&mut page, OWN);
    let own = own_strategy();
    let highlights = edit_highlights(&mut page, own.highlights.clone());
    page.click(&editor_control("save"));
    let strategy = updated(act_given(&mut page), OWN);
    assert_eq!(strategy, OperatingStrategy { highlights, ..own });
    assert_nothing_selected(&mut page);
}

/// A line that comes to an end of the list goes no further, and the one before it can.
// Proves: TC-097-020-E
// Factor: edit=highlightsEdited
#[test]
fn a_line_moved_to_an_end_goes_no_further() {
    let mut page = opened();
    choose_entry(&mut page, OWN);
    let mut highlights = own_strategy().highlights;
    page.click(&highlight_control(
        highlights[1].highlight_class,
        "highlight_up",
    ));
    highlights.swap(0, 1);
    assert_lines(&mut page, &highlights);
    let last = highlights.len() - 1;
    page.click(&highlight_control(
        highlights[last - 1].highlight_class,
        "highlight_down",
    ));
    highlights.swap(last - 1, last);
    assert_lines(&mut page, &highlights);
}

/// The first contest of the file in use, its newMultiplier among the lines.
// Proves: TC-097-020-P
// Factor: edit=contestHighlightsEdited
#[test]
fn a_contests_highlights_edited_show_at_once_and_go_whole_with_save() {
    let mut page = opened();
    let contest = contest_table().remove(0);
    choose_entry(&mut page, &contest.name);
    assert!(page.exists(&highlight_line(HighlightClass::NewMultiplier)));
    let highlights = edit_highlights(&mut page, contest.highlights);
    page.click(&editor_control("save"));
    let ShackAct::UpdateEntry(entry) = act_given(&mut page) else {
        panic!("an UpdateEntry of contestKeys");
    };
    assert_eq!(entry.collection, SettingsCollection::ContestKeys);
    assert_eq!(entry.key, contest.id);
    let keys = ContestKeys {
        ranking_keys: contest.ranking_keys,
        auto_keys: contest.auto_keys,
        operator_alert_sound: contest.operator_alert_sound,
        highlights,
    };
    assert_eq!(entry.contest_keys, Some(keys));
    assert_nothing_selected(&mut page);
}

/// The strategy of an UpdateEntry of operatingStrategies with this key.
#[track_caller]
pub fn updated(act: ShackAct, key: &str) -> OperatingStrategy {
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

/// The Factory reset of an entry, chosen, asked and confirmed.
fn factory_reset(page: &mut Page, name: &str) {
    choose_entry(page, name);
    reset_chosen(page, name);
}

/// The Factory reset of the entry chosen, asked and confirmed.
fn reset_chosen(page: &mut Page, name: &str) {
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

/// Once the settings have set the built-in back, its lines are the shipped ones; a change of a line
/// that was not saved is gone too.
// Proves: TC-097-020-P
// Factor: edit=factoryReset
#[test]
fn factory_reset_shows_the_shipped_highlights_of_the_built_in() {
    let mut strategies = builtin_operating_strategies();
    strategies[0].highlights = changed(strategies[0].highlights.clone());
    let changed = strategies[0].highlights.clone();
    let mut page = opened_with(strategies, contest_table());
    choose_entry(&mut page, "Default");
    assert_lines(&mut page, &changed);
    let line = highlight_control(changed[3].highlight_class, "highlight_up");
    page.click(&line);
    reset_chosen(&mut page, "Default");
    page.one_post();
    let shipped = builtin_operating_strategies();
    page.shack(vec![ShackValue::OperatingStrategies(shipped.clone())]);
    page.settle();
    assert_lines(&mut page, &shipped[0].highlights);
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

// Proves: TC-097-020-P
// Factor: edit=contestKeysReset
#[test]
fn a_contests_keys_reset_show_its_shipped_highlights() {
    let mut contests = contest_table();
    contests[0].highlights = changed(contests[0].highlights.clone());
    let changed = contests[0].highlights.clone();
    let mut page = opened_with(builtin_operating_strategies(), contests);
    let (name, _) = contest_name_and_id();
    choose_entry(&mut page, &name);
    assert_lines(&mut page, &changed);
    reset_chosen(&mut page, &name);
    page.one_post();
    let shipped = contest_table();
    page.shack(vec![ShackValue::Contests(shipped.clone())]);
    page.settle();
    assert_lines(&mut page, &shipped[0].highlights);
}
