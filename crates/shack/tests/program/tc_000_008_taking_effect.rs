//! TC-000-008 'A setting or a selection taking effect at a station' ('FR-033'), on the assembled
//! program with TestFakes at the OutsideThings and the test's clock. The run
//! `change=wantedCallsign` stands in `tc_000_008_wanted_callsign`.
//!
//! The runs with two stations use the stand-in FlexRadio at FlexSessionSeam: they prove the
//! stations, not the FlexRadio's link, and nothing is transmitted on it; what a station would send
//! is its messageToSend. The runs that transmit use the IC-7300 stand-in over CAT. The downloads
//! give the test's own files; no live service is reached.

use wsjt_rust_radiocontroller::{BandRefusal, HamlibExchange};
use wsjt_rust_ranking::settings::Continent;
use wsjt_rust_ranking::{RankedMessage, WhyText};
use wsjt_rust_settings::OperatingMode::{Ft4, Ft8};
use wsjt_rust_settings::StationLetter::{self, A, B};
use wsjt_rust_settings::{Activity, SettingChange, UpdateCountryFile, UpdateMostWanted, WhatRuns};
use wsjt_rust_shack::UiChange;
use wsjt_rust_ui::{
    ActAnswer, AnswerItem, OperatingModeRefused, ShackAct, StationItem, StationValue,
    StationValueName,
};

use crate::common::program::{
    is_key, taken, Happened, RadioSetup, Start, TestProgram, CALLSIGN, DIAL_20M_FT8, DIAL_40M_FT4,
    GRID, OTHER, OTHER_GRID, PERIOD_MS,
};
use crate::common::{signal, TestFolder};

const NEW_GRID: &str = "JN47";
/// A station in Japan, farther from the shack than OTHER in the United States, and heard weaker.
const FAR: &str = "JA1XYZ";
const FAR_GRID: &str = "PM95";

fn active(folder: &TestFolder, radio: RadioSetup) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, radio))
}

/// The messages of the station's last RankedList of the period that began then, in their order.
fn ranked_list(
    program: &TestProgram,
    letter: StationLetter,
    period_start_ms: i64,
) -> Option<Vec<RankedMessage>> {
    program.shown().iter().rev().find_map(|change| {
        let UiChange::StationItem(at, sourced) = &**change else {
            return None;
        };
        let StationItem::RankedList(list) = &sourced.item else {
            return None;
        };
        let is_it = *at == letter && list.period_decoded.period_start_ms == period_start_ms;
        is_it.then(|| list.ranked_messages.clone())
    })
}

/// OTHER and FAR call CQ from the next period on; what stations A and B rank then, each in the
/// first of these periods in which it ranks both CQs.
#[track_caller]
fn both_cqs_ranked(program: &TestProgram) -> [Vec<RankedMessage>; 2] {
    let near = signal::signal(&format!("CQ {OTHER} {OTHER_GRID}"), 1200.0).snr(0.0);
    let far = signal::signal(&format!("CQ {FAR} {FAR_GRID}"), 1800.0).snr(-10.0);
    let mut lists = [Vec::new(), Vec::new()];
    let what = "both CQs ranked at both stations";
    program.called_until(what, Ft8, &[near, far], |p, periods| {
        lists = [A, B].map(|letter| {
            let mut of_periods = periods.iter().filter_map(|&at| ranked_list(p, letter, at));
            of_periods.find(|list| list.len() == 2).unwrap_or_default()
        });
        lists.iter().all(|list| list.len() == 2)
    });
    lists
}

/// The callers of these CQs that have a rank, the first ranked first.
fn callers(list: &[RankedMessage]) -> Vec<&str> {
    let ranked = list.iter().filter(|m| m.rank.is_some());
    ranked
        .map(|m| {
            m.decoded_message
                .content
                .split(' ')
                .nth(1)
                .expect("a caller")
        })
        .collect()
}

fn message_of<'a>(list: &'a [RankedMessage], caller: &str) -> &'a RankedMessage {
    let mut messages = list.iter();
    let of_caller = messages.find(|m| m.decoded_message.content.contains(caller));
    of_caller.expect("the caller's CQ")
}

#[track_caller]
fn selects_strategy(program: &TestProgram, letter: StationLetter, name: &str) {
    assert!(taken(&program.select_strategy(letter, name)));
    program.run_until("the strategy selected", |p| {
        p.selected_strategy(letter).as_deref() == Some(name)
    });
}

/// The CQ the station has to send once it calls CQ.
#[track_caller]
fn cq_of(program: &TestProgram, letter: StationLetter) -> String {
    program.calls_cq(letter);
    program.message_to_send(letter).expect("a CQ to send")
}

// --- What is changed.

