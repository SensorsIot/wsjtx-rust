//! TC-051-006: a station.status of another build has the page load itself again, once for each
//! build and never in the middle of an act ('CL-051-02').
//!
//! The relay gives the page another build in the station.status of its new socket, as a new
//! program would.

use std::time::Instant;

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{
    builtin_operating_strategies, Json, SelectContest, SettingsCollection, SettingsFailed,
    SettingsFailure, SettingsRefusal, SettingsRefused, SettingsRequest, StationUIPlace,
    UpdateEntry,
};
use wsjt_rust_shack::UiAct;
use wsjt_rust_shacklog::{ImportRefusalReason, ImportRefused, ImportResult, LogImport};
use wsjt_rust_ui::{ActAnswer, AnswerItem, ShackAct, ShackValue, StationValue};

use crate::browser::object;
use crate::common::{wait_for, HANGS};
use crate::{meters, shows, swr_text, LinkedPage, CHANGED_SWR, FIRST_SWR, SHACK_TIME_SHOWN};

const UPDATED: &str = "document.querySelector('[data-entry=\"shack_updated\"]') !== null";

/// The build the program serves, and another of its form.
fn builds(page: &LinkedPage) -> (String, String) {
    let html = page.link.get("/");
    let text = html.text();
    let (_, after) = text.split_once("data-build=\"").expect("data-build");
    let own = after.split_once('"').expect("its end").0.to_string();
    let other = if own == "ffffffffffffffff" {
        "0".repeat(16)
    } else {
        "f".repeat(16)
    };
    (own, other)
}

/// The page gets a new socket whose station.status names the other build.
fn other_build_seen(page: &mut LinkedPage) {
    let (own, other) = builds(page);
    page.relay.swap_on_sockets(&own, &other);
    socket_lost(page, CHANGED_SWR);
}

/// The page loses its socket, and the meters change to another SWR than it shows: only its new
/// socket can give that.
fn socket_lost(page: &mut LinkedPage, swr_times_ten: i64) {
    assert_eq!(
        page.eval(&shows("meters", &swr_text(swr_times_ten))),
        Json::Bool(false),
        "another SWR than the page shows"
    );
    page.relay.cut_all();
    page.link.uis.shack_value(meters(swr_times_ten));
}

/// The shack's time goes on by this much at each step: the link gives its station.tick as it
/// passes, as the program's clock does.
const TIME_STEP_MS: i64 = 5_000;

/// The shack's time goes on by a step, and the page has worked off a station.tick: the time in the
/// bar has moved otherwise than by the seconds the page counts by itself, or the page has loaded
/// itself again. The page looks whether it loads itself again in the same piece of work in which it
/// takes the station.tick (page.mjs, `changed`).
fn time_goes_on(page: &mut LinkedPage) {
    const SHOWN: &str = "(document.querySelector('[data-ui=\"shack\"] \
         [data-value=\"current_time_ms\"]')?.textContent ?? '').trim()";
    let Json::String(before) = page.read(SHOWN) else {
        panic!("the time's text");
    };
    page.clock.step(TIME_STEP_MS);
    // Before its first station.tick, also after it has loaded itself again, a page says that the time
    // is not known: no number, and only a station.tick or a load changes it.
    let went_on = format!(
        "(() => {{ const shown = {SHOWN}; const before = '{before}';\
         const seconds = (text) => text.split(':').reduce((sum, part) => 60 * sum + Number(part), 0);\
         const passed = (seconds(shown) - seconds(before) + 86400) % 86400;\
         return Number.isNaN(passed) ? shown !== before : passed >= {}; }})()",
        TIME_STEP_MS / 1000
    );
    page.wait("the next shack time", &went_on);
}

/// Not reloaded, and no reload begun, as the shack's time goes on.
fn stays(page: &mut LinkedPage) {
    for _ in 0..4 {
        time_goes_on(page);
        assert!(page.marked(), "no reload");
    }
}

/// Waits for the reload as the shack's time goes on.
fn reloads(page: &mut LinkedPage, what: &str) {
    let start = Instant::now();
    while page.read("window.wsjtRustTestMark === undefined") != Json::Bool(true) {
        assert!(start.elapsed() < HANGS, "{what}");
        time_goes_on(page);
    }
}

/// `marked` tells a reload from its beginning, while the page still stands.
#[test]
fn a_reload_begun_takes_the_mark() {
    let mut page = LinkedPage::open();
    page.mark();
    assert!(page.marked());
    let begun = page.eval("window.location.reload(); window.wsjtRustTestLeaves === true");
    assert_eq!(begun, Json::Bool(true));
    page.wait("reloaded", "window.wsjtRustTestMark === undefined");
}

