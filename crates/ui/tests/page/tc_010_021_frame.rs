//! TC-010-021 'The frame, its tabs, its Emergency halt, and the shared problems without an
//! OwnStation' (CL-010-30, CL-010-31, CL-037-03). A detached StationUI's window is the browser
//! TestFake's: a frame of this origin, `[data-test-window]`, whose size stands for the window's; an
//! act in it is a press of its element.

use crate::prelude::fit::{assert_no_part_covers_another, give_many_rows, texts_of, Window};
use crate::prelude::*;
use crate::tc_010_059_problems::problems_seen;
use wsjt_rust_radiocontroller::{BandRefusal, HaltCause};
use wsjt_rust_settings::{SettingChange, StationUIPlace};
use wsjt_rust_shacktime::ShackTimeCondition;
use wsjt_rust_ui::{ShackAct, TransmitCondition};

/// The tab of an OwnStation.
fn tab(letter: &str) -> String {
    shack_at(&format!("{}[data-station=\"{letter}\"]", control("tab")))
}

/// A control of a tab: detach, back_to_tabs or open_window.
fn tab_control(name: &str, letter: &str) -> String {
    format!("{}[data-station=\"{letter}\"]", control(name))
}

/// The StationUI of an OwnStation on the page itself.
fn station_ui(letter: &str) -> String {
    format!("[data-ui=\"station\"][data-station=\"{letter}\"]")
}

/// The letters of the tabs, in their order.
fn tabs(page: &mut Page) -> Vec<String> {
    match page.eval(&format!(
        "__wsjtRust.all({}).map(e => e.getAttribute('data-station'))",
        quoted(&shack_at(&control("tab")))
    )) {
        Json::Array(letters) => letters.into_iter().map(|l| l.text()).collect(),
        other => panic!("the tabs: {}", other.text()),
    }
}

/// The shack with these letters active and the values of the OwnStation of each.
fn shack_of(letters: &[StationLetter], shack: Vec<ShackValue>) -> Opening {
    let names = letters.iter().map(|l| letter(*l).to_owned()).collect();
    let mut opening = Opening::new(
        with_shack(shack, ShackValue::AttachedLetters(names)),
        station_base(A),
    );
    opening.own_stations = [StationLetter::A, StationLetter::B]
        .into_iter()
        .map(|l| (l, station_base(l), Vec::new()))
        .collect();
    opening
}

/// The one SaveShack the page gave, its changes.
fn saved(page: &mut Page) -> Vec<SettingChange> {
    match page.one_post().shack_act() {
        ShackAct::SaveShack(save) => save.changes,
        other => panic!("a SaveShack: {other:?}"),
    }
}

// With one OwnStation the operator needs both its tab and an immediate halt.
// Proves: TC-010-021
#[test]
fn tab_a_alone_and_the_emergency_halt_on_the_bar() {
    let mut page = open_base();
    assert_eq!(tabs(&mut page), vec![quoted("A")]);
    assert!(page.visible(&station_ui("A")));
    let label = page.shown_text(&tab("A"));
    assert!(label.starts_with("A · 20m · "), "{label}");
    let order: Vec<f64> = [
        shack_at(&value("current_time_ms")),
        shack_at(&value("meters")),
        shack_at(&control("settings")),
        shack_at(&act("emergency_halt_request")),
        shack_at(&control("close")),
    ]
    .iter()
    .map(|selector| place(&mut page, selector)[0])
    .collect();
    assert!(
        order.windows(2).all(|two| two[0] < two[1]),
        "left to right: {order:?}"
    );
    page.click(&shack_at(&act("emergency_halt_request")));
    let post = page.one_post();
    assert_eq!(post.name, "emergency_halt_request");
    assert_eq!(post.own_station, None);
    assert!(!page.exists("[data-overlay]"), "nothing asks");
}

// The operator must still find OwnStation A when it is inactive.
// Proves: TC-010-021
#[test]
fn tab_a_stands_while_station_a_is_not_active() {
    let mut page = Page::open(shack_of(&[StationLetter::B], shack_base()));
    assert_eq!(tabs(&mut page), vec![quoted("A"), quoted("B")]);
    assert!(
        !page.visible(&station_ui("A")),
        "not shown while not active"
    );
}

// The operator must be able to identify OwnStations by letter and recover the chosen one.
// Proves: TC-010-021
#[test]
fn several_tabs_in_letter_order_the_kept_one_chosen_and_a_choice_saved() {
    let shack = with_shack(shack_base(), ShackValue::StationUIShown(Some("B".into())));
    let mut page = Page::open(shack_of(&[StationLetter::B, StationLetter::A], shack));
    assert_eq!(tabs(&mut page), vec![quoted("A"), quoted("B")]);
    assert!(page.visible(&station_ui("B")), "the kept tab");
    assert!(!page.visible(&station_ui("A")));
    page.click(&tab("A"));
    assert_eq!(
        saved(&mut page),
        vec![SettingChange::StationUIShown(Some("A".into()))]
    );
    assert!(page.visible(&station_ui("A")));
}

