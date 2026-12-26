//! TC-097-020 'An operating strategy copied, edited or deleted' (CL-097-12), in the editor of the
//! shack's Settings. An act is read back as the operator link reads it
//! (wsjt_rust_ui::ShackAct::read), and the TestFake `Settings` keeps it and gives the values after it.

use crate::prelude::*;
use crate::tc_010_027_new_settings::{ask_on_the_open_socket, question};
use crate::tc_039_021_shack_settings::{setting, type_in};
use crate::tc_039_021_tabs::result;
use wsjt_rust_settings::{
    builtin_operating_strategies, contest_table, AutoKeys, Contest, ContestKeys, Continent,
    DeleteEntry, HighlightClass, HighlightEntry, LeaveMode, OperatingStrategy, OperatorAlertSound,
    RegionKind, RenamedStrategy, SettingsCollection, SettingsFailed, SettingsFailure,
    SettingsRefusal, SettingsRefused, SettingsRequest, SettingsTaken, ToJson, WhatRuns, WindowKind,
    WorkedBeforeScope, WorkedSince,
};
use wsjt_rust_ui::{AnswerItem, ShackAct};

/// The operator's own strategy beside the built-ins.
pub const OWN: &str = "My DX";

/// The name the operator gives it.
const RENAMED: &str = "My DX hunt";

/// The reason of a request the link left without an answer ('CL-073-01').
pub const NO_ANSWER: &str = "No answer from the server";

/// The place of a reason at the list.
const LIST: &str = "operating_strategies";

const RETRY: &str = "auto_keys.retry_minutes";
const CQ_CALLS: &str = "auto_keys.cq_calls";
const CQ_WHEN_IDLE: &str = "auto_keys.cq_when_idle";
const LEAVE_MODE: &str = "auto_keys.leave_mode";
const LEAVE_CALLS: &str = "auto_keys.leave_calls";
const LEAVE_CALLS_HEARD: &str = "auto_keys.leave_calls_heard";
const GONE_MINUTES: &str = "auto_keys.gone_minutes";
const REGION: &str = "ranking_keys.region";
const CONTINENTS: &str = "ranking_keys.region_continents";
const SINCE_KIND: &str = "ranking_keys.worked_since.kind";
const FIRST_DATE: &str = "ranking_keys.worked_since.first_date";
const LAST_DATE: &str = "ranking_keys.worked_since.last_date";
const MINIMUM_SNR: &str = "ranking_keys.minimum_snr_db";
const DXCC_ENTITIES: &str = "ranking_keys.dxcc_entities";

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

/// The control of a value in the editor.
pub fn field(path: &str) -> String {
    format!("{} [data-setting=\"{path}\"]", editor())
}

/// The reason shown at the control of a value, or at the list; empty where none shows.
#[track_caller]
pub fn reason_at(page: &mut Page, path: &str) -> String {
    page.shown_text(&format!("{} [data-refusal=\"{path}\"]", editor()))
}

/// Every reason the editor shows.
fn reasons(page: &mut Page) -> Vec<String> {
    let mut texts = page.texts(&format!("{} [data-refusal]", editor()));
    texts.retain(|text| !text.is_empty());
    texts
}

/// The control of this value shows this text.
#[track_caller]
pub fn assert_shows(page: &mut Page, path: &str, text: &str) {
    assert_eq!(
        control_value(page, &field(path)).as_deref(),
        Some(text),
        "{path}"
    );
}

/// The entry the editor shows, by its name.
#[track_caller]
fn assert_entry(page: &mut Page, name: &str) {
    assert_shows(page, "name", name);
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

/// The built-ins and the operator's own strategy.
pub fn strategies_with_own() -> ShackValue {
    ShackValue::OperatingStrategies(Settings::with_own().strategies)
}

/// The page with the editor open, the built-ins and the operator's own strategy given.
pub fn opened() -> Page {
    Settings::with_own().open()
}

/// An entry of the editor's list.
pub enum Entry {
    /// An operating strategy by its name.
    Strategy(String),
    /// A contest by its id.
    Contest(String),
}

/// The operator's own strategy.
pub fn own() -> Entry {
    Entry::Strategy(OWN.into())
}

/// The first contest of the file in use: its name and its entry.
fn first_contest() -> (String, Entry) {
    let contest = contest_table().remove(0);
    (contest.name, Entry::Contest(contest.id))
}

/// The keys of a strategy.
fn keys_of(strategy: OperatingStrategy) -> ContestKeys {
    ContestKeys {
        ranking_keys: strategy.ranking_keys,
        auto_keys: strategy.auto_keys,
        operator_alert_sound: strategy.operator_alert_sound,
        highlights: strategy.highlights,
    }
}

/// The TestFake of the settings: what they hold of the strategies and the contests. A request kept
/// raises the revision it counts with by one, as CL-005-07 says.
pub struct Settings {
    strategies: Vec<OperatingStrategy>,
    contests: Vec<Contest>,
    strategies_revision: i64,
    revision: i64,
}

impl Settings {
    /// The built-ins, the operator's own strategy and the shipped contests.
    pub fn with_own() -> Self {
        let mut strategies = builtin_operating_strategies();
        strategies.push(own_strategy());
        Settings {
            strategies,
            contests: contest_table(),
            strategies_revision: 12,
            revision: 7,
        }
    }

    /// The same with this change of the operator's own strategy.
    fn with_own_changed(change: impl FnOnce(&mut OperatingStrategy)) -> Self {
        let mut settings = Settings::with_own();
        change(settings.strategies.last_mut().expect("the own strategy"));
        settings
    }

    /// Their values, as the shack gives them.
    pub fn values(&self) -> Vec<ShackValue> {
        vec![
            ShackValue::OperatingStrategies(self.strategies.clone()),
            ShackValue::StrategiesRevision(self.strategies_revision),
            ShackValue::Contests(self.contests.clone()),
            ShackValue::Revision(self.revision),
        ]
    }

    /// These values in place of those of this shack.
    pub fn in_shack(&self, shack: Vec<ShackValue>) -> Vec<ShackValue> {
        self.values().into_iter().fold(shack, with_shack)
    }

    /// The page with the editor open and these values given.
    pub fn open(&self) -> Page {
        let mut page = open_shack(self.in_shack(shack_base()));
        open_tab(&mut page, "strategies");
        page
    }

    /// The page with the editor open at the operator's own strategy.
    pub fn open_at_own(&self) -> Page {
        let mut page = self.open();
        choose_entry(&mut page, OWN);
        assert_entry(&mut page, OWN);
        page
    }

    /// The page's new values after a change.
    pub fn give(&self, page: &mut Page) {
        page.shack(self.values());
        page.settle();
    }

    /// The page's new socket gives these values and shackClosing as false.
    pub fn give_on_a_new_socket(&self, page: &mut Page) {
        page.new_socket();
        page.eval("__wsjtRust.open()");
        page.give_opening(&Opening::new(self.in_shack(shack_base()), station_base(A)));
    }

    fn keys(&self, of: &Entry) -> ContestKeys {
        match of {
            Entry::Strategy(name) => {
                let mut found = self.strategies.iter().filter(|one| one.name == *name);
                keys_of(found.next().expect("the strategy").clone())
            }
            Entry::Contest(id) => {
                let mut found = self.contests.iter().filter(|one| one.id == *id);
                let contest = found.next().expect("the contest").clone();
                ContestKeys {
                    ranking_keys: contest.ranking_keys,
                    auto_keys: contest.auto_keys,
                    operator_alert_sound: contest.operator_alert_sound,
                    highlights: contest.highlights,
                }
            }
        }
    }

    /// The act was made from the revision the settings have now.
    #[track_caller]
    fn assert_revision(&self, collection: SettingsCollection, expected: Option<i64>) {
        let revision = if collection == SettingsCollection::OperatingStrategies {
            self.strategies_revision
        } else {
            assert_eq!(collection, SettingsCollection::ContestKeys);
            self.revision
        };
        assert_eq!(expected, Some(revision), "the revision of {collection:?}");
    }

    /// The settings keep this act of the editor, made from the revision they have.
    #[track_caller]
    pub fn keep(&mut self, act: ShackAct) {
        let collection = match act {
            ShackAct::CreateEntry(entry) => {
                self.assert_revision(entry.collection, entry.expected_revision);
                let created = entry.operating_strategy.expect("the strategy");
                self.strategies.push(created);
                entry.collection
            }
            ShackAct::UpdateEntry(entry) => {
                self.assert_revision(entry.collection, entry.expected_revision);
                if let Some(keys) = entry.contest_keys {
                    self.keep_contest(&entry.key, keys);
                } else {
                    let changed = entry.operating_strategy.expect("the strategy");
                    *self.strategy(&entry.key) = changed;
                }
                entry.collection
            }
            ShackAct::DeleteEntry(entry) => {
                self.assert_revision(entry.collection, entry.expected_revision);
                if entry.collection == SettingsCollection::ContestKeys {
                    let mut shipped = contest_table().into_iter();
                    let shipped = shipped.find(|one| one.id == entry.key);
                    *self.contest(&entry.key) = shipped.expect("the contest");
                } else {
                    let mut shipped = builtin_operating_strategies().into_iter();
                    match shipped.find(|one| one.name == entry.key) {
                        Some(shipped) => *self.strategy(&entry.key) = shipped,
                        None => self.strategies.retain(|one| one.name != entry.key),
                    }
                }
                entry.collection
            }
            other => panic!("an act of the editor: {other:?}"),
        };
        if collection == SettingsCollection::OperatingStrategies {
            self.strategies_revision += 1;
        } else {
            self.revision += 1;
        }
    }

    #[track_caller]
    fn strategy(&mut self, name: &str) -> &mut OperatingStrategy {
        let mut all = self.strategies.iter_mut();
        all.find(|one| one.name == name).expect("the strategy")
    }

    #[track_caller]
    fn contest(&mut self, id: &str) -> &mut Contest {
        let mut all = self.contests.iter_mut();
        all.find(|one| one.id == id).expect("the contest")
    }

    #[track_caller]
    fn keep_contest(&mut self, id: &str, keys: ContestKeys) {
        let contest = self.contest(id);
        contest.ranking_keys = keys.ranking_keys;
        contest.auto_keys = keys.auto_keys;
        contest.operator_alert_sound = keys.operator_alert_sound;
        contest.highlights = keys.highlights;
    }

    /// The page has given exactly this many acts, and the last is an UpdateEntry of this entry from
    /// the settings' revision, with all of its keys as the settings hold them but for this change.
    #[track_caller]
    pub fn assert_asked(
        &self,
        page: &mut Page,
        count: usize,
        of: &Entry,
        change: impl FnOnce(&mut ContestKeys),
    ) -> ShackAct {
        let act = given(page, count).shack_act();
        let ShackAct::UpdateEntry(entry) = act.clone() else {
            panic!("an UpdateEntry: {act:?}");
        };
        self.assert_revision(entry.collection, entry.expected_revision);
        let mut expected = self.keys(of);
        change(&mut expected);
        let (key, keys) = match of {
            Entry::Strategy(name) => {
                let strategy = entry.operating_strategy.expect("the whole strategy");
                assert_eq!(strategy.name, *name);
                (name, keys_of(strategy))
            }
            Entry::Contest(id) => (id, entry.contest_keys.expect("all of its keys")),
        };
        assert_eq!(entry.key, *key);
        assert_eq!(keys, expected);
        act
    }

    /// The same, and the settings keep it and give their values.
    #[track_caller]
    pub fn take(
        &mut self,
        page: &mut Page,
        count: usize,
        of: &Entry,
        change: impl FnOnce(&mut ContestKeys),
    ) {
        let act = self.assert_asked(page, count, of, change);
        self.keep(act);
        self.give(page);
    }

    /// The page has given exactly this many acts; the settings keep the last and give their values.
    #[track_caller]
    fn take_act(&mut self, page: &mut Page, count: usize) -> ShackAct {
        let act = given(page, count).shack_act();
        self.keep(act.clone());
        self.give(page);
        act
    }
}

/// The page has given exactly this many acts; the last of them.
#[track_caller]
pub fn given(page: &mut Page, count: usize) -> Post {
    page.wait(
        &format!("__wsjtRust.records.posts.length >= {count}"),
        "the page gives the act",
    );
    page.settle();
    let mut posts = page.posts();
    assert_eq!(posts.len(), count, "{posts:?}");
    posts.pop().expect("the last act")
}

/// A request of the editor, for an answer; the page reads no request in an answer.
fn some_request() -> SettingsRequest {
    SettingsRequest::DeleteEntry(DeleteEntry {
        collection: SettingsCollection::OperatingStrategies,
        expected_revision: None,
        key: OWN.into(),
    })
}

pub fn taken() -> AnswerItem {
    AnswerItem::SettingsTaken(SettingsTaken {
        request: some_request(),
    })
}

/// A refusal with this reason, naming this field.
fn refused_for(reason: SettingsRefusal, field: Option<&str>) -> AnswerItem {
    AnswerItem::SettingsRefused(SettingsRefused {
        request: some_request(),
        reason,
        field: field.map(Into::into),
        what_runs: None,
    })
}

/// The refusal of a value that breaks a rule, at this field.
pub fn refused_at(field: &str) -> AnswerItem {
    refused_for(SettingsRefusal::InvalidSettings, Some(field))
}

/// The refusal while a station has selected the strategy ('CL-119-09').
fn refused_as_selected() -> AnswerItem {
    AnswerItem::SettingsRefused(SettingsRefused {
        request: some_request(),
        reason: SettingsRefusal::InUse,
        field: None,
        what_runs: Some(WhatRuns::Selection),
    })
}

pub fn reason_of(answer: &AnswerItem) -> String {
    answer.message().expect("its reason").to_owned()
}

/// The ways a request is not taken, each with its reason: a refusal, a failure and no answer.
pub fn not_taken(refusal: AnswerItem) -> [(Option<AnswerItem>, String); 3] {
    let failure = AnswerItem::SettingsFailed(SettingsFailed {
        request: some_request(),
        reason: SettingsFailure::StorageUnavailable,
        detail: None,
    });
    let reasons = [reason_of(&refusal), reason_of(&failure)];
    let [refused, failed] = reasons;
    [
        (Some(refusal), refused),
        (Some(failure), failed),
        (None, NO_ANSWER.to_owned()),
    ]
}

/// The next act of this name is answered so.
pub fn answer_so(page: &mut Page, name: &str, answer: Option<&AnswerItem>) {
    match answer {
        Some(answer) => answer_with(page, name, answer),
        None => page.no_answer(name),
    }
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
        let on = is_on(page, &highlight_control(class, "highlight_on"));
        assert_eq!(on, entry.on, "{words} on or off");
        let background = highlight_control(class, "highlight_background");
        let background = control_value(page, &background);
        assert_eq!(background.as_ref(), Some(&entry.background), "{words}");
        let up = page.disabled(&highlight_control(class, "highlight_up"));
        assert_eq!(up, Some(at == 0), "{words} up");
        let down = page.disabled(&highlight_control(class, "highlight_down"));
        assert_eq!(down, Some(at + 1 == highlights.len()), "{words} down");
    }
}