/// The page shows what its new socket gave: the SWR of `socket_lost`. The link counts the time to
/// its next station.tick from the socket's opening, so the shack's time goes on only after this.
fn connected(page: &mut LinkedPage, swr_times_ten: i64) {
    page.wait(
        "the new socket's values",
        &shows("meters", &swr_text(swr_times_ten)),
    );
    page.wait(
        "connected again",
        "document.querySelectorAll('[data-ui][data-stale]').length === 0",
    );
    page.wait("the shack time", SHACK_TIME_SHOWN);
}

// Proves: TC-051-006-P
// Factor: build=own
#[test]
fn the_pages_own_build_loads_nothing() {
    let mut page = LinkedPage::open();
    page.mark();
    socket_lost(&mut page, CHANGED_SWR);
    connected(&mut page, CHANGED_SWR);
    stays(&mut page);
    assert_eq!(page.eval(UPDATED), Json::Bool(false));
}

/// Another build: one reload; after it the same build loads nothing more and shows the entry.
// Proves: TC-051-006-P
// Factor: build=other
// Factor: build=otherReloaded
#[test]
fn another_build_reloads_once_and_then_shows_the_entry() {
    let mut page = LinkedPage::open();
    page.mark();
    other_build_seen(&mut page);
    page.wait("reloaded", "window.wsjtRustTestMark === undefined");
    connected(&mut page, CHANGED_SWR);
    let (_, other) = builds(&page);
    let kept = page.eval("sessionStorage.getItem('wsjt-rust.reloaded_build')");
    assert_eq!(kept, Json::String(other));
    page.mark();
    socket_lost(&mut page, FIRST_SWR);
    connected(&mut page, FIRST_SWR);
    page.wait("the entry shackUpdated", UPDATED);
    stays(&mut page);
}

/// A build it loaded itself for already: the entry, and no load by itself.
// Proves: TC-051-006-P
// Factor: build=otherReloaded
#[test]
fn a_build_already_reloaded_for_shows_the_entry_alone() {
    let mut page = LinkedPage::open();
    let (_, other) = builds(&page);
    page.eval(&format!(
        "sessionStorage.setItem('wsjt-rust.reloaded_build', '{other}')"
    ));
    page.mark();
    other_build_seen(&mut page);
    connected(&mut page, CHANGED_SWR);
    page.wait("the entry shackUpdated", UPDATED);
    stays(&mut page);
}

/// While an act is in work: the entry shackUpdated and no reload; at its end the reload.
fn waits_for_the_act(begin: impl FnOnce(&mut LinkedPage), end: impl FnOnce(&mut LinkedPage)) {
    let mut page = LinkedPage::open();
    page.wait(
        "station A",
        "document.querySelector('[data-ui=\"station\"][data-station=\"A\"]') !== null",
    );
    begin(&mut page);
    page.mark();
    other_build_seen(&mut page);
    connected(&mut page, CHANGED_SWR);
    page.wait("the entry shackUpdated", UPDATED);
    stays(&mut page);
    end(&mut page);
    reloads(&mut page, "reloaded at the end of the act");
}

/// The page sees a QSO in work by the message the station will send.
// Proves: TC-051-006-P
// Factor: hold=qsoActive
#[test]
fn an_active_qso_holds_the_reload_until_it_ends() {
    waits_for_the_act(
        |page| {
            let message = Some("W9XYZ K1ABC FN42".to_string());
            page.link.uis.value(A, StationValue::MessageToSend(message));
        },
        |page| page.link.uis.value(A, StationValue::MessageToSend(None)),
    );
}

// Proves: TC-051-006-P
// Factor: hold=onAir
#[test]
fn being_on_the_air_holds_the_reload_until_it_ends() {
    waits_for_the_act(
        |page| page.link.uis.value(A, StationValue::OnAir(true)),
        |page| page.link.uis.value(A, StationValue::OnAir(false)),
    );
}

// Proves: TC-051-006-P
// Factor: hold=tuneOn
#[test]
fn tune_on_holds_the_reload_until_it_ends() {
    waits_for_the_act(
        |page| page.link.uis.value(A, StationValue::TuneOn(true)),
        |page| page.link.uis.value(A, StationValue::TuneOn(false)),
    );
}

/// An open question: the reload waits until it is answered.
// Proves: TC-051-006-P
// Factor: hold=confirmationOpen
#[test]
fn an_open_confirmation_holds_the_reload_until_it_is_answered() {
    waits_for_the_act(
        |page| {
            page.eval("document.querySelector('[data-control=\"close\"]').click()");
            page.wait(
                "the question",
                "document.querySelector('[data-overlay=\"shack_close\"]') !== null",
            );
        },
        |page| {
            page.eval("document.querySelector('[data-overlay=\"shack_close\"] [data-control=\"no\"]').click()");
        },
    );
}

