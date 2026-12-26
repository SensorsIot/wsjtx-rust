//! TC-000-008 'A setting or a selection taking effect at a station', the runs
//! `change=wantedCallsign` and `change=createdAtStart`, on the assembled program with TestFakes at the OutsideThings and the
//! test's clock.
//!
//! Two stations hear the same band: that both rank OTHER as wanted shows the change of one
//! station's StationUI at every station ('CL-005-07', 'CL-124-02').

use std::sync::atomic::Ordering;

use wsjt_rust_ranking::RankingResultKind;
use wsjt_rust_settings::OperatingMode::Ft8;
use wsjt_rust_settings::StationLetter::{self, A, B};
use wsjt_rust_settings::{
    CreateEntry, CreateSettings, SettingsCollection, SettingsQuestion, WantedEntry,
};
use wsjt_rust_shack::{socket_protocol, UiAct, UiChange};
use wsjt_rust_ui::{ShackAct, StationAct, StationItem};

use crate::common::program::{
    kept_settings, taken, wait_answer, Happened, RadioSetup, Start, TestProgram, OTHER, OTHER_GRID,
    PERIOD_MS,
};
use crate::common::web::{self, Socket};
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
// Factor: change=createdAtStart
#[test]
fn a_start_without_settings_asks_on_the_page_and_searches_a_radio_only_once_they_are_created() {
    let of_the_radio = |h: &Happened| {
        matches!(
            h,
            Happened::PortsRead
                | Happened::Exchange(_)
                | Happened::Flex(_)
                | Happened::FlexSearch
                | Happened::FlexAttempt
        )
    };
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Flex(2));
    let mut program = TestProgram::start(&start);
    let asked = program.wait_asking();
    assert_eq!(Some(asked.as_str()), start.data_directory.to_str());
    // What a page is given at its opening has the question.
    let origin = program.program().origin().expect("the origin");
    let address = origin.trim_start_matches("http://").to_owned();
    let opening = web::opening(&origin, socket_protocol::PATH, socket_protocol::SUBPROTOCOL);
    let page = Socket::open(&address, &opening).expect("the page's socket");
    // The values of the ShackUI name no station.
    let of_the_shack = |values: &String| !values.contains(r#""station":"#);
    let values = std::iter::repeat_with(|| page.message_of("values").write())
        .find(of_the_shack)
        .expect("the values of the ShackUI");
    let open = r#""settings_question":"open""#;
    assert!(values.contains(open), "{values}");
    program.run(2 * PERIOD_MS);
    let all = program.record.all();
    assert!(!all.iter().any(of_the_radio), "{all:?}");
    assert!(kept_settings(&start.data_directory).is_none());

    // Read once the creation has kept and before the settings are told so: until then they keep
    // nothing else. Later the program keeps its settings again by itself, which takes the file away
    // for a moment, and which would hide a creation that kept none.
    program.storage_hold.store(true, Ordering::SeqCst);
    let create = ShackAct::CreateSettings(CreateSettings);
    let created = program.act_later(UiAct::Shack(create));
    program.run_until("the creation's keeping ended", |p| {
        p.storage_ends_held.load(Ordering::SeqCst) > 0
    });
    let read = || kept_settings(&start.data_directory).is_some();
    let holds_settings = program.keepings.read_between(read);
    assert_eq!(holds_settings, Some(true), "the settings created are kept");
    program.storage_hold.store(false, Ordering::SeqCst);
    assert!(taken(&wait_answer(&program, &created)));
    program.wait_in_service();
    program.run_until("a radio searched", |p| {
        p.record.first(of_the_radio).is_some()
    });
    program.name_radio();
    program.wait_stations_active_after_asking();
    program.close();

    let next = TestProgram::start(&start);
    next.wait_in_service();
    assert_eq!(next.settings_question(), Some(SettingsQuestion::None));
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
