//! TC-000-018 'A selection taking effect, and a setting kept over the next start': its courses, on
//! the assembled program with TestFakes at the OutsideThings and the test's clock. What holds in
//! every course, `common::course` checks at each step.

use std::sync::atomic::Ordering;

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{BandPower, OperatingMode, SaveShack, SettingChange};
use wsjt_rust_shacklog::{LoTWUploadCause, LoTWUploadFailure};
use wsjt_rust_ui::{ShackAct, ShackValue, ShackValueName};

use crate::common::course::{Course, Other, OTHER_HZ};
use crate::common::program::{
    kept_settings, period_ms, station_locations, taken, RadioSetup, Start, TestProgram, CALLSIGN,
    OTHER, STEP_MS, TQSL_FAILS,
};
use crate::common::TestFolder;

const DIAL_40M_FT4: f64 = 7_047_500.0;

/// The output powers the settings keep: only those the operator entered.
fn powers_kept(program: &TestProgram) -> Vec<(String, i64)> {
    let kept = program.settings_kept().kept_tx_powers.into_iter();
    kept.map(|p| (p.band, p.power_pct)).collect()
}

/// The radio is on 40 m FT4 with this output power.
#[track_caller]
fn on_40m_ft4_with(course: &Course, power: f64) {
    course.power_at_the_radio(power, 5 * STEP_MS);
    assert_eq!(course.program.cat.get(|c| c.dial_hz), DIAL_40M_FT4);
    assert_eq!(course.program.dial_shown(A), Some(DIAL_40M_FT4));
}

/// The operator goes to another band and OperatingMode, and the radio and the page follow. The radio
/// transmits at the output power the page shows, 100 percent where he entered none, whatever is
/// turned by hand at the radio: else it transmits at a power nobody chose.
// Proves: TC-000-018
#[test]
fn another_band_and_mode_move_the_radio_empty_band_activity_and_set_the_bands_power() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft8);
    course.sets_power("20m", 80);
    course.power_at_the_radio(0.8, 5 * STEP_MS);
    course.hears_ranked(&Other::new("W9XYZ", "EN37", OTHER_HZ));
    assert_eq!(course.program.band_activity(A), ["CQ W9XYZ EN37"]);

    course.selects(OperatingMode::Ft4, "40m");
    on_40m_ft4_with(&course, 1.0);
    assert_eq!(
        course.program.tx_power("40m"),
        Some(100),
        "the page shows 100 percent for a band without an entered output power"
    );
    assert!(course.program.band_activity(A).is_empty());
    assert_eq!(course.program.halt_cause(A), None);

    // Turned down by hand at the radio. It is read once in a period.
    course.program.cat.set(|c| c.output_power = 0.3);
    course.power_at_the_radio(1.0, 2 * period_ms(OperatingMode::Ft4));
    assert_eq!(course.program.tx_power("40m"), Some(100));
    assert_eq!(
        powers_kept(&course.program),
        [("20m".to_owned(), 80)],
        "the 100 percent of a band without an entry is not kept as if entered"
    );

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

/// What the operator set is there again at the next start, the output power he entered and a setting
/// he changed right after it among it, and nothing is sent by itself: else his entry is refused or
/// lost, or he transmits with settings he did not choose.
// Proves: TC-000-018
#[test]
fn a_setting_the_band_the_mode_and_the_log_outlast_a_closing_on_the_air_and_auto_does_not() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    // The start's own saves are kept by now: only the output power's keeping comes after this.
    let shown_before = course.program.revision();
    assert!(shown_before.is_some(), "the revision shown");
    course.sets_power("40m", 40);
    let power = BandPower {
        band: "40m".into(),
        power_pct: 40,
    };
    course.program.run_until("the output power kept", |p| {
        kept_settings(&p.data_directory).is_some_and(|k| k.kept_tx_powers.contains(&power))
    });
    // Only a comment retained is there at the next start. Given once: `TestProgram::save` would
    // try again after a revisionConflict.
    let save = SaveShack {
        expected_revision: shown_before,
        changes: vec![
            SettingChange::RetainQsoComment(true),
            SettingChange::QsoComment(Some("tnx".into())),
            station_locations(&[(CALLSIGN, "Home")]),
        ],
    };
    let answer = course.program.shack_act(ShackAct::SaveShack(save));
    assert!(
        taken(&answer),
        "settings changed right after an output power are taken at the first try: {answer:?}"
    );
    course.selects(OperatingMode::Ft4, "40m");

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
    assert_eq!(course.program.tx_power("20m"), Some(100));
    assert_eq!(
        powers_kept(&course.program),
        [("40m".to_owned(), 40)],
        "the 100 percent of a band without an entry is not kept as if entered"
    );
    // With Auto on he would be called.
    course.hears("CQ N5KO EM12");
    course.ends();
}
