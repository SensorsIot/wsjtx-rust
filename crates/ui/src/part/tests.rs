//! DetailTests of what a StationUI keeps: its periods, its rows and its RankedMessages.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;
use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_qso::Message;
use wsjt_rust_ranking::band_picture as ranked;
use wsjt_rust_ranking::{receive::PeriodDecoded, DXpeditionAddressee, RankedList};
use wsjt_rust_settings::OperatingMode;

struct Owners;

impl StationOwnersSeam for Owners {
    fn request(&mut self, _: ActId, _: StationAct) {}
}

#[derive(Clone, Default)]
struct Links(Rc<RefCell<Vec<SourcedItem>>>);

impl LinksSeam<StationValue> for Links {
    fn shown_value(&mut self, _: &StationValue) {}
    fn act_answer(&mut self, _: ActId, _: ActAnswer) {}
}

impl StationLinksSeam for Links {
    fn shown_item(&mut self, item: &SourcedItem) {
        self.0.borrow_mut().push(item.clone());
    }
}

fn station_ui() -> (StationUI, Links) {
    let links = Links::default();
    let ui = StationUI::new(StationUISeams {
        owners: Box::new(Owners),
        links: Box::new(links.clone()),
    });
    (ui, links)
}

fn decoded(number: u32, start_ms: i64) -> StationItem {
    StationItem::DecodedMessage(Box::new(DecodedMessage {
        content: "CQ K1JT FN20".to_owned(),
        frequency_hz: 1500.0,
        period_start_ms: start_ms,
        snr_db: -7,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: None,
        message_number: number,
        for_rx_frequency: true,
    }))
}

fn message(number: u32, start_ms: i64, rank: Option<u32>) -> RankedMessage {
    RankedMessage {
        decoded_message: ranked::DecodedMessage {
            content: "CQ K1JT FN20".to_owned(),
            frequency_hz: 1500.0,
            period_start_ms: start_ms,
            snr_db: -7,
            dt_s: 0.1,
            a_priori: None,
            low_confidence: false,
            family: None,
            fields: None,
            message_number: number,
            for_rx_frequency: true,
        },
        dxpedition_addressee: None,
        rank,
        result_kind: None,
        grey: false,
        why: None,
        contest_result: None,
        dxcc_entity: None,
        grid_distance: None,
        flags: Vec::new(),
        callsign_standing: None,
        highlight: None,
    }
}

fn ranked_item(number: u32, start_ms: i64) -> StationItem {
    StationItem::RankedMessage(Box::new(message(number, start_ms, None)))
}

fn list(start_ms: i64, messages: Vec<RankedMessage>) -> StationItem {
    StationItem::RankedList(Box::new(RankedList {
        period_decoded: PeriodDecoded {
            period_start_ms: start_ms,
            first_number: 0,
            next_number: 0,
            complete: true,
            transmit_period: false,
            decoded_late: false,
        },
        ranked_messages: messages,
        off_band: false,
        tally: None,
    }))
}

/// Each item shown as a short text: `r<number>`, `l<start in seconds>`, `d<number>` or `sent`.
fn shown(ui: &StationUI) -> Vec<String> {
    let text = |item: &&SourcedItem| match &item.item {
        StationItem::RankedMessage(m) => format!("r{}", m.decoded_message.message_number),
        StationItem::RankedList(l) => format!("l{}", l.period_decoded.period_start_ms / 1000),
        StationItem::DecodedMessage(m) => format!("d{}", m.message_number),
        StationItem::SentMessage(_) => "sent".to_owned(),
        other => panic!("{other:?} is not shown later"),
    };
    ui.shown().1.iter().map(text).collect()
}

fn named(source: u64, message_number: u32) -> RankedMessageRef {
    RankedMessageRef {
        source,
        message_number,
        dxpedition_addressee: None,
    }
}

