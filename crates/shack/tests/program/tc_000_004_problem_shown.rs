//! TC-000-004 'A problem of what the stations need shown until it is gone', on the assembled
//! program with TestFakes at the OutsideThings and the test's clock: each run asserts that the UIs
//! show the problem while it lasts, what goes on meanwhile, and that the problem is gone after it.
//!
//! The runs `receiveNotReady`, `decodedLate` and `shackTimeNotSynchronized` are in
//! crates/receive/tests/tc_000_real_neighbours.rs.

use wsjt_rust_qso::StartCQ;
use wsjt_rust_radiocontroller::level_finding::SWR_FAULT_X10;
use wsjt_rust_radiocontroller::level_monitor::{CONSECUTIVE_READINGS, SWR_HIGH_X10};
use wsjt_rust_radiocontroller::link_times::MAX_RETRY_SECONDS;
use wsjt_rust_radiocontroller::{
    HaltCause, HamlibExchange, LevelWarning, Meter, RadioNotReady, SliceLostAnswer,
};
use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_ui::{ShackAct, ShackValue, ShackValueName, StationAct};

use crate::common::program::{
    is_key, taken, Happened, RadioSetup, Start, TestProgram, PERIOD_MS, STEP_MS,
};
use crate::common::TestFolder;
use crate::tc_009_015_emergency_halt::{difference_kept, every_station_shows, nothing_keyed_from};

fn active(folder: &TestFolder, radio: RadioSetup) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, radio))
}

/// The clock goes on two periods, and this holds after each step.
#[track_caller]
fn lasts(program: &TestProgram, what: &str, holds: impl Fn(&TestProgram) -> bool) {
    for _ in 0..2 * PERIOD_MS / STEP_MS {
        program.run(STEP_MS);
        assert!(
            holds(program),
            "{what}, radioNotReady {:?}",
            program.radio_not_ready()
        );
    }
}

fn shows(program: &TestProgram, reason: RadioNotReady) -> bool {
    program.radio_not_ready().contains(&reason)
}

fn retry_after_ms(program: &TestProgram) -> Option<i64> {
    match program.shack_value(ShackValueName::RetryAfterMs) {
        Some(ShackValue::RetryAfterMs(ms)) => ms,
        other => panic!("retryAfterMs given: {other:?}"),
    }
}

fn warnings(program: &TestProgram) -> Vec<LevelWarning> {
    match program.shack_value(ShackValueName::Warnings) {
        Some(ShackValue::Warnings(warnings)) => warnings,
        other => panic!("warnings given: {other:?}"),
    }
}

/// Station A's Tune keys the radio, which clears every fault of the transmitter twin that its cause
/// no longer holds, and is switched off again.
#[track_caller]
fn a_tune_clears_the_faults(program: &TestProgram) {
    assert!(taken(&program.tune(A, true)));
    program.run_until("the Tune on the air, no fault left", |p| {
        p.tune_on(A) && p.keyed() && p.radio_not_ready().is_empty()
    });
    assert!(taken(&program.tune(A, false)));
    program.run_until("the Tune off", |p| !p.tune_on(A) && !p.keyed());
}

// Proves: TC-000-004-P
#[test]
fn a_radio_link_gone_missing_shows_with_its_wait_until_it_is_back_and_a_cq_waits_for_it() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    program.cat.set(|c| c.silent = true);
    program.run_until("linkMissing", |p| shows(p, RadioNotReady::LinkMissing));
    program.run_until("the wait for the next attempt", |p| {
        retry_after_ms(p).is_some()
    });
    let wait_ms = retry_after_ms(&program).expect("the wait");
    assert!(
        0 < wait_ms && wait_ms <= MAX_RETRY_SECONDS * 1000,
        "{wait_ms}"
    );

    let from = program.record.len();
    let answer = program.station_act(A, StationAct::StartCq(StartCQ));
    assert!(taken(&answer), "StartCQ: {answer:?}");
    lasts(&program, "linkMissing, no halt, A active", |p| {
        shows(p, RadioNotReady::LinkMissing) && p.halt_cause(A).is_none() && p.slice_live(A)
    });
    assert_eq!(program.record.first_from(from, is_key), None, "no key");

    program.cat.set(|c| c.silent = false);
    program.run_until("no reason and no wait left", |p| {
        p.radio_not_ready().is_empty() && retry_after_ms(p).is_none()
    });
    program.on_air_with(A, "the CQ on the air", |m| m.starts_with("CQ "));
    assert!(program.keyed());
    assert_eq!(program.halt_cause(A), None);
}

