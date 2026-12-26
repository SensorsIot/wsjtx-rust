//! TC-000-003 'Up to six stations side by side' ('FR-022'), on the assembled program with
//! TestFakes at the OutsideThings and the test's clock.
//!
//! The runs with more than one station use the stand-in FlexRadio at FlexSessionSeam: they prove
//! the stations, not the FlexRadio's link, and nothing is transmitted on it. `oneSliceByCAT` is the
//! IC-7300 stand-in over CAT.

use std::fs;
use std::sync::atomic::Ordering;

use wsjt_rust_radiocontroller::SliceLostAnswer;
use wsjt_rust_settings::OperatingMode::{self, Ft4, Ft8};
use wsjt_rust_settings::SettingChange;
use wsjt_rust_settings::StationLetter::{self, A, B, C, D};
use wsjt_rust_shack::{ShackLife, ShackStartRefusal, ShackThread};
use wsjt_rust_ui::{ShackAct, ShackValue, ShackValueName, StationAct, StationChosen};

use crate::common::program::{
    is_key, log_file, taken, Happened, RadioSetup, Start, TestProgram, CALLSIGN, DIAL_20M_FT4,
    DIAL_20M_FT8, DIAL_40M_FT4, DIAL_40M_FT8, LETTERS, OTHER, PERIOD_MS, STEP_MS,
};
use crate::common::TestFolder;

/// What a station works on, with the dial its slice then has.
type Work = (&'static str, OperatingMode, f64);
const ON_20M_FT8: Work = ("20m", Ft8, DIAL_20M_FT8);
const ON_20M_FT4: Work = ("20m", Ft4, DIAL_20M_FT4);
const ON_40M_FT8: Work = ("40m", Ft8, DIAL_40M_FT8);
const ON_40M_FT4: Work = ("40m", Ft4, DIAL_40M_FT4);

fn active(folder: &TestFolder, radio: RadioSetup) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, radio))
}

/// The dial at the radio of the station's slice.
fn dial_at_radio(program: &TestProgram, letter: StationLetter) -> Option<f64> {
    match program.radio {
        RadioSetup::Cat => Some(program.cat.get(|c| c.dial_hz)),
        RadioSetup::Flex(_) => {
            let slice = format!("{letter:?}").chars().next();
            program.flex.dial_hz(slice.expect("a letter"))
        }
    }
}

/// The station is active on this band in this OperatingMode, and its slice on that dial.
fn works_on(program: &TestProgram, letter: StationLetter, (band, mode, dial): Work) -> bool {
    program.slice_live(letter)
        && program.band_of(letter).as_deref() == Some(band)
        && program.operating_mode(letter) == Some(mode)
        && dial_at_radio(program, letter) == Some(dial)
}

/// The operator gives the station its band and OperatingMode, and the station works on them.
#[track_caller]
fn set_to_work(program: &TestProgram, letter: StationLetter, work: Work) {
    let (band, mode, _) = work;
    assert!(taken(&program.choose_band(letter, band)));
    assert!(taken(&program.set_mode(letter, mode)));
    program.run_until("the station on its band and OperatingMode", |p| {
        works_on(p, letter, work)
    });
}

/// Every station works on its own, now and a period later.
#[track_caller]
fn side_by_side(program: &TestProgram, each: &[(StationLetter, Work)]) {
    let all_work = |when: &str| {
        for (letter, work) in each {
            assert!(
                works_on(program, *letter, *work),
                "{letter:?} on {work:?} {when}"
            );
        }
    };
    all_work("now");
    program.run(PERIOD_MS);
    all_work("a period later");
}

// --- How many stations.

// Proves: TC-000-003-P
#[test]
fn two_stations_are_active_each_on_its_own_band_and_operating_mode() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    assert_eq!(program.stations(), [A, B]);
    side_by_side(&program, &[(A, ON_20M_FT8), (B, ON_20M_FT8)]);
    set_to_work(&program, B, ON_40M_FT4);
    side_by_side(&program, &[(A, ON_20M_FT8), (B, ON_40M_FT4)]);
    set_to_work(&program, A, ON_20M_FT4);
    side_by_side(&program, &[(A, ON_20M_FT4), (B, ON_40M_FT4)]);
}

// Proves: TC-000-003-P
// Factor: slices=oneSliceByCAT
#[test]
fn a_radio_over_cat_gives_station_a_alone() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    set_to_work(&program, A, ON_40M_FT4);
    side_by_side(&program, &[(A, ON_40M_FT4)]);
    assert_eq!(program.stations(), [A]);
}

// Proves: TC-000-003-P
// Factor: slices=fourSlices
#[test]
fn four_stations_are_active_each_on_its_own_band_and_operating_mode() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(4));
    assert_eq!(program.stations(), [A, B, C, D]);
    let each = [
        (A, ON_40M_FT4),
        (B, ON_20M_FT4),
        (C, ON_40M_FT8),
        (D, ON_20M_FT8),
    ];
    for (letter, work) in each {
        set_to_work(&program, letter, work);
    }
    side_by_side(&program, &each);
}