#[test]
fn the_latest_period_of_each_parity_stays_and_the_one_not_listed_yet() {
    let (mut ui, _) = station_ui();
    for (number, start_ms) in [(0, 0), (1, 15_000), (2, 30_000)] {
        ui.item(ranked_item(number, start_ms));
        ui.item(list(start_ms, vec![message(number, start_ms, Some(1))]));
    }
    assert_eq!(shown(&ui), ["r1", "l15", "r2", "l30"]);
    ui.item(ranked_item(3, 45_000));
    assert_eq!(shown(&ui), ["r1", "l15", "r2", "l30", "r3"]);
    ui.item(list(45_000, vec![message(3, 45_000, Some(1))]));
    assert_eq!(shown(&ui), ["r2", "l30", "r3", "l45"]);
}

#[test]
fn in_ft4_the_parity_is_of_7500_ms() {
    let (mut ui, _) = station_ui();
    ui.value(StationValue::OperatingMode(OperatingMode::Ft4));
    for start_ms in [0, 7_500, 15_000] {
        ui.item(list(start_ms, Vec::new()));
    }
    assert_eq!(shown(&ui), ["l7", "l15"]);
}

#[test]
fn a_list_given_again_takes_the_place_of_the_first_and_its_facts_count() {
    let (mut ui, _) = station_ui();
    ui.item(ranked_item(0, 0));
    ui.item(list(0, vec![message(0, 0, Some(5))]));
    ui.item(list(15_000, Vec::new()));
    ui.item(list(0, vec![message(0, 0, Some(2))]));
    assert_eq!(shown(&ui), ["r0", "l0", "l15"]);
    let rank = ui.ranked_message(named(1, 0)).and_then(|m| m.rank);
    assert_eq!(rank, Some(2));
}

/// What a BrowserPage opened later is given of a message is what ranking gave by itself, as the pages
/// open since then have it.
#[test]
fn a_message_is_shown_later_as_given_by_itself_and_named_as_given_last() {
    let (mut ui, _) = station_ui();
    let highlights = |ui: &StationUI| -> Vec<Option<String>> {
        let (_, items) = ui.shown();
        let highlight = |item: &&SourcedItem| match &item.item {
            StationItem::RankedMessage(message) => Some(message.highlight.clone()),
            _ => None,
        };
        items.iter().filter_map(highlight).collect()
    };
    let highlighted = |highlight: &str, rank| RankedMessage {
        highlight: Some(highlight.to_owned()),
        ..message(0, 0, rank)
    };
    ui.item(StationItem::RankedMessage(Box::new(highlighted(
        "#66ff66", None,
    ))));
    ui.item(list(0, vec![highlighted("#ff6666", Some(3))]));
    assert_eq!(highlights(&ui), [Some("#66ff66".to_owned())]);
    assert_eq!(ui.ranked_message(named(1, 0)).and_then(|m| m.rank), Some(3));
    ui.item(StationItem::RankedMessage(Box::new(highlighted(
        "#0066ff", None,
    ))));
    assert_eq!(highlights(&ui), [Some("#0066ff".to_owned())]);
}

#[test]
fn the_list_given_again_without_messages_after_a_new_source_is_of_the_same_period() {
    let (mut ui, _) = station_ui();
    ui.item(ranked_item(0, 0));
    ui.item(list(0, vec![message(0, 0, Some(5))]));
    ui.new_source();
    ui.item(list(0, Vec::new()));
    assert_eq!(shown(&ui), ["r0", "l0"]);
}

/// The one RankedList shown: its source, the numbers of its RankedMessages and its offBand.
fn listed(ui: &StationUI) -> (Option<u64>, Vec<u32>, bool) {
    let (_, items) = ui.shown();
    let mut lists = items.iter().filter_map(|item| match &item.item {
        StationItem::RankedList(list) => {
            let numbers = list.ranked_messages.iter();
            let numbers = numbers.map(|m| m.decoded_message.message_number).collect();
            Some((item.source, numbers, list.off_band))
        }
        _ => None,
    });
    let list = lists.next().expect("a RankedList is shown");
    assert!(lists.next().is_none(), "one RankedList");
    list
}

