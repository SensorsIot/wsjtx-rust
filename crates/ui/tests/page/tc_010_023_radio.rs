//! TC-010-023 'The radio chosen, a radio that differs and a slice lost' (CL-010-32).
//!
//! The runs of a slice lost stand under ProductQuestion 24 (flex-waits.md): CL-010-32 stands as
//! written and is built so; if the question goes, these runs go with it.

use crate::prelude::*;
use wsjt_rust_settings::{RadioChoice, RadioKind, SaveShack, SettingChange};
use wsjt_rust_ui::ShackAct;

/// The IC-705, a radio of the list other than the one named.
pub fn ic705() -> RadioChoice {
    RadioChoice {
        model: "IC-705".into(),
        kind: RadioKind::Cat,
        slices_offered: 1,
    }
}

/// The answer of `GET /shack/radio_list`: `v` and `radio_list`, each radio as the link writes it.
pub fn give_radio_list(page: &mut Page, radios: &[RadioChoice]) {
    let list = radios
        .iter()
        .map(|r| ShackValue::Radio(Some(r.clone())).json())
        .collect();
    let body = object(vec![
        ("v", Json::Number("1".into())),
        ("radio_list", Json::Array(list)),
    ]);
    page.eval(&format!("__wsjtRust.radioList = {}", body.text()));
}

/// The page of a shack with these values anew.
fn shack_page(values: Vec<ShackValue>) -> Page {
    open_shack(values.into_iter().fold(shack_base(), with_shack))
}

/// The base run: the radio named is the one found; nothing asks, no entry.
// Proves: TC-010-023-P
#[test]
fn the_radio_named_and_found_asks_nothing() {
    let mut page = shack_page(Vec::new());
    assert!(!page.exists(&drawer()));
    assert!(!page.exists(&shack_at(&entry("other_radio_found"))));
    assert!(!page.exists(&shack_at(&overlay("slice_lost"))));
    page.assert_no_post();
}

/// The page of a shack without a radio named and none found.
fn no_radio() -> Page {
    shack_page(vec![
        ShackValue::Radio(None),
        ShackValue::RadioFound(None),
        ShackValue::NoRadio(true),
    ])
}

// Proves: TC-010-023-P
// Factor: radio=noneNamedNoneFound
#[test]
fn without_a_radio_settings_opens_at_radio_asking_to_choose_it() {
    let mut page = no_radio();
    assert!(page.visible(&drawer()));
    assert!(page.visible(&format!("{} [data-section=\"radio\"]", drawer())));
    let text = page.shown_text(&drawer());
    assert!(text.contains("Choose the radio"), "{text}");
    let gets = page.records("gets");
    assert!(
        gets.text().contains("/shack/radio_list"),
        "the list of radios is asked: {}",
        gets.text()
    );
}

/// Once the operator has closed Settings it stays closed, whatever values come, also on a new socket
/// without a load; only a load of the page opens it again.
// Proves: TC-010-023-E
// Factor: radio=noneNamedNoneFound
#[test]
fn settings_closed_by_the_operator_stays_closed_while_there_is_no_radio() {
    let mut page = no_radio();
    page.click(&format!("{} {}", drawer(), control("close")));
    assert!(!page.exists(&drawer()));
    page.shack(vec![ShackValue::NoRadio(true), ShackValue::SliceCount(1)]);
    page.settle();
    assert!(!page.exists(&drawer()), "noRadio is still true");

    page.eval("__wsjtRust.lose()");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    let shack = [
        ShackValue::Radio(None),
        ShackValue::RadioFound(None),
        ShackValue::NoRadio(true),
    ];
    let shack = shack.into_iter().fold(shack_base(), with_shack);
    page.give_opening(&Opening::new(shack, station_base(A)));
    assert!(!page.exists(&drawer()), "a new socket opens nothing");
    page.assert_no_post();
}