/// Whether a switch is on.
fn is_on(page: &mut Page, selector: &str) -> bool {
    page.eval(&format!("__wsjtRust.one({}).checked", quoted(selector))) == Json::Bool(true)
}

/// One line set off, one given a background that asks for white text and one moved up: each shows at
/// once, before the settings give it, and each gives one request with the whole list.
#[track_caller]
fn edit_highlights(page: &mut Page, settings: &mut Settings, of: &Entry) {
    let mut highlights = settings.keys(of).highlights;
    assert_lines(page, &highlights);
    let off = highlights
        .iter_mut()
        .find(|entry| entry.on)
        .expect("a class that is on");
    off.on = false;
    page.click(&highlight_control(off.highlight_class, "highlight_on"));
    assert_lines(page, &highlights);
    settings.take(page, 1, of, |keys| keys.highlights = highlights.clone());

    let last = highlights.last_mut().expect("a line");
    assert_ne!(last.background, WHITE_ON);
    last.background = WHITE_ON.into();
    let class = last.highlight_class;
    let background = highlight_control(class, "highlight_background");
    page.choose(&background, WHITE_ON);
    assert_lines(page, &highlights);
    let named = format!("{} [data-highlight]", highlight_line(class));
    assert_eq!(look(page, &named), Look::on(WHITE_ON, WHITE));
    settings.take(page, 2, of, |keys| keys.highlights = highlights.clone());

    let moved = highlights[2].highlight_class;
    page.click(&highlight_control(moved, "highlight_up"));
    highlights.swap(1, 2);
    assert_lines(page, &highlights);
    settings.take(page, 3, of, |keys| keys.highlights = highlights.clone());
    assert_lines(page, &highlights);
    assert_nothing_selected(page);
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

/// The names of the editor's list, in its order.
fn listed(page: &mut Page) -> Vec<String> {
    page.texts(&format!(
        "{} [data-entry][data-kind] > span:first-child",
        editor()
    ))
}

/// A text typed into the field of a value and given with Enter.
pub fn enter(page: &mut Page, path: &str, text: &str) {
    page.fill(&field(path), text);
    page.key(Key::Enter, 0);
}

/// A click in the middle of the element whose button stays down until the page has taken what came of
/// the press: a person holds it longer than the server needs to answer the text of the field left.
fn click_slowly(page: &mut Page, selector: &str) {
    let centre = page.eval(&format!("__wsjtRust.centre({})", quoted(selector)));
    let at = |name| number(member(&centre, name).expect("a coordinate"));
    let (x, y) = (at("x"), at("y"));
    page.press_at(x, y, "left", 0);
    page.settle();
    page.release_at(x, y, "left", 0);
}

/// Settings is closed by its close control.
pub fn close_settings(page: &mut Page) {
    page.click(&format!("{} {}", drawer(), control("close")));
    page.settle();
    assert!(!page.exists(&drawer()), "closed");
}

/// Settings opens at the editor at once: by a click on the entry of a strategy that was renamed as
/// the settings read it ('CL-010-31'). A tab chosen in the drawer waits for the editor's requests.
fn open_at_the_editor(page: &mut Page) {
    let renamed = RenamedStrategy {
        saved_name: "Casual".into(),
        read_name: "Casual (2)".into(),
    };
    page.shack(vec![ShackValue::RenamedStrategies(vec![renamed])]);
    page.settle();
    page.click(&shack_at(&entry("strategy_renamed")));
    assert_eq!(tab_shown(page), "strategies");
}

/// The shack closes: shackClosing turns true.
fn stops(page: &mut Page) {
    page.shack(vec![ShackValue::ShackClosing(true)]);
    page.settle();
}

fn loses_the_socket(page: &mut Page) {
    page.eval("__wsjtRust.lose()");
    page.settle();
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

/// The strategy of a CreateEntry of operatingStrategies.
#[track_caller]
fn created(act: ShackAct) -> OperatingStrategy {
    let ShackAct::CreateEntry(entry) = act else {
        panic!("a CreateEntry: {act:?}");
    };
    assert_eq!(entry.collection, SettingsCollection::OperatingStrategies);
    entry.operating_strategy.expect("the strategy")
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

/// The act is the DeleteEntry of this key.
#[track_caller]
fn assert_deletes(act: ShackAct, collection: SettingsCollection, key: &str) {
    let ShackAct::DeleteEntry(entry) = act else {
        panic!("a DeleteEntry: {act:?}");
    };
    assert_eq!(entry.collection, collection);
    assert_eq!(entry.key, key);
}

/// The act is the DeleteEntry of this strategy.
#[track_caller]
fn assert_deletes_strategy(act: ShackAct, name: &str) {
    assert_deletes(act, SettingsCollection::OperatingStrategies, name);
}

// --- Copy ------------------------------------------------------------------------------------------

/// The base run: the strategies listed, Default first, the built-ins, the own, then the contests;
/// Copy of Default gives one CreateEntry at once, and once it is taken the copy stands after the
/// operator's own and is the entry shown, its name a field.
// Proves: TC-097-020-P
// Factor: base
#[test]
fn copy_gives_one_create_entry_at_once_and_the_copy_taken_is_shown() {
    let mut settings = Settings::with_own();
    let mut page = settings.open();
    let mut names: Vec<String> = builtin_operating_strategies()
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(names[0], "Default");
    names.push(OWN.into());
    let contests: Vec<String> = contest_table().into_iter().map(|c| c.name).collect();
    assert_eq!(
        listed(&mut page),
        [names.clone(), contests.clone()].concat()
    );

    choose_entry(&mut page, "Default");
    page.click(&editor_control("copy"));
    let copy = created(settings.take_act(&mut page, 1));
    let default = builtin_operating_strategies().remove(0);
    let name = "Default copy".to_owned();
    assert_eq!(copy, OperatingStrategy { name, ..default });

    names.push("Default copy".into());
    assert_eq!(listed(&mut page), [names, contests].concat());
    assert_entry(&mut page, "Default copy");
    assert_eq!(page.disabled(&field("name")), Some(false));
    assert!(
        page.visible(&editor_control("delete")),
        "the operator's own"
    );
    given(&mut page, 1);
    assert_nothing_selected(&mut page);
}

/// The copy has the highlights of the strategy copied, not the shipped ones, in the request and in
/// the editor.
// Proves: TC-097-020-P
// Factor: edit=copied
#[test]
fn a_copy_carries_the_highlights_of_its_strategy() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    page.click(&editor_control("copy"));
    let copy = created(settings.take_act(&mut page, 1));
    let name = format!("{OWN} copy");
    assert_entry(&mut page, &name);
    assert_lines(&mut page, &own_strategy().highlights);
    assert_eq!(
        copy,
        OperatingStrategy {
            name,
            ..own_strategy()
        }
    );
}

// Proves: TC-097-020-N
// Factor: edit=copyRefused
#[test]
fn a_copy_not_taken_shows_its_reason_at_the_list_and_leaves_the_entry_shown() {
    for (answer, reason) in not_taken(refused_for(SettingsRefusal::EntryExists, None)) {
        let settings = Settings::with_own();
        let mut page = settings.open_at_own();
        answer_so(&mut page, "create_entry", answer.as_ref());
        page.click(&editor_control("copy"));
        created(given(&mut page, 1).shack_act());
        assert_eq!(reason_at(&mut page, LIST), reason);
        assert_eq!(reasons(&mut page).len(), 1, "{reason}: there alone");
        assert_entry(&mut page, OWN);
    }
}

// --- A value typed or chosen -------------------------------------------------------------------------

/// One typed value by leaving its field and one by Enter; the leaving after Enter gives nothing more.
// Proves: TC-097-020-P
// Factor: edit=typedValueEdited
#[test]
fn a_typed_value_is_given_by_leaving_its_field_or_by_enter() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    assert!(!page.exists(&editor_control("save")), "no Save");
    page.fill(&field(RETRY), "12");
    page.assert_no_post();
    page.key(Key::Tab, 0);
    settings.take(&mut page, 1, &own(), |k| k.auto_keys.retry_minutes = 12);
    enter(&mut page, MINIMUM_SNR, "-20");
    settings.take(&mut page, 2, &own(), |k| {
        k.ranking_keys.minimum_snr_db = Some(-20);
    });
    page.key(Key::Tab, 0);
    given(&mut page, 2);
    assert_shows(&mut page, RETRY, "12");
    assert_shows(&mut page, MINIMUM_SNR, "-20");
    assert_nothing_selected(&mut page);
}

// Proves: TC-097-020-P
// Factor: edit=typedValueEdited
#[test]
fn in_a_field_of_several_lines_enter_begins_a_line_and_leaving_gives_the_text() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    page.fill(
        &field(DXCC_ENTITIES),
        r#"{"included":[{"kind":"prefix","value":"HB"}],"#,
    );
    page.key(Key::Enter, 0);
    page.type_text(r#""excluded":[]}"#);
    let typed = control_value(&mut page, &field(DXCC_ENTITIES)).unwrap_or_default();
    assert_eq!(typed.lines().count(), 2, "{typed}");
    page.assert_no_post();

    page.key(Key::Tab, 0);
    let strategy = updated(settings.take_act(&mut page, 1), OWN);
    let entities = &strategy.ranking_keys.dxcc_entities;
    let included: Vec<&str> = entities.included.iter().map(|e| &*e.value).collect();
    assert_eq!(included, ["HB"]);
    assert!(entities.excluded.is_empty());
}

/// The rename is given alone, and the editor goes on under the new name.
// Proves: TC-097-020-P
// Factor: edit=typedValueEdited
#[test]
fn after_a_rename_taken_the_editor_goes_on_under_the_new_name() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    enter(&mut page, "name", RENAMED);
    let strategy = updated(settings.take_act(&mut page, 1), OWN);
    let name = RENAMED.to_owned();
    assert_eq!(
        strategy,
        OperatingStrategy {
            name,
            ..own_strategy()
        }
    );
    assert_entry(&mut page, RENAMED);
    let names = listed(&mut page);
    assert!(names.contains(&RENAMED.to_owned()) && !names.contains(&OWN.to_owned()));

    page.click(&field(CQ_WHEN_IDLE));
    let renamed = Entry::Strategy(RENAMED.into());
    settings.take(&mut page, 2, &renamed, |k| {
        k.auto_keys.cq_when_idle = !k.auto_keys.cq_when_idle;
    });
}