#[test]
fn an_empty_list_given_again_leaves_a_later_page_the_rows_and_gives_it_all_else() {
    let empty_off_band = || {
        let StationItem::RankedList(mut empty) = list(0, Vec::new()) else {
            unreachable!("list() gives a RankedList");
        };
        empty.off_band = true;
        StationItem::RankedList(empty)
    };
    for is_new_source in [false, true] {
        let (mut ui, links) = with_a_period(true);
        if is_new_source {
            ui.new_source();
        }
        for _ in 0..2 {
            ui.item(empty_off_band());
            assert_eq!(listed(&ui), (Some(1), vec![0], true), "{is_new_source}");
        }
        let given = links.0.borrow().last().cloned().expect("the list given");
        let StationItem::RankedList(given_list) = &given.item else {
            panic!("{given:?}");
        };
        assert!(
            given_list.ranked_messages.is_empty(),
            "to the open pages as it came"
        );
        assert_eq!(given.source, Some(if is_new_source { 2 } else { 1 }));
    }
}

#[test]
fn a_list_with_messages_takes_the_place_of_the_rows_kept() {
    let (mut ui, _) = with_a_period(true);
    ui.item(list(0, Vec::new()));
    ui.item(list(
        0,
        vec![message(1, 0, Some(1)), message(0, 0, Some(2))],
    ));
    assert_eq!(listed(&ui), (Some(1), vec![1, 0], false));
}

#[test]
fn another_band_begins_empty_and_the_same_one_given_again_does_not() {
    let (mut ui, _) = station_ui();
    ui.value(band("20m"));
    ui.item(decoded(0, 0));
    ui.item(list(0, Vec::new()));
    ui.value(band("20m"));
    assert_eq!(shown(&ui), ["l0", "d0"]);
    ui.value(band("40m"));
    assert_eq!(shown(&ui), ["d0"]);
}

fn band(text: &str) -> StationValue {
    StationValue::Band(Some(text.to_owned()))
}

/// On 20m in FT8, with the period of 0 s come: its message 0, and its RankedList where listed.
fn with_a_period(listed: bool) -> (StationUI, Links) {
    let (mut ui, links) = station_ui();
    ui.value(StationValue::OperatingMode(OperatingMode::Ft8));
    ui.value(band("20m"));
    ui.item(ranked_item(0, 0));
    if listed {
        ui.item(list_of_0());
    }
    (ui, links)
}

/// The RankedList of the period of 0 s with its message.
fn list_of_0() -> StationItem {
    list(0, vec![message(0, 0, Some(1))])
}

/// The marks of the RankedLists given to the links, in their order.
fn marks(links: &Links) -> Vec<bool> {
    let given = links.0.borrow();
    let lists = given
        .iter()
        .filter(|given| matches!(given.item, StationItem::RankedList(_)));
    lists.map(|given| given.hidden).collect()
}

#[test]
fn a_list_given_again_after_another_band_or_mode_is_marked_and_not_shown() {
    for changed in [band("40m"), StationValue::OperatingMode(OperatingMode::Ft4)] {
        let (mut ui, links) = with_a_period(true);
        ui.value(changed);
        ui.item(list_of_0());
        assert!(shown(&ui).is_empty());
        assert_eq!(marks(&links), [false, true]);
    }
}

#[test]
fn messages_given_again_after_another_band_do_not_bring_their_period_back() {
    let (mut ui, links) = with_a_period(true);
    ui.value(band("40m"));
    ui.item(ranked_item(0, 0));
    assert!(shown(&ui).is_empty(), "no period that waits either");
    ui.item(list_of_0());
    assert!(shown(&ui).is_empty());
    assert_eq!(marks(&links), [false, true]);
    let messages = links.0.borrow();
    let messages = messages
        .iter()
        .filter(|given| matches!(given.item, StationItem::RankedMessage(_)));
    assert_eq!(messages.count(), 2, "the message itself goes to the links");
}

