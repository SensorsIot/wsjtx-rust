//! TC-063-005 'The tally of the selected contest', verifying CL-063-09.
//!
//! The tally is seen in RankedList::tally of a period evaluated under the contest.
//!
//! Base run: the test contest (bands 20m and 40m) selected at 11:00:00, duplicates per band,
//! onePlusPer3000Km, a Multiplier per field and band, FT8 and FT4 counted; the shack log is
//! ready and holds the records of `records()`, the last (UA9ABC) logged since the selection.
//! The ExpectedValues of the points come from the reference distances of `common`.

mod common;

use common::*;
use wstx_ranking::settings::{CountedModes, DuplicateQSORule, MultiplierRule, PointsRule};
use wstx_ranking::shack_log::ShackLogRecord;
use wstx_ranking::ContestTally;

fn c(call: &str, band: &str, grid: &str, time_on: &str) -> ShackLogRecord {
    rec(call, Some(band), T0_DATE, time_on)
        .grid(grid)
        .in_contest()
}

/// The last record, UA9ABC since the selection, is the one contestRecord varies.
fn records_with(last: ShackLogRecord) -> Vec<ShackLogRecord> {
    vec![
        c("JA1XYZ", "20m", "PM95", "111000"),
        c("DL1ABC", "20m", "JO51", "112000"),
        c("JA1XYZ", "40m", "PM95", "113000"),
        c("JA1XYZ", "20m", "PM95", "114000").ft4(),
        c("DL1ABC", "20m", "JO52", "115000"),
        c("DK2XY", "20m", "JO52", "115500"),
        c("W1AW", "20m", "FN31", "120500").mode("RTTY", None),
        c("VE3ABC", "20m", "FN03", "121000").mode("SSB", None),
        c("K2ABC", "20m", "EM12", "121500").mode("PSK", Some("PSK31")),
        last,
    ]
}

fn ua9() -> ShackLogRecord {
    c("UA9ABC", "20m", "MO05", "122000")
}

fn records() -> Vec<ShackLogRecord> {
    records_with(ua9())
}

/// The tally of the RankedList of one period under the contest.
fn tally(
    contest: wstx_ranking::settings::Contest,
    records: Vec<ShackLogRecord>,
    log_ready: bool,
) -> Option<ContestTally> {
    let mut bench = Bench::start(Setup {
        contest: Some(contest),
        records,
        log_ready,
        ..Setup::default()
    });
    bench.period(vec![cq("PY1ABC", Some("GG66"))]).tally
}

fn base_contest() -> wstx_ranking::settings::Contest {
    contest(&["20m", "40m"])
}

fn km_to(grid: &str) -> f64 {
    km_raw(grid_centre(SHACK_GRID), grid_centre(grid))
}

fn points(rule: PointsRule, grid: &str) -> u64 {
    let km = km_to(grid);
    match rule {
        PointsRule::OnePlusPer3000Km => 1 + (km / 3000.0).floor() as u64,
        PointsRule::OnePlusPer500KmUp => 1 + (km / 500.0).ceil().max(1.0) as u64,
        PointsRule::Kilometres => {
            if grid[..4] == SHACK_GRID[..4] {
                50
            } else {
                let degrees = angle_rad(grid_centre(SHACK_GRID), grid_centre(grid)).to_degrees();
                1 + (degrees * 111.2).floor() as u64
            }
        }
        PointsRule::FieldDayPoints => 2,
        PointsRule::OnePerCallsign => 1,
        PointsRule::VhfJanuary | PointsRule::VhfJuneSeptember => unreachable!("by band"),
    }
}

fn sum(rule: PointsRule, grids: &[&str]) -> u64 {
    grids.iter().map(|g| points(rule, g)).sum()
}

fn expect(qsos: u32, multipliers: u32, points: u64) -> Option<ContestTally> {
    Some(ContestTally {
        qsos,
        multipliers,
        points,
        score: points * multipliers as u64,
    })
}

/// The grids of the records counted in the base run: R1, R2, R3, DK2XY and UA9ABC.
const BASE_COUNTED: [&str; 5] = ["PM95", "JO51", "PM95", "JO52", "MO05"];

// Proves: TC-063-005-P
#[test]
fn tally_counts_the_records_logged_under_the_contest_since_its_selection() {
    // Fields per band: PM 20m, JO 20m, PM 40m, MO 20m.
    let points = sum(PointsRule::OnePlusPer3000Km, &BASE_COUNTED);
    assert_eq!(tally(base_contest(), records(), true), expect(5, 4, points));
}

