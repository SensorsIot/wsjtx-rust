//! TC-007-006 'A decoded message's row' (CL-010-09), in Band Activity on the page.

use crate::prelude::*;
use wsjt_rust_ranking::{DXpeditionAddressee, Highlight, RankedMessage};
use wsjt_rust_settings::{Activity, OperatingMode};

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
    assert_eq!(page.attr(&row(), "data-highlight").as_deref(), Some("cq"));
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

// Proves: TC-007-006-P
// Factor: window=narrow
#[test]
fn a_narrow_window_shows_a_compact_row_of_two_lines_without_headers() {
    let opening = Opening::new(shack_base(), station_base(A))
        .items(period(T0, vec![ranked(1, "CQ K1ABC FN42", T0)]))
        .sized(layout::phone_width_px(), 800);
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
fn a_dxpedition_message_shows_as_one_row_in_the_place_and_colour_of_the_first() {
    let content = "K1ABC RR73; HB9BLA <KH1/KH7Z> -12";
    let mut first = ranked(2, content, T0);
    first.dxpedition_addressee = Some(DXpeditionAddressee::SecondCallsign);
    first.highlight = Some(Highlight::MyCall);
    first.rank = Some(1);
    let mut other = ranked(1, "CQ DL1XYZ JO62", T0);
    other.rank = Some(2);
    let mut second = ranked(2, content, T0);
    second.dxpedition_addressee = Some(DXpeditionAddressee::FirstCallsign);
    second.highlight = Some(Highlight::Cq);
    second.rank = Some(3);
    let mut page = shown(station_base(A), shack_base(), vec![first, other, second]);
    let messages = page.texts(&cell("message"));
    assert_eq!(messages.len(), 2, "one row for the two: {messages:?}");
    assert_eq!(messages[0], content, "in the place of the first");
    assert_eq!(
        page.attr(&row(), "data-highlight").as_deref(),
        Some("my_call")
    );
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
