//! TC-045-001 'The station's state kept at each change and taken up' ('CL-045-01'), on the
//! assembled program; the record is read in the settings file of the test's program directory.

use wsjt_rust_qso::SetTxOffset;
use wsjt_rust_radiocontroller::SliceLostAnswer;
use wsjt_rust_receive::SetRxOffset;
use wsjt_rust_settings::StationLetter::{self, A, B};
use wsjt_rust_settings::{
    builtin_operating_strategies, Activity, OperatingMode, OperatingStrategy, StationRecord,
};
use wsjt_rust_ui::{SetLogFields, ShackAct, StationAct, StationValue, StationValueName};

use crate::common::program::{
    kept_record, kept_settings, put_settings, taken, RadioSetup, Start, TestProgram, DIAL_20M_FT8,
    DIAL_40M_FT4, PERIOD_MS,
};
use crate::common::{TestClock, TestFolder};

const DEFAULT: &str = wsjt_rust_settings::builtin_operating_strategies::DEFAULT_NAME;
const MINE: &str = "Mine";

fn rx_offset(program: &TestProgram, letter: StationLetter) -> Option<i64> {
    match program.station_value(letter, StationValueName::RxOffset) {
        Some(StationValue::RxOffset(hz)) => Some(hz),
        _ => None,
    }
}

fn tx_offset(program: &TestProgram, letter: StationLetter) -> Option<f64> {
    match program.station_value(letter, StationValueName::TxOffset) {
        Some(StationValue::TxOffset(hz)) => Some(hz),
        _ => None,
    }
}

fn tx_power(program: &TestProgram) -> Option<Option<String>> {
    match program.station_value(A, StationValueName::TxPower) {
        Some(StationValue::TxPower(power)) => Some(power),
        _ => None,
    }
}

fn propagation_mode(program: &TestProgram) -> Option<Option<String>> {
    match program.station_value(A, StationValueName::PropagationMode) {
        Some(StationValue::PropagationMode(mode)) => Some(mode),
        _ => None,
    }
}

/// A record of the letter that names this strategy, with values other than those of the first
/// start.
fn record_of(letter: &str, strategy_name: &str) -> StationRecord {
    StationRecord {
        station_letter: letter.into(),
        band: Some("40m".into()),
        operating_mode: OperatingMode::Ft4,
        selected_strategy_name: strategy_name.into(),
        special_activity: Activity::FieldDay,
        qso_exchange: Some("1A EMA".into()),
        rx_offset_hz: Some(1200),
        tx_offset_hz: Some(1300),
        tx_power: Some("100".into()),
        propagation_mode: Some("F2".into()),
    }
}

/// The program started once to hold the strategy Mine, closed, its settings then given the
/// record and the retains, and started again on them with the radio over CAT.
fn started_on(folder: &TestFolder, record: StationRecord, retain_on: bool) -> TestProgram {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    let mut first = TestProgram::start_active(&start);
    first.create_strategy(MINE);
    let later = first.clock.now() + 60_000;
    first.close();
    let mut kept = kept_settings(&start.data_directory).expect("the settings kept");
    kept.station_records = vec![record];
    kept.retain_tx_power = retain_on;
    kept.retain_propagation_mode = retain_on;
    put_settings(&start.data_directory, kept);
    let program = TestProgram::start_at(&start, TestClock::at(later));
    program.wait_in_service();
    program.wait_stations_active();
    program
}

/// The values of WSJT-X's first start at station A.
#[track_caller]
fn first_start_values(program: &TestProgram) {
    program.run_until("the band shown", |p| p.band_of(A).is_some());
    assert_eq!(program.operating_mode(A), Some(OperatingMode::Ft8));
    assert_eq!(program.selected_strategy(A).as_deref(), Some(DEFAULT));
    assert_eq!(program.special_activity(A), Some(Activity::None));
    assert_eq!(program.qso_exchange(A), None);
    assert_eq!(rx_offset(program, A), Some(1500));
    assert_eq!(tx_offset(program, A), Some(1500.0));
    assert_eq!(tx_power(program), Some(None));
    assert_eq!(propagation_mode(program), Some(None));
    assert_eq!(program.band_of(A).as_deref(), Some("20m"));
    program.run_until("the dial on 20 m FT8", |p| {
        p.cat.get(|c| c.dial_hz) == DIAL_20M_FT8
    });
}