/// The focus, the text typed and what is in view of the section stay; the line alone comes.
// Proves: TC-010-023-P
// Factor: radio=noneFoundWhileSettingsOpen
#[test]
fn settings_open_already_shows_the_line_and_leaves_the_operator_where_he_types() {
    let mut page = shack_page(vec![
        ShackValue::Radio(None),
        ShackValue::RadioFound(None),
        ShackValue::NoRadio(false),
    ]);
    page.click(&shack_at(&control("settings")));
    let choose = format!("{} {}", drawer(), line("settings_line"));
    assert_eq!(page.text(&choose).unwrap_or_default(), "");
    let callsign = format!("{} [data-setting=\"callsign\"]", drawer());
    page.fill(&callsign, "HB9");
    let [_, before, _, _] = place(&mut page, &callsign);

    page.shack(vec![ShackValue::NoRadio(true)]);
    page.settle();
    assert_eq!(page.shown_text(&choose), "Choose the radio");
    assert_eq!(page.count(&drawer()), 1);
    let focus = page.eval(&format!(
        "document.activeElement === __wsjtRust.one({})",
        quoted(&callsign)
    ));
    assert_eq!(focus, Json::Bool(true), "the focus stays");
    assert_eq!(
        control_value(&mut page, &callsign).as_deref(),
        Some("HB9"),
        "the text stays"
    );
    // The line above takes its own height; the section is not left.
    let [_, after, _, _] = place(&mut page, &callsign);
    let [_, top, _, bottom] = place(&mut page, &choose);
    assert!(
        after >= before - 1.0 && after <= before + 3.0 * (bottom - top) + 1.0,
        "the section stays: {before} to {after}"
    );
    // The operator types on.
    page.type_text("XYZ");
    assert_eq!(
        control_value(&mut page, &callsign).as_deref(),
        Some("HB9XYZ")
    );
    page.assert_no_post();
}

/// The page of a shack without a radio named, whose first search has not ended.
fn searching() -> Page {
    shack_page(vec![
        ShackValue::Radio(None),
        ShackValue::RadioFound(None),
        ShackValue::NoRadio(false),
    ])
}

/// The line above the content of the tab shown; empty where it does not show.
fn settings_line(page: &mut Page) -> String {
    page.text(&format!("{} {}", drawer(), line("settings_line")))
        .unwrap_or_default()
}

/// noRadio is false at the loss and true in the new opening, which shows nothing before it is whole.
// Proves: TC-010-023-E
// Factor: radio=noneFoundOverLoss
#[test]
fn a_radio_missing_since_the_loss_opens_settings_at_radio_once_connected_again() {
    let mut page = searching();
    assert!(!page.exists(&drawer()));
    page.eval("__wsjtRust.lose()");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.push(&status_message(crate::server::PAGE_BUILD));
    let shack = [
        ShackValue::Radio(None),
        ShackValue::RadioFound(None),
        ShackValue::NoRadio(true),
    ];
    page.shack(shack.into_iter().fold(shack_base(), with_shack));
    page.station(A, station_base(A));
    page.settle();
    assert!(!page.exists(&drawer()), "the opening is not whole");
    page.push(&bare_message("values.whole"));
    page.settle();
    assert!(page.visible(&drawer()), "Settings opens");
    assert_eq!(tab_shown(&mut page), "radio");
    assert_eq!(settings_line(&mut page), "Choose the radio");
    page.assert_no_post();
}

/// The element that has the focus now is marked, or has it still.
fn mark_focus(page: &mut Page) {
    page.eval("document.activeElement.setAttribute('data-test-focus', '')");
}

#[track_caller]
fn assert_focus_stayed(page: &mut Page) {
    let stayed = page.eval("document.activeElement.hasAttribute('data-test-focus')");
    assert_eq!(stayed, Json::Bool(true), "the focus stays");
}

// Proves: TC-010-023-E
// Factor: radio=noneFoundWhileSettingsOpen; a tab other than radio, from the requirement
#[test]
fn choose_the_radio_shows_in_every_tab_until_there_is_a_radio_and_moves_nothing() {
    let mut page = searching();
    open_tab(&mut page, "display");
    let theme = format!("{} [data-setting=\"display_settings.theme\"]", drawer());
    page.eval(&format!("__wsjtRust.one({}).focus()", quoted(&theme)));
    mark_focus(&mut page);
    assert_eq!(settings_line(&mut page), "");

    page.shack(vec![ShackValue::NoRadio(true)]);
    page.settle();
    assert_eq!(settings_line(&mut page), "Choose the radio");
    assert_eq!(tab_shown(&mut page), "display");
    assert_focus_stayed(&mut page);
    assert_eq!(page.tabs_asked(), ["settings.shack", "settings.display"]);
    for (name, _) in tabs() {
        page.click(&tab(name));
        assert_eq!(tab_shown(&mut page), *name);
        assert_eq!(settings_line(&mut page), "Choose the radio", "{name}");
    }

    page.click(&tab("files"));
    page.eval("document.querySelector('[data-test-focus]')?.removeAttribute('data-test-focus')");
    mark_focus(&mut page);
    page.shack(vec![
        ShackValue::RadioFound(Some(ic7300())),
        ShackValue::NoRadio(false),
    ]);
    page.settle();
    assert_eq!(settings_line(&mut page), "", "there is a radio");
    assert_eq!(tab_shown(&mut page), "files");
    assert_focus_stayed(&mut page);
    page.assert_no_post();
}

