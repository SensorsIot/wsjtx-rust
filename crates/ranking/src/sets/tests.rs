use super::*;
use crate::contest::tests::contest;
use crate::qso::Activity;
use crate::settings::{
    DuplicateQSORule, MultiplierRule, OperatingMode, OperatingStrategy, PointsRule,
};
use crate::types::WorkedBeforeResult;
use crate::worked::moment_ms;
use crate::worked::tests::record;

const SELECTED: &str = "2026-12-14T11:00:00Z";

fn country_file() -> Arc<CountryFile> {
    Arc::new(CountryFile {
        dxcc_entities: Vec::new(),
        entries: Vec::new(),
    })
}

/// K1ABC at 12:00:00 on the day before the selection and an hour after it.
fn records() -> Vec<ShackLogRecord> {
    ["20261213", "20261214"]
        .map(|date| {
            let mut r = record("K1ABC", date, Some("6m"), "FT8");
            r.contest_id = Some("ADIF-TEST".to_string());
            r
        })
        .to_vec()
}

fn test_contest() -> Contest {
    contest(
        DuplicateQSORule::PerBand,
        PointsRule::OnePerCallsign,
        MultiplierRule::NoMultiplier,
    )
}

fn inputs(selection: Selection) -> Inputs {
    Inputs {
        my_call: "HB9BLA".to_string(),
        my_grid: "JN47".to_string(),
        band: Some("6m".to_string()),
        mode: OperatingMode::Ft8,
        selection,
        ignore: Vec::new(),
        activity: Activity::None,
        kept_callsigns: Vec::new(),
        ended_qsos: Vec::new(),
        wanted: Vec::new(),
        heard_by: Vec::new(),
        sending_psk_spots: Vec::new(),
        psk_spots_in_use: false,
        cq_words: Vec::new(),
        own_continent: None,
        most_wanted: None,
        miles: false,
    }
}

fn under_window(kind: WindowKind) -> Inputs {
    let Contest {
        mut ranking_keys,
        auto_keys,
        ..
    } = test_contest();
    ranking_keys.worked_since = Some(WorkedSince {
        kind,
        first_date: Some("2026-12-01".to_string()),
        last_date: None,
    });
    inputs(Selection::Strategy(OperatingStrategy {
        name: "Test".to_string(),
        ranking_keys,
        auto_keys,
        operator_alert_sound: None,
        highlights: Vec::new(),
    }))
}

fn under_contest(contest: Contest, selected_at: &str) -> Inputs {
    inputs(Selection::Contest {
        contest,
        selected_at: Some(selected_at.to_string()),
    })
}

fn noon(date: &str) -> i64 {
    moment_ms(&format!("{date}T12:00:00Z")).unwrap()
}

/// A worked set without a record stands for the kept one: where it stays, nothing was formed.
fn mark(sets: &mut Sets) {
    let empty = || WorkedSet::new(&[], &CountryIndex::new(&country_file()), None, 0);
    sets.log.all = empty();
    if let Some((_, set)) = &mut sets.log.window {
        *set = empty();
    }
    if let Some((_, count)) = &mut sets.log.count {
        count.tally.qsos = u32::MAX;
    }
}

fn worked(set: &WorkedSet) -> bool {
    set.result("K1ABC", Some("6m"), OperatingMode::Ft8) != WorkedBeforeResult::NotWorked
}

#[test]
fn unchanged_records_and_country_file_form_nothing_anew() {
    let (file, log) = (country_file(), Arc::new(records()));
    let inputs = under_window(WindowKind::FromTo);
    let mut sets = Sets::new(&file);
    sets.renew(&file, log.clone(), &inputs, noon("2026-12-14"));
    assert!(worked(sets.all()) && worked(sets.window()));

    mark(&mut sets);
    // Another date changes nothing for a window from date to date.
    sets.renew(&file, log, &inputs, noon("2026-12-15"));
    assert!(!worked(sets.all()) && !worked(sets.window()));
}