// A slow OwnStation startup must not lose the operator's saved choice.
// Proves: TC-010-021
#[test]
fn a_kept_tab_not_yet_active_is_chosen_once_its_station_is() {
    let shack = with_shack(shack_base(), ShackValue::StationUIShown(Some("B".into())));
    let mut page = Page::open(shack_of(&[StationLetter::A], shack));
    assert!(page.visible(&station_ui("A")), "tab A until then");
    page.shack(vec![ShackValue::AttachedLetters(vec![
        "A".into(),
        "B".into(),
    ])]);
    page.settle();
    assert!(page.visible(&station_ui("B")));
    page.assert_no_post();
}

/// A place of OwnStation A.
pub fn place_a(detached: bool, window_place: Option<&str>) -> StationUIPlace {
    StationUIPlace {
        station_letter: "A".into(),
        detached,
        window_place: window_place.map(Into::into),
    }
}

/// The page with OwnStation A detached by its control, its window open and the SaveShack given.
fn detached() -> Page {
    let mut page = open_base();
    page.click(&shack_at(&tab_control("detach", "A")));
    page
}

/// The windows the browser opened, as JSON records.
fn windows(page: &mut Page) -> Vec<Json> {
    match page.records("windows") {
        Json::Array(windows) => windows,
        other => panic!("the windows: {}", other.text()),
    }
}

/// A script that finds an element inside A's window.
pub fn in_window(selector: &str) -> String {
    format!(
        "document.querySelector('[data-test-window=\"A\"]').contentDocument.querySelector({})",
        quoted(selector)
    )
}

// Detaching must keep the intended OwnStation and save where the operator put it.
// Proves: TC-010-021
#[test]
fn detach_shows_the_station_ui_in_its_own_window_and_saves_its_place() {
    let mut page = detached();
    let changes = saved(&mut page);
    match changes.as_slice() {
        [SettingChange::StationUIPlaces(places)] => {
            assert!(
                places.iter().any(|p| p.station_letter == "A" && p.detached),
                "{places:?}"
            );
        }
        other => panic!("one change of stationUIPlaces: {other:?}"),
    }
    let opened = windows(&mut page);
    assert_eq!(opened.len(), 1);
    assert_eq!(member(&opened[0], "letter"), Some(&string("A")));
    assert_eq!(
        page.eval(&format!("!!{}", in_window(&station_ui("A")))),
        Json::Bool(true),
        "the StationUI stands in its window"
    );
    assert!(page.exists(&tab("A")), "the tab stays");
}

// When the browser blocks an OwnStation window the operator needs to know how to open it.
// Proves: TC-010-021
#[test]
fn a_window_the_browser_refuses_asks_to_allow_the_pop_ups_of_the_server() {
    let mut page = open_base();
    refuse_windows(&mut page, true);
    page.click(&shack_at(&tab_control("detach", "A")));
    assert!(page.visible(&result_a()), "the result line shows");
    let asks = page.shown_text(&result_a());
    assert!(asks.contains(POP_UPS), "{asks}");
    assert!(asks.contains("server"), "{asks}");
    assert!(!asks.contains("shack") && !asks.contains("program"));
}

/// What the text that asks the operator to allow the pop-ups speaks of.
const POP_UPS: &str = "pop-ups";

/// The browser refuses each window from now on, or opens it.
fn refuse_windows(page: &mut Page, refuse: bool) {
    page.eval(&format!("__wsjtRust.refuseWindows = {refuse}"));
}

/// The result line of an OwnStation's StationUI on the page, empty where it shows nothing.
fn result_of(page: &mut Page, own_station: StationLetter) -> String {
    page.text(&at(own_station, &line("result")))
        .unwrap_or_default()
}

/// How many lines of the text the page shows speak of the pop-ups.
fn lines_about_pop_ups(page: &mut Page) -> usize {
    match page.eval("document.body.innerText") {
        Json::String(shown) => shown.lines().filter(|l| l.contains(POP_UPS)).count(),
        other => panic!("the page's text: {}", other.text()),
    }
}

// A blocked window must leave its explanation with the affected OwnStation until the next request.
// Proves: TC-010-021
#[test]
fn the_text_on_refused_pop_ups_stands_in_the_line_of_its_station_ui_until_its_next_request() {
    const B: StationLetter = StationLetter::B;
    for (own, other) in [(A, B), (B, A)] {
        let name = letter(own);
        let mut page = Page::open(shack_of(&[A, B], shack_base()));
        page.click(&tab(name));
        refuse_windows(&mut page, true);
        page.click(&shack_at(&tab_control("detach", name)));
        let asks = result_of(&mut page, own);
        assert!(asks.contains(POP_UPS), "{name}: {asks}");
        assert_eq!(result_of(&mut page, other), "", "{name}: the other's line");
        assert_eq!(lines_about_pop_ups(&mut page), 1, "{name}: nowhere else");
        page.choose(&at(other, &act("choose_band")), ENTRY_40M);
        assert_eq!(result_of(&mut page, own), asks, "{name}: not its request");
        page.choose(&at(own, &act("choose_band")), ENTRY_40M);
        assert_eq!(result_of(&mut page, own), "", "{name}: its next request");
        assert_eq!(lines_about_pop_ups(&mut page), 0, "{name}");
    }
}