// Proves: TC-010-023-N
// Factor: radio=searchNotEnded
#[test]
fn before_the_first_search_has_ended_nothing_opens() {
    let mut page = searching();
    assert!(!page.exists(&drawer()));
}

// Proves: TC-010-023-P
// Factor: radio=chosen
#[test]
fn a_radio_chosen_from_the_list_gives_a_save_shack_of_radio() {
    let mut page = open_shack(shack_base());
    give_radio_list(&mut page, &[ic705(), ic7300()]);
    page.shack(vec![
        ShackValue::Radio(None),
        ShackValue::RadioFound(None),
        ShackValue::NoRadio(true),
    ]);
    page.settle();
    let radio = format!("{} [data-setting=\"radio\"]", drawer());
    let offered = option_texts(&mut page, &radio);
    assert!(offered.iter().any(|o| o.contains("IC-705")), "{offered:?}");
    let text = offered
        .into_iter()
        .find(|o| o.contains("IC-705"))
        .unwrap_or_default();
    pick(&mut page, &radio, &text);
    assert_eq!(
        page.one_post().shack_act(),
        ShackAct::SaveShack(SaveShack {
            expected_revision: None,
            changes: vec![SettingChange::Radio(Some(ic705()))],
        })
    );
}

// Proves: TC-010-023-P
// Factor: radio=differs
#[test]
fn a_radio_that_differs_shows_its_entry_and_leaves_the_setting() {
    let mut page = shack_page(vec![
        ShackValue::RadioDiffers(true),
        ShackValue::RadioFound(Some(ic705())),
    ]);
    assert!(page.visible(&shack_at(&entry("other_radio_found"))));
    page.assert_no_post();
}

/// The questions of the slices lost, in their order.
fn questions() -> String {
    shack_at(&overlay("slice_lost"))
}

/// The question of one letter.
fn question(letter: &str) -> String {
    format!("{}[data-station=\"{letter}\"]", questions())
}

/// The page of a shack whose slices of these letters were lost.
fn lost(letters: &[StationLetter]) -> Page {
    shack_page(vec![ShackValue::SlicesLost(letters.to_vec())])
}

/// The question asks in its one line.
#[track_caller]
fn assert_asks(page: &mut Page, letter: &str) {
    assert_eq!(
        page.shown_text(&question(letter))
            .lines()
            .next()
            .unwrap_or_default(),
        format!(
            "Slice {letter} was closed outside the shack, perhaps by SmartSDR. Open a new slice?"
        )
    );
}

// Proves: TC-010-023-P
// Factor: sliceLost=answeredYes
#[test]
fn yes_gives_the_slice_lost_answer_to_open_a_new_slice() {
    let mut page = lost(&[StationLetter::B]);
    assert_asks(&mut page, "B");
    page.click(&format!("{} {}", question("B"), control("yes")));
    let post = page.one_post();
    assert_eq!(post.name, "slice_lost_answer");
    match post.shack_act() {
        ShackAct::SliceLostAnswer(answer) => {
            assert_eq!(answer.letter, StationLetter::B);
            assert!(answer.open_new);
        }
        other => panic!("a SliceLostAnswer: {other:?}"),
    }
}

// Proves: TC-010-023-P
// Factor: sliceLost=answeredNo
#[test]
fn no_gives_the_slice_lost_answer_not_to_open_one() {
    let mut page = lost(&[StationLetter::B]);
    page.click(&format!("{} {}", question("B"), control("no")));
    match page.one_post().shack_act() {
        ShackAct::SliceLostAnswer(answer) => {
            assert_eq!(answer.letter, StationLetter::B);
            assert!(!answer.open_new);
        }
        other => panic!("a SliceLostAnswer: {other:?}"),
    }
}

// Proves: TC-010-023-P
// Factor: sliceLost=two
#[test]
fn two_slices_lost_ask_one_below_the_other() {
    let mut page = lost(&[StationLetter::B, StationLetter::C]);
    assert_asks(&mut page, "B");
    assert_asks(&mut page, "C");
    let b = place(&mut page, &question("B"));
    let c = place(&mut page, &question("C"));
    assert!(b[3] <= c[1] + 0.5, "one below the other");
}

// Proves: TC-010-023-P
// Factor: sliceLost=answeredOnOtherPage
#[test]
fn a_question_goes_when_its_letter_goes_whoever_answered() {
    let mut page = lost(&[StationLetter::B]);
    page.shack(vec![ShackValue::SlicesLost(Vec::new())]);
    page.settle();
    assert!(!page.exists(&question("B")));
    page.assert_no_post();
}
