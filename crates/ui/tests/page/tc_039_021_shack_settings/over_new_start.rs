//! The runs of TC-039-021 in which the server stops and starts again while the drawer is open
//! ('CL-227-01'): what is disabled meanwhile, and what becomes of a typed change not given.

use super::*;
use crate::tc_097_020_editor::{
    choose_entry, editor, editor_control, strategies_with_own, updated, OWN,
};
use wsjt_rust_settings::{CabrilloHeader, UDPMessage};

/// The shack closes: shackClosing turns true.
fn stops(page: &mut Page) {
    page.shack(vec![ShackValue::ShackClosing(true)]);
    page.settle();
}

fn loses_the_socket(page: &mut Page) {
    page.eval("__wsjtRust.lose()");
    page.settle();
}

/// A new socket opens and gives these values of the shack.
fn new_socket_with(page: &mut Page, shack: Vec<ShackValue>) {
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.give_opening(&Opening::new(shack, station_base(A)));
}

/// The end of the run and the new start, which gives shackClosing false with these values.
fn starts_again(page: &mut Page, shack: Vec<ShackValue>) {
    loses_the_socket(page);
    new_socket_with(page, with_shack(shack, ShackValue::ShackClosing(false)));
    assert!(page.visible(&drawer()), "the drawer is still open");
}

/// The page has given exactly this many acts; the last of them.
#[track_caller]
fn given(page: &mut Page, count: usize) -> Post {
    page.wait(
        &format!("__wsjtRust.records.posts.length >= {count}"),
        "the page gives the act",
    );
    page.settle();
    let mut posts = page.posts();
    assert_eq!(posts.len(), count, "{posts:?}");
    posts.pop().expect("the last act")
}

#[track_caller]
fn assert_text(page: &mut Page, field: &str, text: &str) {
    assert_eq!(control_value(page, field).as_deref(), Some(text), "{field}");
}

/// The operator goes into the field and finishes it without typing.
fn finish(page: &mut Page, field: &str) {
    page.click(field);
    page.key(Key::Enter, 0);
}

const CONTROLS: &str = "button, input, select, textarea, a[href], [role=button]";

/// What stays usable while the server stops: the Emergency halt, the tabs and the close control.
const STAYS_USABLE: &str =
    "[data-act=emergency_halt_request], [data-control=section], [data-control=close]";

/// A script over the drawer's controls: `controls`, all but those that stay usable, `isOff`, and
/// `named`, a control as a text that tells it from the others.
fn with_controls(script: &str) -> String {
    format!(
        "(() => {{ const drawer = __wsjtRust.one({}); \
         const controls = [...drawer.querySelectorAll({})].filter(e => !e.matches({})); \
         const isOff = e => e.disabled === true || e.getAttribute('aria-disabled') === 'true'; \
         const sectionOf = e => e.closest('[data-section]')?.dataset.section ?? 'none'; \
         const named = e => [sectionOf(e), e.tagName, e.dataset.setting ?? '', \
         e.dataset.control ?? '', e.getAttribute('aria-label') ?? '', \
         e.tagName === 'BUTTON' ? e.textContent.trim() : ''].join('/'); {script} }})()",
        quoted(&drawer()),
        quoted(CONTROLS),
        quoted(STAYS_USABLE)
    )
}

/// Opens each tab in its order and does this in it.
fn in_each_tab(page: &mut Page, mut look: impl FnMut(&mut Page, &str)) {
    for (section, _) in tabs() {
        page.click(&tab(section));
        assert_eq!(tab_shown(page), *section);
        look(page, section);
    }
}

/// Each control of every tab with whether it is disabled and its help.
fn controls(page: &mut Page) -> Vec<String> {
    let mut all = Vec::new();
    in_each_tab(page, |page, section| {
        let Json::Array(controls) = page.eval(&with_controls(
            "return controls.map(e => `${named(e)} ${isOff(e)} ${e.title}`);",
        )) else {
            panic!("the controls of {section}");
        };
        all.extend(controls.iter().map(Json::text));
    });
    all
}

