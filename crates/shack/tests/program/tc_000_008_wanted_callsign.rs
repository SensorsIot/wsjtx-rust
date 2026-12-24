//! TC-000-008 'A setting or a selection taking effect at a station', the run
//! `change=wantedCallsign`, on the assembled program with TestFakes at the OutsideThings and the
//! test's clock.
//!
//! Two stations hear the same band: that both rank OTHER as wanted shows the change of one
//! station's StationUI at every station ('CL-005-07', 'CL-124-02').

use wsjt_rust_ranking::RankingResultKind;
use wsjt_rust_settings::OperatingMode::Ft8;
use wsjt_rust_settings::StationLetter::{self, A, B};
use wsjt_rust_settings::{CreateEntry, SettingsCollection, WantedEntry};
use wsjt_rust_shack::UiChange;
use wsjt_rust_ui::{StationAct, StationItem};

use crate::common::program::{taken, RadioSetup, Start, TestProgram, OTHER, OTHER_GRID};
use crate::common::{signal, TestFolder};

/// The kind this message has in the station's last RankedList of the period that began then; none
/// while no such list holds it.
fn ranked_as(
    program: &TestProgram,
    letter: StationLetter,
    content: &str,
    period_start_ms: i64,
) -> Option<Option<RankingResultKind>> {
    program.shown().iter().rev().find_map(|change| {
        let UiChange::StationItem(at, sourced) = &**change else {
            return None;
        };
        let StationItem::RankedList(list) = &sourced.item else {
            return None;
        };
        if *at != letter || list.period_decoded.period_start_ms != period_start_ms {
            return None;
        }
        let mut messages = list.ranked_messages.iter();
        messages
            .find(|ranked| ranked.decoded_message.content == content)
            .map(|ranked| ranked.result_kind)
    })
}

/// OTHER calls CQ from the next period on; what stations A and B rank it as, each in the first of
/// these periods in which it ranks it.
#[track_caller]
fn cq_ranked_at_both(program: &TestProgram) -> [Option<RankingResultKind>; 2] {
    let cq = format!("CQ {OTHER} {OTHER_GRID}");
    let signals = [signal::signal(&cq, 1200.0).snr(-5.0)];
    let mut kinds = [None, None];
    let what = "OTHER's CQ ranked at both stations";
    program.called_until(what, Ft8, &signals, |p, periods| {
        let found = [A, B].map(|letter| {
            let mut of_periods = periods.iter();
            of_periods.find_map(|&at| ranked_as(p, letter, &cq, at))
        });
        let [Some(at_a), Some(at_b)] = found else {
            return false;
        };
        kinds = [at_a, at_b];
        true
    });
    kinds
}

// Proves: TC-000-008-P
// Factor: change=wantedCallsign
#[test]
fn a_callsign_put_on_the_wanted_list_at_one_station_is_wanted_at_every_station() {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Flex(2)));
    let candidate = Some(RankingResultKind::Candidate);
    let before = cq_ranked_at_both(&program);
    assert_eq!(before, [candidate, candidate], "wanted at none before");
    let create = CreateEntry {
        collection: SettingsCollection::WantedList,
        expected_revision: program.wanted_list_revision(),
        operating_strategy: None,
        wanted: Some(WantedEntry {
            pattern: OTHER.into(),
            added_utc_ms: 0,
        }),
        frequency: None,
    };
    let answer = program.station_act(A, StationAct::CreateEntry(Box::new(create)));
    assert!(taken(&answer), "the entry added: {answer:?}");
    let wanted = Some(RankingResultKind::Wanted);
    assert_eq!(cq_ranked_at_both(&program), [wanted, wanted]);
}