// Factor: contestDuplicateRule=perBandClassMode
// Proves: TC-063-005-P
#[test]
fn per_band_class_mode_takes_ft8_and_ft4_as_one_class() {
    let mut contest = base_contest();
    contest.duplicate_qso_rule = DuplicateQSORule::PerBandClassMode;
    let points = sum(PointsRule::OnePlusPer3000Km, &BASE_COUNTED);
    assert_eq!(tally(contest, records(), true), expect(5, 4, points));
}

// Factor: contestDuplicateRule=perCallsign
// Proves: TC-063-005-P
#[test]
fn per_callsign_counts_each_station_once_on_any_band() {
    let mut contest = base_contest();
    contest.duplicate_qso_rule = DuplicateQSORule::PerCallsign;
    let points = sum(
        PointsRule::OnePlusPer3000Km,
        &["PM95", "JO51", "JO52", "MO05"],
    );
    assert_eq!(tally(contest, records(), true), expect(4, 3, points));
}

// Factor: contestDuplicateRule=perBandGrid
// Proves: TC-063-005-P
#[test]
fn per_band_grid_counts_a_station_again_from_another_grid() {
    let mut contest = base_contest();
    contest.duplicate_qso_rule = DuplicateQSORule::PerBandGrid;
    let points = sum(
        PointsRule::OnePlusPer3000Km,
        &["PM95", "JO51", "PM95", "JO52", "JO52", "MO05"],
    );
    assert_eq!(tally(contest, records(), true), expect(6, 4, points));
}

// Factor: contestDuplicateRule=perBandGrid, records with and without grid locator
// Proves: TC-063-005-E
#[test]
fn per_band_grid_with_records_without_grid_and_six_character_grids() {
    let mut contest = base_contest();
    contest.duplicate_qso_rule = DuplicateQSORule::PerBandGrid;
    contest.multiplier_rule = MultiplierRule::NoMultiplier;
    contest.points_rule = PointsRule::OnePerCallsign;
    let gridless = |t: &str| rec("K1ABC", Some("20m"), T0_DATE, t).in_contest();
    let rows: Vec<(&str, Vec<ShackLogRecord>, u32)> = vec![
        (
            "no grid after a counted one",
            vec![c("K1ABC", "20m", "FN42", "111000"), gridless("112000")],
            1,
        ),
        (
            "a grid after one without",
            vec![gridless("111000"), c("K1ABC", "20m", "FN43", "112000")],
            1,
        ),
        (
            "two grids",
            vec![
                c("K1ABC", "20m", "FN42", "111000"),
                c("K1ABC", "20m", "FN43", "112000"),
            ],
            2,
        ),
        (
            "the first four characters",
            vec![
                c("K1ABC", "20m", "FN42aa", "111000"),
                c("K1ABC", "20m", "FN42bb", "112000"),
            ],
            1,
        ),
    ];
    for (name, records, qsos) in rows {
        let t = tally(contest.clone(), records, true).expect("a count");
        assert_eq!(t.qsos, qsos, "{name}");
    }
}

// Factor: contestPointsRule=onePlusPer500KmUp
// Proves: TC-063-005-P
#[test]
fn one_plus_per_500_km_begun() {
    let mut contest = base_contest();
    contest.points_rule = PointsRule::OnePlusPer500KmUp;
    assert_eq!(
        tally(contest, records(), true),
        expect(5, 4, sum(PointsRule::OnePlusPer500KmUp, &BASE_COUNTED))
    );
}

// Factor: contestPointsRule=fieldDayPoints
// Proves: TC-063-005-P
#[test]
fn field_day_points_are_two_in_digital() {
    let mut contest = base_contest();
    contest.points_rule = PointsRule::FieldDayPoints;
    assert_eq!(tally(contest, records(), true), expect(5, 4, 10));
}

fn vhf_records() -> Vec<ShackLogRecord> {
    vec![
        c("F1ABC", "2m", "JN18", "111000"),
        c("DL1ABC", "2m", "JO51", "112000"),
        c("F1ABC", "70cm", "JN18", "113000"),
        c("I1ABC", "23cm", "JN61", "114000"),
    ]
}

// Factor: contestPointsRule=vhfJanuary
// Proves: TC-063-005-P
#[test]
fn vhf_january_points_by_band() {
    let mut contest = contest(&["2m", "70cm", "23cm"]);
    contest.points_rule = PointsRule::VhfJanuary;
    // 2m 1, 2m 1, 70cm 2, 23cm 4; fields JN 2m, JO 2m, JN 70cm, JN 23cm.
    assert_eq!(tally(contest, vhf_records(), true), expect(4, 4, 8));
}

