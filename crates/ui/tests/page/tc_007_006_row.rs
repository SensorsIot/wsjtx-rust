//! TC-007-006 'A decoded message's row' (CL-010-09), in Band Activity on the page.

use crate::fit::Window;
use crate::prelude::*;
use wsjt_rust_ranking::{DXpeditionAddressee, RankedMessage};
use wsjt_rust_settings::{Activity, OperatingMode, Theme};

/// A row of Band Activity.
fn row() -> String {
    a(&format!(
        "{} {}",
        part("band_activity"),
        rows_of("received")
    ))
}

/// A cell of the first row of Band Activity.
fn cell(column: &str) -> String {
    format!("{} [data-column=\"{column}\"]", row())
}

/// The page with one period of these RankedMessages, its RankedList come.
fn shown(values: Vec<StationValue>, shack: Vec<ShackValue>, messages: Vec<RankedMessage>) -> Page {
    let period_start = messages
        .first()
        .map(|m| m.decoded_message.period_start_ms)
        .unwrap_or(T0);
    Page::open(Opening::new(shack, values).items(period(period_start, messages)))
}

fn one(message: RankedMessage) -> Page {
    shown(station_base(A), shack_base(), vec![message])
}

/// The base run: standard messages with a grid, in FT8, in km, in a wide window; their DT at, above
/// and below zero.
// Proves: TC-007-006-P, TC-007-006-E
#[test]
fn a_standard_message_with_a_grid_shows_each_column() {
    let mut messages = three_cqs(T0, 1);
    for (message, dt) in messages.iter_mut().zip([0.2, 0.0, -0.3]) {
        message.decoded_message.dt_s = dt;
        message.decoded_message.frequency_hz = 1200.0;
    }
    let mut page = shown(station_base(A), shack_base(), messages);
    assert_eq!(page.count(&row()), 3);
    assert_eq!(
        page.texts(&cell("dt")),
        vec!["+0.2".to_owned(), "+0.0".to_owned(), "-0.3".to_owned()]
    );
    assert_eq!(page.shown_text(&cell("utc")), utc(T0));
    assert_eq!(page.shown_text(&cell("db")), "-7");
    assert_eq!(page.shown_text(&cell("dt")), "+0.2");
    assert_eq!(page.shown_text(&cell("freq")), "1200");
    assert_eq!(page.shown_text(&cell("message")), "CQ K1ABC FN42");
    assert_eq!(page.shown_text(&cell("dxcc")), "United States");
    assert_eq!(page.shown_text(&cell("distance")), "4523 km 285°");
    assert_eq!(
        page.attr(&row(), "data-highlight").as_deref(),
        Some(BLACK_ON)
    );
    assert_eq!(look(&mut page, &row()), Look::on(BLACK_ON, BLACK));
    let headers = page.shown_text(&a(&part("band_activity")));
    for header in ["UTC", "dB", "DT", "Freq", "Message"] {
        assert!(headers.contains(header), "the header {header}");
    }
    let family = page.eval(&format!(
        "getComputedStyle(__wsjtRust.one({})).fontFamily",
        quoted(&cell("message"))
    ));
    assert!(
        family.text().to_lowercase().contains("mono"),
        "a fixed-width font: {}",
        family.text()
    );
}

// Proves: TC-007-006-P
// Factor: stationOperatingMode=ft4
#[test]
fn in_ft4_the_utc_has_a_decimal() {
    let start = T0 + 7_500;
    let values = base_with(StationValue::OperatingMode(OperatingMode::Ft4));
    let mut page = shown(
        values,
        shack_base(),
        vec![ranked(1, "CQ K1ABC FN42", start)],
    );
    assert_eq!(page.shown_text(&cell("utc")), format!("{}.5", utc(start)));
}

// Proves: TC-007-006-P
// Factor: miles=true
#[test]
fn where_ranking_gives_miles_the_distance_is_in_miles() {
    let mut message = ranked(1, "CQ K1ABC FN42", T0);
    if let Some(distance) = message.grid_distance.as_mut() {
        distance.miles = Some(2810);
    }
    let mut page = one(message);
    let distance = page.shown_text(&cell("distance"));
    assert!(distance.contains("2810 mi"), "in miles: {distance}");
    assert!(!distance.contains("km"), "not in km: {distance}");
}

