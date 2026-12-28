//! TC-000-018 'A selection taking effect, and a setting kept over the next start': its courses, on
//! the assembled program with TestFakes at the OutsideThings and the test's clock. What holds in
//! every course, `common::course` checks at each step.

use std::sync::atomic::Ordering;

use wsjt_rust_radiocontroller::SetTxPower;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{OperatingMode, SettingChange};
use wsjt_rust_shacklog::{LoTWUploadCause, LoTWUploadFailure};
use wsjt_rust_ui::{ShackAct, ShackValue, ShackValueName};

use crate::common::course::{Course, Other, OTHER_HZ};
use crate::common::program::{
    station_locations, taken, RadioSetup, Start, CALLSIGN, OTHER, STEP_MS, TQSL_FAILS,
};
use crate::common::TestFolder;

const DIAL_40M_FT4: f64 = 7_047_500.0;

/// The operator gives the band this output power.
#[track_caller]
fn sets_power(course: &Course, band: &str, power_pct: i64) {
    let set = SetTxPower {
        band: band.into(),
        power_pct,
    };
    let answer = course.program.shack_act(ShackAct::SetTxPower(set));
    assert!(taken(&answer), "the output power of {band}: {answer:?}");
}

/// The radio is on 40 m FT4 with this output power.
#[track_caller]
fn on_40m_ft4_with(course: &Course, power: f64) {
    course.run_until("the output power at the radio", 5 * STEP_MS, |p| {
        p.cat.get(|c| c.output_power) == power
    });
    assert_eq!(course.program.cat.get(|c| c.dial_hz), DIAL_40M_FT4);
    assert_eq!(course.program.dial_shown(A), Some(DIAL_40M_FT4));
}

// Proves: TC-000-018
#[test]
fn another_band_and_mode_move_the_radio_empty_band_activity_and_set_the_bands_power() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft8);
    sets_power(&course, "20m", 80);
    sets_power(&course, "40m", 40);
    course.run_until("the output power of 20 m", 5 * STEP_MS, |p| {
        p.cat.get(|c| c.output_power) == 0.8
    });
    course.hears_ranked(&Other::new("W9XYZ", "EN37", OTHER_HZ));
    assert_eq!(course.program.band_activity(A), ["CQ W9XYZ EN37"]);

    course.selects(OperatingMode::Ft4, "40m");
    on_40m_ft4_with(&course, 0.4);
    assert!(course.program.band_activity(A).is_empty());
    assert_eq!(course.program.halt_cause(A), None);

    course.hears_ranked(&Other::new("N5KO", "EM12", OTHER_HZ));
    assert_eq!(course.program.band_activity(A), ["CQ N5KO EM12"]);
    course.double_clicks("CQ N5KO EM12");
    course.sends("N5KO K1ABC FN42");
    let keying = course.program.cat.keyings().pop().expect("keyed");
    assert_eq!(keying.dial_hz, DIAL_40M_FT4);
    course.halts_qso();
    assert_eq!(course.program.halt_cause(A), None);
    course.ends();
}

// Proves: TC-000-018
#[test]
fn a_setting_the_band_the_mode_and_the_log_outlast_a_closing_on_the_air_and_auto_does_not() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    sets_power(&course, "40m", 40);
    course.selects(OperatingMode::Ft4, "40m");
    // Only a comment retained is there at the next start.
    let changes = vec![
        SettingChange::RetainQsoComment(true),
        SettingChange::QsoComment(Some("tnx".into())),
        station_locations(&[(CALLSIGN, "Home")]),
    ];
    let answer = course.program.save(changes);
    assert!(taken(&answer), "the settings: {answer:?}");

    course.sets_auto(true);
    course.hears("CQ W9XYZ EN37");
    course.sends("W9XYZ K1ABC FN42");
    course.hears("K1ABC W9XYZ -10");
    let report = course.report_for("CQ W9XYZ EN37");
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    course.hears("K1ABC W9XYZ RR73");
    course.logs(OTHER);
    course.sends("W9XYZ K1ABC 73");
    course.hears("CQ N5KO EM12");
    course.begins("N5KO K1ABC FN42");
    course.run(1000);
    let log = course.records();
    course.program.tqsl.fails.store(true, Ordering::SeqCst);
    course.program.tqsl.ends.store(true, Ordering::SeqCst);
    course.closes();

    let again = course.program.started_again(&start);
    assert_eq!(again.operating_mode(A), Some(OperatingMode::Ft4));
    assert_eq!(again.band_of(A).as_deref(), Some("40m"));
    assert_eq!(
        again.shack_value(ShackValueName::QsoComment),
        Some(ShackValue::QsoComment(Some("tnx".into())))
    );
    let failure = LoTWUploadFailure {
        callsign: CALLSIGN.into(),
        cause: LoTWUploadCause::TqslFailed {
            exit_code: TQSL_FAILS,
        },
        not_sent: 1,
    };
    assert_eq!(
        again.shack_value(ShackValueName::LotwUploadFailures),
        Some(ShackValue::LotwUploadFailures(vec![failure]))
    );
    assert!(!again.auto_on(A), "Auto is off");

    let course = Course::of(again, OperatingMode::Ft4);
    assert_eq!(course.records(), log);
    on_40m_ft4_with(&course, 0.4);
    // With Auto on he would be called.
    course.hears("CQ N5KO EM12");
    course.ends();
}