/// The own strategy with workedSince of this kind and these dates.
fn with_since(kind: WindowKind, dates: Option<(&str, &str)>) -> Settings {
    Settings::with_own_changed(|own| {
        own.ranking_keys.worked_since = Some(WorkedSince {
            kind,
            first_date: dates.map(|(first, _)| first.into()),
            last_date: dates.map(|(_, last)| last.into()),
        });
    })
}

/// The browser tells a change of a date at every key that leaves it one: none of them gives it.
// Proves: TC-097-020-E
// Factor: edit=typedValueEdited; a date, from the requirement
#[test]
fn a_date_is_given_by_enter_or_by_leaving_and_not_while_it_is_typed() {
    let mut settings = with_since(WindowKind::FromTo, Some(("2026-02-10", "2026-06-20")));
    let mut page = settings.open_at_own();
    let typed = |page: &mut Page, path: &str, before: &str| {
        page.eval(&format!("__wsjtRust.one({}).focus()", quoted(&field(path))));
        page.key(Key::ArrowUp, 0);
        page.key(Key::ArrowUp, 0);
        let typed = control_value(page, &field(path)).unwrap_or_default();
        assert!(!typed.is_empty() && typed != before, "typed: {typed}");
        typed
    };
    let first = typed(&mut page, FIRST_DATE, "2026-02-10");
    page.assert_no_post();
    page.key(Key::Enter, 0);
    settings.take(&mut page, 1, &own(), |k| {
        k.ranking_keys.worked_since.as_mut().unwrap().first_date = Some(first);
    });

    let last = typed(&mut page, LAST_DATE, "2026-06-20");
    given(&mut page, 1);
    page.click(&field(CQ_CALLS));
    settings.take(&mut page, 2, &own(), |k| {
        k.ranking_keys.worked_since.as_mut().unwrap().last_date = Some(last);
    });
}

// Proves: TC-097-020-P
// Factor: edit=choiceMade
#[test]
fn a_choice_and_a_switch_give_one_update_entry_each_at_once() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    let scope = own_strategy().ranking_keys.worked_before_scope;
    assert_ne!(scope, Some(WorkedBeforeScope::ThisBand));
    page.choose(&field("ranking_keys.worked_before_scope"), "this_band");
    settings.take(&mut page, 1, &own(), |k| {
        k.ranking_keys.worked_before_scope = Some(WorkedBeforeScope::ThisBand);
    });
    page.click(&field(CQ_WHEN_IDLE));
    settings.take(&mut page, 2, &own(), |k| {
        k.auto_keys.cq_when_idle = !k.auto_keys.cq_when_idle;
    });
    assert_nothing_selected(&mut page);
}

/// A sound is heard when chosen and Off is not; each gives its request.
// Proves: TC-097-020-P
// Factor: edit=operatorAlertChosen
#[test]
fn an_operator_alert_sound_chosen_is_heard_and_given() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    let sound = field("operator_alert_sound");
    page.choose(&sound, "chime");
    assert_eq!(sounds(&mut page), ["chime"], "heard once when chosen");
    settings.take(&mut page, 1, &own(), |k| {
        k.operator_alert_sound = Some(OperatorAlertSound::Chime);
    });
    pick(&mut page, &sound, "Off");
    settings.take(&mut page, 2, &own(), |k| k.operator_alert_sound = None);
    assert_eq!(sounds(&mut page).len(), 1, "Off is not heard");
}

// --- Delete ------------------------------------------------------------------------------------------

// Proves: TC-097-020-P
// Factor: edit=deleted
#[test]
fn delete_of_an_own_strategy_gives_its_delete_entry() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    page.click(&editor_control("delete"));
    assert_deletes_strategy(settings.take_act(&mut page, 1), OWN);
    assert!(!listed(&mut page).contains(&OWN.to_owned()));
}

