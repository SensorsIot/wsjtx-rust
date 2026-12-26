//! TC-050-010 'The messages of Rx Frequency' (CL-050-09).
//!
//! The base run opens the page with what the real StationUI gives a BrowserPage at its opening
//! (StationUI::shown), so that the rows it begins with are the StationUI's own. Its owners and its
//! links are TestFakes that take nothing: no act is given in that run.

use crate::prelude::*;
use wsjt_rust_bandpicture::{DecodedMessage, FeedCondition, HearingCondition, OtherStationHearing};
use wsjt_rust_qso::{Message, StartRefusal, StartRefused};
use wsjt_rust_ranking::RankedMessage;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_ui::{rx_frequency_rows, AnswerItem};

/// The rows of Rx Frequency of a kind.
fn rows(kind: &str) -> String {
    a(&format!("{} {}", part("rx_frequency"), rows_of(kind)))
}

/// The received row of this message number.
fn row(number: u32) -> String {
    format!("{}[data-message=\"{number}\"]", rows("received"))
}

/// A decoded message receive marked for Rx Frequency, at 1500 Hz, of this number and period.
fn marked(number: u32, content: &str, start: i64) -> DecodedMessage {
    DecodedMessage {
        content: content.into(),
        frequency_hz: 1500.0,
        period_start_ms: start,
        snr_db: -12,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: None,
        message_number: number,
        for_rx_frequency: true,
    }
}

fn decoded_item(message: DecodedMessage) -> SourcedItem {
    sourced(StationItem::DecodedMessage(Box::new(message)))
}

/// The RankedMessage of a marked message, on this highlight and grey or not. Its DecodedMessage is
/// that message: the same frequency, SNR, DT and marks, and like it without family and fields.
fn ranked_as(message: &DecodedMessage, highlight: Option<&str>, grey: bool) -> SourcedItem {
    let mut ranked = ranked(
        message.message_number,
        &message.content,
        message.period_start_ms,
    );
    let same = &mut ranked.decoded_message;
    same.frequency_hz = message.frequency_hz;
    same.snr_db = message.snr_db;
    same.dt_s = message.dt_s;
    same.a_priori = message.a_priori;
    same.low_confidence = message.low_confidence;
    same.for_rx_frequency = message.for_rx_frequency;
    same.family = None;
    same.fields = None;
    assert!(message.family.is_none() && message.fields.is_none());
    ranked.highlight = highlight.map(Into::into);
    ranked.grey = grey;
    sourced(StationItem::RankedMessage(Box::new(ranked)))
}

/// The RankedMessage of a marked message, on a highlight.
fn its_ranked(message: &DecodedMessage) -> SourcedItem {
    ranked_as(message, Some(BLACK_ON), false)
}

/// The page with these items given after its opening.
fn with_items(values: Vec<StationValue>, shack: Vec<ShackValue>, items: Vec<SourcedItem>) -> Page {
    let mut page = Page::open(Opening::new(shack, values));
    for item in items {
        page.item(A, item);
    }
    page
}

/// The message to the shack, received, and its RankedMessage.
fn a_call() -> Vec<SourcedItem> {
    let message = marked(7, "HB9BLA K1ABC FN42", T0);
    vec![its_ranked(&message), decoded_item(message)]
}

/// What the real StationUI gives a BrowserPage that opens after this many marked messages, one a
/// period, numbered from 1, the last with its RankedMessage.
fn opening_after(count: u32) -> Vec<SourcedItem> {
    let mut ui = quiet_station_ui(station_base(A));
    for number in 1..=count {
        let start = T0 + 15_000 * i64::from(number);
        let message = marked(number, &format!("HB9BLA K{number}AA FN42"), start);
        if number == count {
            ui.item(its_ranked(&message).item);
        }
        ui.item(StationItem::DecodedMessage(Box::new(message)));
    }
    let (_, items) = ui.shown();
    items.into_iter().cloned().collect()
}