#[test]
fn a_first_list_after_another_band_is_marked_where_its_messages_came_before() {
    let (mut ui, links) = with_a_period(false);
    ui.value(band("40m"));
    ui.item(list_of_0());
    assert!(shown(&ui).is_empty());
    assert_eq!(marks(&links), [true]);
}

/// The list came before the change of the band, or after it for a period hidden already.
#[test]
fn an_empty_list_of_a_later_source_is_marked_where_its_period_is_hidden() {
    for listed in [true, false] {
        let (mut ui, links) = with_a_period(listed);
        ui.value(band("40m"));
        if !listed {
            ui.item(list_of_0());
        }
        ui.new_source();
        ui.item(list(0, Vec::new()));
        assert!(shown(&ui).is_empty());
        assert_eq!(marks(&links), [!listed, true]);
    }
}

#[test]
fn an_empty_list_of_a_later_source_is_not_marked_where_no_list_had_come() {
    let (mut ui, links) = with_a_period(false);
    ui.value(band("40m"));
    ui.new_source();
    ui.item(list(0, Vec::new()));
    assert_eq!(shown(&ui), ["l0"]);
    assert_eq!(marks(&links), [false]);
}

#[test]
fn a_second_change_of_the_band_forgets_no_hidden_period() {
    let (mut ui, links) = with_a_period(true);
    ui.value(band("40m"));
    ui.value(band("20m"));
    ui.item(list_of_0());
    assert!(shown(&ui).is_empty());
    assert_eq!(marks(&links), [false, true]);
}

/// Its RankedList given again without a message, after one more source, is of that period too.
#[test]
fn a_period_of_a_later_source_with_a_message_shows_at_the_same_start() {
    let (mut ui, links) = with_a_period(true);
    ui.value(band("40m"));
    ui.new_source();
    ui.item(ranked_item(0, 0));
    ui.item(list_of_0());
    assert_eq!(shown(&ui), ["r0", "l0"]);
    ui.new_source();
    ui.item(list(0, Vec::new()));
    assert_eq!(shown(&ui), ["r0", "l0"]);
    assert_eq!(marks(&links), [false, false, false]);
}

/// Two sources have a listed period of 0 s each, both hidden by the change of the band.
#[test]
fn an_empty_list_of_a_third_source_is_of_the_latest_period_of_its_start() {
    let (mut ui, links) = with_a_period(true);
    ui.new_source();
    ui.item(ranked_item(0, 0));
    ui.value(band("40m"));
    ui.item(list_of_0());
    ui.new_source();
    ui.item(list(0, Vec::new()));
    assert!(shown(&ui).is_empty());
    assert_eq!(marks(&links), [false, true, true]);
}

#[test]
fn an_empty_list_is_of_its_own_sources_period_that_waits_and_not_of_the_listed_one() {
    let (mut ui, links) = with_a_period(true);
    ui.new_source();
    ui.item(ranked_item(1, 0));
    assert_eq!(shown(&ui), ["r0", "l0", "r1"]);
    ui.item(list(0, Vec::new()));
    assert_eq!(shown(&ui), ["r1", "l0"], "a new period of the same parity");
    assert_eq!(marks(&links), [false, false]);
}

#[test]
fn the_next_period_after_another_band_shows_without_a_mark() {
    let (mut ui, links) = with_a_period(true);
    ui.value(band("40m"));
    ui.item(ranked_item(1, 15_000));
    ui.item(list(15_000, vec![message(1, 15_000, Some(1))]));
    assert_eq!(shown(&ui), ["r1", "l15"]);
    assert_eq!(marks(&links), [false, false]);
}

#[test]
fn a_list_given_again_on_the_same_band_has_no_mark() {
    let (mut ui, links) = with_a_period(true);
    ui.value(band("20m"));
    ui.item(list_of_0());
    assert_eq!(shown(&ui), ["r0", "l0"]);
    assert_eq!(marks(&links), [false, false]);
}

#[test]
fn a_newer_period_waits_on_while_the_hidden_one_is_given_again() {
    let (mut ui, _) = with_a_period(true);
    ui.value(band("40m"));
    ui.item(ranked_item(1, 15_000));
    ui.item(ranked_item(0, 0));
    ui.item(list_of_0());
    assert_eq!(shown(&ui), ["r1"]);
}