// Proves: TC-097-020-E
// Factor: edit=deleted
#[test]
fn a_typed_value_just_left_and_refused_does_not_hold_back_delete() {
    let settings = Settings::with_own();
    let mut page = settings.open_at_own();
    answer_with(
        &mut page,
        "update_entry",
        &refused_at("autoKeys.retryMinutes"),
    );
    page.fill(&field(RETRY), "0");
    click_slowly(&mut page, &editor_control("delete"));
    let names: Vec<String> = page.posts().into_iter().map(|post| post.name).collect();
    assert_eq!(names, ["update_entry", "delete_entry"]);
    assert_deletes_strategy(given(&mut page, 2).shack_act(), OWN);
    let update = page.posts().remove(0).shack_act();
    assert_eq!(updated(update, OWN).auto_keys.retry_minutes, 0);
}

/// The settings have the strategy under its new name when Delete is given.
// Proves: TC-097-020-E
// Factor: edit=deleted; a rename waits, from the requirement
#[test]
fn delete_pressed_while_a_rename_waits_goes_under_the_new_name() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    hold_with(&mut page, "update_entry", &taken());
    enter(&mut page, "name", RENAMED);
    page.click(&editor_control("delete"));
    settings.keep(given(&mut page, 1).shack_act());
    release(&mut page);
    settings.give(&mut page);
    let delete = given(&mut page, 2).shack_act();
    assert_deletes_strategy(delete.clone(), RENAMED);
    settings.keep(delete);
}

/// The change made meanwhile goes with the strategy; where the Delete is not taken, it is given.
// Proves: TC-097-020-E
// Factor: edit=deleted; a change made while Delete waits, from the requirement
#[test]
fn a_change_made_while_delete_waits_is_given_only_where_the_delete_is_not_taken() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    hold_with(&mut page, "delete_entry", &taken());
    page.click(&editor_control("delete"));
    page.click(&field(CQ_WHEN_IDLE));
    settings.keep(given(&mut page, 1).shack_act());
    release(&mut page);
    settings.give(&mut page);
    given(&mut page, 1);
    assert_eq!(reasons(&mut page), Vec::<String>::new());

    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    hold_with(&mut page, "delete_entry", &refused_as_selected());
    page.click(&editor_control("delete"));
    page.click(&field(CQ_WHEN_IDLE));
    given(&mut page, 1);
    release(&mut page);
    settings.take(&mut page, 2, &own(), |k| {
        k.auto_keys.cq_when_idle = !k.auto_keys.cq_when_idle;
    });
}

/// The Delete held is taken, and its answer and the settings' values after it come in either order.
fn take_held_delete(page: &mut Page, settings: &mut Settings, count: usize, values_first: bool) {
    let delete = given(page, count).shack_act();
    assert_deletes_strategy(delete.clone(), OWN);
    settings.keep(delete);
    if values_first {
        settings.give(page);
        release(page);
    } else {
        release(page);
        settings.give(page);
    }
}

/// Default, or the entry chosen while the Delete waited.
// Proves: TC-097-020-E
// Factor: edit=deleted; what shows after it, from the requirement
#[test]
fn after_a_delete_taken_the_editor_shows_default_or_the_entry_chosen_meanwhile() {
    let other = builtin_operating_strategies().remove(1).name;
    for chosen in [None, Some(other.as_str())] {
        for values_first in [false, true] {
            let mut settings = Settings::with_own();
            let mut page = settings.open_at_own();
            hold_with(&mut page, "delete_entry", &taken());
            page.click(&editor_control("delete"));
            if let Some(name) = chosen {
                choose_entry(&mut page, name);
            }
            take_held_delete(&mut page, &mut settings, 1, values_first);
            assert_entry(&mut page, chosen.unwrap_or("Default"));
            assert!(!listed(&mut page).contains(&OWN.to_owned()));
            assert_eq!(reasons(&mut page), Vec::<String>::new());
            given(&mut page, 1);
        }
    }
}

/// The strategy Copy was pressed at is gone: nothing is copied, not the entry shown instead either.
/// The Delete waits for its answer, or still to be given after a change.
// Proves: TC-097-020-E
// Factor: edit=deleted; Copy pressed while Delete waits, from the requirement
#[test]
fn a_copy_pressed_while_the_delete_of_its_strategy_waits_copies_nothing_once_it_is_taken() {
    for is_after_a_change in [false, true] {
        for values_first in [false, true] {
            let mut settings = Settings::with_own();
            let mut page = if is_after_a_change {
                retry_awaited(&settings, &taken())
            } else {
                settings.open_at_own()
            };
            hold_with(&mut page, "delete_entry", &taken());
            page.click(&editor_control("delete"));
            page.click(&editor_control("copy"));
            let mut count = 1;
            if is_after_a_change {
                settings.keep(given(&mut page, 1).shack_act());
                release(&mut page);
                settings.give(&mut page);
                count = 2;
            }
            take_held_delete(&mut page, &mut settings, count, values_first);
            given(&mut page, count);
            assert_entry(&mut page, "Default");
            assert_eq!(reasons(&mut page), Vec::<String>::new());
        }
    }
}

/// Delete's refusal and that of a rename, each with what runs.
// Proves: TC-097-020-N
// Factor: edit=selectedDeleted
#[test]
fn the_refusal_to_delete_or_rename_a_selected_strategy_shows() {
    let answer = refused_as_selected();
    for name in ["delete_entry", "update_entry"] {
        let mut page = Settings::with_own().open_at_own();
        answer_with(&mut page, name, &answer);
        let at = if name == "delete_entry" {
            page.click(&editor_control("delete"));
            LIST
        } else {
            enter(&mut page, "name", RENAMED);
            "name"
        };
        assert_eq!(given(&mut page, 1).name, name);
        let runs = in_words(&mut page, "what_runs", "selection");
        let shown = reason_at(&mut page, at);
        assert!(shown.contains(&reason_of(&answer)), "{shown}");
        assert!(shown.contains(&runs), "{runs} in {shown}");
        assert!(listed(&mut page).contains(&OWN.to_owned()));
    }
}

// --- A built-in and a contest ------------------------------------------------------------------------

// Proves: TC-097-020-N
// Factor: edit=builtinEdited
#[test]
fn a_built_in_keeps_its_name_and_has_no_delete() {
    let mut page = opened();
    choose_entry(&mut page, "Default");
    assert_name_fixed(&mut page);
}

/// The name of the entry shown is not edited, and it has no Delete.
#[track_caller]
fn assert_name_fixed(page: &mut Page) {
    let fixed = page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({}); return !e || e.disabled || e.readOnly; }})()",
        quoted(&field("name"))
    ));
    assert_eq!(fixed, Json::Bool(true), "its name is not edited");
    assert!(!page.visible(&editor_control("delete")), "no Delete");
}

/// A switch, a highlight and a typed value of an entry are changed and Settings is closed without
/// anything else: each was given, and the next opening shows them as the settings give them.
#[track_caller]
fn assert_edited_in_place(name: &str, of: &Entry) {
    let mut settings = Settings::with_own();
    let mut page = settings.open();
    choose_entry(&mut page, name);
    page.click(&field(CQ_WHEN_IDLE));
    settings.take(&mut page, 1, of, |k| {
        k.auto_keys.cq_when_idle = !k.auto_keys.cq_when_idle;
    });
    let class = settings.keys(of).highlights[0].highlight_class;
    page.click(&highlight_control(class, "highlight_on"));
    settings.take(&mut page, 2, of, |k| {
        k.highlights[0].on = !k.highlights[0].on;
    });
    let minutes = settings.keys(of).auto_keys.retry_minutes + 1;
    page.fill(&field(RETRY), &minutes.to_string());
    close_settings(&mut page);
    settings.take(&mut page, 3, of, |k| k.auto_keys.retry_minutes = minutes);

    open_tab(&mut page, "strategies");
    choose_entry(&mut page, name);
    let keys = settings.keys(of);
    let is_idle = is_on(&mut page, &field(CQ_WHEN_IDLE));
    assert_eq!(is_idle, keys.auto_keys.cq_when_idle);
    assert_lines(&mut page, &keys.highlights);
    assert_shows(&mut page, RETRY, &minutes.to_string());
    given(&mut page, 3);
    assert_nothing_selected(&mut page);
}

// Proves: TC-097-020-P
// Factor: edit=builtinEdited
#[test]
fn a_built_in_is_changed_in_place_and_shows_it_at_the_next_opening() {
    assert_edited_in_place("Default", &Entry::Strategy("Default".into()));
}

// Proves: TC-097-020-P
// Factor: edit=contestKeysEdited
#[test]
fn a_contests_keys_are_changed_in_place_and_show_it_at_the_next_opening() {
    let (name, of) = first_contest();
    assert_edited_in_place(&name, &of);
}

// Proves: TC-097-020-N
// Factor: edit=contestKeysEdited
#[test]
fn a_contest_keeps_its_name_and_has_no_delete_and_no_copy() {
    let mut page = opened();
    choose_entry(&mut page, &first_contest().0);
    assert_name_fixed(&mut page);
    assert!(!page.visible(&editor_control("copy")), "not copied");
}

// --- Factory reset -----------------------------------------------------------------------------------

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
    let before = page.posts().len();
    page.click(&format!("{question} {}", control("factory_reset")));
    assert!(!page.exists(&question), "answered");
    assert!(page.posts().len() <= before + 1, "one request at most");
}

