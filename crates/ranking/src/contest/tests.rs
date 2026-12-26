use super::*;
use crate::qso::Activity;
use crate::settings::{
    AutoKeys, CQDirectiveList, DXCCEntityList, LeaveMode, RankingKeys, USStateFilter,
};

pub(crate) fn contest(
    duplicate: DuplicateQSORule,
    points: PointsRule,
    multiplier: MultiplierRule,
) -> Contest {
    Contest {
        id: "TEST".to_string(),
        adif_contest_id: Some("ADIF-TEST".to_string()),
        name: "Test".to_string(),
        contest_special_activity: Activity::None,
        cq_words: Vec::new(),
        bands: vec!["6m".to_string(), "2m".to_string()],
        duplicate_qso_rule: duplicate,
        points_rule: points,
        multiplier_rule: multiplier,
        counted_modes: CountedModes::Ft8Ft4,
        automation_text: String::new(),
        notes: Vec::new(),
        ranking_keys: RankingKeys {
            bands: None,
            skip_worked: None,
            worked_before_thing: Vec::new(),
            worked_before_scope: None,
            worked_before_basis: None,
            region: None,
            region_continents: Vec::new(),
            minimum_snr_db: None,
            worked_since: None,
            treat73_as_cq: None,
            dxcc_entities: DXCCEntityList {
                included: Vec::new(),
                excluded: Vec::new(),
            },
            states: USStateFilter {
                included: Vec::new(),
                excluded: Vec::new(),
            },
            cq_directives: CQDirectiveList {
                included: Vec::new(),
                excluded: Vec::new(),
            },
            order: Vec::new(),
            calling_stations_first: true,
        },
        auto_keys: AutoKeys {
            leave_mode: LeaveMode::Contest,
            leave_calls: None,
            leave_calls_heard: None,
            gone_minutes: None,
            tx_changes: Some(3),
            move_every_heard: 0,
            move_every_not_heard: 1,
            move_every_no_reports: 2,
            cq_when_idle: false,
            cq_wait_periods: 2,
            retry_minutes: 10,
            cq_quiet_periods: 8,
            cq_calls: 6,
            leave_for_calling_stations: true,
        },
        operator_alert_sound: None,
        highlights: Vec::new(),
    }
}

fn record(call: &str, time: &str, band: &str, grid: Option<&str>) -> ShackLogRecord {
    ShackLogRecord {
        call: call.to_string(),
        gridsquare: grid.map(str::to_string),
        mode: "FT8".to_string(),
        submode: None,
        rst_sent: None,
        rst_rcvd: None,
        qso_date: "20261214".to_string(),
        time_on: time.to_string(),
        qso_date_off: None,
        time_off: None,
        band: Some(band.to_string()),
        freq: None,
        station_callsign: None,
        my_gridsquare: None,
        tx_pwr: None,
        comment: None,
        name: None,
        operator: None,
        prop_mode: None,
        sat_name: None,
        sat_mode: None,
        freq_rx: None,
        stx: None,
        stx_string: None,
        srx: None,
        contest_id: Some("adif-test".to_string()),
        srx_string: None,
        class: None,
        arrl_sect: None,
        state: None,
        lotw_qsl_sent: "N".to_string(),
        lotw_qslsdate: None,
        lotw_qsl_rcvd: None,
        lotw_qslrdate: None,
        qsl_rcvd: None,
        qslrdate: None,
        qsl_rcvd_via: None,
        eqsl_qsl_rcvd: None,
        eqsl_qslrdate: None,
        app_wsjtrust_contact_id: "id".to_string(),
    }
}

const SELECTED: Option<&str> = Some("2026-12-14T12:00:00Z");

#[test]
fn records_since_the_selection_on_the_contest_bands_are_counted_once() {
    let c = contest(
        DuplicateQSORule::PerBand,
        PointsRule::OnePerCallsign,
        MultiplierRule::GridPerBand,
    );
    let records = [
        record("K1ABC", "115959", "6m", Some("FN42")),
        record("K1ABC", "120000", "6m", Some("FN42")),
        record("K1ABC", "120100", "6m", Some("FN42")),
        record("K1ABC", "120200", "2m", Some("FN42")),
        record("W9XYZ", "120300", "20m", Some("EN37")),
        record("W9XYZ", "120400", "6m", None),
    ];
    let count = Count::new(&records, &c, SELECTED, "JN47");
    assert_eq!(count.tally.qsos, 3);
    assert_eq!(count.tally.multipliers, 2);
    assert_eq!(count.tally.points, 3);
    assert_eq!(count.tally.score, 6);
    assert!(count.duplicate("K1ABC", "6m", ModeClass::Digital, Some("FN42")));
    assert!(!count.duplicate("K1ABC", "70cm", ModeClass::Digital, Some("FN42")));
    assert!(!count.new_multiplier(Some("FN42"), "6m"));
    assert!(count.new_multiplier(Some("FN43"), "6m"));
    assert!(!count.new_multiplier(None, "6m"));
}