// Proves: TC-000-004-P
// Factor: problem=sliceNotLive
#[test]
fn a_slice_closed_outside_shows_at_its_station_alone_until_a_new_one_is_open() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    program.flex.slice_goes('B');
    program.run_until("B not live", |p| !p.slice_live(B));
    program.hears_cq(A);
    lasts(&program, "B not live, A live", |p| {
        !p.slice_live(B) && p.slice_live(A)
    });
    let answer = program.shack_act(ShackAct::SliceLostAnswer(SliceLostAnswer {
        letter: B,
        open_new: true,
    }));
    assert!(taken(&answer), "{answer:?}");
    program.run_until("B live again", |p| p.slice_live(B));
    assert!(program.slice_live(A));
}

// Proves: TC-000-004-P
// Factor: problem=radioDiffers
#[test]
fn a_flexradio_of_another_model_shows_as_radio_differs_until_the_operator_names_it() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(4));
    let differs = |p: &TestProgram| {
        p.shack_value(ShackValueName::RadioDiffers) == Some(ShackValue::RadioDiffers(true))
    };
    let named = |p: &TestProgram| match p.shack_value(ShackValueName::Radio) {
        Some(ShackValue::Radio(choice)) => choice.map(|c| c.model),
        other => panic!("radio given: {other:?}"),
    };
    assert!(!differs(&program), "the radio found is the one named");
    let choice = program.radio_choice(RadioSetup::Flex(2));
    program.name_radio_as(RadioSetup::Flex(2));
    program.run_until("radioDiffers", differs);
    lasts(&program, "radioDiffers, the setting as it was", |p| {
        differs(p)
            && named(p).as_ref() == Some(&choice.model)
            && p.stations().iter().all(|&l| p.halt_cause(l).is_none())
    });
    program.name_radio_as(RadioSetup::Flex(4));
    program.run_until("radioDiffers gone", |p| !differs(p));
    program.wait_stations_active_of(RadioSetup::Flex(4));
    assert!(!differs(&program));
}

/// How often the SWR has been read at the radio.
fn swr_readings(program: &TestProgram) -> i64 {
    let is_reading =
        |h: &Happened| matches!(h, Happened::Exchange(HamlibExchange::ReadMeter(Meter::Swr)));
    program.record.count(is_reading) as i64
}

/// The clock goes on to the next reading of the SWR and until the UIs can show what follows it;
/// before it the warnings stay as they are.
#[track_caller]
fn next_swr_reading(program: &TestProgram) {
    let (readings, before) = (swr_readings(program), warnings(program));
    program.run_until("the next reading of the SWR", |p| {
        let read = swr_readings(p) > readings;
        assert!(read || warnings(p) == before, "no change without a reading");
        read
    });
    program.run(1000);
    assert_eq!(swr_readings(program), readings + 1, "one reading");
}

// Proves: TC-000-004-P
// Factor: problem=levelWarning
#[test]
fn a_high_swr_warns_from_the_last_reading_of_its_row_to_the_first_without_it() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    let swr = |x10: i64| program.cat.set(|c| c.swr = x10 as f64 / 10.0);
    swr(SWR_HIGH_X10);
    let before = swr_readings(&program);
    program.calls_cq_on_air(A);
    for reading in 1..=CONSECUTIVE_READINGS {
        next_swr_reading(&program);
        assert_eq!(swr_readings(&program), before + reading);
        let shown = warnings(&program).contains(&LevelWarning::SwrHigh);
        assert_eq!(shown, reading == CONSECUTIVE_READINGS, "reading {reading}");
        assert_eq!(program.halt_cause(A), None, "no halt");
        // The next one is just below the fault.
        swr(SWR_FAULT_X10 - 1);
    }
    let sent = program.sent_messages(A);
    program.cat.set(|c| c.swr = 1.1);
    next_swr_reading(&program);
    assert!(!warnings(&program).contains(&LevelWarning::SwrHigh));
    assert!(program.sent_messages(A) > sent, "the transmissions go on");
    assert_eq!(program.halt_cause(A), None);
}

