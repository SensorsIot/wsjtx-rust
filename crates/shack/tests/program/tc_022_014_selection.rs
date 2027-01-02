//! TC-022-014 'Kept settings of another version read and changed': what the OwnStation works by
//! when the operating strategy it was left with is none of the delivered ones, on the assembled
//! program with TestFakes at the OutsideThings and the test's clock.

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{
    builtin_operating_strategies, Activity, KeptPart, OperatingMode, OperatingStrategy,
    StationRecord,
};

use crate::common::program::{first_settings, put_parts, RadioSetup, Start, TestProgram};
use crate::common::TestFolder;

/// A name that earlier versions delivered and this one does not.
const GONE: &str = "DXCC all";

/// The strategy the OwnStation works by after a start on settings in which it was left with GONE.
#[track_caller]
fn strategy_after_a_start(kept: Option<OperatingStrategy>) -> OperatingStrategy {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.station_records = vec![StationRecord {
        station_letter: "A".into(),
        band: None,
        operating_mode: OperatingMode::Ft8,
        selected_strategy_name: GONE.into(),
        special_activity: Activity::None,
        qso_exchange: None,
        rx_offset_hz: None,
        tx_offset_hz: None,
        tx_power: None,
        propagation_mode: None,
        ignore_list: Vec::new(),
    }];
    let strategies = KeptPart::OperatingStrategies {
        strategies: kept.into_iter().collect(),
        strategies_revision: 1,
    };
    let parts = vec![KeptPart::ShackSettings(Box::new(settings)), strategies];
    put_parts(&start.data_directory, parts);
    TestProgram::start_active(&start).selected_strategy(A)
}

/// The operator starts the new version and can work at once, by Default where his strategy is gone.
/// One he has changed is his own, and he goes on with it.
// Proves: TC-022-014
#[test]
fn a_station_left_with_a_strategy_that_is_gone_works_by_default_and_with_one_of_his_own_goes_on() {
    let shipped = builtin_operating_strategies().remove(0);
    assert_eq!(strategy_after_a_start(None), shipped);

    let own = OperatingStrategy {
        name: GONE.into(),
        ..shipped
    };
    assert_eq!(strategy_after_a_start(Some(own.clone())), own);
}