// Proves: TC-000-008-P
#[test]
fn another_band_and_operating_mode_are_at_the_radio_and_the_station_works_in_them() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    assert!(taken(&program.choose_band(B, "40m")));
    assert!(taken(&program.set_mode(B, Ft4)));
    // The radio has the dial before the station shows the band.
    program.run_until("the new choice at the radio and at the station", |p| {
        p.flex.dial_hz('B') == Some(DIAL_40M_FT4) && p.band_of(B).as_deref() == Some("40m")
    });
    // B decodes an FT4 message, which a station in FT8 does not.
    program.hears_cq(B);
    program.run(PERIOD_MS);
    let cq = format!("CQ {OTHER} {OTHER_GRID}");
    assert_eq!(program.ranked(A, &cq), None, "A decodes FT8");
    assert_eq!(program.band_of(A).as_deref(), Some("20m"));
    assert_eq!(program.operating_mode(A), Some(Ft8));
    assert_eq!(program.flex.dial_hz('A'), Some(DIAL_20M_FT8));
}

// Proves: TC-000-008-P
// Factor: change=setting
#[test]
fn a_changed_grid_locator_is_in_the_next_cq_the_station_transmits() {
    assert_ne!(NEW_GRID, GRID);
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    let answer = program.save(vec![SettingChange::GridLocator(NEW_GRID.into())]);
    assert!(taken(&answer), "{answer:?}");
    program.calls_cq_on_air(A);
    assert_eq!(program.sent(A), [format!("CQ {CALLSIGN} {NEW_GRID}")]);
}

/// Default ranks the farther station first, New DXCC the stronger while there is no
/// MostWantedList ('CL-097-03').
// Proves: TC-000-008-P
// Factor: change=operatingStrategy
#[test]
fn another_operating_strategy_orders_the_next_ranking_of_its_station_alone() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    let [at_a, at_b] = both_cqs_ranked(&program);
    assert_eq!(callers(&at_a), [FAR, OTHER]);
    assert_eq!(callers(&at_b), [FAR, OTHER]);
    selects_strategy(&program, B, "New DXCC");
    let [at_a, at_b] = both_cqs_ranked(&program);
    assert_eq!(callers(&at_b), [OTHER, FAR], "by the new strategy");
    assert_eq!(callers(&at_a), [FAR, OTHER], "A keeps its own");
}

/// Under WW Digi a CQ carries WW ('CL-010-12').
// Proves: TC-000-008-P
// Factor: change=contest
#[test]
fn a_contest_selected_at_one_station_is_in_force_at_every_station() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    assert!(taken(&program.select_contest(A, Some("ww_digi".into()))));
    program.run_until("the contest in force at both", |p| {
        [A, B].map(|letter| p.activity_in_force(letter)) == [Some(Activity::WwDigi); 2]
    });
    for letter in [A, B] {
        let cq = cq_of(&program, letter);
        assert_eq!(cq, format!("CQ WW {CALLSIGN} {GRID}"), "{letter:?}");
    }
}

/// Under the ARRL Field Day a CQ carries FD ('CL-010-12').
// Proves: TC-000-008-P
// Factor: change=specialActivity
#[test]
fn a_special_activity_is_in_force_at_its_station_and_not_at_the_other() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    let answer = program.set_special_activity(B, Activity::FieldDay, Some("1A EMA"));
    assert!(taken(&answer), "{answer:?}");
    program.run_until("the ARRL Field Day in force at B", |p| {
        p.activity_in_force(B) == Some(Activity::FieldDay)
    });
    assert_eq!(program.activity_in_force(A), Some(Activity::None));
    assert_eq!(cq_of(&program, B), format!("CQ FD {CALLSIGN} {GRID}"));
    assert_eq!(cq_of(&program, A), format!("CQ {CALLSIGN} {GRID}"));
}

/// A CountryFile of the test's: OTHER's callsign stands in it as one of Japan.
const NEWER_COUNTRY_FILE: &str = "\
United States:            05:  08:  NA:   37.60:    91.87:     5.0:  K:\r
    K,W,N;\r
Japan:                    25:  45:  AS:   36.40:  -138.38:    -9.0:  JA:\r
    JA,=W9XYZ,=VER20261201;\r
";

// Proves: TC-000-008-P
// Factor: change=fileTaken
#[test]
fn a_newer_country_file_judges_the_next_decoded_messages() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    let entity_at_each = |lists: [Vec<RankedMessage>; 2]| {
        lists.map(|list| {
            let entity = message_of(&list, OTHER).dxcc_entity.clone();
            let entity = entity.expect("OTHER's DXCCEntity");
            (entity.continent, entity.itu_zone)
        })
    };
    let before = entity_at_each(both_cqs_ranked(&program));
    assert_eq!(before.map(|(continent, _)| continent), [Continent::Na; 2]);
    program.country_file.is(NEWER_COUNTRY_FILE);
    let answer = program.shack_act(ShackAct::UpdateCountryFile(UpdateCountryFile));
    assert!(taken(&answer), "{answer:?}");
    let after = entity_at_each(both_cqs_ranked(&program));
    assert_eq!(after, [(Continent::As, 45); 2]);
}