// Proves: TC-000-003-P
// Factor: sliceCountBelowOffered=true
#[test]
fn a_slice_count_below_those_offered_opens_that_many_slices_and_no_more() {
    let folder = TestFolder::new();
    // The FlexRadio offers two slices, and the slice count says one.
    let program = active(&folder, RadioSetup::Flex(1));
    program.run(PERIOD_MS);
    let Some(ShackValue::RadioFound(Some(radio))) = program.shack_value(ShackValueName::RadioFound)
    else {
        panic!("a radio found");
    };
    assert_eq!(radio.slices_offered, 2);
    assert_eq!(program.slice_count(), Some(1));
    assert_eq!(program.flex.slices(), ['A']);
    assert_eq!(program.stations(), [A, B], "B is there");
    let live = [A, B].map(|letter| program.slice_live(letter));
    assert_eq!(live, [true, false], "A alone is active");
}

/// The run is taken from the requirement 'FR-022', not from a factor: at most six stations,
/// whatever the radio offers.
// Proves: TC-000-003-E
#[test]
fn a_radio_that_offers_eight_slices_gives_six_stations() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(6));
    program.run(PERIOD_MS);
    let Some(ShackValue::RadioFound(Some(radio))) = program.shack_value(ShackValueName::RadioFound)
    else {
        panic!("a radio found");
    };
    assert_eq!(radio.slices_offered, 8);
    assert_eq!(program.stations(), LETTERS);
    assert!(LETTERS.iter().all(|&letter| program.slice_live(letter)));
    assert_eq!(program.flex.slices(), ['A', 'B', 'C', 'D', 'E', 'F']);
}

// --- What happens to the stations.

const STRATEGY: &str = "Casual";

/// Two stations, B on values of its own and with a QSO with OTHER in progress. B's slice then
/// goes at the radio, and B is not active.
#[track_caller]
fn slice_of_b_goes_during_its_qso(program: &TestProgram) {
    set_to_work(program, B, ON_40M_FT4);
    assert_ne!(program.selected_strategy(B).as_deref(), Some(STRATEGY));
    assert!(taken(&program.select_strategy(B, STRATEGY)));
    program.run_until("B's strategy", |p| {
        p.selected_strategy(B).as_deref() == Some(STRATEGY)
    });
    let chosen = StationChosen {
        ranked_message: program.hears_cq(B),
        cq_directive_confirmed: false,
    };
    assert!(taken(
        &program.station_act(B, StationAct::StationChosen(chosen))
    ));
    let ours = format!("{OTHER} {CALLSIGN}");
    program.run_until("B's QSO with OTHER in progress", |p| {
        p.message_to_send(B).is_some_and(|m| m.starts_with(&ours))
    });
    program.flex.slice_goes('B');
    program.run_until("B no longer active", |p| !p.slice_live(B));
}

/// The station has no QSO in progress, and none was logged.
#[track_caller]
fn no_qso(program: &TestProgram, letter: StationLetter) {
    assert_eq!(program.message_to_send(letter), None, "the QSO halted");
    assert!(!program.logged(letter), "not logged");
}

/// B has the values it had before its slice went.
#[track_caller]
fn b_has_its_values(program: &TestProgram) {
    assert_eq!(program.band_of(B).as_deref(), Some("40m"));
    assert_eq!(program.operating_mode(B), Some(Ft4));
    assert_eq!(program.selected_strategy(B).as_deref(), Some(STRATEGY));
}

/// B's QSO is not in progress, and was not logged.
#[track_caller]
fn b_has_no_qso(program: &TestProgram) {
    no_qso(program, B);
    let log = fs::read_to_string(log_file(&program.data_directory)).unwrap_or_default();
    assert!(!log.contains(OTHER), "nothing of the QSO in the shack log");
}

// Proves: TC-000-003-P
// Factor: stationEvent=sliceGone
#[test]
fn a_slice_gone_halts_the_qso_of_its_station_which_keeps_its_values() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    slice_of_b_goes_during_its_qso(&program);
    program.run_until("B's QSO halted", |p| p.message_to_send(B).is_none());
    program.run(2 * PERIOD_MS);
    assert!(!program.slice_live(B), "B is not active");
    assert_eq!(program.stations(), [A, B], "B is not shut down");
    b_has_no_qso(&program);
    b_has_its_values(&program);
    side_by_side(&program, &[(A, ON_20M_FT8)]);
    program.hears_cq(A);
}