// Factor: contestPointsRule=vhfJuneSeptember
// Proves: TC-063-005-P
#[test]
fn vhf_june_september_points_by_band() {
    let mut contest = contest(&["2m", "70cm", "23cm"]);
    contest.points_rule = PointsRule::VhfJuneSeptember;
    // 2m 1, 2m 1, 70cm 2, 23cm 3.
    assert_eq!(tally(contest, vhf_records(), true), expect(4, 4, 7));
}

// Factor: contestPointsRule=vhfJanuary or vhfJuneSeptember, a band of a lower frequency than 6m
// Proves: TC-063-005-E
#[test]
fn vhf_rules_give_one_point_below_6m() {
    for rule in [PointsRule::VhfJanuary, PointsRule::VhfJuneSeptember] {
        for band in ["10m", "160m"] {
            let mut contest = contest(&[band]);
            contest.points_rule = rule;
            let t =
                tally(contest, vec![c("F1ABC", band, "JN18", "111000")], true).expect("a count");
            assert_eq!((t.qsos, t.points), (1, 1), "{rule:?} on {band}");
        }
    }
}

/// The tally of one QSO from `grid` under `rule`, the shack at `shack_grid`.
fn one_qso_points(rule: PointsRule, shack_grid: &str, grid: &str) -> u64 {
    let mut contest = base_contest();
    contest.points_rule = rule;
    let mut bench = Bench::start(Setup {
        grid_locator: shack_grid.into(),
        contest: Some(contest),
        records: vec![c("K1ABC", "20m", grid, "111000")],
        ..Setup::default()
    });
    let t = bench
        .period(vec![cq("PY1ABC", Some("GG66"))])
        .tally
        .expect("a count");
    t.points
}

// Factor: contestPointsRule=onePlusPer3000Km or onePlusPer500KmUp, a distance within half a
// kilometre of a step
// Proves: TC-063-005-E
#[test]
fn points_count_the_distance_not_rounded() {
    // By hand from the reference distances of `common`:
    // JN46 to HP53 is 2999.63 km: no full 3000 km, 1 point; rounded first (3000 km) it would be 2.
    // JN47 to IP68 is 2500.07 km: six 500 km begun, 1 + 6 = 7 points; rounded first (2500 km)
    // it would be 1 + 5 = 6.
    let rows = [
        (
            PointsRule::OnePlusPer3000Km,
            "JN46",
            "HP53",
            (2999.5, 3000.0),
            1u64,
        ),
        (
            PointsRule::OnePlusPer500KmUp,
            "JN47",
            "IP68",
            (2500.0, 2500.5),
            7u64,
        ),
    ];
    for (rule, shack, grid, (low, high), expected) in rows {
        let km = km_raw(grid_centre(shack), grid_centre(grid));
        assert!(low < km && km < high, "{shack} to {grid}: {km} km");
        assert_eq!(
            one_qso_points(rule, shack, grid),
            expected,
            "{rule:?} {grid}"
        );
    }
}

// Factor: contestPointsRule=kilometres
// Proves: TC-063-005-P
#[test]
fn kilometres_and_fifty_within_one_square() {
    let mut contest = base_contest();
    contest.points_rule = PointsRule::Kilometres;
    let mut records = records();
    records.push(c("HB9XYZ", "20m", SHACK_GRID, "122500"));
    let mut grids = BASE_COUNTED.to_vec();
    grids.push(SHACK_GRID);
    // Fields: PM 20m, JO 20m, PM 40m, MO 20m, JN 20m.
    assert_eq!(
        tally(contest, records, true),
        expect(6, 5, sum(PointsRule::Kilometres, &grids))
    );
}

// Factor: contestPointsRule=onePerCallsign
// Proves: TC-063-005-P
#[test]
fn one_point_per_qso() {
    let mut contest = base_contest();
    contest.points_rule = PointsRule::OnePerCallsign;
    assert_eq!(tally(contest, records(), true), expect(5, 4, 5));
}

// Factor: contestMultiplierRule=noMultiplier
// Proves: TC-063-005-P
#[test]
fn without_multiplier_the_score_is_the_points() {
    let mut contest = base_contest();
    contest.multiplier_rule = MultiplierRule::NoMultiplier;
    let points = sum(PointsRule::OnePlusPer3000Km, &BASE_COUNTED);
    assert_eq!(
        tally(contest, records(), true),
        Some(ContestTally {
            qsos: 5,
            multipliers: 0,
            points,
            score: points,
        })
    );
}

