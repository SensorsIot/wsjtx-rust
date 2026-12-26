//! TC-037-004 'A row's actions' (CL-037-05), in Band Activity.

use crate::prelude::fit::*;
use crate::prelude::*;
use wsjt_rust_manualselector::{NotForStation, StationChosen};
use wsjt_rust_ranking::band_picture::PayloadFields;
use wsjt_rust_ranking::RankedMessage;
use wsjt_rust_settings::{
    CreateEntry, DeleteEntry, SettingsCollection, SettingsFailed, SettingsFailure, SettingsRefusal,
    SettingsRefused, SettingsRequest, WantedEntry,
};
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

/// Everything is smaller than at full size: a click on each row in view, near its upper and its lower
/// edge, gives the callsign of that row.
// Proves: TC-037-004-P, TC-037-004-E
// Factor: window=smallest
#[test]
fn in_the_smallest_window_a_click_gives_the_callsign_of_the_row_under_the_pointer() {
    let mut page = Window::Smallest.open();
    give_many_rows(&mut page, T0);
    assert!(fraction(&mut page) < 0.99, "smaller than at full size");
    for number in [1, 2, 13, LEAST_ROWS as u32] {
        let [left, top, right, bottom] = place(&mut page, &row(number));
        let x = (left + right) / 2.0;
        // Nearer to its edge the pointer's pixel can be shared with the next row, which then has it.
        for y in [top + 2.0, bottom - 2.0] {
            page.click_at(x, y, "left", 0);
            assert_dx_call(&page.one_post(), &format!("K{number}AA"));
            page.eval("__wsjtRust.records.posts.length = 0");
        }
    }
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
fn the_other_button_offers_ignore_and_wanted_and_ignore_gives_the_ignore_command() {
    let mut page = with_wanted(&["W1AW"], 7);
    page.right_click(&row(1));
    assert_eq!(offered(&mut page), ["Ignore K1ABC", "Wanted K1ABC"]);
    page.assert_no_post();
    page.click(&choice("ignore_command"));
    let post = page.one_post();
    assert_eq!(post.name, "ignore_command");
    assert_eq!(body_text(&post, "ignore_entry").as_deref(), Some("K1ABC"));
    assert_eq!(body_text(&post, "ignore").as_deref(), Some("true"));
}

// Proves: TC-037-004-P
// Factor: input=longPress
#[test]
fn a_long_press_by_touch_offers_both_choices_and_ignore_gives_the_ignore_command() {
    let mut page = with_wanted(&["W1AW"], 7);
    page.long_press(&row(1));
    assert_eq!(offered(&mut page), ["Ignore K1ABC", "Wanted K1ABC"]);
    page.assert_no_post();
    page.click(&choice("ignore_command"));
    let post = page.one_post();
    assert_eq!(post.name, "ignore_command");
    assert_eq!(body_text(&post, "ignore_entry").as_deref(), Some("K1ABC"));
    assert_eq!(body_text(&post, "ignore").as_deref(), Some("true"));
}

/// The wanted list with these patterns, and its revision.
fn wanted_values(patterns: &[&str], revision: i64) -> Vec<ShackValue> {
    let entries = patterns.iter().map(|pattern| WantedEntry {
        pattern: (*pattern).into(),
        added_utc_ms: T0 - 60_000,
    });
    vec![
        ShackValue::WantedList(entries.collect()),
        ShackValue::WantedListRevision(revision),
    ]
}

/// The base period in a shack whose wanted list has these patterns, at this revision.
fn with_wanted(patterns: &[&str], revision: i64) -> Page {
    with_wanted_and(patterns, revision, station_base(A))
}

/// The same while Auto is on.
fn with_wanted_under_auto(patterns: &[&str], revision: i64) -> Page {
    with_wanted_and(patterns, revision, base_with(StationValue::AutoOn(true)))
}

fn with_wanted_and(patterns: &[&str], revision: i64, station: Vec<StationValue>) -> Page {
    let shack = wanted_values(patterns, revision)
        .into_iter()
        .fold(shack_base(), with_shack);
    Page::open(Opening::new(shack, station).items(period(T0, three_cqs(T0, 1))))
}

/// The choices the other button opened on a row.
fn choices() -> String {
    a(&overlay("row_choices"))
}

/// The choice that gives this act.
fn choice(name: &str) -> String {
    format!("{} {}", choices(), act(name))
}

/// The texts of all that the open choices offer, in their order.
fn offered(page: &mut Page) -> Vec<String> {
    let open = choices();
    page.texts(&format!(
        "{open} button, {open} [data-act], {open} [role=\"menuitem\"]"
    ))
}

/// The act is a request of station A for the wanted list, from this revision, in the form the
/// operator link reads.
#[track_caller]
fn assert_of_wanted_list(post: &Post, name: &str, revision: i64) {
    assert_eq!(post.name, name);
    assert_eq!(post.station.as_deref(), Some("A"));
    assert_eq!(
        body_text(post, "collection").as_deref(),
        Some("wanted_list")
    );
    assert_eq!(
        body_text(post, "expected_revision"),
        Some(revision.to_string())
    );
    post.station_act();
}

/// The act is a CreateEntry of the wanted list with this callsign.
#[track_caller]
fn assert_created(post: &Post, callsign: &str, revision: i64) {
    assert_of_wanted_list(post, "create_entry", revision);
    let wanted = post.get("wanted").expect("the WantedEntry");
    assert_eq!(member(wanted, "pattern"), Some(&string(callsign)));
}

/// The act is a DeleteEntry of the wanted list with this callsign.
#[track_caller]
fn assert_deleted(post: &Post, callsign: &str, revision: i64) {
    assert_of_wanted_list(post, "delete_entry", revision);
    assert_eq!(body_text(post, "key").as_deref(), Some(callsign));
}

// Proves: TC-037-004-P
// Factor: input=wantedChoice
#[test]
fn wanted_on_a_callsign_not_listed_gives_one_create_entry() {
    let mut page = with_wanted(&["W1AW"], 7);
    page.right_click(&row(1));
    page.click(&choice("create_entry"));
    assert_created(&page.one_post(), "K1ABC", 7);
    assert!(!page.exists(&choices()), "the choices close");
}

// Proves: TC-037-004-P
// Factor: input=wantedChoice
// Factor: wantedStanding=exactListed
#[test]
fn not_wanted_on_a_callsign_that_is_an_entry_gives_one_delete_entry() {
    let mut page = with_wanted(&["K1*", "K1ABC"], 7);
    page.right_click(&row(1));
    assert_eq!(offered(&mut page), ["Ignore K1ABC", "Not wanted K1ABC"]);
    page.click(&choice("delete_entry"));
    assert_deleted(&page.one_post(), "K1ABC", 7);
}

// Proves: TC-037-004-E
// Factor: input=wantedChoice
// Factor: wantedStanding=patternOnly
#[test]
fn wanted_on_a_callsign_only_patterns_match_gives_a_create_entry() {
    let mut page = with_wanted(&["K1*", "K?ABC"], 7);
    page.right_click(&row(1));
    assert_eq!(offered(&mut page), ["Ignore K1ABC", "Wanted K1ABC"]);
    page.click(&choice("create_entry"));
    assert_created(&page.one_post(), "K1ABC", 7);
}

// Proves: TC-037-004-E
// Factor: input=wantedChoice
#[test]
fn a_choice_carries_the_revision_given_last_when_it_is_pressed() {
    let mut page = with_wanted(&[], 7);
    page.right_click(&row(1));
    page.shack(wanted_values(&["W1AW"], 8));
    page.settle();
    page.click(&choice("create_entry"));
    assert_created(&page.one_post(), "K1ABC", 8);
}

// Proves: TC-037-004-E
// Factor: input=wantedChoice
#[test]
fn wanted_stays_wanted_when_the_callsign_is_listed_while_the_choices_are_open() {
    let mut page = with_wanted(&[], 7);
    page.right_click(&row(1));
    page.shack(wanted_values(&["K1ABC"], 8));
    page.settle();
    assert_eq!(offered(&mut page), ["Ignore K1ABC", "Wanted K1ABC"]);
    page.click(&choice("create_entry"));
    assert_created(&page.one_post(), "K1ABC", 8);
}

// Proves: TC-037-004-E
// Factor: input=wantedChoice
// Factor: wantedStanding=exactListed
#[test]
fn not_wanted_stays_not_wanted_when_the_entry_goes_while_the_choices_are_open() {
    let mut page = with_wanted(&["K1ABC"], 7);
    page.right_click(&row(1));
    page.shack(wanted_values(&[], 8));
    page.settle();
    assert_eq!(offered(&mut page), ["Ignore K1ABC", "Not wanted K1ABC"]);
    page.click(&choice("delete_entry"));
    assert_deleted(&page.one_post(), "K1ABC", 8);
}

/// The next period of the row's parity takes the row away.
// Proves: TC-037-004-E
// Factor: input=wantedChoice
#[test]
fn the_choices_keep_their_callsign_when_the_row_goes_while_they_are_open() {
    let mut page = with_wanted(&[], 7);
    page.right_click(&row(1));
    for item in period(T0 + 30_000, vec![ranked(9, "CQ W1AW FN31", T0 + 30_000)]) {
        page.item(A, item);
    }
    assert!(!page.exists(&row(1)), "the row has gone");
    assert_eq!(offered(&mut page), ["Ignore K1ABC", "Wanted K1ABC"]);
    page.click(&choice("create_entry"));
    assert_created(&page.one_post(), "K1ABC", 7);
}

// Proves: TC-037-004-N
// Factor: input=autoOnWhileChoicesOpen
#[test]
fn choices_open_when_auto_goes_on_close_and_give_nothing() {
    let mut page = with_wanted(&["W1AW"], 7);
    page.right_click(&row(1));
    let [left, top, right, bottom] = place(&mut page, &choice("create_entry"));
    page.station(A, vec![StationValue::AutoOn(true)]);
    page.settle();
    assert!(!page.exists(&choices()), "the choices close");
    page.click_at((left + right) / 2.0, (top + bottom) / 2.0, "left", 0);
    page.assert_no_post();
}

// Proves: TC-037-004-P
// Factor: input=wantedChoiceUnderAuto, autoOn=true
#[test]
fn while_auto_is_on_the_other_button_offers_wanted_alone_and_it_gives_one_create_entry() {
    let mut page = with_wanted_under_auto(&["W1AW"], 7);
    page.right_click(&row(1));
    assert_eq!(offered(&mut page), ["Wanted K1ABC"]);
    page.assert_no_post();
    page.click(&choice("create_entry"));
    assert_created(&page.one_post(), "K1ABC", 7);
}

// Proves: TC-037-004-P
// Factor: input=wantedChoiceUnderAuto, autoOn=true, wantedStanding=exactListed
#[test]
fn while_auto_is_on_the_other_button_offers_not_wanted_alone_and_it_gives_one_delete_entry() {
    let mut page = with_wanted_under_auto(&["K1*", "K1ABC"], 7);
    page.right_click(&row(1));
    assert_eq!(offered(&mut page), ["Not wanted K1ABC"]);
    page.assert_no_post();
    page.click(&choice("delete_entry"));
    assert_deleted(&page.one_post(), "K1ABC", 7);
}

// Proves: TC-037-004-P
// Factor: input=longPress, autoOn=true
#[test]
fn while_auto_is_on_a_long_press_offers_wanted_alone_and_it_gives_one_create_entry() {
    let mut page = with_wanted_under_auto(&["W1AW"], 7);
    page.long_press(&row(1));
    assert_eq!(offered(&mut page), ["Wanted K1ABC"]);
    page.assert_no_post();
    page.click(&choice("create_entry"));
    assert_created(&page.one_post(), "K1ABC", 7);
}

/// The values that come put the callsign on the wanted list, change the station's message and take
/// the row away; then Auto goes off and on again.
// Proves: TC-037-004-E
// Factor: input=wantedChoiceUnderAuto, autoOn=true
#[test]
fn a_choice_opened_while_auto_is_on_stays_as_it_was_when_values_come_and_auto_goes_off_and_on() {
    let mut page = with_wanted_under_auto(&[], 7);
    page.right_click(&row(1));
    page.shack(wanted_values(&["K1ABC"], 8));
    page.station(
        A,
        vec![StationValue::MessageToSend(Some(
            "DL1XYZ HB9BLA -07".into(),
        ))],
    );
    for item in period(T0 + 30_000, vec![ranked(9, "CQ W1AW FN31", T0 + 30_000)]) {
        page.item(A, item);
    }
    page.settle();
    assert!(!page.exists(&row(1)), "the row has gone");
    assert_eq!(offered(&mut page), ["Wanted K1ABC"], "values came");
    for auto_on in [false, true] {
        page.station(A, vec![StationValue::AutoOn(auto_on)]);
        page.settle();
        assert_eq!(offered(&mut page), ["Wanted K1ABC"], "Auto on: {auto_on}");
    }
    page.assert_no_post();
    page.click(&choice("create_entry"));
    assert_created(&page.one_post(), "K1ABC", 8);
}

/// The settings' refusal of a request for the wanted list.
fn refused(request: SettingsRequest, reason: SettingsRefusal) -> AnswerItem {
    AnswerItem::SettingsRefused(SettingsRefused {
        request,
        reason,
        field: None,
        what_runs: None,
    })
}

// Proves: TC-037-004-N
// Factor: input=wantedChoice
#[test]
fn a_refusal_or_a_failure_of_the_settings_shows_in_the_result_line() {
    let create = || {
        SettingsRequest::CreateEntry(Box::new(CreateEntry {
            collection: SettingsCollection::WantedList,
            expected_revision: Some(7),
            operating_strategy: None,
            wanted: Some(WantedEntry {
                pattern: "DL1XYZ".into(),
                added_utc_ms: 0,
            }),
            frequency: None,
        }))
    };
    let delete = SettingsRequest::DeleteEntry(DeleteEntry {
        collection: SettingsCollection::WantedList,
        expected_revision: Some(7),
        key: "K1ABC".into(),
    });
    let failed = AnswerItem::SettingsFailed(SettingsFailed {
        request: create(),
        reason: SettingsFailure::StorageUnavailable,
        detail: None,
    });
    let rows = [
        (
            2,
            "create_entry",
            refused(create(), SettingsRefusal::EntryExists),
        ),
        (
            1,
            "delete_entry",
            refused(delete, SettingsRefusal::EntryUnknown),
        ),
        (
            2,
            "create_entry",
            refused(create(), SettingsRefusal::RevisionConflict),
        ),
        (2, "create_entry", failed),
    ];
    // K1ABC of row 1 is an entry, DL1XYZ of row 2 is none.
    let mut page = with_wanted(&["K1ABC"], 7);
    for (at, (number, name, answer)) in rows.iter().enumerate() {
        answer_with(&mut page, name, answer);
        page.right_click(&row(*number));
        page.click(&choice(name));
        assert_eq!(posts(&mut page, at + 1).len(), at + 1, "given once");
        let message = answer.message().expect("its words");
        let shown = page.shown_text(&result_a());
        assert!(shown.contains(message), "{message} in {shown}");
    }
}

// Proves: TC-037-004-N
// Factor: input=wantedChoice
#[test]
fn a_wanted_choice_without_an_answer_shows_so_in_the_result_line() {
    let mut page = with_wanted(&[], 7);
    page.no_answer("create_entry");
    page.right_click(&row(1));
    page.click(&choice("create_entry"));
    page.one_post();
    assert_eq!(page.shown_text(&result_a()), "No answer from the server");
}

/// A row whose message has this text in place of the callsign that transmitted it.
fn without_callsign(number: u32, text: Option<&str>) -> RankedMessage {
    let mut message = ranked(number, "DL1XYZ <PJ4/K1ABC> -05", T0);
    message.decoded_message.content = "DL1XYZ <...> -05".into();
    let Some(PayloadFields::Standard(fields)) = &mut message.decoded_message.fields else {
        panic!("a standard message");
    };
    fields.from_callsign.text = text.map(Into::into);
    message
}

// Proves: TC-037-004-N
// Factor: input=otherButton
#[test]
fn a_row_without_a_callsign_that_transmitted_it_gives_and_offers_nothing() {
    let mut page = shown(
        station_base(A),
        vec![
            without_callsign(1, None),
            without_callsign(2, Some("<...>")),
            ranked(3, "TNX BOB 73 GL", T0),
        ],
    );
    for number in 1..=3 {
        page.right_click(&row(number));
        assert!(!page.exists(&a("[data-overlay]")), "row {number}: nothing");
        page.click(&row(number));
        page.eval(&format!("__wsjtRust.one({}).focus()", quoted(&row(number))));
        page.key(Key::Enter, 0);
    }
    page.assert_no_post();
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
fn while_auto_is_on_a_click_a_double_click_enter_and_a_double_tap_on_a_row_give_nothing() {
    let mut page = cqs(base_with(StationValue::AutoOn(true)));
    page.click(&row(1));
    page.double_click(&row(2));
    page.eval(&format!("__wsjtRust.one({}).focus()", quoted(&row(1))));
    page.key(Key::Enter, 0);
    page.double_tap(&row(3));
    page.assert_no_post();
}