// Proves: TC-000-003-P
// Factor: stationEvent=attachedAgain
#[test]
fn a_slice_attached_again_makes_its_station_active_with_its_values_and_without_its_qso() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    slice_of_b_goes_during_its_qso(&program);
    let answer = program.shack_act(ShackAct::SliceLostAnswer(SliceLostAnswer {
        letter: B,
        open_new: true,
    }));
    assert!(taken(&answer), "{answer:?}");
    program.run_until("B active again on its band and OperatingMode", |p| {
        works_on(p, B, ON_40M_FT4)
    });
    b_has_its_values(&program);
    program.run(2 * PERIOD_MS);
    b_has_no_qso(&program);
    side_by_side(&program, &[(A, ON_20M_FT8), (B, ON_40M_FT4)]);
}

// Proves: TC-000-003-P
// Factor: stationEvent=shackClosed
#[test]
fn a_confirmed_closing_shuts_every_station_down_and_ends_the_shack() {
    let folder = TestFolder::new();
    let mut program = active(&folder, RadioSetup::Flex(2));
    // Each station calls CQ, so that its shutdown shows: it ends the QSO in progress.
    program.calls_cq(A);
    program.calls_cq(B);
    a_keeping_is_held(&program);
    for letter in [A, B] {
        let to_send = program.message_to_send(letter);
        assert!(to_send.is_some(), "{letter:?}'s CQ goes on");
    }
    let _answer = program.confirm_closing();
    program.run_until("every QSO halted", |p| {
        [A, B].iter().all(|&l| p.message_to_send(l).is_none())
    });
    program.run(PERIOD_MS);
    no_qso(&program, A);
    no_qso(&program, B);
    assert_ne!(program.life(), ShackLife::Ended, "the keeping runs");
    program.storage_hold.store(false, Ordering::SeqCst);
    program.run_until("the shack ended", |p| p.life() == ShackLife::Ended);
    assert_eq!(program.flex.slices(), [], "their slices closed");
    program.run_to_end();
}

/// The settings keep a change, and the test holds the end of that keeping. The shack waits for it
/// without a bound ('CL-005-09'), so that the stations are seen in shutdown before the shack ends:
/// what a UI still shows after the end is not promised.
#[track_caller]
fn a_keeping_is_held(program: &TestProgram) {
    let held = program.storage_ends_held.load(Ordering::SeqCst);
    program.storage_hold.store(true, Ordering::SeqCst);
    // A view change is saved without a revision, so no other save can make it a revisionConflict.
    let _saved = program.save_later(vec![SettingChange::StationUIShown(Some("B".into()))]);
    program.run_until("a change being kept", |p| {
        p.storage_ends_held.load(Ordering::SeqCst) > held
    });
}

// Proves: TC-000-003-P
// Factor: stationEvent=radioSettingsChanged
#[test]
fn changed_radio_settings_take_every_slice_and_bring_the_stations_back_by_themselves() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    set_to_work(&program, B, ON_40M_FT4);
    // The search takes its time, as on a network, so that the stations are seen without slices.
    program.flex.set(|f| f.search_takes_ms = 10 * STEP_MS);
    let answer = program.save(vec![SettingChange::FlexRadioAddress(Some(
        "192.168.1.20".into(),
    ))]);
    assert!(taken(&answer), "{answer:?}");
    program.run_until("every slice gone", |p| !p.slice_live(A) && !p.slice_live(B));
    assert_eq!(program.stations(), [A, B], "the stations stay");
    program.run_until("both active again", |p| {
        works_on(p, A, ON_20M_FT8) && works_on(p, B, ON_40M_FT4)
    });
    side_by_side(&program, &[(A, ON_20M_FT8), (B, ON_40M_FT4)]);
}

// --- A second start.

// Proves: TC-000-003-N
// Factor: secondProgramStart=true
#[test]
fn a_second_start_shows_the_main_window_and_ends_and_the_running_shack_goes_on() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Flex(2));
    let running = TestProgram::start_active(&start);
    // The read of the shack log never comes: the refusal does not wait for it.
    start.hold_at_start = vec![ShackThread::Log];
    let second = TestProgram::start(&start);
    second.run_until("the second start ended", |p| p.life() == ShackLife::Ended);
    assert_eq!(second.start_refusal(), Some(ShackStartRefusal::OtherShack));
    assert_eq!(second.stations(), [], "it starts no station");
    let [main] = start.desktop.ids()[..] else {
        panic!("one main window: {:?}", start.desktop.windows());
    };
    let shown = second.record.first(|h| *h == Happened::WindowToFront(main));
    assert!(shown.is_some(), "the window: {:?}", second.record.all());
    drop(second);
    assert_eq!(running.life(), ShackLife::InService);
    set_to_work(&running, B, ON_40M_FT4);
    running.hears_cq(A);
    side_by_side(&running, &[(A, ON_20M_FT8), (B, ON_40M_FT4)]);
    assert_eq!(running.record.first(is_key), None, "nothing keyed");
}