/// The columns stand one beside the other, each below its header.
// Proves: TC-007-006-P
// Factor: window=smallest
#[test]
fn the_smallest_window_shows_the_columns_and_their_headers() {
    let window = Window::Smallest;
    let (width, height) = window.size();
    let opening = Opening::new(shack_base(), station_base(A))
        .items(period(T0, vec![ranked(1, "CQ K1ABC FN42", T0)]))
        .sized(width, height);
    let mut page = Page::open(opening);
    let columns = ["utc", "db", "dt", "freq", "message", "dxcc", "distance"];
    let places = columns.map(|name| place(&mut page, &cell(name)));
    assert!(
        places.windows(2).all(|two| two[0][2] <= two[1][0] + 0.5),
        "side by side: {places:?}"
    );
    let shown = columns.map(|name| page.shown_text(&cell(name)));
    let expected = [
        &utc(T0),
        "-7",
        "+0.2",
        "1200",
        "CQ K1ABC FN42",
        "United States",
        "4523 km 285°",
    ];
    assert_eq!(shown, expected);
    let headers = page.shown_text(&a(&part("band_activity")));
    for header in ["UTC", "dB", "DT", "Freq", "Message"] {
        assert!(headers.contains(header), "the header {header}");
    }
}

// Proves: TC-007-006-P
// Factor: window=phone
#[test]
fn a_phone_shows_a_compact_row_of_two_lines_without_headers() {
    let (width, height) = Window::Phone.size();
    let opening = Opening::new(shack_base(), station_base(A))
        .items(period(T0, vec![ranked(1, "CQ K1ABC FN42", T0)]))
        .sized(width, height)
        .touch();
    let mut page = Page::open(opening);
    let [_, top, _, bottom] = place(&mut page, &row());
    let line = number(&page.eval(&format!(
        "parseFloat(getComputedStyle(__wsjtRust.one({})).lineHeight) || 16",
        quoted(&cell("message"))
    )));
    assert!(
        bottom - top >= 1.8 * line,
        "two lines: {} for {line}",
        bottom - top
    );
    let text = page.shown_text(&a(&part("band_activity")));
    for header in ["Freq", "Message"] {
        assert!(!text.contains(header), "no header {header}");
    }
    assert!(text.contains("CQ K1ABC FN42"));
}

// Proves: TC-007-006-P
// Factor: message=hashedCallsign
#[test]
fn a_hashed_callsign_shows_as_text_in_angle_brackets() {
    let mut page = one(ranked(1, "CQ <PJ4/K1ABC> FK52", T0));
    assert_eq!(page.shown_text(&cell("message")), "CQ <PJ4/K1ABC> FK52");
}

// Proves: TC-007-006-P
// Factor: message=aPriori
#[test]
fn a_message_decoded_with_a_priori_help_shows_its_mark() {
    let mut message = ranked(1, "K1ABC HB9BLA JN47", T0);
    message.decoded_message.a_priori = Some(3);
    let mut page = one(message);
    let text = page.shown_text(&cell("message"));
    assert!(text.starts_with("K1ABC HB9BLA JN47"), "{text}");
    assert!(text.ends_with("a3"), "apart, after it: {text}");
}

// Proves: TC-007-006-P
// Factor: message=lowConfidence
#[test]
fn a_message_of_low_confidence_shows_the_question_mark() {
    let mut message = ranked(1, "CQ K1ABC FN42", T0);
    message.decoded_message.low_confidence = true;
    let mut page = one(message);
    let text = page.shown_text(&cell("message"));
    assert!(
        text.ends_with('?') && text.starts_with("CQ K1ABC FN42"),
        "{text}"
    );
}

// Proves: TC-007-006-P
// Factor: message=noGrid
#[test]
fn without_a_grid_the_distance_is_that_of_the_entity_with_a_tilde() {
    let mut message = ranked(1, "CQ K1ABC", T0);
    message.grid_distance = None;
    let mut page = one(message);
    assert_eq!(page.shown_text(&cell("distance")), "~6300 km");
}

// Proves: TC-007-006-P
// Factor: message=dxpedition
#[test]
fn a_dxpedition_message_shows_as_one_row_in_the_place_and_highlight_of_the_first() {
    let content = "K1ABC RR73; HB9BLA <KH1/KH7Z> -12";
    let mut first = ranked(2, content, T0);
    first.dxpedition_addressee = Some(DXpeditionAddressee::SecondCallsign);
    first.highlight = Some(WHITE_ON.into());
    first.rank = Some(1);
    let mut other = ranked(1, "CQ DL1XYZ JO62", T0);
    other.rank = Some(2);
    let mut second = ranked(2, content, T0);
    second.dxpedition_addressee = Some(DXpeditionAddressee::FirstCallsign);
    second.highlight = Some(BLACK_ON.into());
    second.rank = Some(3);
    let messages = vec![first, other, second.clone()];
    let mut page = shown(station_base(A), shack_base(), messages);
    let messages = page.texts(&cell("message"));
    assert_eq!(messages.len(), 2, "one row for the two: {messages:?}");
    assert_eq!(messages[0], content, "in the place of the first");
    assert_eq!(look(&mut page, &row()), Look::on(WHITE_ON, WHITE));
    // The second given again changes nothing of the row.
    second.highlight = Some("#00ff00".into());
    given_again(&mut page, second);
    assert_eq!(page.texts(&cell("message")), messages);
    assert_eq!(look(&mut page, &row()), Look::on(WHITE_ON, WHITE));
}