// Proves: TC-045-001-P
// Factor: recordOf=ownLetter
// Factor: changed=noChange
// Factor: keptStrategy=operatorsOwn
// Factor: retainOn=false
// Factor: sliceAttachedAgain=false
#[test]
fn the_record_of_its_letter_is_taken_up() {
    let folder = TestFolder::new();
    let program = started_on(&folder, record_of("A", MINE), false);
    program.run_until("FT4 taken up", |p| {
        p.operating_mode(A) == Some(OperatingMode::Ft4)
    });
    assert_eq!(program.selected_strategy(A).as_deref(), Some(MINE));
    assert_eq!(program.special_activity(A), Some(Activity::FieldDay));
    assert_eq!(program.qso_exchange(A).as_deref(), Some("1A EMA"));
    assert_eq!(rx_offset(&program, A), Some(1200));
    assert_eq!(tx_offset(&program, A), Some(1300.0));
    assert_eq!(tx_power(&program), Some(None), "retain off");
    assert_eq!(propagation_mode(&program), Some(None), "retain off");
    program.run_until("the band taken up", |p| {
        p.band_of(A).as_deref() == Some("40m")
    });
    program.run_until("the dial on 40 m FT4", |p| {
        p.cat.get(|c| c.dial_hz) == DIAL_40M_FT4
    });
    assert!(!program.keyed(), "taking up keys nothing");
    assert_eq!(program.message_to_send(A), None);
}

// Proves: TC-045-001-P
// Factor: recordOf=noRecord
#[test]
fn without_a_record_the_first_start_values_hold() {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    first_start_values(&program);
    program.run(PERIOD_MS);
    assert_eq!(program.record_kept("A"), None, "nothing kept");
}

// Proves: TC-045-001-P
// Factor: recordOf=otherLetterOnly
#[test]
fn a_record_of_another_letter_alone_is_not_taken_up() {
    let folder = TestFolder::new();
    let program = started_on(&folder, record_of("B", MINE), false);
    first_start_values(&program);
}

/// A change at A, asked for by the operator, and the record that follows it.
fn changed(act: impl FnOnce(&TestProgram), kept: impl Fn(&StationRecord) -> bool) {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    act(&program);
    program.run_until("the record kept", |p| {
        kept_record(&p.data_directory, "A").is_some_and(|r| kept(&r))
    });
}

// Proves: TC-045-001-P
// Factor: changed=band
#[test]
fn a_band_change_is_kept() {
    changed(
        |p| assert!(taken(&p.choose_band(A, "40m"))),
        |r| r.band.as_deref() == Some("40m"),
    );
}

// Proves: TC-045-001-P
// Factor: changed=operatingMode
#[test]
fn a_mode_change_is_kept() {
    changed(
        |p| assert!(taken(&p.set_mode(A, OperatingMode::Ft4))),
        |r| r.operating_mode == OperatingMode::Ft4,
    );
}

// Proves: TC-045-001-P
// Factor: changed=operatingStrategy
#[test]
fn a_strategy_change_is_kept() {
    changed(
        |p| {
            p.create_strategy(MINE);
            assert!(taken(&p.select_strategy(A, MINE)));
        },
        |r| r.selected_strategy_name == MINE,
    );
}

// Proves: TC-045-001-P
// Factor: changed=specialActivity
#[test]
fn a_special_activity_change_is_kept() {
    changed(
        |p| {
            assert!(taken(&p.set_special_activity(
                A,
                Activity::FieldDay,
                Some("1A EMA")
            )))
        },
        |r| r.special_activity == Activity::FieldDay && r.qso_exchange.as_deref() == Some("1A EMA"),
    );
}

// Proves: TC-045-001-P
// Factor: changed=rxOffset
#[test]
fn an_rx_offset_change_is_kept() {
    changed(
        |p| {
            let set = SetRxOffset {
                frequency_hz: 1200.0,
            };
            assert!(taken(&p.station_act(A, StationAct::SetRxOffset(set))));
        },
        |r| r.rx_offset_hz == Some(1200),
    );
}