// An older band result must not obscure the reason an OwnStation window failed to open.
// Proves: TC-010-021
#[test]
fn the_text_on_refused_pop_ups_takes_priority_over_a_band_refusal_and_its_changes_until_the_next_request(
) {
    let mut page = open_base();
    let words = in_words(&mut page, "band_refusal", "qso_active");
    page.choose(&a(&act("choose_band")), ENTRY_40M);
    let refused = |refusal| vec![StationValue::BandRefusal(Some(refusal))];
    page.own_station(A, refused(BandRefusal::QsoActive));
    page.settle();
    assert_eq!(result_of(&mut page, A), words, "the refusal shows first");
    refuse_windows(&mut page, true);
    page.click(&shack_at(&tab_control("detach", "A")));
    let asks = result_of(&mut page, A);
    assert!(asks.contains(POP_UPS), "{asks}");
    assert!(!asks.contains(&words), "in place of the refusal: {asks}");
    page.own_station(A, refused(BandRefusal::OutsideRadio));
    page.settle();
    assert_eq!(
        result_of(&mut page, A),
        asks,
        "a change of bandRefusal is no request"
    );
    page.click(&a(&act("start_cq")));
    assert_eq!(result_of(&mut page, A), "", "gone at the next request");
}

// Once an OwnStation window opens the operator must not see a stale warning about it.
// Proves: TC-010-021
#[test]
fn the_text_on_refused_pop_ups_ends_when_the_window_opens() {
    let mut page = kept_detached();
    let open_window = shack_at(&tab_control("open_window", "A"));
    refuse_windows(&mut page, true);
    page.click(&open_window);
    let asks = result_of(&mut page, A);
    assert!(asks.contains(POP_UPS), "{asks}");
    refuse_windows(&mut page, false);
    page.click(&open_window);
    page.settle();
    assert_eq!(
        page.eval(&format!("!!{}", in_window(&station_ui("A")))),
        Json::Bool(true),
        "its window opened"
    );
    let line = page.eval(&format!("{}.textContent.trim()", in_window(&result_a())));
    assert_eq!(line, string(""), "its line in the window");
    assert_eq!(lines_about_pop_ups(&mut page), 0, "nor on the page");
}

/// The page after the detach, its SaveShack given and taken.
pub fn detached_and_kept() -> Page {
    let mut page = detached();
    page.one_post();
    page.shack(vec![ShackValue::StationUIPlaces(vec![place_a(
        true,
        Some("left=0,top=0,width=800,height=600"),
    )])]);
    page.settle();
    page.eval("__wsjtRust.records.posts.length = 0");
    page
}

/// The SaveShack names OwnStation A as a tab again.
#[track_caller]
fn assert_back_to_tab(changes: Vec<SettingChange>) {
    match changes.as_slice() {
        [SettingChange::StationUIPlaces(places)] => assert!(
            places
                .iter()
                .all(|p| p.station_letter != "A" || !p.detached),
            "{places:?}"
        ),
        other => panic!("one change of stationUIPlaces: {other:?}"),
    }
}

// Returning to the tabs must give the operator access to the detached OwnStation there.
// Proves: TC-010-021
#[test]
fn back_to_the_tabs_in_the_window_shows_it_as_a_tab_again() {
    let mut page = detached_and_kept();
    page.eval(&format!(
        "{}.click()",
        in_window(&tab_control("back_to_tabs", "A"))
    ));
    assert_back_to_tab(saved(&mut page));
    page.shack(vec![ShackValue::StationUIPlaces(vec![place_a(
        false, None,
    )])]);
    page.settle();
    assert!(page.visible(&station_ui("A")), "a tab again");
    assert_eq!(
        member(&windows(&mut page)[0], "closed"),
        Some(&Json::Bool(true)),
        "its window closes"
    );
}

// Closing an OwnStation window must leave the OwnStation accessible in the main page.
// Proves: TC-010-021
#[test]
fn closing_its_window_shows_it_as_a_tab_again() {
    let mut page = detached_and_kept();
    page.eval("document.querySelector('[data-test-window=\"A\"]').remove()");
    page.advance(page_constant_ms("WINDOW_STILL_MS"));
    assert_back_to_tab(saved(&mut page));
}

/// A constant of page.mjs, in ms.
fn page_constant_ms(name: &str) -> u64 {
    match page_module_constant(name) {
        Some(ms) => ms,
        None => panic!("page.mjs has {name}"),
    }
}

/// A number page.mjs exports: `export const <name> = <number>;`.
fn page_module_constant(name: &str) -> Option<u64> {
    let file = wsjt_rust_ui::PAGE_FILES
        .iter()
        .find(|file| file.name == "page.mjs")?;
    let text = std::str::from_utf8(file.bytes).ok()?;
    let rest = text.split(&format!("export const {name} = ")).nth(1)?;
    rest.split(';').next()?.trim().parse().ok()
}

// The final window size must be saved so the operator can resume at that size.
// Proves: TC-010-021
#[test]
fn the_end_of_a_resize_of_the_window_saves_its_place() {
    // A resize in two steps: the page learns of each only when the window's size reaches it (in
    // the TestFake at the next frame), so its end lies at least WINDOW_STILL_MS after the last
    // step, and no moment after it is pinned here; the promise is one save, at the end.
    let resize = |page: &mut Page, width: u32| {
        page.eval(&format!(
            "document.querySelector('[data-test-window=\"A\"]').style.width = '{width}px'"
        ));
    };
    let mut page = detached_and_kept();
    let still = page_constant_ms("WINDOW_STILL_MS");
    resize(&mut page, 700);
    page.advance(still / 2);
    page.assert_no_post();
    resize(&mut page, 750);
    page.advance(still - 1);
    page.assert_no_post();
    page.advance(still);
    match saved(&mut page).as_slice() {
        [SettingChange::StationUIPlaces(places)] => {
            let a = places.iter().find(|p| p.station_letter == "A").expect("A");
            assert!(a.detached);
            let at = a.window_place.clone().unwrap_or_default();
            assert!(at.contains("width=750"), "the place at the end: {at}");
        }
        other => panic!("one change of stationUIPlaces: {other:?}"),
    }
}