/// Every control in every tab is disabled, and its help says that the server stops, not that the
/// shack or a program does ('CL-010-31'). A click on each of them gives nothing.
#[track_caller]
fn assert_all_held(page: &mut Page, when: &str) {
    in_each_tab(page, |page, section| {
        let count = page.eval(&with_controls("return controls.length > 0;"));
        assert_eq!(count, Json::Bool(true), "{when}: controls in {section}");
        let not_held = page.eval(&with_controls(
            "const says = t => /server/i.test(t) && /stop/i.test(t) && !/shack|program/i.test(t); \
             return controls.filter(e => !(isOff(e) && says(e.title))) \
             .map(e => `${named(e)} ${isOff(e)} ${e.title}`);",
        ));
        assert_eq!(not_held, Json::Array(Vec::new()), "{when}: not held");
        page.eval(&with_controls("for (const e of controls) e.click();"));
        page.assert_no_post();
    });
}

fn log_at(address: &str) -> UDPTarget {
    UDPTarget {
        address: address.into(),
        port: 2237,
        enabled: true,
        messages: vec![UDPMessage::QsoLogged],
        multicast_ttl: 1,
        multicast_interface: None,
    }
}

/// A shack with an entry in every list of the drawer, and in this LevelMode.
fn full_shack(level_mode: LevelMode) -> Vec<ShackValue> {
    shack_with(vec![
        ShackValue::LevelMode(level_mode),
        audio_drives(DRIVE_DB),
        tx_powers(POWER_PCT),
        working_frequencies(),
        wanted(),
        ShackValue::LotwStationLocations(two_locations()),
        ShackValue::UdpTargets(vec![log_at("127.0.0.1")]),
        ShackValue::CabrilloHeader(Box::new(cabrillo_header(None))),
        strategies_with_own(),
    ])
}

fn cabrillo_header(club: Option<&str>) -> CabrilloHeader {
    CabrilloHeader {
        location: None,
        contest_name: None,
        header_callsign: None,
        category_operator: None,
        category_transmitter: None,
        category_power: None,
        category_assisted: None,
        category_band: None,
        claimed_score: None,
        operators: None,
        club: club.map(str::to_owned),
        operator_name: None,
        address1: None,
        address2: None,
    }
}

/// The run in the order the SysmlModel names.
// Proves: TC-039-021-P
// Factor: section=shack, change=typedOverNewStart
#[test]
fn a_grid_locator_typed_when_the_server_stops_is_given_once_finished_after_the_new_start() {
    let mut page = opened("shack", shack_base());
    let grid = setting("grid_locator");
    type_in(&mut page, &setting("callsign"), "HB9XYZ");
    let callsign = given(&mut page, 1).shack_act();
    assert_eq!(callsign, save(SettingChange::Callsign("HB9XYZ".into())));
    page.fill(&grid, "JN37");

    stops(&mut page);
    assert_text(&mut page, &grid, "JN37");
    assert_eq!(page.disabled(&grid), Some(true));
    assert_eq!(page.disabled(&setting("operator_callsign")), Some(true));
    given(&mut page, 1);
    assert!(!asks_before_leaving(&mut page), "the shack closes");
    loses_the_socket(&mut page);
    assert_text(&mut page, &grid, "JN37");
    assert!(!asks_before_leaving(&mut page), "the socket is lost");

    let callsign = ShackValue::Callsign("HB9XYZ".into());
    let operator = ShackValue::OperatorCallsign(None);
    let shack = shack_with(vec![callsign, operator]);
    new_socket_with(
        &mut page,
        with_shack(shack, ShackValue::ShackClosing(false)),
    );
    assert!(page.visible(&drawer()), "the drawer is still open");
    assert_text(&mut page, &grid, "JN37");
    given(&mut page, 1);
    assert!(asks_before_leaving(&mut page), "still not given");

    finish(&mut page, &grid);
    let grid = given(&mut page, 2).shack_act();
    assert_eq!(grid, save(SettingChange::GridLocator("JN37".into())));
    assert!(!asks_before_leaving(&mut page), "given");

    type_in(&mut page, &setting("operator_callsign"), "HB9ABC");
    let operator = Some("HB9ABC".to_owned());
    assert_eq!(
        given(&mut page, 3).shack_act(),
        save(SettingChange::OperatorCallsign(operator))
    );
}