/// The station in a QSO with K1ABC, heard by two, whether K1ABC hears it unknown.
fn in_qso_heard_by_two() -> Vec<StationValue> {
    let mut values = station_base(A);
    for value in [
        StationValue::MessageToSend(Some("K1ABC HB9BLA -12".into())),
        StationValue::OtherStationHearing(Some(OtherStationHearing {
            callsign: "K1ABC".into(),
            condition: HearingCondition::Unknown,
            spot_seconds: None,
            snr_db: None,
        })),
        StationValue::HeardBy(vec!["W1AW".into(), "JA1AAA".into()]),
        StationValue::HeardByCount(Some(2)),
        StationValue::FeedCondition(FeedCondition::Connected),
    ] {
        values = with_station(values, value);
    }
    values
}

/// The base run: a page that opens late begins with the latest rows, at most
/// rxFrequencyRows::atOpening, oldest first and newest at the bottom, a marked row in the colour of
/// its RankedMessage; a single click on a row gives nothing. Above them 'Heard by 2', the callsigns
/// on the pointer, and 'Hears us: unknown'.
// Proves: TC-050-010-P, TC-050-010-E
#[test]
fn a_page_opened_later_begins_with_the_latest_rows_oldest_first() {
    let limit = rx_frequency_rows::AT_OPENING as u32;
    let all = Page::open(Opening::new(shack_base(), station_base(A)).items(opening_after(limit)))
        .count(&rows("received"));
    assert_eq!(all, limit as usize, "at the limit every row");
    let mut page = Page::open(
        Opening::new(shack_base(), in_qso_heard_by_two()).items(opening_after(limit + 1)),
    );
    assert_eq!(page.count(&rows("received")), limit as usize);
    let marked_row = row(limit + 1);
    assert_eq!(look(&mut page, &marked_row), Look::on(BLACK_ON, BLACK));
    let heard = a(&line("heard"));
    let text = page.shown_text(&heard);
    assert!(text.contains("Heard by 2"), "{text}");
    assert!(text.contains("Hears us: unknown"), "{text}");
    let on_pointer = page.eval(&format!(
        "[...__wsjtRust.one({0}).querySelectorAll('[title]'), __wsjtRust.one({0})].map(e => e.title).join(' ')",
        quoted(&heard)
    ));
    let titles = match on_pointer {
        Json::String(text) => text,
        other => other.text(),
    };
    assert!(
        titles.contains("W1AW") && titles.contains("JA1AAA"),
        "the callsigns on the pointer: {titles}"
    );
    assert!(!page.exists(&row(1)), "the oldest goes");
    let first = place(&mut page, &row(2));
    let last = place(&mut page, &row(limit + 1));
    assert!(first[1] < last[1], "oldest first, newest at the bottom");
    let cells = page.texts(&format!("{} [data-column]", row(limit + 1)));
    assert_eq!(cells.len(), 5, "UTC, dB, DT, Freq and Message: {cells:?}");
    let start = T0 + 15_000 * i64::from(limit + 1);
    assert_eq!(
        cells,
        vec![
            utc(start),
            "-12".to_owned(),
            "+0.1".into(),
            "1500".into(),
            format!("HB9BLA K{}AA FN42", limit + 1)
        ]
    );
    page.click(&row(limit + 1));
    page.assert_no_post();
}

/// The message has come and its RankedMessage has not; once that comes, the same row has its
/// highlight.
// Proves: TC-050-010-P
// Factor: row=withoutRankedMessage
#[test]
fn a_row_without_a_ranked_message_has_no_colour_and_takes_no_double_click() {
    let message = marked(8, "HB9BLA DL1XYZ JO62", T0);
    let items = vec![decoded_item(message.clone())];
    let mut page = with_items(station_base(A), shack_base(), items);
    assert_eq!(page.attr(&row(8), "data-highlight"), None);
    let theme = theme_look(&mut page, &row(8));
    assert_eq!(look(&mut page, &row(8)), theme, "nor is it grey");
    page.double_click(&row(8));
    page.assert_no_post();
    page.item(A, its_ranked(&message));
    assert_eq!(contents(&mut page), ["HB9BLA DL1XYZ JO62"], "the same row");
    assert_eq!(look(&mut page, &row(8)), Look::on(BLACK_ON, BLACK));
}