/// A typed change of the settings not given: the reload waits until it is given or dropped.
// Proves: TC-051-006-P
// Factor: hold=settingsTyped
#[test]
fn a_typed_setting_not_given_holds_the_reload() {
    waits_for_the_act(
        |page| {
            page.eval(
                "document.querySelector('[data-ui=\"shack\"] [data-control=\"settings\"]').click()",
            );
            page.wait(
                "the settings",
                "document.querySelector('[data-setting=\"callsign\"]') !== null",
            );
            page.eval(
                "const field = document.querySelector('[data-setting=\"callsign\"]');\
                 field.value = 'W9XYZ'; field.dispatchEvent(new Event('input', {bubbles: true}))",
            );
        },
        |page| {
            page.eval("document.querySelector('[data-overlay=\"settings\"] [data-control=\"close\"]').click()");
        },
    );
}

/// Whether the browser would ask before the page is left now: the page prevents the default of a real
/// BeforeUnloadEvent, or gives it a returnValue.
fn asks_before_leaving(page: &mut LinkedPage) -> bool {
    page.eval(
        "(() => { const e = document.createEvent('BeforeUnloadEvent'); \
         e.initEvent('beforeunload', false, true); window.dispatchEvent(e); \
         return e.defaultPrevented || (e.returnValue !== '' && e.returnValue !== true); })()",
    ) == Json::Bool(true)
}

const EDITOR: &str = "document.querySelector('[data-ui=\"shack\"] [data-overlay=\"settings\"] \
     [data-section=\"strategies\"]')";

/// Settings opened with the built-in strategies in their editor, and nothing changed yet.
fn editor_open(page: &mut LinkedPage) {
    page.link.uis.shack_values(vec![
        ShackValue::OperatingStrategies(builtin_operating_strategies()),
        ShackValue::Contests(Vec::new()),
        ShackValue::StrategiesRevision(1),
    ]);
    page.wait(
        "Settings on the bar",
        "document.querySelector('[data-ui=\"shack\"] [data-control=\"settings\"]') !== null",
    );
    page.eval("document.querySelector('[data-ui=\"shack\"] [data-control=\"settings\"]').click()");
    page.wait(
        "the tabs",
        "document.querySelector('[data-control=\"section\"]') !== null",
    );
    page.eval(
        "document.querySelector('[data-control=\"section\"][data-choice=\"strategies\"]').click()",
    );
    page.wait(
        "a strategy in the editor",
        &format!("Boolean({EDITOR}?.querySelector('[data-setting=\"operator_alert_sound\"]'))"),
    );
    assert!(!asks_before_leaving(page), "nothing changed yet");
}

const CQ_CALLS: &str = "auto_keys.cq_calls";

/// The operator chooses the other of the first two sounds of the OperatorAlert.
fn another_sound_chosen(page: &mut LinkedPage) {
    page.eval(&format!(
        "(() => {{ const e = {EDITOR}.querySelector('[data-setting=\"operator_alert_sound\"]'); \
         e.selectedIndex = e.selectedIndex === 0 ? 1 : 0; \
         for (const type of ['input', 'change']) \
         e.dispatchEvent(new Event(type, {{ bubbles: true }})); }})()"
    ));
}

/// The operator types this number of CQ calls and leaves the field.
fn cq_calls_typed_and_left(page: &mut LinkedPage, calls: i64) {
    page.eval(&format!(
        "(() => {{ const e = {EDITOR}.querySelector('[data-setting=\"{CQ_CALLS}\"]'); \
         e.focus(); e.select(); }})()"
    ));
    let typed = object(vec![("text", Json::String(calls.to_string()))]);
    page.browser.page("Input.insertText", typed);
    page.eval("document.activeElement.blur()");
}

fn update_entry(act: UiAct) -> Box<UpdateEntry> {
    let UiAct::Shack(ShackAct::UpdateEntry(entry)) = act else {
        panic!("an UpdateEntry: {act:?}");
    };
    assert_eq!(entry.collection, SettingsCollection::OperatingStrategies);
    entry
}

/// The newest act the owners got, once they have got this many.
fn newest_of(page: &LinkedPage, count: usize) -> Box<UpdateEntry> {
    let mut requests = wait_for("the act at its owner", || {
        let requests = page.link.uis.requests();
        (requests.len() >= count).then_some(requests)
    });
    assert_eq!(requests.len(), count, "{requests:?}");
    update_entry(requests.pop().expect("an act"))
}