/// A new socket alone, and one of the run that still closes, let nothing go: only shackClosing
/// given as false does. Then every control is as it was before.
// Proves: TC-039-021-N, TC-039-021-E
// Factor: levelMode=manual; the shack closes and starts again, from the requirement
#[test]
fn every_control_is_disabled_and_says_why_from_the_closing_until_the_new_start() {
    let mut page = opened("strategies", full_shack(LevelMode::Manual));
    choose_entry(&mut page, OWN);
    let before = controls(&mut page);

    stops(&mut page);
    assert_all_held(&mut page, "the shack closes");
    assert!(!asks_before_leaving(&mut page), "nothing typed");
    loses_the_socket(&mut page);
    assert_all_held(&mut page, "the socket is lost");
    let closing = with_shack(
        full_shack(LevelMode::Manual),
        ShackValue::ShackClosing(true),
    );
    new_socket_with(&mut page, closing);
    assert_all_held(&mut page, "a new socket of the shack that closes");
    loses_the_socket(&mut page);
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.push(&status_message(crate::server::PAGE_BUILD));
    page.settle();
    assert_all_held(&mut page, "shackClosing not given yet");

    page.give_opening(&Opening::new(
        full_shack(LevelMode::Manual),
        station_base(A),
    ));
    assert!(page.visible(&drawer()), "the drawer is still open");
    assert_eq!(controls(&mut page), before, "as before the closing");
    assert!(!asks_before_leaving(&mut page), "nothing typed");
}

// Proves: TC-039-021-P
// Factor: the shack closes, from the requirement
#[test]
fn the_halt_the_tabs_and_the_close_stay_usable_while_the_server_stops() {
    let mut page = opened("shack", full_shack(LevelMode::Manual));
    stops(&mut page);
    let usable = page.eval(&format!(
        "__wsjtRust.one({}).querySelectorAll({}).length \
         === [...__wsjtRust.one({0}).querySelectorAll({1})].filter(e => !e.disabled).length",
        quoted(&drawer()),
        quoted(STAYS_USABLE)
    ));
    assert_eq!(usable, Json::Bool(true));
    page.click(&tab("display"));
    assert_eq!(tab_shown(&mut page), "display");
    page.assert_no_post();

    page.click(&format!("{} {}", drawer(), act("emergency_halt_request")));
    let halt = page.one_post().shack_act();
    assert!(
        matches!(halt, ShackAct::EmergencyHaltRequest(_)),
        "{halt:?}"
    );
    page.click(&format!("{} {}", drawer(), control("close")));
    page.settle();
    assert!(!page.visible(&drawer()), "closed");
}

/// The other rules that disable a control hold over the new start: the audio drive while the levels
/// are automatic, and the import while one runs.
// Proves: TC-039-021-N
// Factor: levelMode=automatic; the shack closes and starts again while an import runs, from the requirement
#[test]
fn the_automatic_drive_and_a_running_import_stay_disabled_after_the_new_start() {
    let mut page = opened("files", full_shack(LevelMode::Automatic));
    let import = import_control();
    let held = [("files", import.clone()), ("radio", drive_field())];
    let answer = import_taken([77, 0, 0], Vec::new());
    hold_with(&mut page, "log_import", &answer);
    import_a_file(&mut page);
    let why = |page: &mut Page| {
        held.clone().map(|(of, field)| {
            page.click(&tab(of));
            assert_eq!(page.disabled(&field), Some(true), "{field}");
            page.help(&field)
        })
    };
    let before = why(&mut page);

    stops(&mut page);
    assert_ne!(
        why(&mut page),
        before,
        "the help says that the server stops"
    );
    starts_again(&mut page, full_shack(LevelMode::Automatic));
    assert_eq!(why(&mut page), before, "each for its own reason again");
    assert_eq!(page.disabled(&power_field()), Some(false));
    page.click(&tab("files"));
    let address = setting("udp_targets[1].address");
    assert_eq!(page.disabled(&address), Some(false));

    release(&mut page);
    page.wait(
        &format!("__wsjtRust.disabled({}) === false", quoted(&import)),
        "the import ended",
    );
}

