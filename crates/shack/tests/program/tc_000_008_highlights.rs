//! TC-000-008 'A setting or a selection taking effect at a station', the run
//! `change=highlightsEdited`, on the assembled program with TestFakes at the OutsideThings and the
//! test's clock.
//!
//! What the StationUI is given is read here: Band Activity and Rx Frequency both take the highlight of
//! a row from the RankedMessage given last by itself, joined by source and message number. That the
//! page puts the rows on it is proven by TC-007-006 and TC-050-010.

use wsjt_rust_settings::OperatingMode::Ft8;
use wsjt_rust_settings::StationLetter::{self, A, B};
use wsjt_rust_settings::{
    HighlightClass, HighlightEntry, OperatingStrategy, SettingsCollection, UpdateEntry,
};
use wsjt_rust_shack::UiChange;
use wsjt_rust_ui::{ShackAct, StationItem};

use crate::common::program::{
    taken, RadioSetup, Start, TestProgram, CALLSIGN, OTHER, OTHER_GRID, PERIOD_MS, STEP_MS,
};
use crate::common::{signal, TestFolder};

/// Backgrounds no shipped entry has.
const NEW_CALL_TO_US: &str = "#12345a";
const NEW_CQ: &str = "#abcdef";

/// The highlight of each RankedMessage of this content the station's UI was given by itself, in
/// order.
fn highlights_given(
    program: &TestProgram,
    letter: StationLetter,
    content: &str,
) -> Vec<Option<String>> {
    let given = program.shown();
    let given = given.iter().filter_map(|change| match &**change {
        UiChange::StationItem(at, sourced) if *at == letter => match &sourced.item {
            StationItem::RankedMessage(ranked) if ranked.decoded_message.content == content => {
                Some(ranked.highlight.clone())
            }
            _ => None,
        },
        _ => None,
    });
    given.collect()
}

/// The source and the number of the row of this content in the station's Band Activity: in the last
/// RankedList of the period, which is complete: the last decoder run of the period was made and has
/// ended ('CL-007-01').
fn row_in_band_activity(
    program: &TestProgram,
    letter: StationLetter,
    content: &str,
    period_start_ms: i64,
) -> Option<(Option<u64>, u32)> {
    program.shown().iter().rev().find_map(|change| {
        let UiChange::StationItem(at, sourced) = &**change else {
            return None;
        };
        let StationItem::RankedList(list) = &sourced.item else {
            return None;
        };
        let period = &list.period_decoded;
        if *at != letter || period.period_start_ms != period_start_ms || !period.complete {
            return None;
        }
        let mut messages = list.ranked_messages.iter();
        messages
            .find(|ranked| ranked.decoded_message.content == content)
            .map(|ranked| (sourced.source, ranked.decoded_message.message_number))
    })
}

/// The source and the number of the row of this content in the station's Rx Frequency.
fn row_in_rx_frequency(
    program: &TestProgram,
    letter: StationLetter,
    content: &str,
) -> Option<(Option<u64>, u32)> {
    program.shown().iter().rev().find_map(|change| {
        let UiChange::StationItem(at, sourced) = &**change else {
            return None;
        };
        match &sourced.item {
            StationItem::DecodedMessage(message)
                if *at == letter && message.content == content && message.for_rx_frequency =>
            {
                Some((sourced.source, message.message_number))
            }
            _ => None,
        }
    })
}

/// The source and the number of the RankedMessage of this content given last by itself.
fn row_given_last(
    program: &TestProgram,
    letter: StationLetter,
    content: &str,
) -> Option<(Option<u64>, u32)> {
    let named = program.ranked(letter, content)?;
    Some((Some(named.source), named.message_number))
}