// --- The titles of the windows ('CL-103-01', 'CL-010-16'), by which the shack tells them apart too.

/// A text the page gives for a script.
#[track_caller]
fn text_of(page: &mut Page, script: &str) -> String {
    match page.eval(script) {
        Json::String(text) => text,
        other => panic!("{script}: {}", other.text()),
    }
}

/// The BrowserPage's own title and what it must be, connected or not.
#[track_caller]
fn assert_page_title(page: &mut Page, is_connected: bool, when: &str) {
    let origin = text_of(page, "location.origin");
    let title = if is_connected {
        format!("wsjt-rust · {origin}")
    } else {
        format!("wsjt-rust · No link · {origin}")
    };
    assert_eq!(text_of(page, "document.title"), title, "{when}");
}

/// The title of A's window, and what it must be with this label.
#[track_caller]
fn assert_window_title(page: &mut Page, label: &str, when: &str) {
    let script = "document.querySelector('[data-test-window=\"A\"]').contentDocument.title";
    let origin = text_of(page, "location.origin");
    let title = format!("{label} · wsjt-rust · {origin}");
    assert_eq!(text_of(page, script), title, "{when}");
}

// The operator must be able to identify a detached OwnStation and its server during link loss.
// Proves: TC-007-002
#[test]
fn the_title_of_a_detached_window_is_its_label_and_the_origin_with_and_without_the_link() {
    let mut page = detached_and_kept();
    assert_window_title(&mut page, "A · 20m · Tx on", "as it opens");
    assert_page_title(&mut page, true, "beside its detached window");

    page.own_station(
        A,
        vec![
            StationValue::Band(Some("40m".into())),
            StationValue::TransmitCondition(TransmitCondition::Off),
            StationValue::TuneOn(true),
        ],
    );
    page.settle();
    let label = "A · 40m · Tx off";
    assert_window_title(&mut page, label, "after a change");

    page.eval("__wsjtRust.lose()");
    page.settle();
    assert_window_title(&mut page, label, "without the link");
    assert_page_title(&mut page, false, "without the link");
}

// A window opened offline must still identify the OwnStation and its server.
// Proves: TC-007-002
#[test]
fn the_title_of_a_window_opened_without_the_link_is_that_of_one_with_it() {
    let mut page = kept_detached();
    let halted = vec![
        StationValue::TransmitCondition(TransmitCondition::Halted),
        StationValue::EmergencyHaltCause(Some(HaltCause::OperatorAsked)),
    ];
    page.own_station(A, halted);
    page.eval("__wsjtRust.lose()");
    page.settle();
    page.click(&shack_at(&tab_control("open_window", "A")));
    page.settle();
    // The cause stands once, in the field of problems.
    assert_window_title(&mut page, "A · 20m · Tx off · halted", "as it opens");
}

/// The page that opens with OwnStation A detached at a kept place.
fn kept_detached() -> Page {
    let shack = with_shack(
        shack_base(),
        ShackValue::StationUIPlaces(vec![place_a(
            true,
            Some("left=10,top=20,width=900,height=700"),
        )]),
    );
    open_shack(shack)
}

// A detached OwnStation without a window here must remain usable from this page.
// Proves: TC-010-021
#[test]
fn a_detached_station_ui_without_its_window_here_shows_under_its_tab() {
    let mut page = kept_detached();
    assert!(windows(&mut page).is_empty(), "no window opens by itself");
    assert!(page.visible(&station_ui("A")));
    assert_eq!(
        page.shown_text(&shack_at(&tab_control("open_window", "A"))),
        "Open its window"
    );
    page.assert_no_post();
}

// The operator must be able to reopen an OwnStation at its saved place and return it to a tab.
// Proves: TC-010-021
#[test]
fn open_its_window_opens_it_at_the_kept_place_and_a_tab_again_closes_it() {
    let mut page = kept_detached();
    page.click(&shack_at(&tab_control("open_window", "A")));
    page.settle();
    let opened = windows(&mut page);
    assert_eq!(opened.len(), 1);
    assert_eq!(
        member(&opened[0], "place"),
        Some(&string("left=10,top=20,width=900,height=700"))
    );
    page.shack(vec![ShackValue::StationUIPlaces(vec![place_a(
        false, None,
    )])]);
    page.settle();
    assert_eq!(
        member(&windows(&mut page)[0], "closed"),
        Some(&Json::Bool(true)),
        "every page closes its window when the place names a tab"
    );
}

// An inactive OwnStation must disappear without losing its saved window place.
// Proves: TC-010-021
#[test]
fn the_station_ui_of_a_station_not_active_is_not_shown_and_its_place_stays() {
    let shack = with_shack(
        shack_base(),
        ShackValue::StationUIPlaces(vec![StationUIPlace {
            station_letter: "B".into(),
            detached: true,
            window_place: Some("left=10,top=20,width=900,height=700".into()),
        }]),
    );
    let mut page = Page::open(shack_of(&[StationLetter::A], shack));
    assert!(!page.visible(&station_ui("B")));
    assert!(windows(&mut page).is_empty());
    page.assert_no_post();
}