// Proves: TC-000-004-P
// Factor: problem=faultAtRadio
#[test]
fn a_value_the_radio_does_not_take_back_shows_until_a_tune_check_finds_it_right() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    difference_kept(&program, "otherValue");
    program.run_until("valueNotSetBack", |p| {
        shows(p, RadioNotReady::ValueNotSetBack)
    });
    every_station_shows(&program, HaltCause::RadioDiffers);
    let from = program.record.len();
    let _refused_or_waits = program.station_act(A, StationAct::StartCq(StartCQ));
    nothing_keyed_from(&program, from);
    assert!(shows(&program, RadioNotReady::ValueNotSetBack));

    // The cause is gone: the radio takes the setting, or its operator switches VOX off.
    program.cat.set(|c| {
        c.takes_only.clear();
        c.vox = false;
    });
    lasts(&program, "valueNotSetBack after its cause", |p| {
        shows(p, RadioNotReady::ValueNotSetBack)
    });
    assert_eq!(program.record.first_from(from, is_key), None, "no key");
    assert!(taken(&program.halt_qso(A)));
    a_tune_clears_the_faults(&program);
    program.calls_cq_on_air(A);
    assert_eq!(program.radio_not_ready(), []);
}

// Proves: TC-000-004-P
// Factor: problem=linkDoesNotClose
#[test]
fn a_missing_link_that_does_not_close_ends_the_qso_and_shows_until_a_new_link() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    program.qso_waits_for_answer(A);
    assert!(taken(&program.set_auto(A, true)));
    program.run_until("Auto on", |p| p.auto_on(A));
    // The radio still has to confirm the release of our report; without that the release is a fault
    // of its own.
    program.run(1000);
    assert!(program.message_to_send(A).is_some(), "the QSO in progress");
    program.cat.set(|c| {
        c.silent = true;
        c.close_hangs = true;
    });
    program.run_until("A not live, its QSO ended", |p| {
        !p.slice_live(A) && p.message_to_send(A).is_none()
    });
    lasts(&program, "linkMissing, no halt, Auto on", |p| {
        shows(p, RadioNotReady::LinkMissing)
            && !p.slice_live(A)
            && p.halt_cause(A).is_none()
            && p.auto_on(A)
    });
    assert_eq!(program.logged_calls(A), [""; 0], "nothing logged");

    program.cat.set(|c| {
        c.silent = false;
        c.close_hangs = false;
    });
    program.cat.call_returns();
    program.run_until("the new link, A live", |p| {
        let live = p.slice_live(A);
        assert!(live || shows(p, RadioNotReady::LinkMissing), "until then");
        live && p.radio_not_ready().is_empty()
    });
    assert!(program.auto_on(A));
    assert_eq!(program.halt_cause(A), None);
}

// Proves: TC-000-004-P
// Factor: problemAt=transmitting
#[test]
fn a_radio_silent_on_the_air_shows_the_missing_link_and_the_release_not_confirmed() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    program.calls_cq_on_air(A);
    program.cat.set(|c| c.silent = true);
    let from = program.record.len();
    program.run_until("linkMissing and keyNotConfirmed", |p| {
        shows(p, RadioNotReady::LinkMissing) && shows(p, RadioNotReady::KeyNotConfirmed)
    });
    every_station_shows(&program, HaltCause::RadioError);
    lasts(&program, "both reasons while the radio is silent", |p| {
        shows(p, RadioNotReady::LinkMissing) && shows(p, RadioNotReady::KeyNotConfirmed)
    });
    assert!(program.cat.transmitting(), "no release has reached it");
    assert_eq!(program.record.first_from(from, is_key), None, "no key");

    program.cat.set(|c| c.silent = false);
    program.run_until("released, keyNotConfirmed alone", |p| {
        !p.keyed() && p.radio_not_ready() == [RadioNotReady::KeyNotConfirmed]
    });
    lasts(&program, "keyNotConfirmed until a Tune check", |p| {
        p.radio_not_ready() == [RadioNotReady::KeyNotConfirmed]
    });
    assert_eq!(program.record.first_from(from, is_key), None, "no key");
    a_tune_clears_the_faults(&program);
    program.calls_cq_on_air(A);
}
