use wsjt_rust_settings::{builtin_operating_strategies, contest_table, Json, StationLetter};
use wsjt_rust_ui::ShackValue;

use super::{Next, PageFeed, Shown};
use crate::operator_link::UiChange;
use crate::socket::{ServerMessage, SettingsSection, SpectrumDetail};

const A: StationLetter = StationLetter::A;
const B: StationLetter = StationLetter::B;
/// The shack time where no UI has given it.
const SEAM_TIME: i64 = 77;

fn number(value: i64) -> Json {
    Json::Number(value.to_string())
}

fn value(station: Option<StationLetter>, name: &'static str, given: i64) -> Shown {
    Shown::Value(station, name, number(given))
}

fn item(station: StationLetter, name: &'static str, given: i64) -> Shown {
    Shown::Item(station, name, vec![("n".to_owned(), number(given))])
}

/// A feed whose opening went out at 0.
fn opened(shown: Vec<Shown>) -> PageFeed {
    let mut feed = PageFeed::new("1", "b", shown);
    while feed.next(0, || SEAM_TIME).unwrap() != Next::Message(ServerMessage::Whole) {}
    feed
}

/// What goes at a time, each written as short as the tests need it.
fn at(feed: &mut PageFeed, now: i64) -> Vec<String> {
    let mut out = Vec::new();
    while let Some(next) = feed.next(now, || SEAM_TIME) {
        let text = match next {
            Next::Message(message) => short(&message),
            other => format!("{other:?}"),
        };
        let ends = text == "Silent";
        out.push(text);
        if ends {
            break;
        }
    }
    out
}

fn short(message: &ServerMessage) -> String {
    match message {
        ServerMessage::Values { station, values } => {
            let values = values.iter().map(|(n, v)| format!(" {n}={}", v.text()));
            let of = station.map_or("shack".to_owned(), |letter| format!("{letter:?}"));
            of + &values.collect::<String>()
        }
        ServerMessage::Item {
            station,
            name,
            item,
        } => format!("{station:?} {name} {}", item[0].1.text()),
        ServerMessage::StationTick {
            current_time_ms,
            period_gone_pct,
        } => format!("tick {current_time_ms} {period_gone_pct:?}"),
        ServerMessage::StationStatus { .. } => "status".to_owned(),
        ServerMessage::Whole => "whole".to_owned(),
        ServerMessage::SpectrumSubscription { id, .. } => format!("subscribed {id}"),
        ServerMessage::SettingsSubscription { id, tab: None } => format!("off {id}"),
        ServerMessage::SettingsSubscription {
            id,
            tab: Some((section, values)),
        } => {
            let values = values.iter().map(|(n, v)| format!(" {n}={}", v.text()));
            format!("{section:?} {id}") + &values.collect::<String>()
        }
        other => format!("{other:?}"),
    }
}

#[test]
fn the_opening_gives_every_value_then_the_items_in_their_order() {
    let mut feed = PageFeed::new(
        "1",
        "b",
        vec![
            item(B, "decoded_message", 1),
            value(Some(A), "rx_offset", 2),
            value(None, "current_time_ms", 3),
            Shown::Station(B, true),
            value(Some(A), "period_gone_pct", 4),
            item(A, "spectrum_row", 5),
            item(A, "ranked_list", 6),
        ],
    );
    feed.change(value(Some(A), "rx_offset", 9));
    assert_eq!(
        at(&mut feed, 10),
        [
            "status",
            "shack current_time_ms=3",
            "A rx_offset=2 period_gone_pct=4",
            "B decoded_message 1",
            "A ranked_list 6",
            "whole",
            "A rx_offset=9",
        ]
    );
}

#[test]
fn a_change_goes_at_once_and_a_faster_one_with_its_latest() {
    let mut feed = opened(vec![]);
    feed.change(value(Some(A), "rx_offset", 1));
    assert_eq!(at(&mut feed, 100), ["A rx_offset=1"]);
    feed.change(value(Some(A), "rx_offset", 2));
    feed.change(value(Some(A), "on_air", 1));
    feed.change(value(Some(A), "rx_offset", 3));
    feed.change(value(None, "no_radio", 1));
    assert_eq!(at(&mut feed, 150), ["shack no_radio=1"]);
    assert!(at(&mut feed, 999).is_empty());
    assert_eq!(at(&mut feed, 1099), Vec::<String>::new());
    assert_eq!(at(&mut feed, 1100), ["A rx_offset=3 on_air=1"]);
    assert!(at(&mut feed, 2200).is_empty());
}