/// The first change loses its answer with the socket, the second is given with the values of the new
/// one and stays at its owner, and the third waits for it ('CL-097-12').
// Proves: TC-051-006-P
// Factor: hold=settingsTyped; a change of the editor that waits for the one before it, from the requirement
#[test]
fn a_change_of_the_editor_that_waits_holds_the_reload_until_it_is_given() {
    const CALLS: i64 = 7;
    let mut page = LinkedPage::open();
    editor_open(&mut page);
    page.link.uis.hold();
    another_sound_chosen(&mut page);
    newest_of(&page, 1);
    page.eval(&format!(
        "{EDITOR}.querySelector('[data-setting=\"auto_keys.cq_when_idle\"]').click()"
    ));
    cq_calls_typed_and_left(&mut page, CALLS);
    page.mark();
    lost_to_the_other_build(&mut page, "operator_alert_sound");
    connected(&mut page, CHANGED_SWR);
    let second = newest_of(&page, 2);
    let changed = second.operating_strategy.expect("the whole strategy");
    assert_ne!(changed.auto_keys.cq_calls, CALLS, "the third waits");
    page.wait("the entry shackUpdated", UPDATED);
    assert!(asks_before_leaving(&mut page), "the third is not given");
    stays(&mut page);

    page.link.uis.release();
    let mut strategies = builtin_operating_strategies();
    let place = strategies.iter().position(|s| s.name == changed.name);
    strategies[place.expect("the strategy changed")] = changed;
    page.link.uis.shack_values(vec![
        ShackValue::OperatingStrategies(strategies),
        ShackValue::StrategiesRevision(2),
    ]);
    let third = newest_of(&page, 3);
    assert_eq!(third.expected_revision, Some(2));
    let changed = third.operating_strategy.expect("the whole strategy");
    assert_eq!(changed.auto_keys.cq_calls, CALLS);
    reloads(&mut page, "reloaded once no change waits");
}

/// A reason stands at this control of the editor.
fn reason_shown(page: &mut LinkedPage, path: &str) {
    page.wait(
        "the reason at the control",
        &format!(
            "({EDITOR}.querySelector('[data-refusal=\"{path}\"]')?.textContent ?? '').trim() !== ''"
        ),
    );
}

/// The socket is lost with the request in work, and the next one names the other build. No
/// connection is taken until the reason of the lost answer stands at this control, as the browser
/// may send a request whose connection was cut once more by itself.
fn lost_to_the_other_build(page: &mut LinkedPage, path: &str) {
    let (own, other) = builds(page);
    page.relay.swap_on_sockets(&own, &other);
    page.lose_while(|page| {
        page.link.uis.shack_value(meters(CHANGED_SWR));
        reason_shown(page, path);
    });
}

/// A refusal or a failure of the settings, for the next act.
fn not_taken(fails: bool) -> AnswerItem {
    let request = SettingsRequest::SelectContest(SelectContest { contest_id: None });
    if fails {
        AnswerItem::SettingsFailed(SettingsFailed {
            request,
            reason: SettingsFailure::StorageUnavailable,
            detail: None,
        })
    } else {
        AnswerItem::SettingsRefused(SettingsRefused {
            request,
            reason: SettingsRefusal::InvalidSettings,
            field: Some(CQ_CALLS.into()),
            what_runs: None,
        })
    }
}

/// The value stays at its control with its reason, and was given: it is no typed change not given.
// Proves: TC-051-006-N
// Factor: hold=settingsTyped; a value refused or failed in the editor, from the requirement
#[test]
fn a_value_the_editor_keeps_after_a_refusal_or_a_failure_holds_no_reload() {
    for fails in [false, true] {
        let mut page = LinkedPage::open();
        editor_open(&mut page);
        let answer = ActAnswer::Item(Box::new(not_taken(fails)));
        page.link.uis.answer_next(answer);
        cq_calls_typed_and_left(&mut page, 7);
        reason_shown(&mut page, CQ_CALLS);
        page.mark();
        other_build_seen(&mut page);
        page.wait("reloaded", "window.wsjtRustTestMark === undefined");
        newest_of(&page, 1);
    }
}

/// The answer is lost with the socket, and the next one names the other build.
// Proves: TC-051-006-N
// Factor: hold=settingsTyped; a value without an answer in the editor, from the requirement
#[test]
fn a_value_the_editor_keeps_without_an_answer_holds_no_reload() {
    let mut page = LinkedPage::open();
    editor_open(&mut page);
    page.link.uis.hold();
    cq_calls_typed_and_left(&mut page, 7);
    newest_of(&page, 1);
    page.mark();
    lost_to_the_other_build(&mut page, CQ_CALLS);
    page.wait("reloaded", "window.wsjtRustTestMark === undefined");
    newest_of(&page, 1);
}

/// The text is typed as the operator types it, and the focus stays in the text area until the
/// operator leaves it.
// Proves: TC-051-006-E
// Factor: hold=settingsTyped; a field of several lines in the editor, from the requirement
#[test]
fn a_text_typed_in_a_text_area_holds_the_reload_and_brings_the_question() {
    waits_for_the_act(
        |page| {
            editor_open(page);
            page.eval(&format!(
                "(() => {{ const e = {EDITOR}.querySelector('textarea'); e.focus(); e.select(); }})()"
            ));
            let text = r#"{"included":[{"kind":"prefix","value":"HB"}],"excluded":[]}"#;
            let typed = object(vec![("text", Json::String(text.into()))]);
            page.browser.page("Input.insertText", typed);
            let shown = page.eval(&format!("{EDITOR}.querySelector('textarea').value"));
            assert_eq!(shown, Json::String(text.into()));
            assert!(asks_before_leaving(page), "not given");
        },
        |page| {
            page.link.uis.assert_no_request();
            page.eval("document.activeElement.blur()");
            update_entry(page.link.uis.request());
        },
    );
}