#[test]
fn without_a_selection_moment_nothing_is_counted() {
    let c = contest(
        DuplicateQSORule::PerBand,
        PointsRule::OnePerCallsign,
        MultiplierRule::NoMultiplier,
    );
    let records = [record("K1ABC", "120000", "6m", Some("FN42"))];
    assert_eq!(Count::new(&records, &c, None, "JN47").tally.qsos, 0);
    let count = Count::new(&records, &c, SELECTED, "JN47");
    assert_eq!(count.tally.score, count.tally.points);
}

#[test]
fn per_band_grid_takes_a_gridless_record_as_every_grid() {
    let c = contest(
        DuplicateQSORule::PerBandGrid,
        PointsRule::OnePerCallsign,
        MultiplierRule::NoMultiplier,
    );
    let records = [
        record("K1ABC", "120000", "6m", Some("FN42")),
        record("K1ABC", "120100", "6m", Some("FN43")),
        record("K1ABC", "120200", "6m", None),
        record("W9XYZ", "120300", "6m", None),
        record("W9XYZ", "120400", "6m", Some("EN37")),
    ];
    let count = Count::new(&records, &c, SELECTED, "JN47");
    assert_eq!(count.tally.qsos, 3);
    assert!(count.duplicate("K1ABC", "6m", ModeClass::Digital, None));
    assert!(!count.duplicate("K1ABC", "6m", ModeClass::Digital, Some("FN44")));
    assert!(count.duplicate("W9XYZ", "6m", ModeClass::Digital, Some("EN38")));
}

#[test]
fn the_points_rules() {
    let rule = |p| contest(DuplicateQSORule::PerBand, p, MultiplierRule::NoMultiplier);
    let points = |p, mine: &str, theirs: Option<&str>, band: &str, class| {
        Count::new(&[], &rule(p), SELECTED, mine).points(mine, theirs, band, class)
    };
    assert_eq!(
        points(
            PointsRule::Kilometres,
            "JN47",
            Some("JN47"),
            "2m",
            ModeClass::Digital
        ),
        Some(50)
    );
    assert_eq!(
        points(
            PointsRule::Kilometres,
            "JN47",
            Some("JN48"),
            "2m",
            ModeClass::Digital
        ),
        Some(112)
    );
    assert_eq!(
        points(
            PointsRule::Kilometres,
            "JN47",
            None,
            "2m",
            ModeClass::Digital
        ),
        None
    );
    assert_eq!(
        points(
            PointsRule::OnePlusPer500KmUp,
            "JN47",
            Some("JN47"),
            "2m",
            ModeClass::Digital
        ),
        Some(1)
    );
    assert_eq!(
        points(
            PointsRule::OnePlusPer500KmUp,
            "JN47",
            Some("JN48"),
            "2m",
            ModeClass::Digital
        ),
        Some(2)
    );
    assert_eq!(
        points(
            PointsRule::OnePlusPer3000Km,
            "JN47",
            Some("JN48"),
            "2m",
            ModeClass::Digital
        ),
        Some(1)
    );
    assert_eq!(
        points(
            PointsRule::FieldDayPoints,
            "JN47",
            None,
            "20m",
            ModeClass::Phone
        ),
        Some(1)
    );
    assert_eq!(
        points(
            PointsRule::FieldDayPoints,
            "JN47",
            None,
            "20m",
            ModeClass::Digital
        ),
        Some(2)
    );
    assert_eq!(
        points(
            PointsRule::VhfJanuary,
            "JN47",
            None,
            "70cm",
            ModeClass::Digital
        ),
        Some(2)
    );
    assert_eq!(
        points(
            PointsRule::VhfJanuary,
            "JN47",
            None,
            "13cm",
            ModeClass::Digital
        ),
        Some(8)
    );
    assert_eq!(
        points(
            PointsRule::VhfJuneSeptember,
            "JN47",
            None,
            "23cm",
            ModeClass::Digital
        ),
        Some(3)
    );
}

#[test]
fn the_classes_of_modes() {
    assert_eq!(mode_class("CW"), ModeClass::Cw);
    assert_eq!(mode_class("SSB"), ModeClass::Phone);
    assert_eq!(mode_class("MFSK"), ModeClass::Digital);
}
