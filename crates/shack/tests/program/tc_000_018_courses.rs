//! TC-000-018 'The bands offered, a selection taking effect, and a setting kept over the next start':
//! its courses, on the assembled program with TestFakes at the OutsideThings and the test's clock.
//! What holds in every course, `common::course` checks at each step.

use std::sync::atomic::Ordering;

use wsjt_rust_radiocontroller::{BandRefusal, ChooseBand};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{
    Activity, BandPower, CreateEntry, OperatingMode, ResetFrequencies, SaveShack, SettingChange,
    SettingsCollection, UpdateEntry, WorkingFrequency,
};
use wsjt_rust_shacklog::{LoTWUploadCause, LoTWUploadFailure};
use wsjt_rust_ui::{
    ShackAct, ShackValue, ShackValueName, StationAct, StationValue, StationValueName,
};

use crate::common::course::{Course, Other, OTHER_HZ};
use crate::common::program::{
    kept_settings, period_ms, station_locations, taken, RadioSetup, Start, TestProgram, CALLSIGN,
    OTHER, PERIOD_MS, STEP_MS, TQSL_FAILS,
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
    course.logs(OTHER);
    course.hears("K1ABC W9XYZ RR73");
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

/// The band list holds exactly these entries, each a band with its dial frequency in Hz, the lowest
/// first, and the one at `selected` is the station's.
#[track_caller]
fn offers(course: &Course, when: &str, expected: &[(&str, i64)], selected: Option<i64>) {
    course.run(10 * STEP_MS);
    let given = course
        .program
        .station_value(A, StationValueName::BandOffers);
    let Some(StationValue::BandOffers(mut given)) = given else {
        panic!("{when}: no band list: {given:?}");
    };
    given.sort_by_key(|offer| offer.dial_frequency_hz);
    let entries: Vec<(&str, i64)> = given
        .iter()
        .map(|offer| (offer.band.as_str(), offer.dial_frequency_hz))
        .collect();
    assert_eq!(entries, expected, "the band list {when}");
    let desired = given.iter().filter(|offer| offer.desired);
    let desired: Vec<i64> = desired.map(|offer| offer.dial_frequency_hz).collect();
    let selected: Vec<i64> = selected.into_iter().collect();
    assert_eq!(desired, selected, "the entry selected {when}");
}

/// The station is on this band, with the radio and the page at this dial frequency.
#[track_caller]
fn stands_on(course: &Course, when: &str, band: &str, dial_hz: f64) {
    let program = &course.program;
    assert_eq!(program.band_of(A).as_deref(), Some(band), "the band {when}");
    let at_the_radio = program.cat.get(|c| c.dial_hz);
    assert_eq!(at_the_radio, dial_hz, "the radio's dial {when}");
    assert_eq!(
        program.dial_shown(A),
        Some(dial_hz),
        "the dial shown {when}"
    );
}

/// The operator chooses this entry of the band list, and the radio goes there.
#[track_caller]
fn chooses_entry(course: &Course, band: &str, dial_hz: i64) {
    let choose = ChooseBand {
        band: Some(band.into()),
        dial_frequency_hz: Some(dial_hz),
    };
    let answer = course
        .program
        .station_act(A, StationAct::ChooseBand(choose));
    assert!(taken(&answer), "{band} at {dial_hz} Hz: {answer:?}");
    reaches_the_radio(course, dial_hz);
}

/// The clock goes on until the radio and the page have this dial frequency.
#[track_caller]
fn reaches_the_radio(course: &Course, dial_hz: i64) {
    course.run_until("the frequency chosen at the radio", PERIOD_MS, |p| {
        p.cat.get(|c| c.dial_hz) == dial_hz as f64 && p.dial_shown(A) == Some(dial_hz as f64)
    });
}

/// The operator types this dial frequency, which names no band, and the page shows what became of it:
/// the reason of a refusal, or none.
#[track_caller]
fn types_frequency(course: &Course, dial_hz: i64, refusal: Option<BandRefusal>) {
    let choose = ChooseBand {
        band: None,
        dial_frequency_hz: Some(dial_hz),
    };
    let answer = course
        .program
        .station_act(A, StationAct::ChooseBand(choose));
    assert!(taken(&answer), "{dial_hz} Hz: {answer:?}");
    let what = format!("{refusal:?} for {dial_hz} Hz on the page");
    course.run_until(&what, 5 * STEP_MS, |p| {
        p.station_value(A, StationValueName::BandRefusal)
            == Some(StationValue::BandRefusal(refusal))
    });
}

/// The operator types any frequency of an amateur band, and the station hears and calls there, on the
/// band and with the output power that belong to it: else he calls on a frequency he did not choose or
/// with the power of another band. One that would take the station outside the band, that his radio
/// cannot transmit on, or that comes in the middle of a QSO is refused with its reason and moves
/// nothing: else he transmits where he must not, or leaves his partner.
// Proves: TC-000-018
#[test]
fn a_frequency_typed_takes_the_station_to_its_band_and_power_and_one_refused_moves_nothing() {
    const DIAL_20M: f64 = 14_080_000.0;
    const DIAL_40M: f64 = 7_056_000.0;
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft8);
    course.sets_power("20m", 80);
    course.sets_power("40m", 40);

    // No working frequency of FT8.
    types_frequency(&course, 14_080_000, None);
    reaches_the_radio(&course, 14_080_000);
    stands_on(&course, "at the frequency typed", "20m", DIAL_20M);

    // The reasons take turns, so that each is seen to be given anew.
    for (dial_hz, refusal) in [
        (14_349_000, BandRefusal::OutsideBand),
        // 15 m, on which this radio cannot transmit.
        (21_080_000, BandRefusal::OutsideRadio),
        (13_500_000, BandRefusal::OutsideBand),
    ] {
        types_frequency(&course, dial_hz, Some(refusal));
        course.run(PERIOD_MS);
        let when = format!("after {dial_hz} Hz was refused");
        stands_on(&course, &when, "20m", DIAL_20M);
    }

    course.hears_ranked(&Other::new("W9XYZ", "EN37", OTHER_HZ));
    course.double_clicks("CQ W9XYZ EN37");
    course.sends("W9XYZ K1ABC FN42");
    let keying = course.program.cat.keyings().pop().expect("keyed");
    assert_eq!(keying.dial_hz, DIAL_20M, "he calls where he typed");

    // The station receives in its QSO: the frequency would be taken but for the QSO.
    types_frequency(&course, 7_056_000, Some(BandRefusal::QsoActive));
    course.hears("K1ABC W9XYZ -10");
    let report = course.report_for("CQ W9XYZ EN37");
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    stands_on(&course, "in the QSO", "20m", DIAL_20M);
    let keying = course.program.cat.keyings().pop().expect("keyed");
    assert_eq!(keying.dial_hz, DIAL_20M, "the QSO goes on where it was");
    course.halts_qso();
    // The slice twin is told of the halt within a step.
    course.run(STEP_MS);

    types_frequency(&course, 7_056_000, None);
    reaches_the_radio(&course, 7_056_000);
    stands_on(&course, "at the frequency of 40 m typed", "40m", DIAL_40M);
    course.hears_ranked(&Other::new("N5KO", "EM12", OTHER_HZ));
    course.double_clicks("CQ N5KO EM12");
    course.begins("N5KO K1ABC FN42");
    let on_air = course.program.cat.get(|c| (c.dial_hz, c.output_power));
    assert_eq!(on_air, (DIAL_40M, 0.4), "on the air with the power of 40 m");
    course.transmission_ends();
    course.halts_qso();
    course.ends();
}

