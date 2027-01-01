//! TC-039-074 'Each band is on its own, and an operating strategy holds on every band': its course,
//! on the assembled program with TestFakes at the OutsideThings and the test's clock. What holds in
//! every course, `common::course` checks at each step.

use wsjt_rust_ranking::RankedList;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{DXCCEntityEntry, DXCCEntityEntryKind, OperatingMode};
use wsjt_rust_shack::UiChange;
use wsjt_rust_ui::StationItem;

use crate::common::course::{Course, Other};
use crate::common::program::{period_ms, TestProgram, STEP_MS};
use crate::common::signal::Signal;
use crate::common::TestFolder;

use super::tc_039_062_courses::{ignores, started};

/// The lists the page was given, without the first `skipped` of them.
fn lists(program: &TestProgram, skipped: usize) -> Vec<RankedList> {
    let shown = program.shown();
    let lists = shown.iter().filter_map(|change| match &**change {
        UiChange::StationItem(A, sourced) => match &sourced.item {
            StationItem::RankedList(list) => Some((**list).clone()),
            _ => None,
        },
        _ => None,
    });
    lists.skip(skipped).collect()
}

/// A row of a list: its message, its rank and the reason the page gives.
pub type Row = (String, Option<u32>, Option<String>);

/// The other stations send these in one period; the rows of its first list, from the top.
#[track_caller]
pub fn ranking_of(course: &Course, signals: &[Signal]) -> Vec<Row> {
    let before = lists(&course.program, 0).len();
    course.hears_all(signals);
    let first = signals.first().expect("a signal");
    let heard = course.program.heard(A, &first.text).expect("heard");
    let of_the_period = |program: &TestProgram| {
        let mut lists = lists(program, before).into_iter();
        lists.find(|list| list.period_decoded.period_start_ms == heard.period_start_ms)
    };
    let within = period_ms(OperatingMode::Ft4);
    course.run_until("the list of the period", within, |p| {
        of_the_period(p).is_some()
    });
    let list = of_the_period(&course.program).expect("the list");
    let rows = list.ranked_messages.into_iter();
    rows.map(|row| (row.decoded_message.content, row.rank, row.why))
        .collect()
}

/// Whether the message of these rows has a rank.
#[track_caller]
fn has_rank(rows: &[Row], signal: &Signal) -> bool {
    let row = rows.iter().find(|(content, ..)| *content == signal.text);
    row.expect("a row of the list").1.is_some()
}

/// The shack moves from band to band and keeps its strategy. Else Auto calls stations of the band just
/// left, which cannot hear it, or stands still on a band for no reason the operator sees; and a station
/// he wants no QSO with gets one on the next band.
// Proves: TC-039-074
#[test]
fn another_band_begins_empty_and_the_same_stations_are_ranked_and_called_there_as_on_the_first() {
    const CALLER: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const CALLS_CQ: Other = Other::new("JA1ABC", "PM95", 1700.0);
    /// Of a country the strategy leaves out.
    const LEFT_OUT: Other = Other::new("DL1XYZ", "JN58", 2200.0);
    /// Calls the shack, and the operator has put him on the ignore list on 20 m.
    const IGNORED: Other = Other::new("K6ABC", "CM87", 700.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    let band = course.program.band_of(A);
    assert_eq!(band.as_deref(), Some("20m"), "inconclusive: the band");
    course.program.strategy_changed(A, |strategy| {
        let countries = ["Japan", "United States"];
        strategy.ranking_keys.dxcc_entities.included = countries
            .map(|country| DXCCEntityEntry {
                kind: DXCCEntityEntryKind::DxccEntity,
                value: country.into(),
            })
            .into();
    });
    ignores(&course, &IGNORED);

    let on_the_band = [
        CALLER.calls(),
        CALLS_CQ.cq(""),
        LEFT_OUT.cq(""),
        IGNORED.calls(),
    ];
    let on_20m = ranking_of(&course, &on_the_band);
    for (signal, is_ranked) in on_the_band.iter().zip([true, true, false, false]) {
        assert_eq!(has_rank(&on_20m, signal), is_ranked, "{}", signal.text);
    }

    course.goes_to("40m");
    assert!(course.program.band_activity(A).is_empty(), "on 40 m");
    let before = lists(&course.program, 0).len();
    // The operator looks at a strategy that counts only the QSOs of today and takes his own again:
    // for that ranking gives its latest period again, which is that of 20 m.
    course.program.strategy_selected(A, "POTA/SOTA");
    course.program.strategy_selected(A, "Default");
    let given_again = !lists(&course.program, before).is_empty();
    assert!(given_again, "inconclusive: the latest period does not come");
    course.sets_auto(true);
    course.sends_nothing(1);
    for list in lists(&course.program, before) {
        let rows = list.ranked_messages.iter();
        let of_20m: Vec<&str> = rows.map(|r| r.decoded_message.content.as_str()).collect();
        assert!(of_20m.is_empty(), "on 40 m, of 20 m: {of_20m:?}");
    }

    let on_40m = ranking_of(&course, &on_the_band);
    assert_eq!(on_40m, on_20m, "the same messages on 40 m and on 20 m");
    auto_answers(&mut course, &CALLER);

    course.goes_to("20m");
    course.sets_auto(true);
    let again = ranking_of(&course, &on_the_band);
    assert_eq!(again, on_20m, "on 20 m as before");
    auto_answers(&mut course, &CALLER);
    course.ends();
}

/// Auto calls this station, who has called the shack; then the operator switches Auto off and halts
/// the QSO, which leaves him free to change the band.
#[track_caller]
fn auto_answers(course: &mut Course, caller: &Other) {
    let report = course.report_for(&caller.calls().text);
    course.sends(&format!("{} K1ABC {report}", caller.callsign));
    course.sets_auto(false);
    course.halts_qso();
    // The radio controller takes the release of the transmitter within a step; before, a band is refused.
    course.run(STEP_MS);
}