// Proves: TC-097-020-P
// Factor: edit=factoryReset
#[test]
fn factory_reset_asks_first_then_gives_the_delete_entry_of_the_built_in() {
    let mut page = opened();
    choose_entry(&mut page, "Default");
    page.click(&editor_control("factory_reset"));
    page.assert_no_post();
    let cancel = format!("{} {}", overlay("factory_reset"), control("cancel"));
    page.click(&shack_at(&cancel));
    page.assert_no_post();
    reset_chosen(&mut page, "Default");
    assert_deletes_strategy(given(&mut page, 1).shack_act(), "Default");
}

/// Once the settings have set the built-in back, its lines are the shipped ones.
// Proves: TC-097-020-P
// Factor: edit=factoryReset
#[test]
fn factory_reset_shows_the_shipped_highlights_of_the_built_in() {
    let mut settings = Settings::with_own();
    let shipped = settings.strategies[0].highlights.clone();
    settings.strategies[0].highlights = changed(shipped.clone());
    let mut page = settings.open();
    choose_entry(&mut page, "Default");
    assert_lines(&mut page, &changed(shipped.clone()));
    reset_chosen(&mut page, "Default");
    settings.take_act(&mut page, 1);
    assert_lines(&mut page, &shipped);
}

/// The reset is given whatever became of the changes before it, and the value refused goes, with its
/// reason, as the reset is given: also where that value still waited when the reset was confirmed.
// Proves: TC-097-020-E
// Factor: edit=factoryReset; a value refused before it, from the requirement
#[test]
fn a_factory_reset_given_takes_a_refused_value_away() {
    for waits in [false, true] {
        let settings = Settings::with_own();
        let mut page = settings.open();
        choose_entry(&mut page, "Default");
        let minutes = control_value(&mut page, &field(RETRY)).expect("a value");
        let refusal = refused_at("autoKeys.retryMinutes");
        hold_with(&mut page, "update_entry", &refusal);
        hold_with(&mut page, "delete_entry", &taken());
        enter(&mut page, RETRY, "0");
        given(&mut page, 1);
        if !waits {
            release(&mut page);
            assert_eq!(reason_at(&mut page, RETRY), reason_of(&refusal));
        }
        reset_chosen(&mut page, "Default");
        if waits {
            given(&mut page, 1);
            release(&mut page);
        }
        assert_deletes_strategy(given(&mut page, 2).shack_act(), "Default");
        assert_shows(&mut page, RETRY, &minutes);
        assert_eq!(reasons(&mut page), Vec::<String>::new());
    }
}

/// Its keys and its highlights are the shipped ones again.
// Proves: TC-097-020-P
// Factor: edit=contestKeysReset
#[test]
fn a_contests_keys_are_reset_by_a_delete_entry_of_contest_keys() {
    let mut settings = Settings::with_own();
    let shipped = settings.contests[0].clone();
    settings.contests[0].highlights = changed(shipped.highlights.clone());
    let mut page = settings.open();
    choose_entry(&mut page, &shipped.name);
    assert_lines(&mut page, &changed(shipped.highlights.clone()));
    reset_chosen(&mut page, &shipped.name);
    let act = settings.take_act(&mut page, 1);
    assert_deletes(act, SettingsCollection::ContestKeys, &shipped.id);
    assert_lines(&mut page, &shipped.highlights);
}

// --- A value refused ---------------------------------------------------------------------------------

/// The value stays at its control with its reason, a change of another group goes without it, and it
/// is gone once another entry was open.
// Proves: TC-097-020-N
// Factor: edit=refusedValue
#[test]
fn a_value_not_taken_stays_with_its_reason_until_another_entry_was_open() {
    for (answer, reason) in not_taken(refused_at("autoKeys.retryMinutes")) {
        let mut settings = Settings::with_own();
        let mut page = settings.open_at_own();
        let minutes = control_value(&mut page, &field(RETRY)).expect("a value");
        answer_so(&mut page, "update_entry", answer.as_ref());
        enter(&mut page, RETRY, "0");
        settings.assert_asked(&mut page, 1, &own(), |k| k.auto_keys.retry_minutes = 0);
        assert_shows(&mut page, RETRY, "0");
        assert_eq!(reason_at(&mut page, RETRY), reason);

        page.click(&field(CQ_WHEN_IDLE));
        settings.take(&mut page, 2, &own(), |k| {
            k.auto_keys.cq_when_idle = !k.auto_keys.cq_when_idle;
        });
        assert_shows(&mut page, RETRY, "0");
        assert_eq!(reason_at(&mut page, RETRY), reason);

        choose_entry(&mut page, "Default");
        assert_entry(&mut page, "Default");
        choose_entry(&mut page, OWN);
        assert_entry(&mut page, OWN);
        assert_shows(&mut page, RETRY, &minutes);
        assert_eq!(reasons(&mut page), Vec::<String>::new());
        given(&mut page, 2);
    }
}

/// Settings stays open behind the question, its control at the settings' value.
// Proves: TC-097-020-E
// Factor: edit=refusedValue; the question for new settings shows before the answer, from the requirement
#[test]
fn a_value_not_taken_after_the_question_for_new_settings_shows_its_reason_in_the_result_line() {
    for (answer, reason) in not_taken(refused_at("autoKeys.retryMinutes")) {
        let settings = Settings::with_own();
        let mut page = settings.open_at_own();
        let minutes = control_value(&mut page, &field(RETRY)).expect("a value");
        assert_ne!(minutes, "0");
        hold_with(
            &mut page,
            "update_entry",
            answer.as_ref().unwrap_or(&taken()),
        );
        enter(&mut page, RETRY, "0");
        given(&mut page, 1);
        ask_on_the_open_socket(&mut page);
        assert!(page.visible(&question()), "inconclusive: nothing asks");
        assert_shows(&mut page, RETRY, &minutes);
        assert_eq!(result(&mut page), "", "not answered yet");

        if answer.is_some() {
            release(&mut page);
        } else {
            page.eval("__wsjtRust.failHeld()");
            page.settle();
        }
        assert_eq!(result(&mut page), reason);
        assert_shows(&mut page, RETRY, &minutes);
        assert_eq!(reasons(&mut page), Vec::<String>::new(), "{reason}");
        given(&mut page, 1);
    }
}

/// The settings name an entry of the list inside the value; corrected and taken, the reason goes.
// Proves: TC-097-020-N
// Factor: edit=refusedValue; a field inside a value, from the requirement
#[test]
fn a_refusal_of_a_part_of_a_value_shows_at_the_field_of_the_value() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    let refusal = refused_at("rankingKeys.states.included[1]");
    answer_with(&mut page, "update_entry", &refusal);
    let states = "ranking_keys.states";
    let included = format!("{} input", field(states));
    page.fill(&included, "ZZ");
    page.key(Key::Enter, 0);
    settings.assert_asked(&mut page, 1, &own(), |k| {
        k.ranking_keys.states.included = vec!["ZZ".into()];
    });
    assert_eq!(reason_at(&mut page, states), reason_of(&refusal));

    page.fill(&included, "CA");
    page.key(Key::Enter, 0);
    settings.take(&mut page, 2, &own(), |k| {
        k.ranking_keys.states.included = vec!["CA".into()];
    });
    assert_eq!(reasons(&mut page), Vec::<String>::new());
}

/// What the operator presses to leave the strategy shown: another entry, or Copy.
const LEAVINGS: [&str; 2] = ["another entry", "Copy"];

fn press_leaving(page: &mut Page, leaving: &str) {
    if leaving == "Copy" {
        page.click(&editor_control("copy"));
    } else {
        choose_entry(page, "Default");
    }
}

/// The leaving went through: the other entry shows, or the copy of the strategy as the settings hold
/// it was asked for as the act of this number.
#[track_caller]
fn assert_left(page: &mut Page, settings: &Settings, leaving: &str, count: usize) {
    if leaving == "Copy" {
        let copy = created(given(page, count).shack_act());
        assert_eq!(copy.name, format!("{OWN} copy"));
        assert_eq!(keys_of(copy), settings.keys(&own()));
    } else {
        assert_eq!(page.posts().len(), count - 1);
        assert_entry(page, "Default");
    }
}

/// The very press leaves the field, whose text is then not taken, or refused by the field itself: the
/// strategy stays with the reason, and the next press goes through.
// Proves: TC-097-020-N
// Factor: edit=refusedValue; another entry or Copy pressed from the field, from the requirement
#[test]
fn a_press_that_leaves_a_refused_value_goes_through_only_the_next_time() {
    for leaving in LEAVINGS {
        let mut cases: Vec<_> = not_taken(refused_at("autoKeys.retryMinutes"))
            .into_iter()
            .map(|(answer, reason)| ("0", 1, answer, reason))
            .collect();
        let of_the_field = "Retry after minutes must be a number".to_owned();
        cases.push(("1x", 0, None, of_the_field));
        for (text, given_first, answer, reason) in cases {
            let settings = Settings::with_own();
            let mut page = settings.open_at_own();
            if given_first == 1 {
                answer_so(&mut page, "update_entry", answer.as_ref());
            }
            page.fill(&field(RETRY), text);
            press_leaving(&mut page, leaving);
            page.settle();
            assert_eq!(page.posts().len(), given_first, "{leaving}: {reason}");
            assert_entry(&mut page, OWN);
            assert_shows(&mut page, RETRY, text);
            assert_eq!(reason_at(&mut page, RETRY), reason, "{leaving}");

            press_leaving(&mut page, leaving);
            assert_left(&mut page, &settings, leaving, given_first + 1);
        }
    }
}