// --- What would be lost by the load: an import and its outcome, a change that waits, a new member ---

/// The other build is seen while station A is on the air, which holds the load: the loss of the
/// socket that brings the build would end an act begun before it.
fn build_seen_on_the_air() -> LinkedPage {
    let mut page = page_with_message(None);
    page.link.uis.value(A, StationValue::OnAir(true));
    page.mark();
    other_build_seen(&mut page);
    connected(&mut page, CHANGED_SWR);
    page.wait("the entry shackUpdated", UPDATED);
    page
}

/// Nothing else holds the load from now on, and nothing loads.
fn stays_off_the_air(page: &mut LinkedPage) {
    page.link.uis.value(A, StationValue::OnAir(false));
    stays(page);
}

/// Clicks the control in the ShackUI, once it is there and can be used.
#[track_caller]
fn click(page: &mut LinkedPage, selector: &str) {
    let control = format!("document.querySelector('[data-ui=\"shack\"] {selector}')");
    page.wait(selector, &format!("{control}?.disabled === false"));
    page.eval(&format!("{control}.click(); true"));
}

fn open_settings_at(page: &mut LinkedPage, section: &str) {
    click(page, "[data-control=\"settings\"]");
    open_tab(page, section);
}

fn open_tab(page: &mut LinkedPage, section: &str) {
    click(
        page,
        &format!("[data-control=\"section\"][data-choice=\"{section}\"]"),
    );
    page.wait(
        section,
        &format!("document.querySelector('[data-section=\"{section}\"]') !== null"),
    );
}

fn close_settings(page: &mut LinkedPage) {
    click(page, "[data-overlay=\"settings\"] [data-control=\"close\"]");
    page.wait(
        "Settings closed",
        "document.querySelector('[data-overlay=\"settings\"]') === null",
    );
}

/// The page, off the air, whose import of a log the shack log has got and answers at `release` with
/// this; Settings is open at files.
fn import_running(answer: AnswerItem) -> LinkedPage {
    let mut page = build_seen_on_the_air();
    page.link.uis.hold();
    page.link.uis.answer_next(ActAnswer::Item(Box::new(answer)));
    open_settings_at(&mut page, "files");
    const INPUT: &str = "document.querySelector('[data-section=\"files\"] \
         input[type=\"file\"][data-control=\"import_log\"], [data-section=\"files\"] \
         [data-control=\"import_log\"] input[type=\"file\"]')";
    page.wait("the import", &format!("{INPUT} !== null"));
    page.eval(&format!(
        "(() => {{ const input = {INPUT}; const data = new DataTransfer(); \
         data.items.add(new File(['<EOH>'], 'old.adi')); input.files = data.files; \
         input.dispatchEvent(new Event('change', {{ bubbles: true }})); }})()"
    ));
    let UiAct::Shack(ShackAct::LogImport(_)) = page.link.uis.request() else {
        panic!("one LogImport");
    };
    stays_off_the_air(&mut page);
    page
}

/// An import taken, which added this many records.
const ADDED: usize = 1201;

fn import_taken() -> AnswerItem {
    AnswerItem::ImportResult(ImportResult {
        log_import: LogImport { file: Vec::new() },
        added: ADDED,
        present: 0,
        confirmed: 0,
        values_corrected: 0,
        values_left_out: 0,
        faults: Vec::new(),
        callsign_log_counts: Vec::new(),
    })
}

fn result_shows(page: &mut LinkedPage) {
    page.wait(
        "the result of the import",
        &format!(
            "(document.querySelector('[data-section=\"files\"] [data-text=\"import_result\"]') \
             ?.textContent ?? '').replace(/\\D/g, '').includes('{ADDED}')"
        ),
    );
}

/// The result comes in the open tab files: the load waits until Settings is closed after that.
// Proves: TC-051-006-P
// Factor: build=other, hold=importRuns
#[test]
fn a_running_import_holds_the_reload_until_its_result_has_shown_and_settings_is_closed() {
    let mut page = import_running(import_taken());
    page.link.uis.release();
    result_shows(&mut page);
    stays(&mut page);
    close_settings(&mut page);
    reloads(&mut page, "the result has been read");
}

/// Settings opened at another tab and closed shows no result.
// Proves: TC-051-006-P
// Factor: build=other, hold=importOutcomeUnread
#[test]
fn a_result_that_came_while_settings_was_closed_holds_the_reload_until_files_has_been_open() {
    let mut page = import_running(import_taken());
    close_settings(&mut page);
    stays(&mut page);
    page.link.uis.release();
    stays(&mut page);
    open_settings_at(&mut page, "radio");
    close_settings(&mut page);
    stays(&mut page);
    open_settings_at(&mut page, "files");
    result_shows(&mut page);
    stays(&mut page);
    close_settings(&mut page);
    reloads(&mut page, "the result has been read");
}