/// The focus goes to a control that stays usable, and Enter is pressed. The new start gives another
/// grid locator, and time passes. Leaving the field finishes it as Enter does.
// Proves: TC-039-021-N, TC-039-021-E
// Factor: section=shack, change=typedOverNewStart; the field loses the focus while the shack closes, from the requirement
#[test]
fn a_typed_text_that_loses_the_focus_while_the_server_stops_stays_and_is_not_given() {
    let mut page = opened("shack", shack_base());
    let grid = setting("grid_locator");
    page.fill(&grid, "JN37");
    stops(&mut page);
    page.key(Key::Enter, 0);
    page.click(&tab("shack"));
    page.assert_no_post();
    assert_text(&mut page, &grid, "JN37");

    let other = ShackValue::GridLocator("JN36".into());
    starts_again(&mut page, shack_with(vec![other]));
    page.advance_with_heartbeats(60_000);
    page.assert_no_post();
    assert_text(&mut page, &grid, "JN37");

    page.click(&grid);
    page.key(Key::Tab, 0);
    let act = given(&mut page, 1).shack_act();
    assert_eq!(act, save(SettingChange::GridLocator("JN37".into())));
}

/// The question Factory reset of a built-in, and the one whether to leave the unsaved draft for
/// another entry: each with its answer that gives the request or drops the draft.
const QUESTIONS: [(&str, &str); 2] = [("factory_reset", "factory_reset"), ("leave_edited", "yes")];

const DRAFT_NAME: &str = "My DX hunt";

fn draft_name() -> String {
    format!("{} [data-setting=name]", editor())
}

/// The page of the server that stops while this question of the editor is open; the question, and the
/// help its answer had before.
fn stops_at_question(name: &str, answer: &str) -> (Page, String, Option<String>) {
    let mut page = opened("strategies", full_shack(LevelMode::Manual));
    if name == "factory_reset" {
        choose_entry(&mut page, "Default");
        page.click(&editor_control("factory_reset"));
    } else {
        choose_entry(&mut page, OWN);
        page.fill(&draft_name(), DRAFT_NAME);
        choose_entry(&mut page, "Default");
    }
    let question = shack_at(&overlay(name));
    assert!(page.visible(&question), "{name} asks");
    let help = page.help(&format!("{question} {}", control(answer)));
    stops(&mut page);
    assert!(page.visible(&question), "{name} stays open");
    (page, question, help)
}

/// The answer is disabled over the lost socket too; a click on it gives nothing and leaves the
/// question open. After the new start the answer is used.
// Proves: TC-039-021-N, TC-039-021-E
// Factor: section=strategies; a question of the editor is open when the shack closes, from the requirement
#[test]
fn the_answer_of_an_open_question_of_the_editor_is_disabled_until_the_new_start() {
    for (name, answer) in QUESTIONS {
        let (mut page, question, help) = stops_at_question(name, answer);
        let answer = format!("{question} {}", control(answer));
        for when in ["the shack closes", "the socket is lost"] {
            assert_eq!(page.disabled(&answer), Some(true), "{name}: {when}");
            let why = page.help(&answer).unwrap_or_default().to_lowercase();
            assert!(why.contains("server") && why.contains("stop"), "{why}");
            page.click(&answer);
            page.assert_no_post();
            assert!(page.visible(&question), "{name}: {when}: still open");
            if when == "the shack closes" {
                loses_the_socket(&mut page);
            }
        }
        new_socket_with(&mut page, full_shack(LevelMode::Manual));
        assert!(page.visible(&question), "{name}: open after the new start");
        assert_eq!(page.disabled(&answer), Some(false), "{name}");
        assert_eq!(page.help(&answer), help, "{name}: as before the closing");
        page.assert_no_post();

        page.click(&answer);
        if name == "factory_reset" {
            let ShackAct::DeleteEntry(entry) = page.one_post().shack_act() else {
                panic!("a DeleteEntry");
            };
            assert_eq!(entry.collection, SettingsCollection::OperatingStrategies);
            assert_eq!(entry.key, "Default");
        } else {
            page.assert_no_post();
            assert_text(&mut page, &draft_name(), "Default");
            assert!(!asks_before_leaving(&mut page), "the draft is dropped");
        }
        assert!(!page.visible(&question), "{name}: answered");
    }
}