/// A text the field refuses itself gives nothing and stays with its reason, whatever is answered for
/// another value, of its group where it has one; that request carries the settings' value of its key.
// Proves: TC-097-020-N
// Factor: edit=refusedValue; a text the field refuses itself, from the requirement
#[test]
fn a_text_the_field_refuses_stays_with_its_reason_while_another_value_is_taken() {
    for (path, text, says) in [
        (LEAVE_CALLS, "4x", "Leave after calls must be a number"),
        (DXCC_ENTITIES, "HB, DL", "DXCC entities"),
        (DXCC_ENTITIES, r#"{"included":[]}"#, "DXCC entities"),
    ] {
        let mut settings = Settings::with_own();
        let mut page = settings.open_at_own();
        page.fill(&field(path), text);
        page.key(Key::Tab, 0);
        page.assert_no_post();
        assert_shows(&mut page, path, text);
        let reason = reason_at(&mut page, path);
        assert!(reason.contains(says), "{says} in {reason}");

        enter(&mut page, LEAVE_CALLS_HEARD, "6");
        settings.take(&mut page, 1, &own(), |k| {
            k.auto_keys.leave_calls_heard = Some(6);
        });
        assert_shows(&mut page, path, text);
        assert_eq!(reason_at(&mut page, path), reason);
    }
}

// --- Values valid only together ----------------------------------------------------------------------

// Proves: TC-097-020-P
// Factor: edit=keysValidTogether
#[test]
fn region_selected_waits_at_its_control_for_a_continent_and_is_taken_with_it() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    let refusal = refused_at("rankingKeys.regionContinents");
    answer_with(&mut page, "update_entry", &refusal);
    page.choose(&field(REGION), "selected");
    settings.assert_asked(&mut page, 1, &own(), |k| {
        k.ranking_keys.region = Some(RegionKind::Selected);
    });
    assert_shows(&mut page, REGION, "selected");
    assert_eq!(reason_at(&mut page, CONTINENTS), reason_of(&refusal));
    assert_eq!(reasons(&mut page).len(), 1, "there alone");

    page.click(&format!("{} [aria-label=eu]", field(CONTINENTS)));
    settings.take(&mut page, 2, &own(), |k| {
        k.ranking_keys.region = Some(RegionKind::Selected);
        k.ranking_keys.region_continents = vec![Continent::Eu];
    });
    assert_eq!(reasons(&mut page), Vec::<String>::new());
    assert_shows(&mut page, REGION, "selected");
}

/// leaveMode untilLogged without the numbers of calls.
fn until_logged(keys: &mut AutoKeys) {
    keys.leave_mode = LeaveMode::UntilLogged;
    keys.leave_calls = None;
    keys.leave_calls_heard = None;
}

// Proves: TC-097-020-P
// Factor: edit=keysValidTogether
#[test]
fn until_logged_takes_the_numbers_of_calls_away_and_is_taken_with_its_minutes() {
    let mut settings = Settings::with_own();
    assert_eq!(own_strategy().auto_keys.leave_mode, LeaveMode::Calls);
    let mut page = settings.open_at_own();
    let refusal = refused_at("autoKeys.goneMinutes");
    answer_with(&mut page, "update_entry", &refusal);
    page.choose(&field(LEAVE_MODE), "until_logged");
    settings.assert_asked(&mut page, 1, &own(), |k| until_logged(&mut k.auto_keys));
    assert_shows(&mut page, LEAVE_MODE, "until_logged");
    assert_shows(&mut page, LEAVE_CALLS, "");
    assert_shows(&mut page, LEAVE_CALLS_HEARD, "");
    assert_eq!(reason_at(&mut page, GONE_MINUTES), reason_of(&refusal));

    enter(&mut page, GONE_MINUTES, "5");
    settings.take(&mut page, 2, &own(), |k| {
        until_logged(&mut k.auto_keys);
        k.auto_keys.gone_minutes = Some(5);
    });
    assert_eq!(reasons(&mut page), Vec::<String>::new());
}

/// The day is set as the calendar of the browser sets it, and given with Enter.
fn enter_date(page: &mut Page, path: &str, day: &str) {
    let before = page.posts().len();
    page.choose(&field(path), day);
    assert_eq!(page.posts().len(), before, "not while it is typed");
    page.key(Key::Enter, 0);
}

/// The one reason of the group moves from the first date to the last.
// Proves: TC-097-020-E
// Factor: edit=keysValidTogether; workedSince fromTo, from the requirement
#[test]
fn worked_since_from_to_shows_its_reason_at_the_date_that_is_missing() {
    let mut settings = with_since(WindowKind::All, None);
    let mut page = settings.open_at_own();
    let first = refused_at("rankingKeys.workedSince.firstDate");
    let last = refused_at("rankingKeys.workedSince.lastDate");
    let since = |first: Option<&str>, last: Option<&str>| WorkedSince {
        kind: WindowKind::FromTo,
        first_date: first.map(Into::into),
        last_date: last.map(Into::into),
    };
    answer_with(&mut page, "update_entry", &first);
    page.choose(&field(SINCE_KIND), "from_to");
    settings.assert_asked(&mut page, 1, &own(), |k| {
        k.ranking_keys.worked_since = Some(since(None, None));
    });
    assert_eq!(reason_at(&mut page, FIRST_DATE), reason_of(&first));
    assert_eq!(reasons(&mut page).len(), 1);

    answer_with(&mut page, "update_entry", &last);
    enter_date(&mut page, FIRST_DATE, "2026-01-01");
    settings.assert_asked(&mut page, 2, &own(), |k| {
        k.ranking_keys.worked_since = Some(since(Some("2026-01-01"), None));
    });
    assert_eq!(reason_at(&mut page, LAST_DATE), reason_of(&last));
    assert_eq!(reasons(&mut page).len(), 1, "one reason of the group");

    enter_date(&mut page, LAST_DATE, "2026-06-30");
    settings.take(&mut page, 3, &own(), |k| {
        k.ranking_keys.worked_since = Some(since(Some("2026-01-01"), Some("2026-06-30")));
    });
    assert_eq!(reasons(&mut page), Vec::<String>::new());
}

/// Back at the choice before, the values it has show again as the settings give them and are carried,
/// and the reason of a value that is gone goes with it.
// Proves: TC-097-020-E
// Factor: edit=keysValidTogether; the choice before is made again, from the requirement
#[test]
fn a_value_taken_away_shows_again_with_the_choice_that_has_it() {
    let settings = Settings::with_own();
    let mut page = settings.open_at_own();
    let calls = control_value(&mut page, &field(LEAVE_CALLS)).expect("a number");
    assert_ne!(calls, "");
    let refusal = refused_at("autoKeys.goneMinutes");
    answer_with(&mut page, "update_entry", &refusal);
    hold_with(&mut page, "update_entry", &taken());
    page.choose(&field(LEAVE_MODE), "until_logged");
    given(&mut page, 1);
    assert_shows(&mut page, LEAVE_CALLS, "");
    page.choose(&field(LEAVE_MODE), "calls");
    settings.assert_asked(&mut page, 2, &own(), |_| {});
    assert_shows(&mut page, LEAVE_CALLS, &calls);
    assert_eq!(reasons(&mut page), Vec::<String>::new(), "at once");
}

// Proves: TC-097-020-N
// Factor: edit=keysValidTogether; a value the choice does not have, from the requirement
#[test]
fn a_value_typed_that_the_choice_does_not_have_is_given_and_refused_as_any_other() {
    let settings = Settings::with_own();
    let mut page = settings.open_at_own();
    let refusal = refused_at("autoKeys.goneMinutes");
    answer_with(&mut page, "update_entry", &refusal);
    enter(&mut page, GONE_MINUTES, "5");
    settings.assert_asked(&mut page, 1, &own(), |k| {
        k.auto_keys.gone_minutes = Some(5);
    });
    assert_shows(&mut page, GONE_MINUTES, "5");
    assert_eq!(reason_at(&mut page, GONE_MINUTES), reason_of(&refusal));
}

// --- One request at a time ---------------------------------------------------------------------------

/// The page at the own strategy with the retry minutes given as 12 and held for this answer.
fn retry_awaited(settings: &Settings, answer: &AnswerItem) -> Page {
    let mut page = settings.open_at_own();
    hold_with(&mut page, "update_entry", answer);
    enter(&mut page, RETRY, "12");
    settings.assert_asked(&mut page, 1, &own(), |k| k.auto_keys.retry_minutes = 12);
    page
}

/// The second waits for the answer and for the values after it, whichever comes first; both show
/// meanwhile.
// Proves: TC-097-020-P
// Factor: edit=changedWhileAwaited
#[test]
fn a_change_made_while_one_waits_goes_after_it_with_the_new_revision_and_carries_both() {
    for are_values_first in [false, true] {
        let mut settings = Settings::with_own();
        let mut page = retry_awaited(&settings, &taken());
        enter(&mut page, CQ_CALLS, "7");
        settings.keep(given(&mut page, 1).shack_act());
        assert_shows(&mut page, RETRY, "12");
        assert_shows(&mut page, CQ_CALLS, "7");
        if are_values_first {
            settings.give(&mut page);
            given(&mut page, 1);
            release(&mut page);
        } else {
            release(&mut page);
            given(&mut page, 1);
            settings.give(&mut page);
        }
        settings.take(&mut page, 2, &own(), |k| k.auto_keys.cq_calls = 7);
        assert_eq!(settings.keys(&own()).auto_keys.retry_minutes, 12);
        assert_shows(&mut page, RETRY, "12");
        assert_shows(&mut page, CQ_CALLS, "7");
    }
}