/// Where the outcome of an import that was not taken shows.
const OUTCOME_PLACES: [&str; 2] = [
    "[data-section=\"files\"] [data-refusal=\"log_import\"]",
    "[data-text=\"result\"]",
];

/// The outcome shows in the open tab files, or with Settings closed in the result line, and holds the
/// load; the closing of Settings or the next request takes it away, and the page loads.
#[track_caller]
fn assert_holds_while_it_shows(page: &mut LinkedPage, place: &str, words: &str) {
    let shows = format!(
        "(document.querySelector('[data-ui=\"shack\"] {place}')?.textContent ?? '')\
         .includes({})",
        Json::String(words.into()).text()
    );
    page.wait(&format!("{words} at {place}"), &shows);
    stays(page);
    assert_eq!(page.eval(&shows), Json::Bool(true), "it still shows");
    if place == OUTCOME_PLACES[0] {
        close_settings(page);
    } else {
        click(page, "[data-act=\"emergency_halt_request\"]");
    }
    reloads(page, "the outcome shows no more");
}

// Proves: TC-051-006-N
// Factor: build=other, hold=importOutcomeUnread; the import is refused, from the requirement
#[test]
fn the_refusal_of_an_import_holds_the_reload_as_long_as_it_shows() {
    let refused = || {
        AnswerItem::ImportRefused(ImportRefused {
            log_import: LogImport { file: Vec::new() },
            reason: ImportRefusalReason::CutOff,
            callsign_log_counts: Vec::new(),
        })
    };
    let words = refused().message().expect("its reason").to_owned();
    for place in OUTCOME_PLACES {
        let mut page = import_running(refused());
        if place != OUTCOME_PLACES[0] {
            close_settings(&mut page);
        }
        page.link.uis.release();
        assert_holds_while_it_shows(&mut page, place, &words);
    }
}

/// The link fails while the import runs, and comes back.
// Proves: TC-051-006-N
// Factor: build=other, hold=importOutcomeUnread; the import gets no answer, from the requirement
#[test]
fn an_import_without_an_answer_holds_the_reload_as_long_as_that_shows() {
    const WORDS: &str = "No answer from the server";
    for place in OUTCOME_PLACES {
        let mut page = import_running(import_taken());
        if place != OUTCOME_PLACES[0] {
            close_settings(&mut page);
        }
        page.lose_while(|page| {
            page.link.uis.shack_value(meters(FIRST_SWR));
            page.wait(
                "no answer",
                &format!(
                    "(document.querySelector('[data-ui=\"shack\"] {place}')?.textContent ?? '')\
                     .includes('{WORDS}')"
                ),
            );
        });
        page.link.uis.release();
        connected(&mut page, FIRST_SWR);
        assert_holds_while_it_shows(&mut page, place, WORDS);
    }
}

/// A switch changed twice: the second change waits for the answer to the first, and is given before
/// the load.
// Proves: TC-051-006-P
// Factor: build=other, hold=settingsTyped; a change that waits to be given, from the requirement
#[test]
fn a_change_that_waits_to_be_given_holds_the_reload() {
    let mut page = build_seen_on_the_air();
    page.link.uis.shack_value(ShackValue::RetainTxPower(false));
    page.link.uis.hold();
    open_settings_at(&mut page, "shack");
    for _ in 0..2 {
        click(&mut page, "[data-setting=\"retain_tx_power\"]");
    }
    stays_off_the_air(&mut page);
    assert_eq!(page.link.uis.requests().len(), 1, "the second waits");
    page.link.uis.release();
    reloads(&mut page, "nothing waits");
    assert_eq!(page.link.uis.requests().len(), 2, "both given");
}

/// Types this text in the box, a script, as the operator does; an empty one empties it.
fn type_in(page: &mut LinkedPage, field: &str, text: &str) {
    page.wait("the box", &format!("{field}?.disabled === false"));
    let kind = if text.is_empty() {
        "deleteContentBackward"
    } else {
        "insertText"
    };
    page.eval(&format!(
        "(() => {{ const e = {field}; e.focus(); e.value = '{text}'; \
         const view = e.ownerDocument.defaultView; \
         e.dispatchEvent(new view.InputEvent('input', {{ bubbles: true, inputType: '{kind}' }})); }})()"
    ));
}

/// The boxes for a new member in Settings, each with its tab.
const BOXES: [(&str, &str); 5] = [
    ("wanted_and_contests", "Wanted callsign or pattern"),
    ("radio", "Band of the new working frequency"),
    ("radio", "Dial frequency in MHz"),
    ("files", "Callsign of the new station location"),
    ("files", "Name of the new station location"),
];

fn box_of(label: &str) -> String {
    format!("document.querySelector('[data-ui=\"shack\"] [aria-label=\"{label}\"]')")
}

