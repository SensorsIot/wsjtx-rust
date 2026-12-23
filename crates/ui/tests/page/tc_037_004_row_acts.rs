//! TC-037-004 'A row's actions' (CL-037-05), in Band Activity.

use crate::prelude::*;
use wsjt_rust_manualselector::{NotForStation, StationChosen};
use wsjt_rust_ranking::RankedMessage;
use wsjt_rust_ui::AnswerItem;

/// The received row of Band Activity of this message number.
fn row(number: u32) -> String {
    format!(
        "{} {}[data-message=\"{number}\"]",
        a(&part("band_activity")),
        rows_of("received")
    )
}

/// The page with one period of these RankedMessages, its RankedList come.
fn shown(values: Vec<StationValue>, messages: Vec<RankedMessage>) -> Page {
    let start = messages
        .first()
        .map(|m| m.decoded_message.period_start_ms)
        .unwrap_or(T0);
    Page::open(Opening::new(shack_base(), values).items(period(start, messages)))
}

/// The base period: three CQs, numbers 1 to 3, K1ABC first.
fn cqs(values: Vec<StationValue>) -> Page {
    shown(values, three_cqs(T0, 1))
}

/// The acts the page gave once it has given this many.
fn posts(page: &mut Page, count: usize) -> Vec<Post> {
    page.wait(
        &format!("__wsjtRust.records.posts.length >= {count}"),
        "the page gives its acts",
    );
    page.settle();
    page.posts()
}

/// The act is a dx_call_given of this callsign for station A.
#[track_caller]
fn assert_dx_call(post: &Post, callsign: &str) {
    assert_eq!(post.name, "dx_call_given");
    assert_eq!(post.station.as_deref(), Some("A"));
    assert_eq!(body_text(post, "callsign").as_deref(), Some(callsign));
    assert_eq!(body_text(post, "station_letter").as_deref(), Some("A"));
}

/// The act is a station_chosen of this message of the first source.
#[track_caller]
fn assert_chosen(post: &Post, number: u32, confirmed: bool) {
    assert_eq!(post.name, "station_chosen");
    assert_eq!(post.station.as_deref(), Some("A"));
    let (source, message, _) = named_message(post);
    assert_eq!(source.as_deref(), Some("1"));
    assert_eq!(message, Some(number.to_string()));
    assert_eq!(
        body_text(post, "cq_directive_confirmed").as_deref(),
        Some(if confirmed { "true" } else { "false" })
    );
}

/// The base run: a click on a CQ's row gives its callsign as the DX call, and nothing else.
// Proves: TC-037-004-P
#[test]
fn a_click_on_a_row_gives_its_callsign_as_the_dx_call() {
    let mut page = cqs(station_base(A));
    page.click(&row(1));
    let post = page.one_post();
    assert_dx_call(&post, "K1ABC");
    page.settle();
    assert_eq!(
        page.posts().len(),
        1,
        "it changes no QSO and no transmission"
    );
}

// Proves: TC-037-004-P
// Factor: qsoInProgress=true
#[test]
fn a_click_during_a_qso_in_progress_gives_the_dx_call_too() {
    let mut page = cqs(base_with(StationValue::MessageToSend(Some(
        "K1ABC HB9BLA -07".into(),
    ))));
    page.click(&row(2));
    assert_dx_call(&page.one_post(), "DL1XYZ");
    page.settle();
    assert_eq!(page.posts().len(), 1);
}

// Proves: TC-037-004-P
// Factor: input=enterOnRow
#[test]
fn enter_on_a_row_with_the_focus_gives_the_dx_call() {
    let mut page = cqs(station_base(A));
    page.eval(&format!("__wsjtRust.one({}).focus()", quoted(&row(3))));
    page.key(Key::Enter, 0);
    assert_dx_call(&page.one_post(), "JA1AAA");
}

// Proves: TC-037-004-P
// Factor: input=doubleClick
#[test]
fn a_double_click_gives_the_dx_call_at_the_first_and_station_chosen_at_the_second() {
    let mut page = cqs(station_base(A));
    page.double_click(&row(2));
    let posts = posts(&mut page, 2);
    assert_eq!(posts.len(), 2, "{posts:?}");
    assert_dx_call(&posts[0], "DL1XYZ");
    assert_chosen(&posts[1], 2, false);
}

// Proves: TC-037-004-P
// Factor: input=doubleTap
#[test]
fn a_double_tap_acts_as_a_double_click() {
    let mut page = cqs(station_base(A));
    page.double_tap(&row(3));
    let posts = posts(&mut page, 2);
    assert_eq!(posts.len(), 2, "{posts:?}");
    assert_dx_call(&posts[0], "JA1AAA");
    assert_chosen(&posts[1], 3, false);
}