#[test]
fn a_message_of_a_hidden_period_can_be_named_while_its_source_counts() {
    let (mut ui, _) = with_a_period(true);
    ui.value(band("40m"));
    ui.item(list(0, vec![message(0, 0, Some(7))]));
    let rank = ui.ranked_message(named(1, 0)).and_then(|m| m.rank);
    assert_eq!(rank, Some(7), "as given last");
    ui.new_source();
    assert!(ui.ranked_message(named(1, 0)).is_none());
}

#[test]
fn the_rows_are_the_latest_50_each_with_its_ranked_messages_once() {
    let (mut ui, _) = station_ui();
    for number in 0..60 {
        ui.item(decoded(number, 0));
        ui.item(ranked_item(number, 0));
    }
    ui.item(StationItem::SentMessage(Message {
        content: "K1JT HB9BLA JN37".to_owned(),
        frequency_hz: 1500.0,
        period_start_ms: 15_000,
        snr_db: None,
    }));
    ui.value(StationValue::Band(None));
    ui.value(StationValue::Band(Some("20m".to_owned())));
    let items = shown(&ui);
    assert_eq!(items[..3], ["d11", "r11", "d12"]);
    assert_eq!(items.len(), 2 * 49 + 1);
    assert_eq!(items.last().map(String::as_str), Some("sent"));
}

#[test]
fn the_source_is_1_for_the_first_whether_its_beginning_is_given_or_not() {
    for given_first in [false, true] {
        let (mut ui, links) = station_ui();
        if given_first {
            ui.new_source();
        }
        ui.item(decoded(0, 0));
        ui.new_source();
        ui.item(decoded(0, 15_000));
        let sources: Vec<_> = links.0.borrow().iter().map(|item| item.source).collect();
        assert_eq!(sources, [Some(1), Some(2)]);
    }
}

#[test]
fn a_message_of_an_earlier_source_cannot_be_named() {
    let (mut ui, _) = station_ui();
    ui.item(ranked_item(0, 0));
    assert!(ui.ranked_message(named(1, 0)).is_some());
    ui.new_source();
    assert!(ui.ranked_message(named(1, 0)).is_none());
    assert!(ui.ranked_message(named(2, 0)).is_none());
}

#[test]
fn both_messages_of_a_dxpedition_message_are_named_apart() {
    let (mut ui, _) = station_ui();
    for addressee in [
        DXpeditionAddressee::FirstCallsign,
        DXpeditionAddressee::SecondCallsign,
    ] {
        let mut ranked = message(0, 0, Some(1));
        ranked.dxpedition_addressee = Some(addressee);
        ui.item(StationItem::RankedMessage(Box::new(ranked)));
    }
    assert_eq!(shown(&ui), ["r0", "r0"]);
    let second = RankedMessageRef {
        dxpedition_addressee: Some(DXpeditionAddressee::SecondCallsign),
        ..named(1, 0)
    };
    let found = ui
        .ranked_message(second)
        .and_then(|m| m.dxpedition_addressee);
    assert_eq!(found, second.dxpedition_addressee);
}

#[test]
fn the_kept_messages_of_the_band_picture_can_be_named_and_the_memory_stays_bounded() {
    use wsjt_rust_bandpicture::kept_messages::MAXIMUM_KEPT;
    let (mut ui, _) = station_ui();
    let given = 6 * MAXIMUM_KEPT as u32;
    for number in 0..given {
        let start_ms = i64::from(number / 50) * 15_000;
        ui.item(ranked_item(number, start_ms));
        if number % 50 == 49 {
            ui.item(list(start_ms, Vec::new()));
        }
    }
    for number in given - MAXIMUM_KEPT as u32..given {
        assert!(ui.ranked_message(named(1, number)).is_some(), "{number}");
    }
    assert!(ui.ranked_message(named(1, 0)).is_none());
}