/// The strategy with a call to the shack on another background, and CQ first in the list, on and on
/// another background.
fn edited(mut strategy: OperatingStrategy) -> OperatingStrategy {
    for entry in &mut strategy.highlights {
        if entry.highlight_class == HighlightClass::ToOwnCallsign {
            entry.background = NEW_CALL_TO_US.into();
        }
    }
    let is_cq = |entry: &HighlightEntry| entry.highlight_class == HighlightClass::Cq;
    strategy.highlights.retain(|entry| !is_cq(entry));
    let cq = HighlightEntry {
        highlight_class: HighlightClass::Cq,
        on: true,
        background: NEW_CQ.into(),
    };
    strategy.highlights.insert(0, cq);
    strategy
}

/// Stations A and B hear the same two messages, A with the operating strategy that is edited and B
/// with another. After the edit the rows of A's latest period have the new highlights, the call to
/// the shack in both lists, and B is given nothing anew.
// Proves: TC-000-008-P
// Factor: change=highlightsEdited
#[test]
fn the_highlights_of_the_selected_strategy_edited_reach_the_rows_of_the_latest_period() {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Flex(2)));
    let strategies = program.strategies();
    let (selected, other) = (&strategies[0], &strategies[1]);
    assert_eq!(program.selected_strategy(A).as_ref(), Some(&selected.name));
    let answer = program.select_strategy(B, &other.name);
    assert!(taken(&answer), "another strategy at B: {answer:?}");
    program.run_until("another strategy at B", |p| {
        p.selected_strategy(B).as_ref() == Some(&other.name)
    });

    let at = program.period_start() + PERIOD_MS;
    let call = format!("{CALLSIGN} {OTHER} {OTHER_GRID}");
    let cq = "CQ N0AAA EM48".to_owned();
    let signals = [
        signal::signal(&call, 1200.0).snr(-5.0),
        signal::signal(&cq, 1900.0).snr(-5.0),
    ];
    program.band.put(at, Ft8, &signals);
    program.run_until("the whole period ranked at both stations", |p| {
        let ranked = |letter, content| row_in_band_activity(p, letter, content, at).is_some();
        [A, B]
            .iter()
            .all(|&letter| ranked(letter, &call) && ranked(letter, &cq))
    });
    let to_us = selected
        .highlights
        .iter()
        .find(|entry| entry.highlight_class == HighlightClass::ToOwnCallsign)
        .map(|entry| entry.background.clone());
    for letter in [A, B] {
        let given = highlights_given(&program, letter, &call);
        assert_eq!(given.last(), Some(&to_us), "before the edit at {letter:?}");
    }
    let row = row_in_band_activity(&program, A, &call, at);
    assert_eq!(
        row_in_rx_frequency(&program, A, &call),
        row,
        "in both lists"
    );
    let given_at_b = [&call, &cq].map(|content| highlights_given(&program, B, content));
    let runs_before = program.pace.decoder_runs();

    let update = UpdateEntry {
        collection: SettingsCollection::OperatingStrategies,
        expected_revision: program.strategies_revision(),
        key: selected.name.clone(),
        operating_strategy: Some(edited(selected.clone())),
        frequency: None,
        station_record: None,
        contest_keys: None,
    };
    let answer = program.shack_act(ShackAct::UpdateEntry(Box::new(update)));
    assert!(taken(&answer), "the highlights edited: {answer:?}");
    program.run_until("the new highlights at A", |p| {
        let last = |content| highlights_given(p, A, content).last().cloned().flatten();
        last(&call).as_deref() == Some(NEW_CALL_TO_US) && last(&cq).as_deref() == Some(NEW_CQ)
    });
    assert_eq!(row_given_last(&program, A, &call), row, "the same message");
    // Every thread has then had a whole round after the edit, that of B too.
    program.run(2 * STEP_MS);
    let runs = program.pace.decoder_runs();
    assert_eq!(runs, runs_before, "by the edit, not by a decoder run");
    let after_at_b = [&call, &cq].map(|content| highlights_given(&program, B, content));
    assert_eq!(after_at_b, given_at_b, "B has another strategy");
}