// Proves: TC-037-004-P
// Factor: input=otherButton
#[test]
fn the_other_button_offers_the_one_choice_to_ignore_the_callsign() {
    let mut page = cqs(station_base(A));
    page.right_click(&row(1));
    let menu = a(&overlay("ignore"));
    assert_eq!(page.shown_text(&menu), "Ignore K1ABC");
    let choices = format!("{menu} button, {menu} [data-act], {menu} [role=\"menuitem\"]");
    assert_eq!(page.count(&choices), 1, "a row offers nothing else");
    page.assert_no_post();
    page.click(&format!("{menu} {}", act("ignore_command")));
    let post = page.one_post();
    assert_eq!(post.name, "ignore_command");
    assert_eq!(body_text(&post, "ignore_entry").as_deref(), Some("K1ABC"));
    assert_eq!(body_text(&post, "ignore").as_deref(), Some("true"));
}

// Proves: TC-037-004-E
// Factor: input=redrawnBetweenClicks
#[test]
fn the_second_click_chooses_the_row_the_first_met_though_it_moved() {
    let messages = three_cqs(T0, 1);
    // The period's first RankedList is of a partial attempt; its next one takes its place
    // ('CL-055-04').
    let mut items = period(T0, messages.clone());
    for sourced in &mut items {
        if let StationItem::RankedList(list) = &mut sourced.item {
            list.period_decoded.complete = false;
        }
    }
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)).items(items));
    let at = page.first_click(&row(1));
    let before = place(&mut page, &row(1));
    let mut reordered = messages;
    reordered.reverse();
    for (rank, message) in reordered.iter_mut().enumerate() {
        message.rank = Some(rank as u32 + 1);
    }
    page.item(
        A,
        sourced(StationItem::RankedList(Box::new(ranked_list(
            T0, reordered,
        )))),
    );
    assert_ne!(
        place(&mut page, &row(1))[1],
        before[1],
        "the row the first click met has moved"
    );
    page.second_click(at);
    let posts = posts(&mut page, 2);
    assert_eq!(posts.len(), 2, "{posts:?}");
    assert_dx_call(&posts[0], "K1ABC");
    assert_chosen(&posts[1], 1, false);
}

/// A CQ directed elsewhere, number 4, with ranking's why.
fn cq_not_for_station() -> RankedMessage {
    let mut message = ranked(4, "CQ NA W1AW FN31", T0);
    message.why = Some("CQ NA: not for EU".into());
    message
}

/// The page with that CQ, double-clicked, and the manual selector's NotForStation come back.
fn not_for_station() -> Page {
    let message = cq_not_for_station();
    let mut page = shown(station_base(A), vec![message.clone()]);
    let answer = AnswerItem::NotForStation(Box::new(NotForStation {
        station_chosen: StationChosen {
            ranked_message: message,
            cq_directive_confirmed: false,
        },
    }));
    answer_with(&mut page, "station_chosen", &answer);
    page.double_click(&row(4));
    posts(&mut page, 2);
    page.settle();
    page
}

// Proves: TC-037-004-P
// Factor: row=cqNotForStation
#[test]
fn not_for_station_asks_in_one_line_with_its_why() {
    let mut page = not_for_station();
    let question = a(&overlay("answer_anyway"));
    let text = page.shown_text(&question);
    assert!(
        text.contains("CQ NA: not for EU") && text.contains("Answer anyway?"),
        "{text}"
    );
    page.click(&format!("{question} {}", control("cancel")));
    page.settle();
    assert_eq!(page.posts().len(), 2, "Cancel gives nothing");
    assert!(!page.visible(&question));
}

// Proves: TC-037-004-P
// Factor: input=answerAnyway
#[test]
fn answer_anyway_gives_station_chosen_again_confirmed() {
    let mut page = not_for_station();
    let question = a(&overlay("answer_anyway"));
    page.click(&format!("{question} {}", control("yes")));
    let posts = posts(&mut page, 3);
    assert_eq!(posts.len(), 3, "{posts:?}");
    assert_chosen(&posts[2], 4, true);
}

// Proves: TC-037-004-P
// Factor: row=qsoBetweenOthers
#[test]
fn a_row_of_a_qso_between_others_gives_the_callsign_that_transmitted() {
    let mut page = shown(station_base(A), vec![ranked(5, "K1ABC DL1XYZ -05", T0)]);
    page.click(&row(5));
    assert_dx_call(&page.one_post(), "DL1XYZ");
}

// Proves: TC-037-004-N
// Factor: autoOn=true
#[test]
fn while_auto_is_on_no_act_on_a_row_gives_anything() {
    let mut page = cqs(base_with(StationValue::AutoOn(true)));
    page.click(&row(1));
    page.double_click(&row(2));
    page.right_click(&row(3));
    page.eval(&format!("__wsjtRust.one({}).focus()", quoted(&row(1))));
    page.key(Key::Enter, 0);
    page.assert_no_post();
    assert!(!page.exists(&a(&overlay("ignore"))), "no menu");
}