/// The row of this message number.
fn row_of(number: u32) -> String {
    format!("{}[data-message=\"{number}\"]", row())
}

/// The RankedMessage is given again by itself, after the RankedList of its period.
fn given_again(page: &mut Page, message: RankedMessage) {
    let again = StationItem::RankedMessage(Box::new(message));
    page.item(A, sourced(again));
}

/// Every text of the row is white, also the mark that stands apart.
// Proves: TC-007-006-P
// Factor: rowGround=highlightWithWhiteText
#[test]
fn a_dark_highlight_is_the_rows_ground_with_every_text_white() {
    let mut message = ranked(1, "K1ABC HB9BLA JN47", T0);
    message.highlight = Some(WHITE_ON.into());
    message.decoded_message.a_priori = Some(3);
    let mut page = one(message);
    assert!(page.shown_text(&cell("message")).ends_with("a3"));
    assert_eq!(look(&mut page, &row()), Look::on(WHITE_ON, WHITE));
}

/// Black on one side of the equal contrast to black and white, white on the other. Both are equal at
/// the relative luminance L with (L + 0.05) / 0.05 = 1.05 / (L + 0.05), L = 0.1791: between
/// #74757a (0.1784) and #76757a (0.1798). #0066ff has L = 0.167. The same in every theme.
// Proves: TC-007-006-E
// Factor: rowGround=highlightWithWhiteText
#[test]
fn the_text_turns_from_white_to_black_at_equal_contrast_in_every_theme() {
    let highlights = [("#74757a", WHITE), ("#76757a", BLACK), ("#0066ff", WHITE)];
    let messages = three_cqs(T0, 1).into_iter().zip(highlights);
    let messages = messages.map(|(message, (highlight, _))| RankedMessage {
        highlight: Some(highlight.into()),
        ..message
    });
    let mut page = shown(station_base(A), shack_base(), messages.collect());
    for chosen in [Theme::Day, Theme::Dark, Theme::Night] {
        page.shack(vec![theme(chosen)]);
        page.settle();
        for (number, (highlight, text)) in (1..).zip(highlights) {
            let found = look(&mut page, &row_of(number));
            assert_eq!(found, Look::on(highlight, text), "{chosen:?}");
        }
    }
}

// Proves: TC-007-006-P
// Factor: rowGround=noHighlight
#[test]
fn a_row_without_a_highlight_has_the_ground_and_the_text_of_the_theme() {
    let mut message = ranked(1, "CQ K1ABC FN42", T0);
    message.highlight = None;
    let mut page = one(message);
    assert_eq!(page.attr(&row(), "data-highlight"), None);
    let expected = theme_look(&mut page, &row());
    assert_eq!(look(&mut page, &row()), expected);
}

/// The Look of a grey row without a highlight: the ground of the theme and one other text colour.
#[track_caller]
fn assert_grey(page: &mut Page, row: &str) {
    let theme = theme_look(page, row);
    let grey = look(page, row);
    assert_eq!(grey.ground, theme.ground, "the ground of the theme");
    assert_eq!(grey.texts.len(), 1, "every text: {grey:?}");
    assert_ne!(grey.texts, theme.texts, "the grey text");
}

// Proves: TC-007-006-P
// Factor: rowGround=greyWithoutHighlight
#[test]
fn a_grey_row_without_a_highlight_has_the_ground_of_the_theme_and_the_grey_text() {
    let mut message = ranked(1, "CQ K1ABC FN42", T0);
    message.highlight = None;
    message.grey = true;
    let mut page = one(message);
    assert_grey(&mut page, &row());
}