fn closing(closes: bool) -> Shown {
    Shown::Value(None, "shack_closing", Json::Bool(closes))
}

#[test]
fn once_the_shack_has_ended_its_closing_alone_goes_ahead_of_the_pace() {
    let mut feed = opened(vec![]);
    feed.change(value(None, "revision", 1));
    assert_eq!(at(&mut feed, 100), ["shack revision=1"]);
    feed.change(value(None, "revision", 2));
    feed.change(value(Some(A), "rx_offset", 1));
    feed.change(closing(true));
    feed.reply(ServerMessage::Heartbeat);
    feed.shack_ended();
    assert!(feed.owes_closing());
    assert_eq!(
        at(&mut feed, 200),
        ["shack shack_closing=true", "Heartbeat", "A rx_offset=1"]
    );
    // It is told once it is out, and no sooner.
    assert!(feed.owes_closing());
    feed.went_out(200, 300);
    assert!(!feed.owes_closing());
    assert!(at(&mut feed, 1199)
        .iter()
        .all(|text| !text.contains("revision")));
    assert_eq!(at(&mut feed, 1200), ["shack revision=2"]);
}

#[test]
fn the_closing_keeps_the_pace_until_the_shack_has_ended() {
    let mut feed = opened(vec![]);
    feed.change(closing(false));
    assert!(!feed.owes_closing());
    assert_eq!(at(&mut feed, 100), ["shack shack_closing=false"]);
    feed.change(closing(true));
    assert!(at(&mut feed, 999).is_empty());
    assert!(feed.owes_closing());
    feed.shack_ended();
    assert_eq!(at(&mut feed, 999), ["shack shack_closing=true"]);
}

#[test]
fn a_page_that_opens_while_the_shack_closes_is_told_by_its_opening() {
    let mut feed = PageFeed::new("1", "b", vec![closing(true)]);
    feed.shack_ended();
    assert!(feed.owes_closing());
    assert_eq!(
        at(&mut feed, 0),
        ["status", "shack shack_closing=true", "whole"]
    );
    feed.went_out(0, 1);
    assert!(!feed.owes_closing());
}

/// What a value of the ShackUI becomes on the way to the feed.
fn give(feed: &mut PageFeed, value: ShackValue) {
    Shown::of(&UiChange::ShackValue(value)).for_each(|shown| feed.change(shown));
}

#[test]
fn the_values_of_a_tab_go_when_it_opens_and_their_changes_while_it_is_open() {
    let given = [ShackValue::HoldTx(true), ShackValue::Revision(1)];
    let given = given.map(UiChange::ShackValue);
    let mut feed = PageFeed::new("1", "b", given.iter().flat_map(Shown::of).collect());
    assert_eq!(at(&mut feed, 0), ["status", "shack revision=1", "whole"]);

    // Closed: the revision alone goes, and the change is in the answer to the opening.
    give(&mut feed, ShackValue::HoldTx(false));
    give(&mut feed, ShackValue::Revision(2));
    assert_eq!(at(&mut feed, 10), ["shack revision=2"]);
    feed.open_tab(1, Some(SettingsSection::Operating));
    assert_eq!(at(&mut feed, 20), ["Operating 1 hold_tx=false"]);

    give(&mut feed, ShackValue::HoldTx(true));
    give(&mut feed, ShackValue::Revision(3));
    assert_eq!(at(&mut feed, 1010), ["shack hold_tx=true revision=3"]);

    // What waits of a tab does not go once another takes its place.
    give(&mut feed, ShackValue::HoldTx(false));
    feed.open_tab(2, Some(SettingsSection::Display));
    assert_eq!(at(&mut feed, 2010), ["Display 2"]);
    give(&mut feed, ShackValue::HoldTx(true));
    feed.open_tab(3, None);
    assert_eq!(at(&mut feed, 4000), ["off 3"]);
}