/// The names of the problems the page itself tells, outside every StationUI.
fn told_by_the_page(page: &mut Page) -> Vec<String> {
    page.settle();
    let (_, own) = problems_seen(page, Window::Wide);
    own.into_iter().map(|problem| problem.name).collect()
}

// On a page without an OwnStation a problem of the shack or a lost connection must still be told,
// or it looks as if nothing were wrong. Beside an OwnStation it would only stand there twice.
// Proves: TC-010-021
#[test]
fn only_a_page_that_shows_no_station_tells_the_problems_of_the_shack_and_the_lost_link_itself() {
    let clock_wrong = || {
        vec![ShackValue::TimeCondition(
            ShackTimeCondition::Unsynchronized,
        )]
    };
    for which in ["OwnStation A in its own window", "no OwnStation active"] {
        let mut page = if which == "no OwnStation active" {
            let nobody = ShackValue::AttachedLetters(Vec::new());
            let mut opening = Opening::new(with_shack(shack_base(), nobody), Vec::new());
            opening.own_stations.clear();
            Page::open(opening)
        } else {
            detached_and_kept()
        };
        assert!(!page.visible(&station_ui("A")), "{which}");
        assert!(told_by_the_page(&mut page).is_empty(), "{which}: all well");
        page.shack(clock_wrong());
        assert_eq!(told_by_the_page(&mut page), ["shack_time_off"], "{which}");
        page.eval("__wsjtRust.lose()");
        assert_eq!(
            told_by_the_page(&mut page),
            ["link_lost"],
            "{which}: the lost connection alone"
        );
    }

    let mut page = open_base();
    page.shack(clock_wrong());
    assert!(
        told_by_the_page(&mut page).is_empty(),
        "the OwnStation shown tells the problem of the shack"
    );
    page.eval("__wsjtRust.lose()");
    assert!(
        told_by_the_page(&mut page).is_empty(),
        "the OwnStation shown tells the lost connection"
    );
}

// A panel covering the bar must leave Emergency halt within reach.
// Proves: TC-010-021
#[test]
fn while_an_overlay_covers_the_bar_a_second_emergency_halt_stands_at_the_top() {
    let mut page = open_base();
    page.click(&shack_at(&control("settings")));
    let halts = page.eval(&format!(
        "__wsjtRust.all({}).filter(e => {{ const b = e.getBoundingClientRect(); \
         const top = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2); \
         return top === e || e.contains(top); }}).length",
        quoted(&act("emergency_halt_request"))
    ));
    assert!(
        number(&halts) >= 1.0,
        "an Emergency halt on top of the overlay"
    );
    page.eval(&format!(
        "__wsjtRust.all({}).find(e => {{ const b = e.getBoundingClientRect(); \
         const top = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2); \
         return top === e || e.contains(top); }}).setAttribute('data-test-halt', '')",
        quoted(&act("emergency_halt_request"))
    ));
    page.click("[data-test-halt]");
    let post = page.one_post();
    assert_eq!(post.name, "emergency_halt_request");
}

/// The Emergency halts that lie at the top of the window, whole and uncovered, but for that of a
/// StationUI's controls: the middle of each.
fn halts_at_the_top(page: &mut Page) -> Vec<(f64, f64)> {
    let halts = page.eval(&format!(
        "__wsjtRust.all({}).filter((e) => !e.closest('[data-part]')).map((e) => {{ \
         const b = e.getBoundingClientRect(); const x = b.left + b.width / 2, y = b.top + b.height / 2; \
         const isMet = (down) => {{ const met = document.elementFromPoint(x, down); return met !== null && e.contains(met); }}; \
         return b.height > 0 && b.top >= 0 && y < innerHeight / 4 && b.left >= 0 && b.right <= innerWidth \
           && [b.top + b.height / 4, y, b.bottom - b.height / 4].every(isMet) \
           ? [x, y] : null; }}).filter((one) => one !== null)",
        quoted(&act("emergency_halt_request"))
    ));
    let Json::Array(halts) = halts else {
        panic!("the halts: {}", halts.text());
    };
    halts
        .iter()
        .map(|place| match place {
            Json::Array(two) => (number(&two[0]), number(&two[1])),
            other => panic!("a place: {}", other.text()),
        })
        .collect()
}

/// The page scrolls the bar away: a second Emergency halt stands at the top of the window, where the
/// bar's own was, and a press of it gives the request at once.
#[track_caller]
fn assert_second_halt_once_the_bar_is_away(page: &mut Page) {
    let bar = shack_at(&control("settings"));
    assert_eq!(halts_at_the_top(page).len(), 1, "the bar's own alone");
    page.eval("window.scrollTo(0, document.scrollingElement.scrollHeight)");
    page.settle();
    let [_, _, _, bottom] = place(page, &bar);
    assert!(bottom <= 0.0, "the bar is scrolled away: {bottom}");
    page.wait(
        "__wsjtRust.all('[data-act=\"emergency_halt_request\"]').some((e) => { \
         const b = e.getBoundingClientRect(); return b.height > 0 && b.top >= 0 && b.bottom < innerHeight / 4; })",
        "the second Emergency halt shows",
    );
    let halts = halts_at_the_top(page);
    assert_eq!(halts.len(), 1, "{halts:?}");
    page.click_at(halts[0].0, halts[0].1, "left", 0);
    let post = page.one_post();
    assert_eq!(post.name, "emergency_halt_request");
    assert_eq!(post.own_station, None);
    assert!(!page.exists("[data-overlay]"), "nothing asks");
}