/// Grey changes the text only where the row has no highlight.
// Proves: TC-007-006-E
// Factor: rowGround=greyWithoutHighlight
#[test]
fn a_grey_row_on_a_highlight_has_the_text_of_the_highlight() {
    let mut message = ranked(1, "CQ K1ABC FN42", T0);
    message.grey = true;
    let mut page = one(message);
    assert_eq!(look(&mut page, &row()), Look::on(BLACK_ON, BLACK));
}

// Proves: TC-007-006-P
// Factor: rowGround=givenAgain
#[test]
fn a_message_given_again_keeps_its_row_its_place_and_its_tip_on_the_other_highlight() {
    let messages = three_cqs(T0, 1);
    let mut again = messages[1].clone();
    let tip = again.why.clone();
    assert!(tip.is_some(), "the RankedList has a tip");
    let mut page = shown(station_base(A), shack_base(), messages);
    let before = page.texts(&cell("message"));
    again.highlight = Some(WHITE_ON.into());
    again.why = None;
    given_again(&mut page, again);
    assert_eq!(page.texts(&cell("message")), before, "no other row");
    assert_eq!(page.attr(&row_of(2), "title"), tip);
    assert_eq!(look(&mut page, &row_of(2)), Look::on(WHITE_ON, WHITE));
    for other in [1, 3] {
        assert_eq!(look(&mut page, &row_of(other)), Look::on(BLACK_ON, BLACK));
    }
}

/// The grey is the RankedList's: a message given again without a highlight goes back to the theme,
/// grey only where the list has it so.
// Proves: TC-007-006-E
// Factor: rowGround=givenAgain
#[test]
fn a_message_given_again_does_not_change_the_grey_of_the_ranked_list() {
    let mut messages = three_cqs(T0, 1);
    messages[1].grey = true;
    let again = |at: usize, grey| RankedMessage {
        highlight: None,
        grey,
        ..messages[at].clone()
    };
    let (first, second) = (again(0, true), again(1, false));
    let mut page = shown(station_base(A), shack_base(), messages);
    given_again(&mut page, first);
    given_again(&mut page, second);
    let theme = theme_look(&mut page, &row_of(1));
    assert_eq!(look(&mut page, &row_of(1)), theme, "not grey in the list");
    assert_grey(&mut page, &row_of(2));
}

/// A later RankedList of the period gives the place, the tip and the grey, and no highlight.
// Proves: TC-007-006-E
// Factor: rowGround=givenAgain
#[test]
fn a_ranked_list_given_again_leaves_the_highlight_given_by_itself() {
    let messages = three_cqs(T0, 1);
    let mut page = shown(station_base(A), shack_base(), messages.clone());
    let mut anew = messages;
    anew.rotate_left(1);
    for message in &mut anew {
        message.highlight = Some(WHITE_ON.into());
        message.why = Some("wanted".into());
    }
    let list = StationItem::RankedList(Box::new(ranked_list(T0, anew)));
    page.item(A, sourced(list));
    assert_eq!(
        page.texts(&cell("message")),
        ["CQ DL1XYZ JO62", "CQ JA1AAA PM95", "CQ K1ABC FN42"]
    );
    for number in [1, 2, 3] {
        assert_eq!(
            page.attr(&row_of(number), "title").as_deref(),
            Some("wanted")
        );
        assert_eq!(look(&mut page, &row_of(number)), Look::on(BLACK_ON, BLACK));
    }
}

/// The RankedList of the period T0, given alone: none of its RankedMessages comes by itself.
fn list_alone(messages: Vec<RankedMessage>) -> SourcedItem {
    sourced(StationItem::RankedList(Box::new(ranked_list(T0, messages))))
}

// Proves: TC-007-006-P
// Factor: message=unresolvedHash
#[test]
fn a_message_from_an_unresolved_hash_is_on_the_highlight_of_the_ranked_list() {
    let list = list_alone(vec![from_unresolved_hash(1, "-10", T0)]);
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)).items(vec![list]));
    assert_eq!(page.texts(&cell("message")), ["HB9BLA <...> -10"]);
    assert_eq!(look(&mut page, &row()), Look::on(BLACK_ON, BLACK));
}