// Factor: contestMultiplierRule=gridPerBand
// Proves: TC-063-005-P
#[test]
fn grid_per_band_counts_four_characters() {
    let mut contest = base_contest();
    contest.multiplier_rule = MultiplierRule::GridPerBand;
    // PM95 20m, JO51 20m, PM95 40m, JO52 20m, MO05 20m.
    let points = sum(PointsRule::OnePlusPer3000Km, &BASE_COUNTED);
    assert_eq!(tally(contest, records(), true), expect(5, 5, points));
}

// Factor: contestCountedModes=digital
// Proves: TC-063-005-P
#[test]
fn digital_counts_every_mode_but_cw_and_phone() {
    let mut contest = base_contest();
    contest.counted_modes = CountedModes::Digital;
    let mut grids = BASE_COUNTED.to_vec();
    grids.extend(["FN31", "EM12"]);
    // Fields + FN 20m, EM 20m.
    assert_eq!(
        tally(contest, records(), true),
        expect(7, 6, sum(PointsRule::OnePlusPer3000Km, &grids))
    );
}

// Factor: contestCountedModes=digital, records whose submode is not under MFSK
// Proves: TC-063-005-E
#[test]
fn class_of_a_record_is_that_of_its_adif_mode() {
    // CW with the submode PCW is CW, DIGITALVOICE with FREEDV is phone: neither is counted.
    let mut contest = base_contest();
    contest.counted_modes = CountedModes::Digital;
    let mut records = records();
    records.push(c("W2ABC", "20m", "FN20", "122500").mode("CW", Some("PCW")));
    records.push(c("VE2ABC", "20m", "FN35", "123000").mode("DIGITALVOICE", Some("FREEDV")));
    let mut grids = BASE_COUNTED.to_vec();
    grids.extend(["FN31", "EM12"]);
    assert_eq!(
        tally(contest, records, true),
        expect(7, 6, sum(PointsRule::OnePlusPer3000Km, &grids))
    );

    // Under fieldDayPoints DIGITALVOICE with FREEDV gives the 1 point of phone.
    let mut contest = base_contest();
    contest.counted_modes = CountedModes::Any;
    contest.points_rule = PointsRule::FieldDayPoints;
    let records = vec![c("VE2ABC", "20m", "FN35", "111000").mode("DIGITALVOICE", Some("FREEDV"))];
    let t = tally(contest, records, true).expect("a count");
    assert_eq!((t.qsos, t.points), (1, 1));
}

// Factor: contestCountedModes=digitalNoRTTY
// Proves: TC-063-005-P
#[test]
fn digital_without_rtty() {
    let mut contest = base_contest();
    contest.counted_modes = CountedModes::DigitalNoRtty;
    let mut grids = BASE_COUNTED.to_vec();
    grids.push("EM12");
    assert_eq!(
        tally(contest, records(), true),
        expect(6, 5, sum(PointsRule::OnePlusPer3000Km, &grids))
    );
}

// Factor: contestCountedModes=any
// Proves: TC-063-005-P
#[test]
fn any_mode_counts() {
    let mut contest = base_contest();
    contest.counted_modes = CountedModes::Any;
    let mut grids = BASE_COUNTED.to_vec();
    grids.extend(["FN31", "FN03", "EM12"]);
    assert_eq!(
        tally(contest, records(), true),
        expect(8, 6, sum(PointsRule::OnePlusPer3000Km, &grids))
    );
}

/// The tally of the base run without UA9ABC's record counted.
fn without_ua9() -> Option<ContestTally> {
    expect(
        4,
        3,
        sum(
            PointsRule::OnePlusPer3000Km,
            &["PM95", "JO51", "PM95", "JO52"],
        ),
    )
}

// Factor: contestRecord=beforeSelection
// Proves: TC-063-005-N
#[test]
fn record_that_started_before_the_selection_is_not_counted() {
    let mut r = ua9();
    r.time_on = "105959".into();
    assert_eq!(tally(base_contest(), records_with(r), true), without_ua9());
}