// Proves: TC-050-010-P
// Factor: row=fromUnresolvedHash
#[test]
fn a_row_from_an_unresolved_hash_is_on_the_highlight_of_its_ranked_message() {
    let message = marked(8, "HB9BLA <...> -10", T0);
    let StationItem::RankedMessage(of_message) = its_ranked(&message).item else {
        unreachable!("its_ranked gives a RankedMessage");
    };
    // What ranking gives of a message that names no other station, of this DecodedMessage.
    let ranked = RankedMessage {
        decoded_message: of_message.decoded_message,
        ..from_unresolved_hash(8, "-10", T0)
    };
    let ranked = sourced(StationItem::RankedMessage(Box::new(ranked)));
    let items = vec![decoded_item(message), ranked];
    let mut page = with_items(station_base(A), shack_base(), items);
    assert_eq!(contents(&mut page), ["HB9BLA <...> -10"]);
    assert_eq!(look(&mut page, &row(8)), Look::on(BLACK_ON, BLACK));
}

/// Rx Frequency with three marked messages, numbered 7 to 9, the middle one with this RankedMessage;
/// and the middle message.
fn three_rows(highlight: Option<&str>, grey: bool) -> (Page, DecodedMessage) {
    let messages: Vec<DecodedMessage> = (7..=9)
        .map(|n| marked(n, &format!("HB9BLA K{n}AA FN42"), T0))
        .collect();
    let mut items = vec![ranked_as(&messages[1], highlight, grey)];
    items.extend(messages.iter().cloned().map(decoded_item));
    let page = with_items(station_base(A), shack_base(), items);
    (page, messages[1].clone())
}

/// The messages of the received rows, top first.
fn contents(page: &mut Page) -> Vec<String> {
    page.texts(&format!("{} [data-column=\"message\"]", rows("received")))
}

/// The three rows stand as they came.
#[track_caller]
fn assert_three_rows(page: &mut Page) {
    let expected = [7, 8, 9].map(|n| format!("HB9BLA K{n}AA FN42"));
    assert_eq!(contents(page), expected, "the same rows in their place");
}

// Proves: TC-050-010-P
// Factor: highlightShown=givenAgain
#[test]
fn a_ranked_message_given_again_puts_its_row_on_the_other_highlight() {
    let (mut page, message) = three_rows(Some(BLACK_ON), false);
    assert_eq!(look(&mut page, &row(8)), Look::on(BLACK_ON, BLACK));
    page.item(A, ranked_as(&message, Some(WHITE_ON), false));
    assert_three_rows(&mut page);
    assert_eq!(look(&mut page, &row(8)), Look::on(WHITE_ON, WHITE));
    // And without one it is on the ground of the theme again.
    page.item(A, ranked_as(&message, None, false));
    let theme = theme_look(&mut page, &row(8));
    assert_eq!(look(&mut page, &row(8)), theme);
}

// Proves: TC-050-010-P
// Factor: highlightShown=greyGivenAgain
#[test]
fn a_ranked_message_given_again_grey_gives_its_row_the_grey_text() {
    let (mut page, message) = three_rows(None, false);
    let theme = theme_look(&mut page, &row(8));
    assert_eq!(look(&mut page, &row(8)), theme, "not grey before");
    page.item(A, ranked_as(&message, None, true));
    assert_three_rows(&mut page);
    let grey = look(&mut page, &row(8));
    assert_eq!(grey.ground, theme.ground, "the ground of the theme");
    assert_eq!(grey.texts.len(), 1, "every text: {grey:?}");
    assert_ne!(grey.texts, theme.texts, "the grey text");
    page.item(A, ranked_as(&message, None, false));
    assert_eq!(look(&mut page, &row(8)), theme, "given again not grey");
}