/// The lists are known and empty, and a text stands in this box.
fn type_new_member(page: &mut LinkedPage, section: &str, label: &str) {
    page.link.uis.shack_values(vec![
        ShackValue::WantedList(Vec::new()),
        ShackValue::WorkingFrequencies(Vec::new()),
        ShackValue::LotwStationLocations(Vec::new()),
    ]);
    open_settings_at(page, section);
    type_in(page, &box_of(label), "20m");
}

// Proves: TC-051-006-P
// Factor: build=other, hold=newMemberTyped; each box of the ShackUI's Settings, from the requirement
#[test]
fn a_text_for_a_new_member_holds_the_reload_until_its_box_is_emptied() {
    for (section, label) in BOXES {
        waits_for_the_act(
            |page| type_new_member(page, section, label),
            |page| type_in(page, &box_of(label), ""),
        );
    }
}

// Proves: TC-051-006-E
// Factor: build=other, hold=newMemberTyped; another tab is shown, from the requirement
#[test]
fn a_text_for_a_new_member_holds_the_reload_also_while_another_tab_is_shown() {
    for (section, label) in BOXES {
        waits_for_the_act(
            |page| {
                type_new_member(page, section, label);
                open_tab(page, "display");
            },
            |page| {
                open_tab(page, section);
                type_in(page, &box_of(label), "");
            },
        );
    }
}

// Proves: TC-051-006-E
// Factor: build=other, hold=newMemberTyped; Settings is closed over the text, from the requirement
#[test]
fn a_text_for_a_new_member_holds_no_reload_once_settings_is_closed() {
    let (section, label) = BOXES[0];
    waits_for_the_act(|page| type_new_member(page, section, label), close_settings);
}

/// The window station A's StationUI stands in: the page's, or that of the detached one.
const WINDOWS: [&str; 2] = ["window", "window.wsjtRustTestDetached"];

/// A place in station A's StationUI in this window, a script.
fn in_station(window: &str, inside: &str) -> String {
    format!("{window}.document.querySelector('[data-ui=\"station\"][data-station=\"A\"] {inside}')")
}

/// The box for a new entry of the ignore list, open in this window, which holds a text.
fn type_new_ignored(page: &mut LinkedPage, window: &str) {
    page.link.uis.value(A, StationValue::IgnoreList(Vec::new()));
    if window != "window" {
        page.wait(
            "the detach control",
            "document.querySelector('[data-control=\"detach\"][data-station=\"A\"]') !== null",
        );
        page.eval(
            "(() => { const open = window.open.bind(window); \
             window.open = (...given) => (window.wsjtRustTestDetached = open(...given)); \
             document.querySelector('[data-control=\"detach\"][data-station=\"A\"]').click(); })()",
        );
        page.link
            .uis
            .shack_value(ShackValue::StationUIPlaces(vec![StationUIPlace {
                station_letter: "A".into(),
                detached: true,
                window_place: Some("left=0,top=0,width=800,height=600".into()),
            }]));
    }
    let opens = in_station(window, "[data-control=\"ignored\"]");
    page.wait(
        "station A in its window",
        &format!("Boolean({window}) && {opens} !== null"),
    );
    page.eval(&format!("{opens}.click(); true"));
    type_in(page, &ignore_box(window), "K1ABC");
}

fn ignore_box(window: &str) -> String {
    in_station(window, "[data-overlay=\"ignored\"] input")
}

// Proves: TC-051-006-P
// Factor: build=other, hold=newMemberTyped
#[test]
fn a_text_for_the_ignore_list_holds_the_reload_until_its_box_is_emptied() {
    for window in WINDOWS {
        waits_for_the_act(
            |page| type_new_ignored(page, window),
            |page| type_in(page, &ignore_box(window), ""),
        );
    }
}

/// Blanks are no text: they take the place of a text that held the load, and the page loads. A box of
/// Settings, and that of the ignore list.
// Proves: TC-051-006-E
// Factor: build=other, hold=newMemberTyped; the box holds only blanks, from the requirement
#[test]
fn a_box_for_a_new_member_that_holds_only_blanks_holds_no_reload() {
    const BLANKS: &str = "   ";
    let (section, label) = BOXES[0];
    waits_for_the_act(
        |page| type_new_member(page, section, label),
        |page| type_in(page, &box_of(label), BLANKS),
    );
    let window = WINDOWS[0];
    waits_for_the_act(
        |page| type_new_ignored(page, window),
        |page| type_in(page, &ignore_box(window), BLANKS),
    );
}

// Proves: TC-051-006-E
// Factor: build=other, hold=newMemberTyped; the ignore list is closed over the text, from the requirement
#[test]
fn a_text_for_the_ignore_list_holds_no_reload_once_the_list_is_closed() {
    for window in WINDOWS {
        waits_for_the_act(
            |page| type_new_ignored(page, window),
            |page| {
                let closes = "[data-overlay=\"ignored\"] [data-control=\"close\"]";
                page.eval(&format!("{}.click(); true", in_station(window, closes)));
            },
        );
    }
}