/// The operator becomes a Hound, or leaves it with `Activity::None`.
#[track_caller]
fn sets_activity(course: &Course, activity: Activity) {
    let answer = course.program.set_special_activity(A, activity, None);
    assert!(taken(&answer), "{activity:?}: {answer:?}");
    course.run_until("the activity in force", 10 * STEP_MS, |p| {
        p.activity_in_force(A) == Some(activity)
    });
}

/// The operator gives this act on the Settings page, against the revision it shows.
#[track_caller]
fn edits_frequencies(course: &Course, act: impl FnOnce(Option<i64>) -> ShackAct) {
    let answer = course.program.shack_act(act(course.program.revision()));
    assert!(taken(&answer), "the working frequencies: {answer:?}");
}

/// The band list offers each band the radio can transmit on once, at its usual frequency, and beside
/// it only what the operator added and, for a Hound, the DXpedition frequencies, also after the next
/// start: else he calls where nobody listens, disturbs a DXpedition or misses the Fox. The list alone
/// never moves his radio.
// Proves: TC-000-018
#[test]
fn the_band_list_has_each_band_once_and_more_only_for_a_hound_or_by_the_operators_own() {
    const FT8: [(&str, i64); 3] = [("80m", 3_573_000), ("40m", 7_074_000), ("20m", 14_074_000)];
    const FT4: [(&str, i64); 3] = [("80m", 3_575_000), ("40m", 7_047_500), ("20m", 14_080_000)];
    const FT8_HOUND: [(&str, i64); 6] = [
        ("80m", 3_567_000),
        ("80m", 3_573_000),
        ("40m", 7_056_000),
        ("40m", 7_074_000),
        ("20m", 14_074_000),
        ("20m", 14_090_000),
    ];
    const FT8_ADDED: [(&str, i64); 4] = [
        ("80m", 3_573_000),
        ("40m", 7_074_000),
        ("20m", 14_074_000),
        ("20m", 14_076_000),
    ];
    const FT8_ALTERED: [(&str, i64); 4] = [
        ("80m", 3_573_000),
        ("40m", 7_076_000),
        ("20m", 14_074_000),
        ("20m", 14_076_000),
    ];
    let ft8 = |band: &str, dial_frequency_hz| WorkingFrequency {
        operating_mode: OperatingMode::Ft8,
        band: band.into(),
        dial_frequency_hz,
    };

    // The working frequencies as shipped, of which the radio can transmit on 80, 40 and 20 m.
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft8);
    edits_frequencies(&course, |expected_revision| {
        ShackAct::ResetFrequencies(ResetFrequencies { expected_revision })
    });
    offers(&course, "in FT8 as shipped", &FT8, Some(14_074_000));
    course.selects(OperatingMode::Ft4, "20m");
    offers(&course, "in FT4 as shipped", &FT4, Some(14_080_000));
    course.selects(OperatingMode::Ft8, "20m");
    offers(&course, "back in FT8", &FT8, Some(14_074_000));

    // A Hound who stays on the usual frequency, then one who goes to that of the DXpedition.
    sets_activity(&course, Activity::Hound);
    offers(&course, "of a Hound", &FT8_HOUND, Some(14_074_000));
    sets_activity(&course, Activity::None);
    course.run(PERIOD_MS);
    offers(&course, "after the Hound", &FT8, Some(14_074_000));
    stands_on(&course, "after the Hound", "20m", 14_074_000.0);
    sets_activity(&course, Activity::Hound);
    chooses_entry(&course, "20m", 14_090_000);
    offers(&course, "at the Fox", &FT8_HOUND, Some(14_090_000));
    sets_activity(&course, Activity::None);
    course.run(PERIOD_MS);
    offers(&course, "after the Hound at the Fox", &FT8, None);
    stands_on(&course, "after the Hound at the Fox", "20m", 14_090_000.0);
    chooses_entry(&course, "20m", 14_074_000);

    // The operator's own frequencies: one added, and the usual one of 40 m altered.
    edits_frequencies(&course, |expected_revision| {
        ShackAct::CreateEntry(Box::new(CreateEntry {
            collection: SettingsCollection::WorkingFrequencies,
            expected_revision,
            operating_strategy: None,
            wanted: None,
            frequency: Some(ft8("20m", 14_076_000)),
        }))
    });
    offers(&course, "with one added", &FT8_ADDED, Some(14_074_000));
    edits_frequencies(&course, |expected_revision| {
        ShackAct::UpdateEntry(Box::new(UpdateEntry {
            collection: SettingsCollection::WorkingFrequencies,
            expected_revision,
            key: "FT8 40m 7074000".into(),
            operating_strategy: None,
            frequency: Some(ft8("40m", 7_076_000)),
            station_record: None,
            contest_keys: None,
        }))
    });
    offers(&course, "with 40 m altered", &FT8_ALTERED, Some(14_074_000));
    chooses_entry(&course, "40m", 7_076_000);
    offers(&course, "on 40 m", &FT8_ALTERED, Some(7_076_000));
    // The altered one is the band's frequency also where the operator names none, as at a change of
    // the OperatingMode.
    course.selects(OperatingMode::Ft4, "40m");
    offers(&course, "in FT4 on 40 m", &FT4, Some(7_047_500));
    course.selects(OperatingMode::Ft8, "40m");
    offers(
        &course,
        "in FT8 on 40 m again",
        &FT8_ALTERED,
        Some(7_076_000),
    );
    stands_on(&course, "in FT8 on 40 m again", "40m", 7_076_000.0);

    // The settings kept hold the whole list, and the next start offers the same short one.
    let kept = course.program.settings_kept().working_frequencies;
    for (band, dial_hz) in [("40m", 7_056_000), ("20m", 14_090_000), ("2m", 144_174_000)] {
        let is_kept = kept.contains(&ft8(band, dial_hz));
        assert!(is_kept, "{band} at {dial_hz} Hz stays in the settings");
    }
    course.closes();
    let again = course.program.started_again(&start);
    let course = Course::of(again, OperatingMode::Ft8);
    offers(&course, "after a restart", &FT8_ALTERED, Some(7_076_000));
    stands_on(&course, "after a restart", "40m", 7_076_000.0);
    course.ends();
}