/// HB9BLA's own message on the air at 12:00:15.
fn sent() -> SourcedItem {
    sourced(StationItem::SentMessage(Message {
        content: "K1ABC HB9BLA -12".into(),
        frequency_hz: 1500.0,
        period_start_ms: T0 + 15_000,
        snr_db: None,
    }))
}

// Proves: TC-050-010-P
// Factor: row=ownTransmission
#[test]
fn an_own_transmission_shows_as_one_row_at_its_period() {
    let mut items = a_call();
    items.push(sent());
    let mut page = with_items(station_base(A), shack_base(), items);
    assert_eq!(page.count(&rows("sent")), 1);
    let text = page.shown_text(&rows("sent"));
    for part in [utc(T0 + 15_000).as_str(), "Tx", "1500", "K1ABC HB9BLA -12"] {
        assert!(text.contains(part), "{part} in {text}");
    }
    let received = place(&mut page, &row(7));
    let own = place(&mut page, &rows("sent"));
    assert!(received[1] < own[1], "at its period, after the one before");
    page.double_click(&rows("sent"));
    page.assert_no_post();
}

// Proves: TC-050-010-N
// Factor: row=ownTransmission, txMessages=off
#[test]
fn with_tx_messages_off_no_own_transmission_shows() {
    let shack = with_shack(
        shack_base(),
        display_with(|d| d.tx_messages_to_rx_frequency = false),
    );
    let mut page = with_items(station_base(A), shack, vec![sent()]);
    assert_eq!(page.count(&rows("sent")), 0);
}

// Proves: TC-050-010-P
// Factor: erased=true
#[test]
fn after_erase_only_the_rows_that_come_after_show() {
    let mut page = with_items(station_base(A), shack_base(), a_call());
    page.click(&a(&control("erase")));
    assert_eq!(
        page.count(&a(&format!("{} [data-row]", part("rx_frequency")))),
        0
    );
    page.item(
        A,
        decoded_item(marked(9, "HB9BLA JA1AAA PM95", T0 + 15_000)),
    );
    assert_eq!(page.count(&rows("received")), 1);
    assert!(page.exists(&row(9)));
}

/// A received row and an own transmission, before and after a change of the station's band and, from
/// the requirement, of its OperatingMode. In FT4 the UTC of a row may show its tenth (RowColumn).
// Proves: TC-050-010-P
// Factor: bandChanged=true
#[test]
fn a_change_of_the_band_or_of_the_operating_mode_leaves_the_rows() {
    let mut items = a_call();
    items.push(sent());
    let mut page = with_items(station_base(A), shack_base(), items);
    let every = a(&format!("{} [data-row]", part("rx_frequency")));
    let shown = |page: &mut Page| -> Vec<String> {
        let texts = page.texts(&every).into_iter();
        texts
            .map(|t| t.replace(":00.0\n", ":00\n").replace(":15.0\n", ":15\n"))
            .collect()
    };
    let before = shown(&mut page);
    assert_eq!(before.len(), 2);
    let rows_stay = |page: &mut Page| {
        page.settle();
        assert_eq!(shown(page), before);
        assert!(page.exists(&row(7)));
        assert_eq!(page.count(&rows("sent")), 1);
    };
    page.station(A, vec![StationValue::Band(Some("40m".into()))]);
    rows_stay(&mut page);
    page.station(A, vec![StationValue::OperatingMode(OperatingMode::Ft4)]);
    rows_stay(&mut page);
}

// Proves: TC-050-010-P
// Factor: doubleClick=true
#[test]
fn a_double_click_on_a_marked_row_gives_station_chosen_alone() {
    let mut page = with_items(station_base(A), shack_base(), a_call());
    page.double_click(&row(7));
    let post = page.one_post();
    assert_eq!(post.name, "station_chosen");
    let (source, number, _) = named_message(&post);
    assert_eq!(
        (source.as_deref(), number.as_deref()),
        (Some("1"), Some("7"))
    );
    page.settle();
    assert_eq!(page.posts().len(), 1, "no DX call from Rx Frequency");
}