/// The socket is lost, the station's message to send changes meanwhile, and the new opening, which
/// names the other build, is held back before it is whole. Nothing has loaded by then, and the page
/// shows linkLost alone.
fn opening_of_another_build_held(page: &mut LinkedPage, message: Option<&str>) {
    let (own, other) = builds(page);
    page.relay.swap_on_sockets(&own, &other);
    page.mark();
    page.keep_messages();
    page.relay.hold_from("values.whole");
    let message = message.map(String::from);
    page.lose_while(|page| {
        page.link.uis.value(A, StationValue::MessageToSend(message));
        page.link.uis.shack_value(meters(CHANGED_SWR));
    });
    page.opening_held();
    assert!(page.marked(), "no reload before the opening is whole");
    let entries = page.entries();
    assert!(entries.split(',').all(|e| e == "link_lost"), "{entries}");
}

/// The page with station A shown and this message to send.
fn page_with_message(message: Option<&str>) -> LinkedPage {
    const LINE: &str = "document.querySelector('[data-ui=\"station\"][data-station=\"A\"] \
         [data-text=\"message_to_send\"]')";
    let mut page = LinkedPage::open();
    page.wait("station A", &format!("{LINE} !== null"));
    if let Some(message) = message {
        let shown = StationValue::MessageToSend(Some(message.into()));
        page.link.uis.value(A, shown);
        page.wait(
            "the message to send",
            &format!("{LINE}.textContent.includes('{message}')"),
        );
    }
    page
}

const MESSAGE: &str = "W9XYZ K1ABC FN42";

/// A QSO began while the socket was lost: the page knows of it only by the new opening.
// Proves: TC-051-006-P
// Factor: build=other, changeOverLoss=qsoBegan
#[test]
fn a_qso_begun_while_the_socket_was_lost_holds_the_reload() {
    let mut page = page_with_message(None);
    opening_of_another_build_held(&mut page, Some(MESSAGE));
    page.relay.release();
    connected(&mut page, CHANGED_SWR);
    page.wait("the entry shackUpdated", UPDATED);
    stays(&mut page);
    assert_eq!(page.eval(UPDATED), Json::Bool(true));
}

/// A QSO ended while the socket was lost: it holds the reload no more once the opening is whole.
// Proves: TC-051-006-P
// Factor: build=other, changeOverLoss=qsoEnded
#[test]
fn a_qso_ended_while_the_socket_was_lost_lets_the_page_load_once_the_opening_is_whole() {
    let mut page = page_with_message(Some(MESSAGE));
    opening_of_another_build_held(&mut page, None);
    page.relay.release();
    page.wait("reloaded", "window.wsjtRustTestMark === undefined");
    connected(&mut page, CHANGED_SWR);
}

/// The act that held the reload ends while the socket is lost: nothing loads until the whole opening
/// of the next one.
// Proves: TC-051-006-N
// Factor: build=other, hold=confirmationOpen
#[test]
fn nothing_loads_while_the_socket_is_lost() {
    let mut page = LinkedPage::open();
    page.eval("document.querySelector('[data-control=\"close\"]').click()");
    page.wait(
        "the question",
        "document.querySelector('[data-overlay=\"shack_close\"]') !== null",
    );
    page.mark();
    other_build_seen(&mut page);
    connected(&mut page, CHANGED_SWR);
    page.wait("the entry shackUpdated", UPDATED);
    page.keep_messages();
    page.relay.hold_from("values.whole");
    page.lose_while(|page| {
        page.link.uis.shack_value(meters(FIRST_SWR));
        page.wait(
            "lost",
            "document.querySelectorAll('[data-ui][data-stale]').length > 0",
        );
        page.eval(
            "document.querySelector('[data-overlay=\"shack_close\"] [data-control=\"no\"]').click()",
        );
        page.wait(
            "the question answered",
            "document.querySelector('[data-overlay=\"shack_close\"]') === null",
        );
        assert!(page.marked(), "no reload while the socket is lost");
    });
    page.opening_held();
    assert!(page.marked(), "no reload before the opening is whole");
    page.relay.release();
    page.wait("reloaded", "window.wsjtRustTestMark === undefined");
}

/// A click on the entry loads the page again at once.
// Proves: TC-051-006-P
// Factor: hold=onAir
#[test]
fn a_click_on_the_entry_reloads_at_once() {
    let mut page = LinkedPage::open();
    page.link.uis.value(A, StationValue::OnAir(true));
    page.mark();
    other_build_seen(&mut page);
    connected(&mut page, CHANGED_SWR);
    page.wait("the entry shackUpdated", UPDATED);
    page.eval("document.querySelector('[data-entry=\"shack_updated\"]').click()");
    page.wait("reloaded", "window.wsjtRustTestMark === undefined");
}
