//! TC-007-009 'The keys tried' (CL-010-08), with real key events of the DevTools protocol.

use crate::prelude::*;

/// The page with one period of three CQs in Band Activity.
fn with_period() -> Page {
    Page::open(Opening::new(shack_base(), station_base(A)).items(period(T0, three_cqs(T0, 1))))
}

/// Everything the page shows, to see that nothing changed.
fn snapshot(page: &mut Page) -> Json {
    page.eval("document.body.innerText")
}

/// Presses Tab until the control has the focus, each focus visible on the way; false where it never
/// gets it.
fn tab_to(page: &mut Page, selector: &str) -> bool {
    for _ in 0..200 {
        page.key(Key::Tab, 0);
        let focused = page.eval(&format!(
            "(() => {{ const e = document.activeElement; \
             if (!e || e === document.body) return 'none'; \
             if (!e.matches(':focus-visible')) return 'hidden'; \
             return e.matches({}) ? 'there' : 'on'; }})()",
            quoted(selector)
        ));
        match focused {
            Json::String(s) if s == "there" => return true,
            Json::String(s) if s == "hidden" => panic!("the focus is visible on each control"),
            _ => {}
        }
    }
    false
}

/// The base run: no key, no act.
// Proves: TC-007-009-P
#[test]
fn without_a_key_the_page_gives_no_act() {
    let mut page = with_period();
    page.assert_no_post();
}

// Proves: TC-007-009-P
// Factor: key=tabAndEnter
#[test]
fn tab_reaches_each_control_with_the_focus_visible_and_enter_and_space_press_it() {
    let mut page = with_period();
    assert!(tab_to(&mut page, &a(&act("start_cq"))), "Tab reaches CQ");
    page.key(Key::Enter, 0);
    let post = page.one_post();
    assert_eq!(post.name, "start_cq");
    assert!(
        tab_to(&mut page, &a(&act("halt_qso"))),
        "Tab reaches Halt QSO"
    );
    page.key(Key::Space, 0);
    page.wait(
        "__wsjtRust.records.posts.length == 2",
        "Space presses Halt QSO",
    );
    let posts = page.posts();
    assert_eq!(posts[1].name, "halt_qso");
    assert_eq!(posts.len(), 2);
}

// Proves: TC-007-009-P
// Factor: key=enterOnRow
#[test]
fn enter_on_a_row_of_band_activity_gives_the_dx_call() {
    let mut page = with_period();
    let row = a(&format!(
        "{} {}",
        part("band_activity"),
        rows_of("received")
    ));
    assert!(tab_to(&mut page, &row), "Tab reaches a row");
    let callsign = page.eval("document.activeElement.innerText.includes('K1ABC')");
    assert_eq!(
        callsign,
        Json::Bool(true),
        "the first row has the focus first"
    );
    page.key(Key::Enter, 0);
    let post = page.one_post();
    assert_eq!(post.name, "dx_call_given");
    assert_eq!(body_text(&post, "callsign").as_deref(), Some("K1ABC"));
    assert_eq!(body_text(&post, "station_letter").as_deref(), Some("A"));
}

// Proves: TC-007-009-P
// Factor: key=arrowOnOffset
#[test]
fn an_arrow_key_steps_the_offset_field_that_has_the_focus() {
    let mut page = with_period();
    let step = page_constant("RX_TX_STRIP", "STEP_HZ");
    assert!(
        tab_to(&mut page, &a(&control("rx_offset"))),
        "Tab reaches the Rx offset"
    );
    page.key(Key::ArrowUp, 0);
    let post = page.one_post();
    assert_eq!(post.name, "set_rx_offset");
    assert_eq!(
        number(post.get("frequency").expect("frequency")),
        1500.0 + step
    );
}

/// Help open, and the closing's question over it.
fn question_over_help(page: &mut Page) {
    page.click(&a(&control("help")));
    assert!(page.visible(&overlay("help")), "Help opens");
    page.click(&shack_at(&control("close")));
    assert!(page.visible(&overlay("shack_close")), "the question opens");
}

// Proves: TC-007-009-P
// Factor: key=escQuestion
#[test]
fn escape_closes_the_open_question_alone() {
    let mut page = with_period();
    question_over_help(&mut page);
    page.key(Key::Escape, 0);
    assert!(!page.exists(&overlay("shack_close")), "the question closes");
    assert!(page.visible(&overlay("help")), "the overlay stays");
    page.assert_no_post();
}

// Proves: TC-007-009-P
// Factor: key=escOverlay
#[test]
fn escape_closes_the_open_overlay_when_no_question_is_open() {
    let mut page = with_period();
    page.click(&a(&control("help")));
    assert!(page.visible(&overlay("help")));
    page.key(Key::Escape, 0);
    assert!(!page.exists(&overlay("help")), "the overlay closes");
    page.assert_no_post();
}

// Proves: TC-007-009-N
// Factor: key=escNothingOpen
#[test]
fn escape_with_nothing_open_does_nothing() {
    let mut page = with_period();
    let before = snapshot(&mut page);
    page.key(Key::Escape, 0);
    assert_eq!(snapshot(&mut page), before);
    page.assert_no_post();
}

// Proves: TC-007-009-N
// Factor: key=otherKey
#[test]
fn no_other_key_gives_an_act_of_its_own() {
    let mut page = with_period();
    let before = snapshot(&mut page);
    for key in ['c', 't', 'h', 'e', 'a', '1', ' '] {
        page.key(Key::Char(key), 0);
        page.key(Key::Char(key), 8);
    }
    assert_eq!(snapshot(&mut page), before);
    page.assert_no_post();
}

/// What a key does on a row of Band Activity that has the focus: how often it asks the browser for
/// the row's menu, and whether an overlay of the StationUI opens.
fn on_a_row_with_the_focus(key: Key, modifiers: u32) -> (Json, bool) {
    let mut page = with_period();
    let row = a(&format!(
        "{} {}",
        part("band_activity"),
        rows_of("received")
    ));
    assert!(tab_to(&mut page, &row), "Tab reaches a row");
    page.eval(&format!(
        "(() => {{ window.menus = 0; window.addEventListener('contextmenu', (event) => {{ \
         if (event.target.closest({})) window.menus += 1; }}, true); }})()",
        quoted(&row)
    ));
    page.key(key, modifiers);
    page.assert_no_post();
    (page.eval("window.menus"), page.exists(&a("[data-overlay]")))
}

/// The two keys by which a browser opens the menu of what has the focus, as the other button does.
// Proves: TC-007-009-N
// Factor: key=otherKey
#[test]
fn no_key_opens_the_choices_on_a_row() {
    let found = [(Key::ContextMenu, 0), (Key::F10, 8)]
        .map(|(key, modifiers)| (key, on_a_row_with_the_focus(key, modifiers)));
    let asks_and_opens_nothing = (Json::Number("1".into()), false);
    assert_eq!(
        found,
        [
            (Key::ContextMenu, asks_and_opens_nothing.clone()),
            (Key::F10, asks_and_opens_nothing),
        ]
    );
}