#[test]
fn the_names_of_the_strategies_and_of_the_contests_go_when_they_change() {
    let mut strategies = builtin_operating_strategies();
    strategies.truncate(1);
    let mut contests = contest_table();
    contests.truncate(1);
    let given = [
        ShackValue::OperatingStrategies(strategies.clone()),
        ShackValue::Contests(contests.clone()),
    ];
    let given = given.map(UiChange::ShackValue);
    let mut feed = PageFeed::new("1", "b", given.iter().flat_map(Shown::of).collect());
    let names = format!(
        r#"shack strategy_names=["{}"] contest_names=[{{"id":"{}","name":"{}"}}]"#,
        strategies[0].name, contests[0].id, contests[0].name
    );
    assert_eq!(at(&mut feed, 0), ["status", &names, "whole"]);

    // The same names again: another of their values changed.
    give(
        &mut feed,
        ShackValue::OperatingStrategies(strategies.clone()),
    );
    assert!(at(&mut feed, 1000)
        .iter()
        .all(|text| !text.contains("names")));
    strategies[0].name = "Mine".to_owned();
    give(&mut feed, ShackValue::OperatingStrategies(strategies));
    assert_eq!(at(&mut feed, 1010), [r#"shack strategy_names=["Mine"]"#]);
}

#[test]
fn the_seconds_of_the_tune_alone_go_at_the_pace_of_the_detail() {
    let name = "tune_remaining_seconds";
    for (detail, gone) in [
        (SpectrumDetail::Off, vec![1000, 6000]),
        (SpectrumDetail::Thin, vec![1000, 6000]),
        (
            SpectrumDetail::Detail,
            vec![1000, 2000, 3000, 4000, 5000, 6000, 7000],
        ),
    ] {
        let mut feed = opened(vec![]);
        feed.subscribe(1, A, detail);
        let mut went = Vec::new();
        for now in (1000..=7000).step_by(1000) {
            feed.change(value(Some(A), name, 60 - now / 1000));
            if at(&mut feed, now).iter().any(|text| text.contains(name)) {
                went.push(now);
            }
        }
        assert_eq!(went, gone, "{detail:?}");
    }
    // With another value it goes at once.
    let mut feed = opened(vec![]);
    feed.change(value(Some(A), name, 10));
    at(&mut feed, 100);
    feed.change(value(Some(A), name, 8));
    assert!(at(&mut feed, 1100).iter().all(|text| !text.contains(name)));
    feed.change(value(Some(A), "tune_on", 0));
    assert_eq!(
        at(&mut feed, 1200),
        ["A tune_remaining_seconds=8 tune_on=0"]
    );
}

#[test]
fn a_tick_goes_for_each_station_at_the_pace_of_its_detail() {
    let mut feed = opened(vec![
        value(Some(A), "period_gone_pct", 10),
        Shown::Station(B, true),
    ]);
    feed.subscribe(1, A, SpectrumDetail::Detail);
    assert_eq!(at(&mut feed, 1), ["subscribed 1"]);
    assert!(at(&mut feed, 999).is_empty());
    assert_eq!(at(&mut feed, 1000), ["tick 77 [(A, 10)]"]);
    assert!(at(&mut feed, 1999).is_empty());
    feed.change(value(None, "current_time_ms", 5));
    feed.change(value(Some(A), "period_gone_pct", 20));
    feed.change(value(Some(B), "period_gone_pct", 30));
    assert_eq!(at(&mut feed, 2500), ["tick 5 [(A, 20)]"]);
    assert_eq!(at(&mut feed, 3000), ["tick 5 [(A, 20)]"]);
    assert_eq!(
        at(&mut feed, 5000),
        ["Heartbeat", "tick 5 [(A, 20), (B, 30)]"]
    );
}

#[test]
fn without_a_station_a_tick_carries_the_time() {
    let mut feed = opened(vec![]);
    assert!(at(&mut feed, 4999).is_empty());
    assert_eq!(at(&mut feed, 5000), ["Heartbeat", "tick 77 []"]);
}

#[test]
fn rows_go_by_the_detail_of_their_station() {
    let mut feed = opened(vec![]);
    let both = |feed: &mut PageFeed, station, given| {
        feed.change(item(station, "spectrum_row", given));
        feed.change(item(station, "detailed_spectrum_row", given));
    };
    both(&mut feed, A, 1);
    assert!(at(&mut feed, 0).is_empty());

    feed.subscribe(1, A, SpectrumDetail::Thin);
    both(&mut feed, A, 2);
    both(&mut feed, B, 2);
    assert_eq!(at(&mut feed, 10), ["subscribed 1", "A spectrum_row 2"]);
    both(&mut feed, A, 3);
    both(&mut feed, A, 4);
    assert!(at(&mut feed, 2009).is_empty());
    assert_eq!(at(&mut feed, 2010), ["A spectrum_row 4"]);

    both(&mut feed, A, 5);
    feed.subscribe(2, A, SpectrumDetail::Detail);
    assert_eq!(at(&mut feed, 2020), ["subscribed 2"]);
    for given in 1..=30 {
        both(&mut feed, A, given);
    }
    let rows = at(&mut feed, 2030);
    assert_eq!(rows.len(), 25);
    assert_eq!(rows[0], "A detailed_spectrum_row 6");
    assert_eq!(rows[24], "A detailed_spectrum_row 30");
}

#[test]
fn the_rows_of_two_stations_take_turns() {
    let mut feed = opened(vec![]);
    for (id, station) in [(1, A), (2, B)] {
        feed.subscribe(id, station, SpectrumDetail::Detail);
        feed.change(item(station, "detailed_spectrum_row", 1));
        feed.change(item(station, "detailed_spectrum_row", 2));
    }
    let rows: Vec<_> = at(&mut feed, 1).split_off(2);
    let turns: Vec<_> = rows.iter().map(|row| &row[..1]).collect();
    assert_eq!(turns, ["A", "B", "A", "B"]);
}

#[test]
fn nothing_of_a_station_that_ended_goes_and_its_detail_is_off_again() {
    let mut feed = opened(vec![]);
    feed.subscribe(1, A, SpectrumDetail::Detail);
    at(&mut feed, 1);
    feed.change(value(Some(A), "rx_offset", 1));
    feed.change(item(A, "decoded_message", 1));
    feed.change(item(A, "detailed_spectrum_row", 1));
    feed.change(Shown::Station(A, false));
    assert!(at(&mut feed, 2).is_empty());
    feed.change(Shown::Station(A, true));
    feed.change(item(A, "detailed_spectrum_row", 2));
    assert!(at(&mut feed, 3).is_empty());
}

#[test]
fn a_socket_that_answers_no_ping_is_silent_at_the_heartbeat() {
    let heartbeats = |feed: &mut PageFeed, now| {
        let mut went = at(feed, now);
        went.retain(|text| !text.starts_with("tick"));
        went
    };
    let mut feed = opened(vec![]);
    assert_eq!(heartbeats(&mut feed, 5000), ["Heartbeat"]);
    feed.ping_answered(5100);
    for now in [10_000, 15_000, 20_000] {
        assert_eq!(heartbeats(&mut feed, now), ["Heartbeat"]);
    }
    assert!(heartbeats(&mut feed, 24_999).is_empty());
    assert_eq!(heartbeats(&mut feed, 25_000), ["Silent"]);
}

#[test]
fn the_time_a_message_goes_out_is_no_silence() {
    let mut feed = opened(vec![]);
    let silent = |feed: &mut PageFeed, now| at(feed, now).contains(&"Silent".to_owned());
    assert!(!silent(&mut feed, 5000));
    // From 6000 to 36000 one message goes out: 6000 ms of silence before it.
    feed.went_out(6000, 36_000);
    assert!(!silent(&mut feed, 44_999));
    assert!(silent(&mut feed, 50_000));

    // A ping answered while the message goes out ends the silence.
    let mut feed = opened(vec![]);
    assert!(!silent(&mut feed, 5000));
    feed.ping_answered(20_000);
    feed.went_out(6000, 36_000);
    assert!(!silent(&mut feed, 41_000));
    assert!(!silent(&mut feed, 50_999));
    assert!(silent(&mut feed, 56_000));
}
