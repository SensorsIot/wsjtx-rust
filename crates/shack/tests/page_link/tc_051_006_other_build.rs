//! TC-051-006: a station.status of another build has the page load itself again, once for each
//! build and never in the middle of an act ('CL-051-02').
//!
//! The relay gives the page another build in the station.status of its new socket, as a new
//! program would.

use std::time::Instant;

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{builtin_operating_strategies, Json, SettingsCollection};
use wsjt_rust_shack::UiAct;
use wsjt_rust_ui::{ShackAct, ShackValue, StationValue};

use crate::browser::object;
use crate::common::HANGS;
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

/// The shack's time goes on by a step, and the page has worked off the station.tick of it: the bar
/// shows another time, or the page has loaded itself again. The page looks whether it loads itself
/// again in the same piece of work in which it shows the time (page.mjs, `changed`).
fn time_goes_on(page: &mut LinkedPage) {
    const SHOWN: &str = "document.querySelector('[data-ui=\"shack\"] \
         [data-value=\"current_time_ms\"]')?.textContent ?? ''";
    let Json::String(before) = page.read(SHOWN) else {
        panic!("the time's text");
    };
    page.clock.step(TIME_STEP_MS);
    page.wait("the next shack time", &format!("({SHOWN}) !== '{before}'"));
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
    let strategies = builtin_operating_strategies();
    page.link
        .uis
        .shack_value(ShackValue::OperatingStrategies(strategies));
    page.wait(
        "Settings on the bar",
        "document.querySelector('[data-ui=\"shack\"] [data-control=\"settings\"]') !== null",
    );
    page.eval("document.querySelector('[data-ui=\"shack\"] [data-control=\"settings\"]').click()");
    page.wait(
        "a strategy in the editor",
        &format!("Boolean({EDITOR}?.querySelector('[data-setting=\"operator_alert_sound\"]'))"),
    );
    assert!(!asks_before_leaving(page), "nothing changed yet");
}

/// The operator saves the draft of the editor, and the owner of the settings gets it.
fn saves_the_draft(page: &mut LinkedPage) {
    page.eval(&format!(
        "document.activeElement?.blur(); \
         {EDITOR}.querySelector('[data-control=\"save\"]').click()"
    ));
    let UiAct::Shack(ShackAct::UpdateEntry(entry)) = page.link.uis.request() else {
        panic!("one UpdateEntry");
    };
    assert_eq!(entry.collection, SettingsCollection::OperatingStrategies);
}

/// A draft of the strategies' editor made with a choice alone: no field holds a typed text.
// Proves: TC-051-006-P
// Factor: hold=settingsTyped
#[test]
fn an_unsaved_draft_made_with_a_choice_holds_the_reload_and_brings_the_question() {
    waits_for_the_act(
        |page| {
            editor_open(page);
            page.eval(&format!(
                "(() => {{ const e = {EDITOR}.querySelector('[data-setting=\"operator_alert_sound\"]'); \
                 e.selectedIndex = e.selectedIndex === 0 ? 1 : 0; \
                 for (const type of ['input', 'change']) \
                 e.dispatchEvent(new Event(type, {{ bubbles: true }})); }})()"
            ));
            assert!(asks_before_leaving(page), "not saved");
        },
        saves_the_draft,
    );
}

/// The text is typed as the operator types it, and the focus stays in the text area.
// Proves: TC-051-006-E
// Factor: hold=settingsTyped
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
            assert!(asks_before_leaving(page), "not saved");
        },
        saves_the_draft,
    );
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
