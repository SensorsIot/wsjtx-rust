//! TC-045-004 'The state kept and taken up at the next start' ('CL-045-04'): the assembled program
//! started twice on one program's directory, the second start a minute after the first has ended.

use wstx_settings::StationLetter::{A, B, C};
use wstx_settings::{OperatingMode, SettingChange, StationUIPlace};
use wstx_ui::{ShackValue, ShackValueName};

use crate::common::program::{
    is_key, taken, RadioSetup, Start, TestProgram, DIAL_40M_FT8, PERIOD_MS,
};
use crate::common::TestFolder;

/// The second start keys nothing over two periods.
#[track_caller]
fn nothing_keyed(program: &TestProgram) {
    program.run(2 * PERIOD_MS);
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
    assert!(!program.keyed());
}

// Proves: TC-045-004-P
// Factor: kept=stationRecord
// Factor: atEnd=idle
#[test]
fn the_stations_record_is_taken_up_at_the_next_start() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut first = TestProgram::start_active(&start);
    assert!(taken(&first.choose_band(A, "40m")));
    first.run_until("on 40m", |p| p.band_of(A).as_deref() == Some("40m"));
    let second = first.restart(&start);
    assert_eq!(second.band_of(A).as_deref(), Some("40m"));
    assert_eq!(second.operating_mode(A), Some(OperatingMode::Ft8));
    second.run_until("the radio on the kept band", |p| {
        p.cat.get(|c| c.dial_hz) == DIAL_40M_FT8
    });
    nothing_keyed(&second);
}

// Proves: TC-045-004-P
// Factor: kept=stationUIShown
#[test]
fn the_station_ui_shown_is_taken_up_at_the_next_start() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Flex(2));
    let mut first = TestProgram::start_active(&start);
    let answer = first.save(vec![SettingChange::StationUIShown(Some("B".into()))]);
    assert!(taken(&answer), "{answer:?}");
    let second = first.restart(&start);
    assert_eq!(
        second.shack_value(ShackValueName::StationUIShown),
        Some(ShackValue::StationUIShown(Some("B".into())))
    );
}

// Proves: TC-045-004-P
// Factor: kept=stationUIPlace
#[test]
fn the_station_ui_places_are_taken_up_at_the_next_start() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Flex(2));
    let mut first = TestProgram::start_active(&start);
    let places = vec![StationUIPlace {
        station_letter: "B".into(),
        detached: true,
        window_place: Some("left=40,top=30,width=900,height=700".into()),
    }];
    let answer = first.save(vec![SettingChange::StationUIPlaces(places.clone())]);
    assert!(taken(&answer), "{answer:?}");
    let second = first.restart(&start);
    assert_eq!(
        second.shack_value(ShackValueName::StationUIPlaces),
        Some(ShackValue::StationUIPlaces(places))
    );
}

// Proves: TC-045-004-P
// Factor: kept=sliceCount
#[test]
fn the_slice_count_is_taken_up_at_the_next_start() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Flex(4));
    let mut first = TestProgram::start_active(&start);
    let answer = first.save(vec![SettingChange::SliceCount(3)]);
    assert!(taken(&answer), "{answer:?}");
    first.run_until("three stations", |p| p.stations() == [A, B, C]);
    first.close();
    let second = TestProgram::start_at(
        &start,
        crate::common::TestClock::at(first.clock.now() + 60_000),
    );
    second.wait_in_service();
    second.run_until("three stations again", |p| {
        p.stations() == [A, B, C] && [A, B, C].iter().all(|&l| p.slice_live(l))
    });
    assert_eq!(
        second.shack_value(ShackValueName::SliceCount),
        Some(ShackValue::SliceCount(3))
    );
}

// Proves: TC-045-004-P
// Factor: kept=selectedContest
#[test]
fn the_selected_contest_is_taken_up_with_its_moment() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Flex(2));
    let mut first = TestProgram::start_active(&start);
    let contest = first.contests().remove(0);
    assert!(taken(&first.select_contest(A, Some(contest.id.clone()))));
    first.run_until("the contest selected", |p| {
        p.selected_contest().is_some_and(|c| c.id == contest.id)
    });
    let at = first
        .contest_selected_at()
        .expect("the moment of the selection");
    let second = first.restart(&start);
    let selected = second.selected_contest().expect("the contest again");
    assert_eq!(selected.id, contest.id);
    assert_eq!(second.contest_selected_at(), Some(at), "the moment it had");
    // Selected at every station again.
    for letter in [A, B] {
        assert_eq!(
            second.activity_in_force(letter),
            Some(contest.contest_special_activity),
            "{letter:?}"
        );
    }
}

// --- What would transmit by itself is not kept.

// Proves: TC-045-004-N
// Factor: atEnd=autoOn
#[test]
fn auto_on_at_the_end_is_off_at_the_next_start() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut first = TestProgram::start_active(&start);
    assert!(taken(&first.set_auto(A, true)));
    first.run_until("Auto on", |p| p.auto_on(A));
    let second = first.restart(&start);
    assert!(!second.auto_on(A), "Auto off");
    nothing_keyed(&second);
}

// Proves: TC-045-004-N
// Factor: atEnd=qsoInProgress
#[test]
fn a_qso_in_progress_at_the_end_is_not_resumed() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut first = TestProgram::start_active(&start);
    first.calls_cq(A);
    let second = first.restart(&start);
    assert_eq!(second.message_to_send(A), None, "no QSO");
    nothing_keyed(&second);
}

// Proves: TC-045-004-N
// Factor: atEnd=tuneOn
#[test]
fn a_tune_on_at_the_end_is_off_at_the_next_start() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut first = TestProgram::start_active(&start);
    assert!(taken(&first.tune(A, true)));
    first.run_until("the Tune on", |p| p.tune_on(A));
    let second = first.restart(&start);
    assert!(!second.tune_on(A), "no Tune");
    nothing_keyed(&second);
}

// Proves: TC-045-004-N
// Factor: atEnd=onAir
#[test]
fn a_transmission_on_the_air_at_the_end_is_not_taken_up() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut first = TestProgram::start_active(&start);
    first.calls_cq_on_air(A);
    let second = first.restart(&start);
    assert!(!second.on_air(A), "nothing on the air");
    nothing_keyed(&second);
}