/// Cancel closes the question and keeps the draft, which is still not saved after the new start.
// Proves: TC-039-021-P
// Factor: section=strategies; a question of the editor is open when the shack closes, from the requirement
#[test]
fn the_cancel_and_the_halt_of_an_open_question_stay_usable_while_the_server_stops() {
    for (name, answer) in QUESTIONS {
        let (mut page, question, _) = stops_at_question(name, answer);
        page.click(&format!("{question} {}", act("emergency_halt_request")));
        let halt = page.one_post().shack_act();
        assert!(
            matches!(halt, ShackAct::EmergencyHaltRequest(_)),
            "{name}: {halt:?}"
        );
        assert!(page.visible(&question), "{name}: open after the halt");

        page.click(&format!("{question} {}", control("cancel")));
        page.settle();
        assert!(!page.visible(&question), "{name}: cancelled");
        assert!(page.visible(&drawer()), "{name}: the drawer stays open");
        given(&mut page, 1);
        if name == "leave_edited" {
            assert_text(&mut page, &draft_name(), DRAFT_NAME);
            starts_again(&mut page, full_shack(LevelMode::Manual));
            assert_text(&mut page, &draft_name(), DRAFT_NAME);
            assert!(asks_before_leaving(&mut page), "the draft is kept");
        }
    }
}

/// The window loses the browser's focus to a new tab, or has it again, as the browser itself tells
/// the page: one window of the browser without windows never takes it from another. While it is lost
/// the page draws no frame, so that `settle` does not end.
fn window_focus(page: &mut Page, has_focus: bool) {
    if !has_focus {
        let context = page.browser.context().to_owned();
        page.browser.command(
            "Target.createTarget",
            object(vec![
                ("url", string("about:blank")),
                ("browserContextId", string(&context)),
            ]),
        );
    } else {
        page.browser.page("Page.bringToFront", object(vec![]));
    }
    page.wait(
        &format!("document.hasFocus() === {has_focus}"),
        "the focus of the window",
    );
}

/// The operator is in the field again after the new start when he goes to another window: the field
/// keeps the focus in the document. Back in the window, Enter gives the text.
// Proves: TC-039-021-N
// Factor: section=shack, change=typedOverNewStart; the window loses the focus, from the requirement
#[test]
fn a_typed_text_kept_over_the_new_start_is_not_given_when_the_window_loses_the_focus() {
    let page = Page::open_own(Opening::new(shack_base(), station_base(A)));
    let mut page = at_tab(page, "shack");
    let grid = setting("grid_locator");
    page.fill(&grid, "JN37");
    stops(&mut page);
    starts_again(&mut page, shack_base());
    page.click(&grid);
    page.eval(
        "window.wsjtRustTestLost = []; for (const at of [document, window]) \
         at.addEventListener(at === window ? 'blur' : 'focusout', \
         e => { if (e.target === at || at === document) window.wsjtRustTestLost.push(e.type); })",
    );

    window_focus(&mut page, false);
    assert_eq!(
        page.eval("window.wsjtRustTestLost").text(),
        r#"["focusout","blur"]"#,
        "the field and the window are told"
    );
    let has_field = format!(
        "document.activeElement === __wsjtRust.one({})",
        quoted(&grid)
    );
    assert_eq!(
        page.eval(&has_field),
        Json::Bool(true),
        "still in the field"
    );
    window_focus(&mut page, true);
    page.assert_no_post();
    assert_text(&mut page, &grid, "JN37");
    assert!(asks_before_leaving(&mut page), "not given");

    page.key(Key::Enter, 0);
    let act = given(&mut page, 1).shack_act();
    assert_eq!(act, save(SettingChange::GridLocator("JN37".into())));
}

/// The text typed stands over the new start, and Enter alone gives it.
#[track_caller]
fn stands_and_is_given(section: &str, field: &str, text: &str) -> Page {
    let mut page = opened(section, full_shack(LevelMode::Manual));
    page.fill(field, text);
    stops(&mut page);
    assert_text(&mut page, field, text);
    starts_again(&mut page, full_shack(LevelMode::Manual));
    page.assert_no_post();
    assert_text(&mut page, field, text);
    assert!(asks_before_leaving(&mut page), "{field}: not given");
    finish(&mut page, field);
    page.one_post();
    page
}