/// The page with a CQ, given by itself too, and two messages from unresolved hashes, 2 and 3; then
/// the RankedList again with this highlight for the first of the two. The rows keep their places, and
/// the two others their look.
fn list_given_again(highlight: Option<&str>) -> Page {
    let cq = ranked(1, "CQ K1ABC FN42", T0);
    let mut messages = vec![
        cq.clone(),
        from_unresolved_hash(2, "-10", T0),
        from_unresolved_hash(3, "-12", T0),
    ];
    let by_itself = sourced(StationItem::RankedMessage(Box::new(cq)));
    let items = vec![by_itself, list_alone(messages.clone())];
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)).items(items));
    let contents = ["CQ K1ABC FN42", "HB9BLA <...> -10", "HB9BLA <...> -12"];
    assert_eq!(page.texts(&cell("message")), contents);
    messages[1].highlight = highlight.map(Into::into);
    page.item(A, list_alone(messages));
    assert_eq!(page.texts(&cell("message")), contents, "each in its place");
    for other in [1, 3] {
        assert_eq!(look(&mut page, &row_of(other)), Look::on(BLACK_ON, BLACK));
    }
    page
}

// Proves: TC-007-006-P
// Factor: rowGround=listGivenAgain, message=unresolvedHash
#[test]
fn a_ranked_list_given_again_gives_a_message_from_an_unresolved_hash_its_other_highlight() {
    let mut page = list_given_again(Some(WHITE_ON));
    assert_eq!(look(&mut page, &row_of(2)), Look::on(WHITE_ON, WHITE));
}

// Proves: TC-007-006-E
// Factor: rowGround=listGivenAgain, message=unresolvedHash
#[test]
fn a_ranked_list_given_again_without_the_highlight_gives_the_row_the_theme() {
    let mut page = list_given_again(None);
    let theme = theme_look(&mut page, &row_of(2));
    assert_eq!(look(&mut page, &row_of(2)), theme);
}

// Proves: TC-007-006-P
// Factor: message=unranked
#[test]
fn a_message_ranking_does_not_rank_shows_without_a_rank() {
    let mut message = ranked(1, "K1ABC DL1XYZ 73", T0);
    message.rank = None;
    message.result_kind = None;
    message.highlight = None;
    let mut page = one(message);
    assert_eq!(page.count(&row()), 1, "every decoded message shows");
    assert_eq!(page.attr(&row(), "data-highlight"), None);
    assert!(!page.exists(&format!("{} [data-value=\"rank\"]", row())));
}

/// A hound shack where Fox codes show, and one message of a Fox's code.
fn fox_code(code: &str, activity: Activity, show: bool) -> usize {
    let values = base_with(StationValue::ActivityInForce(activity));
    let shack = with_shack(shack_base(), display_with(|d| d.show_fox_codes = show));
    let mut page = shown(values, shack, vec![ranked(1, &format!("K8R.{code}"), T0)]);
    page.count(&row())
}

// Proves: TC-007-006-P
// Factor: message=foxCodeShown
#[test]
fn a_fox_code_shows_under_hound_with_the_setting_on() {
    assert_eq!(fox_code("920749", Activity::Hound, true), 1);
}

// Proves: TC-007-006-N
// Factor: message=foxCodeHidden
#[test]
fn a_fox_code_000000_stays_hidden() {
    assert_eq!(fox_code("000000", Activity::Hound, true), 0);
}

// Proves: TC-007-006-N
// Factor: message=foxCodeHidden
#[test]
fn a_fox_code_stays_hidden_with_the_setting_off() {
    assert_eq!(fox_code("920749", Activity::Hound, false), 0);
}

// Proves: TC-007-006-N
// Factor: message=foxCodeHidden
#[test]
fn a_fox_code_stays_hidden_while_the_activity_is_not_hound() {
    assert_eq!(fox_code("920749", Activity::None, true), 0);
}

/// The page with no period, or one of these.
fn empty_with(items: Vec<SourcedItem>) -> String {
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)).items(items));
    page.shown_text(&a(&format!("{} [data-empty]", part("band_activity"))))
}

fn empty_list(complete: bool) -> Vec<SourcedItem> {
    let mut list = ranked_list(T0, Vec::new());
    list.period_decoded.complete = complete;
    vec![sourced(wsjt_rust_ui::StationItem::RankedList(Box::new(
        list,
    )))]
}

// Proves: TC-007-006-P
// Factor: empty=noPeriodYet
#[test]
fn before_the_first_ranked_list_it_listens_for_the_operating_mode() {
    assert_eq!(empty_with(Vec::new()), "Listening for FT8");
}

// Proves: TC-007-006-P
// Factor: empty=completeEmpty
#[test]
fn a_complete_period_without_messages_shows_no_stations_decoded() {
    assert_eq!(empty_with(empty_list(true)), "No stations decoded");
}

// Proves: TC-007-006-P
// Factor: empty=partialEmpty
#[test]
fn a_partial_period_without_messages_says_so() {
    assert_eq!(
        empty_with(empty_list(false)),
        "No stations decoded in partial attempt"
    );
}