/// A setting was taken just before, and its revision comes only after the first change of the contest
/// is answered: that revision is not the one after the contest's change.
// Proves: TC-097-020-E
// Factor: edit=changedWhileAwaited; of a contest, the values of a setting taken before come between, from the requirement
#[test]
fn a_change_of_a_contest_waits_for_the_values_after_the_one_before_it_not_for_those_of_a_setting() {
    let mut settings = Settings::with_own();
    let (name, of) = first_contest();
    let mut page = open_shack(settings.in_shack(shack_base()));
    open_tab(&mut page, "shack");
    type_in(&mut page, &setting("callsign"), "HB9XYZ");
    assert_eq!(given(&mut page, 1).name, "save_shack");
    settings.revision += 1;
    page.click(&tab("strategies"));
    choose_entry(&mut page, &name);

    hold_with(&mut page, "update_entry", &taken());
    let minutes = settings.keys(&of).auto_keys.retry_minutes + 1;
    enter(&mut page, RETRY, &minutes.to_string());
    page.click(&field(CQ_WHEN_IDLE));
    let first = settings.assert_asked(&mut page, 2, &of, |k| {
        k.auto_keys.retry_minutes = minutes;
    });
    let after_the_setting = settings.values();
    settings.keep(first);
    release(&mut page);
    given(&mut page, 2);
    page.shack(after_the_setting);
    page.settle();
    given(&mut page, 2);

    settings.give(&mut page);
    settings.take(&mut page, 3, &of, |k| {
        k.auto_keys.cq_when_idle = !k.auto_keys.cq_when_idle;
    });
    assert_eq!(settings.keys(&of).auto_keys.retry_minutes, minutes);
    assert_eq!(reasons(&mut page), Vec::<String>::new());
}

/// One change waits for the Copy or the Delete, another for that change: neither is a next request
/// where the reason shows, at the list or, with Settings closed as it comes, in the result line.
// Proves: TC-097-020-N
// Factor: edit=copyRefused; changes that wait, from the requirement
// Factor: edit=selectedDeleted; changes that wait, from the requirement
#[test]
fn the_reason_of_a_refused_copy_or_delete_stays_while_changes_that_waited_are_given() {
    for (press, name, refusal) in [
        (
            "copy",
            "create_entry",
            refused_for(SettingsRefusal::EntryExists, None),
        ),
        ("delete", "delete_entry", refused_as_selected()),
    ] {
        for is_closed in [false, true] {
            let what = format!("{press}, closed: {is_closed}");
            let shown = |page: &mut Page| {
                if is_closed {
                    result(page)
                } else {
                    reason_at(page, LIST)
                }
            };
            let mut settings = Settings::with_own();
            let mut page = settings.open_at_own();
            hold_with(&mut page, name, &refusal);
            hold_with(&mut page, "update_entry", &taken());
            page.click(&editor_control(press));
            enter(&mut page, RETRY, "12");
            assert_eq!(given(&mut page, 1).name, name);
            if is_closed {
                close_settings(&mut page);
            }
            release(&mut page);
            let first = settings.assert_asked(&mut page, 2, &own(), |k| {
                k.auto_keys.retry_minutes = 12;
            });
            let reason = shown(&mut page);
            assert!(reason.contains(&reason_of(&refusal)), "{what}: {reason}");

            if is_closed {
                open_at_the_editor(&mut page);
                assert_entry(&mut page, OWN);
            }
            enter(&mut page, CQ_CALLS, "7");
            given(&mut page, 2);
            assert_eq!(shown(&mut page), reason, "{what}: the second waits");

            settings.keep(first);
            release(&mut page);
            settings.give(&mut page);
            settings.take(&mut page, 3, &own(), |k| k.auto_keys.cq_calls = 7);
            assert_eq!(shown(&mut page), reason, "{what}: the second is given");
        }
    }
}

/// The change that waited carries the refused value where it is of its group alone.
// Proves: TC-097-020-E
// Factor: edit=changedWhileAwaited; the first is refused, from the requirement
#[test]
fn a_change_that_waited_carries_a_refused_value_of_its_group_alone() {
    let refusal = refused_at("autoKeys.leaveCalls");
    for is_of_the_group in [true, false] {
        let mut settings = Settings::with_own();
        let mut page = settings.open_at_own();
        hold_with(&mut page, "update_entry", &refusal);
        enter(&mut page, LEAVE_CALLS, "0");
        let second = if is_of_the_group {
            LEAVE_CALLS_HEARD
        } else {
            CQ_CALLS
        };
        enter(&mut page, second, "7");
        given(&mut page, 1);
        release(&mut page);
        settings.take(&mut page, 2, &own(), |k| {
            if is_of_the_group {
                k.auto_keys.leave_calls = Some(0);
                k.auto_keys.leave_calls_heard = Some(7);
            } else {
                k.auto_keys.cq_calls = 7;
            }
        });
        let reason = reason_at(&mut page, LEAVE_CALLS);
        if is_of_the_group {
            assert_eq!(reason, "", "taken with the second");
        } else {
            assert_eq!(reason, reason_of(&refusal), "it stands");
        }
        assert_shows(&mut page, LEAVE_CALLS, "0");
    }
}

/// Another entry opens, and Copy is given, once the change is taken; the copy has the changed value.
/// After a refusal the strategy stays with the reason, and the next press goes through.
// Proves: TC-097-020-E
// Factor: edit=changedWhileAwaited; another entry or Copy pressed, from the requirement
#[test]
fn another_entry_or_copy_pressed_while_a_change_waits_goes_through_once_it_is_taken() {
    for leaving in LEAVINGS {
        let mut settings = Settings::with_own();
        let mut page = retry_awaited(&settings, &taken());
        press_leaving(&mut page, leaving);
        settings.keep(given(&mut page, 1).shack_act());
        assert_entry(&mut page, OWN);
        release(&mut page);
        settings.give(&mut page);
        assert_left(&mut page, &settings, leaving, 2);

        let settings = Settings::with_own();
        let refusal = refused_at("autoKeys.retryMinutes");
        let mut page = retry_awaited(&settings, &refusal);
        press_leaving(&mut page, leaving);
        release(&mut page);
        given(&mut page, 1);
        assert_entry(&mut page, OWN);
        assert_shows(&mut page, RETRY, "12");
        assert_eq!(reason_at(&mut page, RETRY), reason_of(&refusal));
        press_leaving(&mut page, leaving);
        assert_left(&mut page, &settings, leaving, 2);
    }
}

/// The value refused is changed again, or taken away by a choice, before its refusal comes: its
/// reason shows neither in the editor nor in the result line, and another entry chosen meanwhile is
/// held back all the same.
// Proves: TC-097-020-E
// Factor: edit=changedWhileAwaited; the first is refused and changed again meanwhile, from the requirement
#[test]
fn a_refused_value_changed_again_meanwhile_shows_no_reason_and_holds_back_another_entry() {
    for (is_typed_again, is_closed) in [(true, false), (true, true), (false, false), (false, true)]
    {
        let mut settings = Settings::with_own();
        let mut page = settings.open_at_own();
        hold_with(
            &mut page,
            "update_entry",
            &refused_at("autoKeys.leaveCalls"),
        );
        hold_with(&mut page, "update_entry", &taken());
        enter(&mut page, LEAVE_CALLS, "0");
        if is_typed_again {
            enter(&mut page, LEAVE_CALLS, "5");
        } else {
            page.choose(&field(LEAVE_MODE), "until_logged");
        }
        if is_closed {
            close_settings(&mut page);
        } else {
            choose_entry(&mut page, "Default");
        }
        given(&mut page, 1);
        release(&mut page);
        let act = settings.assert_asked(&mut page, 2, &own(), |k| {
            if is_typed_again {
                k.auto_keys.leave_calls = Some(5);
            } else {
                until_logged(&mut k.auto_keys);
            }
        });
        assert_eq!(result(&mut page), "");
        assert_eq!(reasons(&mut page), Vec::<String>::new());
        settings.keep(act);
        release(&mut page);
        settings.give(&mut page);
        assert_eq!(result(&mut page), "");
        if !is_closed {
            assert_entry(&mut page, OWN);
            choose_entry(&mut page, "Default");
            assert_entry(&mut page, "Default");
        }
        given(&mut page, 2);
    }
}

/// A change made without a socket waits for the settings' values and goes with their revision.
// Proves: TC-097-020-E
// Factor: edit=changedWhileAwaited; the socket alone is lost, from the requirement
#[test]
fn a_change_made_while_the_socket_is_lost_waits_for_the_values_of_the_next_one() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    loses_the_socket(&mut page);
    page.click(&field(CQ_WHEN_IDLE));
    page.assert_no_post();
    // Another page has changed them meanwhile.
    settings.strategies_revision += 1;
    settings.give_on_a_new_socket(&mut page);
    settings.take(&mut page, 1, &own(), |k| {
        k.auto_keys.cq_when_idle = !k.auto_keys.cq_when_idle;
    });
    assert_eq!(reasons(&mut page), Vec::<String>::new());
}

/// The settings took the rename, and only its answer was lost.
// Proves: TC-097-020-E
// Factor: edit=typedValueEdited; a rename taken without an answer, from the requirement
#[test]
fn a_rename_left_without_an_answer_and_taken_goes_on_under_the_new_name() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    page.no_answer("update_entry");
    enter(&mut page, "name", RENAMED);
    let act = given(&mut page, 1).shack_act();
    assert_eq!(reason_at(&mut page, "name"), NO_ANSWER);
    settings.keep(act);
    settings.give(&mut page);
    assert_entry(&mut page, RENAMED);
    assert_eq!(reasons(&mut page), Vec::<String>::new());
    page.click(&field(CQ_WHEN_IDLE));
    let renamed = Entry::Strategy(RENAMED.into());
    settings.take(&mut page, 2, &renamed, |k| {
        k.auto_keys.cq_when_idle = !k.auto_keys.cq_when_idle;
    });
}

// --- Settings closed ---------------------------------------------------------------------------------