/// One field of each kind: a list's row, a member of a value, and a level and a power of a band.
// Proves: TC-039-021-E
// Factor: change=typedOverNewStart, levelMode=manual; in the sections radio and files, from the requirement
#[test]
fn a_text_typed_in_any_kind_of_field_stands_over_the_new_start() {
    let mut page = stands_and_is_given("radio", &first_dial(), "14.075000");
    assert_eq!(updated_dial_hz(&mut page), Some(14_075_000));

    let mut locations = two_locations();
    locations[1].name = "Jura".into();
    let header = Box::new(cabrillo_header(Some("USKA")));
    for (of, field, text, act) in [
        (
            "files",
            location_field(2, "name"),
            "Jura",
            save(SettingChange::LotwStationLocations(locations)),
        ),
        (
            "files",
            setting("udp_targets[1].address"),
            "127.0.0.2",
            save(SettingChange::UdpTargets(vec![log_at("127.0.0.2")])),
        ),
        (
            "files",
            setting("cabrillo_header.club"),
            "USKA",
            save(SettingChange::CabrilloHeader(header)),
        ),
        ("radio", drive_field(), "-12", set_audio_drive(-12)),
        ("radio", power_field(), "80", set_tx_power(80)),
    ] {
        let mut page = stands_and_is_given(of, &field, text);
        assert_eq!(page.one_post().shack_act(), act, "{field}");
    }
}

/// The operator opens another tab while the server stops; after the new start the text stands in the
/// tab it was typed in, also before that tab's values have come again. A member of a list, whose row
/// waits for the list, and a value.
// Proves: TC-039-021-E
// Factor: change=typedOverNewStart; another tab is opened while the shack closes, from the requirement
#[test]
fn a_typed_text_stands_over_the_new_start_in_a_tab_that_is_not_shown() {
    let udp = save(SettingChange::UdpTargets(vec![log_at("127.0.0.2")]));
    let club = Box::new(cabrillo_header(Some("USKA")));
    for (field, text, act) in [
        (setting("udp_targets[1].address"), "127.0.0.2", udp),
        (
            setting("cabrillo_header.club"),
            "USKA",
            save(SettingChange::CabrilloHeader(club)),
        ),
    ] {
        let mut page = opened("files", full_shack(LevelMode::Manual));
        page.fill(&field, text);
        stops(&mut page);
        page.click(&tab("display"));
        page.click(&tab("files"));
        assert_text(&mut page, &field, text);
        page.click(&tab("display"));
        page.assert_no_post();
        starts_again(&mut page, full_shack(LevelMode::Manual));
        assert_eq!(tab_shown(&mut page), "display");
        assert!(asks_before_leaving(&mut page), "{field}: still not given");

        page.hold_tabs(true);
        page.click(&tab("files"));
        assert_text(&mut page, &field, text);
        assert_eq!(page.disabled(&field), Some(true), "its value has not come");
        page.answer_tab();
        assert_text(&mut page, &field, text);
        assert_eq!(page.disabled(&field), Some(false));
        page.assert_no_post();
        finish(&mut page, &field);
        assert_eq!(page.one_post().shack_act(), act, "{field}");
        assert!(!asks_before_leaving(&mut page), "{field}: given");
    }
}

/// What is typed for an entry not added yet.
// Proves: TC-039-021-E
// Factor: section=files, change=typedOverNewStart; a new station location, from the requirement
#[test]
fn a_new_station_location_typed_stands_over_the_new_start_and_is_added_after_it() {
    let mut page = opened("files", full_shack(LevelMode::Manual));
    let new = location("DL/HB9BLA", "Black Forest");
    page.fill(&new_location("Callsign"), &new.callsign);
    page.fill(&new_location("Name"), &new.name);
    stops(&mut page);
    starts_again(&mut page, full_shack(LevelMode::Manual));
    page.assert_no_post();
    assert_text(&mut page, &new_location("Callsign"), &new.callsign);
    assert_text(&mut page, &new_location("Name"), &new.name);
    page.click(&location_control("add"));
    let mut locations = two_locations();
    locations.push(new);
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::LotwStationLocations(locations))
    );
}