// Proves: TC-050-010-N
// Factor: doubleClick=true; the start refused, from the requirement
#[test]
fn a_double_click_refused_shows_its_reason_in_the_result_line() {
    let mut page = with_items(station_base(A), shack_base(), a_call());
    let refused = AnswerItem::StartRefused(StartRefused {
        reason: StartRefusal::CallsignsNotSendable,
    });
    answer_with(&mut page, "station_chosen", &refused);
    page.double_click(&row(7));
    page.one_post();
    let shown = page.shown_text(&result_a());
    assert_eq!(Some(shown.as_str()), refused.message());
}

// Proves: TC-050-010-N
// Factor: doubleClick=true
#[test]
fn while_auto_is_on_a_double_click_gives_nothing() {
    let mut page = with_items(
        base_with(StationValue::AutoOn(true)),
        shack_base(),
        a_call(),
    );
    page.double_click(&row(7));
    page.double_tap(&row(7));
    page.assert_no_post();
}

/// The line of who hears the station, with this count of the band picture and no callsign.
fn heard_by(count: Option<usize>) -> String {
    let mut page = open(base_with(StationValue::HeardByCount(count)));
    page.shown_text(&a(&line("heard")))
}

// Proves: TC-050-010-E
// Factor: heardByShown=zero
#[test]
fn heard_by_nobody_shows_zero() {
    let line = heard_by(Some(0));
    assert!(line.contains("Heard by 0"), "{line}");
    assert!(!line.contains('—'), "{line}");
}

// Proves: TC-050-010-P
// Factor: heardByShown=absent
#[test]
fn without_a_count_who_hears_the_station_is_not_known() {
    let line = heard_by(None);
    assert!(line.contains("Heard by —"), "{line}");
}

/// The line of who hears the station, while K1ABC is in a QSO with it.
fn hearing(condition: HearingCondition, spot: Option<i64>, snr: Option<i32>) -> String {
    let values = with_station(
        base_with(StationValue::OtherStationHearing(Some(
            OtherStationHearing {
                callsign: "K1ABC".into(),
                condition,
                spot_seconds: spot,
                snr_db: snr,
            },
        ))),
        StationValue::MessageToSend(Some("K1ABC HB9BLA -12".into())),
    );
    open(values).shown_text(&a(&line("heard")))
}

/// 12:00:20, as seconds.
const SPOT: i64 = T0 / 1000 + 20;

// Proves: TC-050-010-P
// Factor: hearing=heard
#[test]
fn heard_shows_the_time_of_the_spot_and_its_snr() {
    let line = hearing(HearingCondition::Heard, Some(SPOT), Some(-14));
    assert!(line.contains("Hears us at 12:00:20 · -14 dB"), "{line}");
}

// Proves: TC-050-010-E
// Factor: hearing=heard
#[test]
fn heard_without_an_snr_shows_the_time_alone() {
    let line = hearing(HearingCondition::Heard, Some(SPOT), None);
    assert!(line.contains("Hears us at 12:00:20"), "{line}");
    assert!(!line.contains("dB"), "{line}");
}

// Proves: TC-050-010-P
// Factor: hearing=notHeard
#[test]
fn not_heard_shows_no() {
    let line = hearing(HearingCondition::No, None, None);
    assert!(line.contains("Hears us: no"), "{line}");
}

// Proves: TC-050-010-P
// Factor: hearing=doesNotReport
#[test]
fn a_station_not_reporting_shows_so() {
    let line = hearing(HearingCondition::NotReporting, None, None);
    assert!(line.contains("Does not report"), "{line}");
}

// Proves: TC-050-010-P
// Factor: reportLost=true
#[test]
fn a_lost_reception_report_shows() {
    let mut page = open(base_with(StationValue::ReceptionReportLost(true)));
    let text = page.shown_text(&a(&part("rx_frequency")));
    assert!(text.contains("Reception report lost"), "{text}");
}