/// The second change is still given; opened meanwhile, the editor is at the strategy it belongs to,
/// and once none waits each opening begins at Default.
// Proves: TC-097-020-P
// Factor: edit=closedWhileAwaited
#[test]
fn a_change_that_waits_is_given_after_settings_is_closed() {
    for is_opened_meanwhile in [false, true] {
        let mut settings = Settings::with_own();
        let mut page = retry_awaited(&settings, &taken());
        enter(&mut page, CQ_CALLS, "7");
        close_settings(&mut page);
        if is_opened_meanwhile {
            open_at_the_editor(&mut page);
            assert_entry(&mut page, OWN);
            assert_shows(&mut page, CQ_CALLS, "7");
        }
        settings.keep(given(&mut page, 1).shack_act());
        release(&mut page);
        given(&mut page, 1);
        settings.give(&mut page);
        settings.take(&mut page, 2, &own(), |k| k.auto_keys.cq_calls = 7);
        assert_eq!(result(&mut page), "");

        if is_opened_meanwhile {
            close_settings(&mut page);
        }
        open_tab(&mut page, "strategies");
        assert_entry(&mut page, "Default");
        choose_entry(&mut page, OWN);
        assert_shows(&mut page, RETRY, "12");
        assert_shows(&mut page, CQ_CALLS, "7");
        given(&mut page, 2);
    }
}

/// Two changes, the first refused after Settings has been closed: the second carries it where it is
/// of its group. The reason stands in the result line until a request of its group is taken; the
/// value itself is dropped once none waits.
// Proves: TC-097-020-E
// Factor: edit=closedWhileAwaited; the first is refused, from the requirement
#[test]
fn a_value_refused_after_closing_goes_with_a_waiting_change_of_its_group_or_is_dropped() {
    let refusal = refused_at("autoKeys.leaveCalls");
    for is_of_the_group in [true, false] {
        let mut settings = Settings::with_own();
        let mut page = settings.open_at_own();
        let calls = control_value(&mut page, &field(LEAVE_CALLS)).expect("a number");
        hold_with(&mut page, "update_entry", &refusal);
        hold_with(&mut page, "update_entry", &taken());
        enter(&mut page, LEAVE_CALLS, "0");
        let second = if is_of_the_group {
            LEAVE_CALLS_HEARD
        } else {
            CQ_CALLS
        };
        enter(&mut page, second, "7");
        close_settings(&mut page);
        assert_eq!(result(&mut page), "");
        release(&mut page);
        assert_eq!(result(&mut page), reason_of(&refusal), "the second waits");
        let act = settings.assert_asked(&mut page, 2, &own(), |k| {
            if is_of_the_group {
                k.auto_keys.leave_calls = Some(0);
                k.auto_keys.leave_calls_heard = Some(7);
            } else {
                k.auto_keys.cq_calls = 7;
            }
        });
        settings.keep(act);
        release(&mut page);
        settings.give(&mut page);
        let (reason, shown) = if is_of_the_group {
            (String::new(), "0")
        } else {
            (reason_of(&refusal), calls.as_str())
        };
        assert_eq!(result(&mut page), reason);
        open_tab(&mut page, "strategies");
        choose_entry(&mut page, OWN);
        assert_shows(&mut page, LEAVE_CALLS, shown);
        assert_eq!(reasons(&mut page), Vec::<String>::new());
        given(&mut page, 2);
    }
}

/// Settings opened again while the second change still waits: the refused value stands.
// Proves: TC-097-020-E
// Factor: edit=closedWhileAwaited; opened again while a change waits, from the requirement
#[test]
fn a_value_refused_after_closing_stands_at_its_control_while_a_change_still_waits() {
    let settings = Settings::with_own();
    let refusal = refused_at("autoKeys.retryMinutes");
    let mut page = retry_awaited(&settings, &refusal);
    hold_with(&mut page, "update_entry", &taken());
    enter(&mut page, CQ_CALLS, "7");
    close_settings(&mut page);
    release(&mut page);
    given(&mut page, 2);
    open_at_the_editor(&mut page);
    assert_entry(&mut page, OWN);
    assert_shows(&mut page, RETRY, "12");
    assert_eq!(reason_at(&mut page, RETRY), reason_of(&refusal));
}

// --- The server stops --------------------------------------------------------------------------------

/// The second change is never given: it counts as one without an answer and stays at its control over
/// the new start, until the operator changes it.
// Proves: TC-097-020-P
// Factor: edit=closingWhileAwaited
#[test]
fn a_change_that_waits_when_the_server_stops_stays_without_an_answer_and_is_not_given() {
    let mut settings = Settings::with_own();
    let mut page = retry_awaited(&settings, &taken());
    enter(&mut page, CQ_CALLS, "7");
    stops(&mut page);
    let assert_stands = |page: &mut Page| {
        given(page, 1);
        assert_entry(page, OWN);
        assert_shows(page, CQ_CALLS, "7");
        assert_eq!(reason_at(page, CQ_CALLS), NO_ANSWER);
    };
    assert_stands(&mut page);
    settings.keep(given(&mut page, 1).shack_act());
    release(&mut page);
    assert_stands(&mut page);
    loses_the_socket(&mut page);
    settings.give_on_a_new_socket(&mut page);
    assert_stands(&mut page);
    assert_shows(&mut page, RETRY, "12");
    assert_eq!(reasons(&mut page).len(), 1);

    enter(&mut page, CQ_CALLS, "8");
    settings.take(&mut page, 2, &own(), |k| k.auto_keys.cq_calls = 8);
    assert_eq!(reasons(&mut page), Vec::<String>::new());
}

/// With Settings closed the reason stands in the result line, for a change as for the others.
// Proves: TC-097-020-E
// Factor: edit=closingWhileAwaited; a Copy, a Delete or a Factory reset waits, or Settings is closed, from the requirement
#[test]
fn whatever_waits_when_the_server_stops_is_not_given_and_says_so() {
    for is_closed in [false, true] {
        for (waits, name) in [
            ("change", OWN),
            ("copy", OWN),
            ("delete", OWN),
            ("factory_reset", "Default"),
        ] {
            let mut page = Settings::with_own().open();
            choose_entry(&mut page, name);
            hold_with(&mut page, "update_entry", &taken());
            enter(&mut page, RETRY, "12");
            match waits {
                "change" => enter(&mut page, CQ_CALLS, "7"),
                "factory_reset" => reset_chosen(&mut page, name),
                other => page.click(&editor_control(other)),
            }
            if is_closed {
                close_settings(&mut page);
            }
            stops(&mut page);
            given(&mut page, 1);
            if is_closed {
                assert_eq!(result(&mut page), NO_ANSWER, "{waits}");
            } else {
                let at = if waits == "change" { CQ_CALLS } else { LIST };
                assert_eq!(reason_at(&mut page, at), NO_ANSWER, "{waits}");
            }
            release(&mut page);
            given(&mut page, 1);
        }
    }
}

// --- The highlights ----------------------------------------------------------------------------------

// Proves: TC-097-020-P
// Factor: edit=highlightsEdited
#[test]
fn each_change_of_a_highlight_shows_at_once_and_gives_the_whole_list() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    edit_highlights(&mut page, &mut settings, &own());
}

/// The first contest of the file in use, its newMultiplier among the lines.
// Proves: TC-097-020-P
// Factor: edit=contestHighlightsEdited
#[test]
fn each_change_of_a_contests_highlight_shows_at_once_and_gives_the_whole_list() {
    let mut settings = Settings::with_own();
    let mut page = settings.open();
    let (name, of) = first_contest();
    choose_entry(&mut page, &name);
    assert!(page.exists(&highlight_line(HighlightClass::NewMultiplier)));
    edit_highlights(&mut page, &mut settings, &of);
}

/// A line that comes to an end of the list goes no further, and the one before it can.
// Proves: TC-097-020-E
// Factor: edit=highlightsEdited
#[test]
fn a_line_moved_to_an_end_goes_no_further() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    let mut highlights = own_strategy().highlights;
    page.click(&highlight_control(
        highlights[1].highlight_class,
        "highlight_up",
    ));
    highlights.swap(0, 1);
    assert_lines(&mut page, &highlights);
    settings.take(&mut page, 1, &own(), |k| k.highlights.swap(0, 1));
    let last = highlights.len() - 1;
    page.click(&highlight_control(
        highlights[last - 1].highlight_class,
        "highlight_down",
    ));
    highlights.swap(last - 1, last);
    assert_lines(&mut page, &highlights);
    settings.take(&mut page, 2, &own(), |k| k.highlights.swap(last - 1, last));
}

/// The browser tells each colour passed over as an input, and the one chosen in the end as a change.
// Proves: TC-097-020-E
// Factor: edit=highlightsEdited; colours passed over, from the requirement
#[test]
fn a_background_is_given_once_chosen_and_its_line_shows_the_colours_passed_over() {
    let mut settings = Settings::with_own();
    let mut page = settings.open_at_own();
    let mut highlights = own_strategy().highlights;
    let class = highlights[1].highlight_class;
    let background = highlight_control(class, "highlight_background");
    let named = format!("{} [data-highlight]", highlight_line(class));
    let pass = |page: &mut Page, colour: &str| {
        page.eval(&format!(
            "(() => {{ const e = __wsjtRust.one({}); e.focus(); e.value = {}; \
             e.dispatchEvent(new Event('input', {{ bubbles: true }})); }})()",
            quoted(&background),
            quoted(colour)
        ));
        page.settle();
        assert_eq!(look(page, &named).ground, rgb(colour), "passed over");
    };
    pass(&mut page, "#12345f");
    pass(&mut page, WHITE_ON);
    page.assert_no_post();
    page.click(&field(CQ_CALLS));
    assert_lines(&mut page, &highlights);
    page.assert_no_post();

    pass(&mut page, "#12345f");
    page.choose(&background, WHITE_ON);
    highlights[1].background = WHITE_ON.into();
    assert_lines(&mut page, &highlights);
    settings.take(&mut page, 1, &own(), |k| k.highlights = highlights.clone());
}