/// The transmitter twin gives its levels at once with the new start, or after the other values.
// Proves: TC-039-021-N, TC-039-021-E
// Factor: section=radio, change=typedOverNewStart, levelMode=automatic
#[test]
fn a_typed_drive_goes_where_the_levels_are_automatic_after_the_new_start() {
    let levels = || vec![audio_drives(DRIVE_DB), tx_powers(POWER_PCT)];
    for is_late in [false, true] {
        let mut page = levels_opened(LevelMode::Manual);
        page.fill(&drive_field(), "-12");
        stops(&mut page);
        assert_text(&mut page, &drive_field(), "-12");
        page.assert_no_post();

        let mut given_at_once = shack_base();
        given_at_once.retain(|v| !matches!(v, ShackValue::LevelMode(_)));
        let mut of_the_twin = levels();
        of_the_twin.push(ShackValue::LevelMode(LevelMode::Automatic));
        if is_late {
            starts_again(&mut page, given_at_once);
            page.shack(of_the_twin);
            page.settle();
        } else {
            given_at_once.extend(of_the_twin);
            starts_again(&mut page, given_at_once);
        }
        assert_eq!(page.disabled(&drive_field()), Some(true));
        assert_field(&mut page, &drive_field(), DRIVE_DB);
        assert!(!asks_before_leaving(&mut page), "the typed text is gone");

        page.shack(vec![ShackValue::LevelMode(LevelMode::Manual)]);
        page.settle();
        assert_field(&mut page, &drive_field(), DRIVE_DB);
        finish(&mut page, &drive_field());
        page.assert_no_post();
    }
}

/// The draft holds a typed name and a choice; after the new start a second choice joins them, and
/// one Save gives all three.
// Proves: TC-039-021-E
// Factor: section=strategies, change=typedOverNewStart
#[test]
fn an_unsaved_draft_of_a_strategy_stands_over_the_new_start_and_is_edited_and_saved() {
    let mut page = opened("strategies", full_shack(LevelMode::Automatic));
    choose_entry(&mut page, OWN);
    let name = format!("{} [data-setting=name]", editor());
    let sound = format!("{} [data-setting=operator_alert_sound]", editor());
    let first = format!(
        "{} [data-setting=\"ranking_keys.calling_stations_first\"]",
        editor()
    );
    page.fill(&name, "My DX hunt");
    let mut chosen = option_texts(&mut page, &sound).into_iter();
    let chosen = chosen.rfind(|o| o != "Off").expect("a sound");
    pick(&mut page, &sound, &chosen);

    stops(&mut page);
    starts_again(&mut page, full_shack(LevelMode::Automatic));
    page.assert_no_post();
    assert_text(&mut page, &name, "My DX hunt");
    assert_eq!(chosen_text(&mut page, &sound), chosen);
    assert!(asks_before_leaving(&mut page), "not saved");

    page.click(&first);
    page.click(&editor_control("save"));
    let saved = updated(page.one_post().shack_act(), OWN);
    let ShackValue::OperatingStrategies(strategies) = strategies_with_own() else {
        panic!("the strategies");
    };
    let own = strategies.last().expect("the own strategy");
    assert_eq!(saved.name, "My DX hunt");
    assert!(saved.operator_alert_sound.is_some());
    assert_ne!(saved.operator_alert_sound, own.operator_alert_sound);
    let was_first = own.ranking_keys.calling_stations_first;
    assert_eq!(saved.ranking_keys.calling_stations_first, !was_first);
    page.settle();
    assert!(!asks_before_leaving(&mut page), "saved");
}

/// Typed and not left: the Save after the new start is what finishes it.
// Proves: TC-039-021-E
// Factor: section=strategies, change=typedOverNewStart; a text area, from the requirement
#[test]
fn a_text_typed_in_a_text_area_of_the_editor_stands_over_the_new_start_and_is_saved() {
    let mut page = opened("strategies", full_shack(LevelMode::Automatic));
    choose_entry(&mut page, OWN);
    let area = format!("{} textarea", editor());
    let text = r#"{"included":[{"kind":"prefix","value":"HB"}],"excluded":[]}"#;
    page.fill(&area, text);
    stops(&mut page);
    assert_text(&mut page, &area, text);
    starts_again(&mut page, full_shack(LevelMode::Automatic));
    page.assert_no_post();
    assert_text(&mut page, &area, text);
    assert!(asks_before_leaving(&mut page), "not saved");
    page.click(&editor_control("save"));
    let saved = updated(page.one_post().shack_act(), OWN);
    let included = saved.ranking_keys.dxcc_entities.included;
    let values: Vec<&str> = included.iter().map(|e| e.value.as_str()).collect();
    assert_eq!(values, ["HB"]);
}