/// Japan's ADIF number is 339, that of the United States 291 (DXCCEntityNumbers). New DXCC orders
/// by the Most Wanted rank before the signal, and its why ends with it ('CL-097-03').
// Proves: TC-000-008-P
// Factor: change=fileTaken
#[test]
fn a_newer_most_wanted_list_ranks_the_next_decoded_messages() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    selects_strategy(&program, B, "New DXCC");
    let takes = |list: &str| {
        program.most_wanted_file.is(list);
        let answer = program.shack_act(ShackAct::UpdateMostWanted(UpdateMostWanted));
        assert!(taken(&answer), "{answer:?}");
    };
    let is_marked = |list: &[RankedMessage], caller: &str, rank: u32| {
        let why = message_of(list, caller).why.clone().unwrap_or_default();
        let mark = format!("{}{rank}", WhyText::MOST_WANTED_MARK);
        assert!(why.ends_with(&mark), "{caller} #{rank}: {why}");
    };
    takes(r#"{"1":"291","2":"339"}"#);
    let [_, at_b] = both_cqs_ranked(&program);
    assert_eq!(callers(&at_b), [OTHER, FAR]);
    is_marked(&at_b, OTHER, 1);
    is_marked(&at_b, FAR, 2);
    takes(r#"{"1":"339","2":"291"}"#);
    let [_, at_b] = both_cqs_ranked(&program);
    assert_eq!(callers(&at_b), [FAR, OTHER], "by the newer list");
    is_marked(&at_b, FAR, 1);
    is_marked(&at_b, OTHER, 2);
}

/// The IC-7300 named in place of the FlexRadio.
// Proves: TC-000-008-P
// Factor: change=radioSetting
#[test]
fn another_radio_named_is_connected_by_itself_and_has_the_stations_dial() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    program.cat.set(|c| c.dial_hz = 7_100_000.0);
    let from = program.record.len();
    program.name_radio_as(RadioSetup::Cat);
    program.run_until("the new radio on the station's dial", |p| {
        p.cat.open() && p.cat.get(|c| c.dial_hz) == DIAL_20M_FT8 && p.slice_live(A)
    });
    let is_open = |h: &Happened| matches!(h, Happened::Exchange(HamlibExchange::Open { .. }));
    let closed = program
        .record
        .first_from(from, |h| *h == Happened::FlexClose);
    let opened = program.record.first_from(from, is_open);
    assert!(closed.is_some() && closed < opened, "the old link closed");
    program.run_until("the one station of a radio over CAT", |p| {
        p.stations() == [A]
    });
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
}

// Proves: TC-000-008-P
// Factor: change=nextStart
#[test]
fn the_next_start_takes_up_the_settings_and_the_stations_selections() {
    const STRATEGY: &str = "Casual";
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut first = TestProgram::start_active(&start);
    let answer = first.save(vec![SettingChange::GridLocator(NEW_GRID.into())]);
    assert!(taken(&answer), "{answer:?}");
    assert!(taken(&first.choose_band(A, "40m")));
    assert!(taken(&first.set_mode(A, Ft4)));
    selects_strategy(&first, A, STRATEGY);
    // The radio of the second start stands on 20 m, as at the first.
    let second = first.restart(&start);
    second.run_until("the radio on the kept band and OperatingMode", |p| {
        p.cat.get(|c| c.dial_hz) == DIAL_40M_FT4
    });
    assert_eq!(second.band_of(A).as_deref(), Some("40m"));
    assert_eq!(second.operating_mode(A), Some(Ft4));
    assert_eq!(second.selected_strategy(A).as_deref(), Some(STRATEGY));
    second.calls_cq_on_air(A);
    assert_eq!(second.sent(A), [format!("CQ {CALLSIGN} {NEW_GRID}")]);
}

// --- What is refused.

// Proves: TC-000-008-N
// Factor: refused=true
#[test]
fn a_band_and_an_operating_mode_are_refused_while_auto_is_on_and_nothing_changes() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    assert!(taken(&program.set_auto(B, true)));
    program.run_until("B's Auto on", |p| p.auto_on(B));
    let answer = program.set_mode(B, Ft4);
    let by_auto = OperatingModeRefused {
        what_runs: WhatRuns::Auto,
    };
    let refused = matches!(&answer, ActAnswer::Item(item)
        if **item == AnswerItem::OperatingModeRefused(by_auto));
    assert!(refused, "{answer:?}");
    program.choose_band(B, "40m");
    program.run_until("the refusal of the band", |p| {
        p.station_value(B, StationValueName::BandRefusal)
            == Some(StationValue::BandRefusal(Some(BandRefusal::AutoOn)))
    });
    program.run(PERIOD_MS);
    assert_eq!(program.band_of(B).as_deref(), Some("20m"));
    assert_eq!(program.operating_mode(B), Some(Ft8));
    assert_eq!(program.flex.dial_hz('B'), Some(DIAL_20M_FT8));
    assert!(program.auto_on(B), "Auto goes on");
}