#[test]
fn changed_records_or_another_country_file_form_every_set_anew() {
    let (file, log) = (country_file(), Arc::new(records()));
    let inputs = under_window(WindowKind::FromTo);
    let moment = noon("2026-12-14");
    let mut sets = Sets::new(&file);
    sets.renew(&file, log.clone(), &inputs, moment);

    mark(&mut sets);
    let more = Arc::new(records());
    sets.renew(&file, more.clone(), &inputs, moment);
    assert!(worked(sets.all()) && worked(sets.window()));

    mark(&mut sets);
    sets.renew(&country_file(), more, &inputs, moment);
    assert!(worked(sets.all()) && worked(sets.window()));
}

#[test]
fn the_window_today_is_formed_anew_at_another_date_only() {
    let (file, log) = (country_file(), Arc::new(records()));
    let inputs = under_window(WindowKind::Today);
    let mut sets = Sets::new(&file);
    sets.renew(&file, log.clone(), &inputs, noon("2026-12-14"));
    assert!(worked(sets.window()));

    mark(&mut sets);
    sets.renew(&file, log.clone(), &inputs, noon("2026-12-14") + 15_000);
    assert!(!worked(sets.window()));
    sets.renew(&file, log.clone(), &inputs, noon("2026-12-13"));
    assert!(worked(sets.window()));
    sets.renew(&file, log, &inputs, noon("2026-12-15"));
    assert!(!worked(sets.window()));
}

#[test]
fn another_window_is_formed_and_the_window_all_is_every_record() {
    let (file, log) = (country_file(), Arc::new(records()));
    let moment = noon("2026-12-15");
    let mut sets = Sets::new(&file);
    sets.renew(&file, log.clone(), &under_window(WindowKind::Today), moment);
    assert!(!worked(sets.window()));
    sets.renew(
        &file,
        log.clone(),
        &under_window(WindowKind::FromTo),
        moment,
    );
    assert!(worked(sets.window()));
    sets.renew(&file, log, &under_window(WindowKind::All), moment);
    assert!(std::ptr::eq(sets.window(), sets.all()));
}

#[test]
fn the_count_is_formed_anew_when_its_basis_changes_only() {
    let (file, log) = (country_file(), Arc::new(records()));
    let moment = noon("2026-12-14");
    let mut sets = Sets::new(&file);
    let mut qsos = |inputs: &Inputs, marked: bool| {
        sets.renew(&file, log.clone(), inputs, moment);
        let qsos = sets.count().map(|c| c.tally.qsos);
        if marked {
            mark(&mut sets);
        }
        qsos
    };
    let base = under_contest(test_contest(), SELECTED);
    assert_eq!(qsos(&base, true), Some(1));
    assert_eq!(qsos(&base, true), Some(u32::MAX), "kept");

    let mut other_rules = test_contest();
    other_rules.bands = vec!["2m".to_string()];
    assert_eq!(qsos(&under_contest(other_rules, SELECTED), true), Some(0));
    assert_eq!(qsos(&base, true), Some(1));
    let later = under_contest(test_contest(), "2026-12-14T12:00:01Z");
    assert_eq!(qsos(&later, true), Some(0));
    let mut other_grid = base.clone();
    other_grid.my_grid = "JN48".to_string();
    assert_eq!(qsos(&other_grid, true), Some(1));
    assert_eq!(qsos(&under_window(WindowKind::All), false), None);
}

#[test]
fn worked_since_takes_the_latest_end_in_any_letter_case() {
    let file = country_file();
    let mut log = records();
    log.reverse();
    log[0].qso_date_off = Some("20261214".to_string());
    log[0].time_off = Some("121000".to_string());
    let mut sets = Sets::new(&file);
    sets.renew_log(&file, Arc::new(log));
    let end = noon("2026-12-14") + 600_000;
    assert!(sets.worked_since(" k1abc ", end));
    assert!(!sets.worked_since("K1ABC", end + 1));
    assert!(!sets.worked_since("W9XYZ", 0));
}