// Scrolling the bar away must leave an immediate way to stop the shack.
// Proves: TC-010-021
#[test]
fn while_the_bar_is_scrolled_away_a_second_emergency_halt_stands_at_the_top() {
    let mut page = Window::Phone.open();
    assert_second_halt_once_the_bar_is_away(&mut page);
}

// A tall waterfall must not put Emergency halt beyond a touch user's reach.
// Proves: TC-010-021
#[test]
fn a_very_high_waterfall_on_a_touch_device_brings_the_second_emergency_halt_too() {
    let window = Window::TouchAtMin;
    let high = display_with(|d| d.signal_height_px = Some(1_500));
    let mut page = window.open_with(with_shack(shack_base(), high));
    give_many_rows(&mut page, T0);
    assert_eq!(page.attr("body", "data-layout").as_deref(), Some("wide"));
    assert_eq!(page.eval("__wsjtRust.scrollsDown()"), Json::Bool(true));
    assert_no_part_covers_another(&mut page, window);
    assert_second_halt_once_the_bar_is_away(&mut page);
}

/// The page is scrolled to this place, and it has followed.
fn scroll_to(page: &mut Page, down: f64) {
    page.eval(&format!("window.scrollTo(0, {down})"));
    page.settle();
}

/// The bar's own Emergency halt: left, top, right, bottom in the window.
fn halt_of_the_bar(page: &mut Page) -> [f64; 4] {
    place(page, &shack_at(&act("emergency_halt_request")))
}

/// The bar's own Emergency halt cannot be pressed whole, yet exactly one stands at the top of the
/// window, and a tap of it gives the request at once.
#[track_caller]
fn assert_one_at_the_top_gives_the_request(page: &mut Page, when: &str) {
    let own = halt_of_the_bar(page);
    assert!(own[1] < 0.0, "{when}: the bar's own is cut: {own:?}");
    let halts = halts_at_the_top(page);
    assert_eq!(halts.len(), 1, "{when}: {halts:?}");
    page.assert_no_post();
    page.tap_at(halts[0].0, halts[0].1);
    let post = page.one_post();
    assert_eq!(post.name, "emergency_halt_request", "{when}");
    assert_eq!(post.own_station, None, "{when}");
    assert!(
        !page.exists("[data-question]:not([data-overlay=\"row_choices\"])"),
        "{when}: nothing asks"
    );
    page.eval("__wsjtRust.records.posts.length = 0");
}

// An open row menu must leave a reachable halt when the bar has scrolled away.
// Proves: TC-010-021
#[test]
fn with_the_menu_of_a_row_open_and_the_bar_scrolled_away_an_emergency_halt_stands_at_the_top() {
    let mut page = Window::Phone.open();
    give_many_rows(&mut page, T0);
    let row = a(&format!(
        "{} {}[data-message=\"20\"]",
        part("band_activity"),
        rows_of("received")
    ));
    page.eval(&format!(
        "__wsjtRust.one({}).scrollIntoView({{ block: 'center', inline: 'center' }})",
        quoted(&row)
    ));
    page.settle();
    let at = number(&page.eval("window.scrollY"));
    let bottom = halt_of_the_bar(&mut page)[3];
    assert!(bottom <= 0.0, "the bar is scrolled away: {bottom}");
    page.long_press(&row);
    let menu = a(&overlay("row_choices"));
    let offered = page.texts(&format!("{menu} button"));
    assert_eq!(
        offered,
        ["Ignore K20AA", "Ignore United States"],
        "the menu with every choice it can have"
    );
    let halts = halts_at_the_top(&mut page);
    assert_eq!(halts.len(), 1, "as the menu opens: {halts:?}");
    assert_eq!(
        number(&page.eval("window.scrollY")),
        at,
        "the page stays where it was as the menu opens, or the operator loses the row he chose"
    );
    let window = ["innerWidth", "innerHeight"].map(|side| number(&page.eval(side)));
    for (what, selector) in [("row", &row), ("menu", &format!("{menu} > *"))] {
        let [left, top, right, bottom] = place(&mut page, selector);
        assert!(
            left >= 0.0 && top >= 0.0 && right <= window[0] && bottom <= window[1],
            "the whole {what} is in the window of {window:?}: {:?}",
            [left, top, right, bottom]
        );
    }
    let bottom = halt_of_the_bar(&mut page)[3];
    assert!(bottom <= 0.0, "the bar is scrolled away: {bottom}");
    assert!(page.visible(&menu), "the menu is still open");
    assert_one_at_the_top_gives_the_request(&mut page, "the menu is open");
}

/// How many Emergency halts the ShackUI itself shows, in sight or scrolled away: that of its bar and
/// the second one.
fn halts_of_the_shack(page: &mut Page) -> f64 {
    number(&page.eval(&format!(
        "__wsjtRust.all({}).filter((e) => !e.closest('[data-ui=\"station\"]') && e.getClientRects().length > 0).length",
        quoted(&act("emergency_halt_request"))
    )))
}