// Factor: contestRecord=selection moment itself
// Proves: TC-063-005-E
#[test]
fn record_that_starts_at_the_selection_is_counted() {
    let mut r = ua9();
    r.time_on = "110000".into();
    let points = sum(PointsRule::OnePlusPer3000Km, &BASE_COUNTED);
    assert_eq!(
        tally(base_contest(), records_with(r), true),
        expect(5, 4, points)
    );
}

// Factor: contestRecord=sinceSelection and beforeSelection, a selection moment and record
// starts with minutes and seconds
// Proves: TC-063-005-E
#[test]
fn record_start_and_selection_moment_compare_to_the_second() {
    // Selected at 11:23:45; (time_on, counted).
    let rows = [("112344", false), ("112345", true), ("112346", true)];
    for (time_on, counted) in rows {
        let mut bench = Bench::start(Setup {
            contest: Some(base_contest()),
            contest_selected_at: "2026-12-14T11:23:45Z".into(),
            records: vec![c("UA9ABC", "20m", "MO05", time_on)],
            ..Setup::default()
        });
        let t = bench
            .period(vec![cq("PY1ABC", Some("GG66"))])
            .tally
            .expect("a count");
        assert_eq!(t.qsos, u32::from(counted), "{time_on}");
    }
}

// Factor: contestRecord=otherContest
// Proves: TC-063-005-N
#[test]
fn record_of_another_contest_id_is_not_counted() {
    assert_eq!(
        tally(
            base_contest(),
            records_with(ua9().contest_id("OTHER-TEST")),
            true
        ),
        without_ua9()
    );
}

// Factor: contestRecord=otherStation
// Proves: TC-063-005-P
#[test]
fn record_logged_by_another_station_of_the_shack_is_counted() {
    let mut r = ua9();
    r.station_callsign = Some("HB9XYZ".into());
    r.operator = Some("HB9XYZ".into());
    let points = sum(PointsRule::OnePlusPer3000Km, &BASE_COUNTED);
    assert_eq!(
        tally(base_contest(), records_with(r), true),
        expect(5, 4, points)
    );
}

// Factor: contestRecord=withoutBand
// Proves: TC-063-005-N
#[test]
fn record_without_band_is_not_counted() {
    let mut r = ua9();
    r.band = None;
    assert_eq!(tally(base_contest(), records_with(r), true), without_ua9());
}

// Factor: contestRecord=adifModeNotCounted
// Proves: TC-063-005-N
#[test]
fn record_of_a_mode_not_counted_is_not_counted() {
    assert_eq!(
        tally(base_contest(), records_with(ua9().mode("SSB", None)), true),
        without_ua9()
    );
}

// Factor: contestRecord=bandNotInContest
// Proves: TC-063-005-N
#[test]
fn record_on_a_band_not_of_the_contest_is_not_counted() {
    let mut r = ua9();
    r.band = Some("15m".into());
    assert_eq!(tally(base_contest(), records_with(r), true), without_ua9());
}

// Factor: contestRecord=withoutGrid
// Proves: TC-063-005-P
#[test]
fn record_without_grid_counts_without_multiplier_and_with_zero_points() {
    let mut r = ua9();
    r.gridsquare = None;
    assert_eq!(
        tally(base_contest(), records_with(r), true),
        expect(
            5,
            3,
            sum(
                PointsRule::OnePlusPer3000Km,
                &["PM95", "JO51", "PM95", "JO52"]
            )
        )
    );
}

// Factor: contestRecord=sameStartAsCounted
// Proves: TC-063-005-N
#[test]
fn record_of_the_same_start_after_a_counted_one_is_a_duplicate() {
    let r = c("JA1XYZ", "20m", "PM95", "111000");
    assert_eq!(tally(base_contest(), records_with(r), true), without_ua9());
}

// Factor: contestRecord=records listed out of the order of their start
// Proves: TC-063-005-E
#[test]
fn records_are_taken_in_the_order_of_their_start() {
    let mut contest = base_contest();
    contest.multiplier_rule = MultiplierRule::NoMultiplier;
    // The later QSO stands first in the shack log; the earlier one is counted.
    let records = vec![
        c("K1ABC", "20m", "JO51", "113000"),
        c("K1ABC", "20m", "FN42", "111000"),
    ];
    let t = tally(contest, records, true).expect("a count");
    assert_eq!(t.qsos, 1);
    assert_eq!(t.points, points(PointsRule::OnePlusPer3000Km, "FN42"));
}

// Factor: logReady=false
// Proves: TC-063-005-N
#[test]
fn without_a_ready_shack_log_there_is_no_tally() {
    assert_eq!(tally(base_contest(), records(), false), None);
}