// Proves: TC-045-001-P
// Factor: changed=txOffset
#[test]
fn a_tx_offset_change_is_kept() {
    changed(
        |p| {
            let set = SetTxOffset {
                frequency_hz: 1300.0,
            };
            assert!(taken(&p.station_act(A, StationAct::SetTxOffset(set))));
        },
        |r| r.tx_offset_hz == Some(1300),
    );
}

// Proves: TC-045-001-P
// Factor: changed=logFields
#[test]
fn a_change_of_the_log_fields_is_kept() {
    changed(
        |p| {
            let set = SetLogFields {
                tx_power: Some("100".into()),
                propagation_mode: Some("F2".into()),
            };
            assert!(taken(&p.station_act(A, StationAct::SetLogFields(set))));
        },
        |r| r.tx_power.as_deref() == Some("100") && r.propagation_mode.as_deref() == Some("F2"),
    );
}

/// The operating strategy station A has after a start on a record that names this one.
#[track_caller]
fn strategy_after_a_start_on(kept_name: &str) -> OperatingStrategy {
    let folder = TestFolder::new();
    let program = started_on(&folder, record_of("A", kept_name), false);
    program.run_until("FT4 taken up", |p| {
        p.operating_mode(A) == Some(OperatingMode::Ft4)
    });
    match program.station_value(A, StationValueName::SelectedStrategy) {
        Some(StationValue::SelectedStrategy(strategy)) => *strategy,
        other => panic!("the strategy of A: {other:?}"),
    }
}

// Proves: TC-045-001-P
// Factor: keptStrategy=builtin
#[test]
fn a_kept_name_of_a_builtin_gives_that_strategy_whole() {
    let mut builtins = builtin_operating_strategies().into_iter();
    let other = builtins
        .find(|s| s.name != DEFAULT)
        .expect("a built-in other than Default");
    assert_eq!(strategy_after_a_start_on(&other.name), other);
}

// Proves: TC-045-001-N
// Factor: keptStrategy=notHeld
#[test]
fn a_kept_strategy_no_longer_held_gives_default() {
    assert_eq!(strategy_after_a_start_on("Gone").name, DEFAULT);
}

// Proves: TC-045-001-E
// Factor: keptStrategy=notHeld, a name that differs in its case alone, and an empty one
#[test]
fn a_kept_name_that_is_not_exactly_a_held_one_gives_default() {
    for name in [MINE.to_lowercase().as_str(), ""] {
        assert_eq!(strategy_after_a_start_on(name).name, DEFAULT, "{name:?}");
    }
}

// Proves: TC-045-001-P
// Factor: retainOn=true
#[test]
fn with_retain_on_the_log_fields_are_taken_up() {
    let folder = TestFolder::new();
    let program = started_on(&folder, record_of("A", MINE), true);
    program.run_until("the Tx power taken up", |p| {
        tx_power(p) == Some(Some("100".into()))
    });
    assert_eq!(propagation_mode(&program), Some(Some("F2".into())));
}

// Proves: TC-045-001-P
// Factor: sliceAttachedAgain=true
#[test]
fn a_slice_attached_again_keeps_its_values() {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Flex(2)));
    assert!(taken(&program.set_mode(B, OperatingMode::Ft4)));
    let set = SetRxOffset {
        frequency_hz: 1200.0,
    };
    assert!(taken(&program.station_act(B, StationAct::SetRxOffset(set))));
    program.run_until("B's values", |p| {
        p.operating_mode(B) == Some(OperatingMode::Ft4) && rx_offset(p, B) == Some(1200)
    });
    program.flex.slice_goes('B');
    program.run_until("B in startup", |p| !p.slice_live(B));
    let answer = program.shack_act(ShackAct::SliceLostAnswer(SliceLostAnswer {
        letter: B,
        open_new: true,
    }));
    assert!(taken(&answer), "{answer:?}");
    program.run_until("B active again", |p| p.slice_live(B));
    program.run(PERIOD_MS);
    assert_eq!(program.operating_mode(B), Some(OperatingMode::Ft4));
    assert_eq!(rx_offset(&program, B), Some(1200));
}