// Scrolling past a panel header must not cost the operator the halt button.
// Proves: TC-010-021
#[test]
fn with_the_page_scrolled_past_the_head_of_an_overlay_an_emergency_halt_stands_at_the_top() {
    let mut page = Window::Phone.open();
    page.click(&a(&control("help")));
    let help = a(&overlay("help"));
    assert!(page.visible(&help));
    let own = format!("{help} {}", act("emergency_halt_request"));
    scroll_to(&mut page, 0.0);
    assert_eq!(
        halts_of_the_shack(&mut page),
        1.0,
        "with the bar in sight its own alone, beside that of Help"
    );
    let past_the_bar = halt_of_the_bar(&mut page)[3] + 1.0;
    let past_the_head = place(&mut page, &own)[3] + 1.0;
    scroll_to(&mut page, past_the_bar);
    let [left, top, right, bottom] = place(&mut page, &own);
    assert_eq!(
        halts_at_the_top(&mut page),
        [((left + right) / 2.0, (top + bottom) / 2.0)],
        "the bar scrolled away, the head of Help in sight: that of Help alone"
    );
    scroll_to(&mut page, past_the_head);
    let bottom = place(&mut page, &own)[3];
    assert!(
        bottom <= 0.0,
        "the overlay's own is scrolled away: {bottom}"
    );
    assert!(page.visible(&help), "Help is still open");
    assert_one_at_the_top_gives_the_request(&mut page, "past the head of Help");
}

// A partly hidden halt must leave a whole target for an urgent press.
// Proves: TC-010-021
#[test]
fn while_the_upper_edge_of_the_window_cuts_the_bars_emergency_halt_another_stands_whole() {
    let mut page = Window::Phone.open();
    let [_, top, _, bottom] = halt_of_the_bar(&mut page);
    for cut in [(bottom - top) / 2.0, 1.0] {
        scroll_to(&mut page, top + cut);
        let own = halt_of_the_bar(&mut page);
        assert!(own[1] < 0.0 && own[3] > 0.0, "cut by {cut}: {own:?}");
        assert_one_at_the_top_gives_the_request(&mut page, &format!("cut by {cut}"));
    }
}

// Returning to the top must leave one unambiguous halt on the bar.
// Proves: TC-010-021
#[test]
fn back_at_the_top_of_the_page_the_bars_emergency_halt_stands_alone() {
    let mut page = Window::Phone.open();
    let own = halt_of_the_bar(&mut page);
    assert_eq!(halts_of_the_shack(&mut page), 1.0, "at first");
    scroll_to(&mut page, own[3] + 1.0);
    assert_eq!(
        halts_of_the_shack(&mut page),
        2.0,
        "the bar's own, out of sight, and the second one"
    );
    scroll_to(&mut page, 0.0);
    assert_eq!(halts_of_the_shack(&mut page), 1.0, "the second one is gone");
    assert_eq!(halt_of_the_bar(&mut page), own);
    let middle = ((own[0] + own[2]) / 2.0, (own[1] + own[3]) / 2.0);
    assert_eq!(halts_at_the_top(&mut page), [middle], "the bar's own alone");
}

/// The numbers a script gives in a list.
#[track_caller]
fn numbers(found: &Json, what: &str) -> Vec<f64> {
    match found {
        Json::Array(all) => all.iter().map(number).collect(),
        other => panic!("{what}: {}", other.text()),
    }
}

/// The operator opens the choices of the lowest row he sees, above the Emergency halt of the
/// StationUI's controls, and then clicks that Emergency halt once.
#[track_caller]
fn assert_the_halt_acts_beside_the_choices_of_the_lowest_row(window: Window) {
    let mut page = window.open();
    give_many_rows(&mut page, T0);
    let (left, top) = window.origin(&mut page);
    let halt = quoted(&a(&format!(
        "{} {}",
        part("controls"),
        act("emergency_halt_request")
    )));
    let rows = quoted(&a(&format!(
        "{} {}",
        part("band_activity"),
        rows_of("received")
    )));
    let row = window.run(
        &mut page,
        &format!(
            "const halt = box(doc.querySelector({halt})); \
             const seen = [...doc.querySelectorAll({rows})].flatMap((row) => {{ const b = box(row); \
               const x = Math.min(Math.max(halt.left + 2, b.left + 4), b.right - 4); \
               for (let y = b.bottom - 2; y > b.top; y -= 1) if (isMet(row, x, y)) return [[x, y]]; \
               return []; }}); \
             return seen.sort((one, other) => one[1] - other[1]).pop() ?? null;"
        ),
    );
    let row = numbers(&row, "the lowest place of a row in sight");
    page.click_at(left + row[0], top + row[1], "right", 0);
    page.assert_no_post();
    let menu = quoted(&a(&overlay("row_choices")));
    let offered = window.run(
        &mut page,
        &format!("return [...doc.querySelectorAll(`${{{menu}}} button`)].map((e) => e.textContent.trim().split(' ')[0]);"),
    );
    assert_eq!(
        texts_of(offered),
        ["Ignore", "Ignore"],
        "{window:?}: the choices of the row are open, its callsign and its country to ignore"
    );
    let covering = window.run(
        &mut page,
        &format!(
            "const halt = box(doc.querySelector({halt})); \
             return [...doc.querySelectorAll(`${{{menu}}} > *, ${{{menu}}} button`)] \
               .filter((e) => overlap(box(e), halt)).map(nameOf);"
        ),
    );
    let covering = texts_of(covering);
    assert!(
        covering.is_empty(),
        "{window:?}: the choices of a row lie over the Emergency halt, so a click on it would \
         ignore an OtherStation and the transmission would go on: {covering:?}"
    );
    let middle = window.run(
        &mut page,
        &format!(
            "const b = box(doc.querySelector({halt})); \
             return [(b.left + b.right) / 2, (b.top + b.bottom) / 2];"
        ),
    );
    let middle = numbers(&middle, "the Emergency halt of the controls");
    page.click_at(left + middle[0], top + middle[1], "left", 0);
    assert_one_halt(&mut page, &format!("{window:?}, the choices of a row open"));
}

/// The click just made on an Emergency halt gave its request, once, and nothing else.
#[track_caller]
fn assert_one_halt(page: &mut Page, when: &str) {
    page.settle();
    let given: Vec<String> = page.posts().into_iter().map(|post| post.name).collect();
    assert_eq!(
        given,
        ["emergency_halt_request"],
        "{when}: the first click on Emergency halt must end the transmission, by one request"
    );
}

// A menu in a detached window must not absorb the first emergency press.
// Proves: TC-010-021
#[test]
fn in_its_own_window_the_first_click_on_emergency_halt_acts_while_the_choices_of_a_row_are_open() {
    assert_the_halt_acts_beside_the_choices_of_the_lowest_row(Window::Detached);
}

// A menu in an OwnStation tab must not absorb the first emergency press.
// Proves: TC-010-021
#[test]
fn in_a_tab_the_first_click_on_emergency_halt_acts_while_the_choices_of_a_row_are_open() {
    assert_the_halt_acts_beside_the_choices_of_the_lowest_row(Window::Wide);
}

/// The middle of each Emergency halt that the operator sees whole beside the panels of what is open
/// under this name: that of the bar or the second one, and that of the controls, each by its place.
fn halts_beside(page: &mut Page, open: &str) -> Vec<(String, f64, f64)> {
    let halts = page.eval(&format!(
        "(() => {{ const panels = __wsjtRust.all({}).map((e) => e.firstElementChild.getBoundingClientRect()); \
         return __wsjtRust.all({}).filter((e) => !e.closest('[data-overlay]')).map((e) => [e, e.getBoundingClientRect()]) \
           .filter(([, b]) => b.height > 0 && b.left >= 0 && b.top >= 0 && b.right <= innerWidth && b.bottom <= innerHeight \
             && panels.length > 0 && panels.every((p) => b.right <= p.left || b.left >= p.right || b.bottom <= p.top || b.top >= p.bottom)) \
           .map(([e, b]) => [e.closest('[data-part]')?.dataset.part ?? 'top', (b.left + b.right) / 2, (b.top + b.bottom) / 2]); }})()",
        quoted(&overlay(open)),
        quoted(&act("emergency_halt_request"))
    ));
    let Json::Array(halts) = halts else {
        panic!("the halts: {}", halts.text());
    };
    halts
        .iter()
        .map(|halt| match halt {
            Json::Array(three) => match three.as_slice() {
                [Json::String(place), x, y] => (place.clone(), number(x), number(y)),
                _ => panic!("a halt: {}", halt.text()),
            },
            other => panic!("a halt: {}", other.text()),
        })
        .collect()
}

/// The page with a drawer or a question open, by its name.
fn with_open(name: &str) -> Page {
    let mut page = open_base();
    match name {
        "settings" => page.click(&shack_at(&control("settings"))),
        "shack_close" => page.click(&shack_at(&control("close"))),
        "slice_lost" => page.shack(vec![ShackValue::SlicesLost(vec![A])]),
        other => panic!("nothing opens {other}"),
    }
    page.settle();
    assert!(page.visible(&overlay(name)), "{name} is open");
    page.assert_no_post();
    page
}

// A visible halt beside a panel or question must act on the first press.
// Proves: TC-010-021
#[test]
fn the_first_click_on_an_emergency_halt_seen_beside_a_drawer_or_a_question_acts() {
    for (name, seen) in [
        ("settings", vec!["controls"]),
        ("shack_close", vec!["top", "controls"]),
        ("slice_lost", vec!["top", "controls"]),
    ] {
        let halts = halts_beside(&mut with_open(name), name);
        for place in seen {
            assert!(
                halts.iter().any(|halt| halt.0 == place),
                "{name}: the Emergency halt of {place} shows beside it: {halts:?}"
            );
        }
        // What is open may close at the click, so each click has a page of its own.
        for (place, x, y) in halts {
            let mut page = with_open(name);
            page.click_at(x, y, "left", 0);
            assert_one_halt(&mut page, &format!("{name} open, that of {place}"));
        }
    }
}

// The operator must be able to halt immediately without answering an open question.
// Proves: TC-010-021
#[test]
fn an_open_question_carries_an_emergency_halt_of_its_own() {
    let mut page = open_base();
    page.click(&shack_at(&control("close")));
    let question = shack_at(&overlay("shack_close"));
    page.click(&format!("{question} {}", act("emergency_halt_request")));
    let post = page.one_post();
    assert_eq!(post.name, "emergency_halt_request");
}
