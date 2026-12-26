//! Two promises of ranking's highlights over all their values: TC-055-011 for the class of each
//! NotWorkedBeforeFlag, and TC-055-002 for the rows given again when a contest is selected or ended.

mod common;

use common::*;
use wsjt_rust_ranking::settings::{HighlightClass as H, HighlightEntry};
use wsjt_rust_ranking::{NotWorkedBeforeFlag as F, RankedMessage, SettingsAttribute};

/// Each NotWorkedBeforeFlag with the HighlightClass of its name ('CL-055-07').
const CLASSES: [(F, H); 12] = [
    (F::NotWorkedBeforeContinent, H::NotWorkedBeforeContinent),
    (
        F::NotWorkedBeforeContinentBand,
        H::NotWorkedBeforeContinentBand,
    ),
    (F::NotWorkedBeforeCQZone, H::NotWorkedBeforeCQZone),
    (F::NotWorkedBeforeCQZoneBand, H::NotWorkedBeforeCQZoneBand),
    (F::NotWorkedBeforeItuZone, H::NotWorkedBeforeItuZone),
    (F::NotWorkedBeforeItuZoneBand, H::NotWorkedBeforeItuZoneBand),
    (F::NotWorkedBeforeDXCCEntity, H::NotWorkedBeforeDXCCEntity),
    (
        F::NotWorkedBeforeDXCCEntityBand,
        H::NotWorkedBeforeDXCCEntityBand,
    ),
    (F::NotWorkedBeforeGrid, H::NotWorkedBeforeGrid),
    (F::NotWorkedBeforeGridBand, H::NotWorkedBeforeGridBand),
    (F::NotWorkedBeforeCallsign, H::NotWorkedBeforeCallsign),
    (
        F::NotWorkedBeforeCallsignBand,
        H::NotWorkedBeforeCallsignBand,
    ),
];

/// The RankedMessage of a CQ of JA1XYZ from PM95 on 20m with one QSO in the shack log, given as
/// the callsign, its band and its grid locator, and with this class alone on.
fn ranked_with(worked: Option<(&str, &str, Option<&str>)>, class: H) -> RankedMessage {
    let mut setup = Setup::default();
    for entry in &mut setup.highlights {
        entry.on = entry.highlight_class == class;
    }
    setup.records = worked
        .into_iter()
        .map(|(call, band, grid)| {
            let record = rec(call, Some(band), "20250101", "120000");
            match grid {
                Some(grid) => record.grid(grid),
                None => record,
            }
        })
        .collect();
    let mut bench = Bench::start(setup);
    bench.give(cq("JA1XYZ", Some("PM95")));
    bench.direct().remove(0)
}

/// Each class alone on gives its background exactly where its own flag stands. The logs tell
/// every two flags apart, so no class can follow another's flag.
// Factor: highlightsList=shippedOffSwitchedOn; from the requirement: each class of a flag
// Proves: TC-055-011-P
#[test]
fn each_not_worked_before_flag_gives_the_highlight_of_its_class() {
    // Of Japan: HL1ABC has the continent and the CQ zone, JD1ABC the continent and the ITU zone,
    // JA2ABC all but the callsign and the grid; DL1ABC has the grid alone.
    let logs = [
        None,
        Some(("HL1ABC", "20m", None)),
        Some(("HL1ABC", "40m", None)),
        Some(("JD1ABC", "20m", None)),
        Some(("JD1ABC", "40m", None)),
        Some(("JA2ABC", "20m", None)),
        Some(("JA2ABC", "40m", None)),
        Some(("JA1XYZ", "20m", None)),
        Some(("JA1XYZ", "40m", None)),
        Some(("DL1ABC", "20m", Some("PM95"))),
        Some(("DL1ABC", "40m", Some("PM95"))),
    ];
    let mut stands = vec![Vec::new(); CLASSES.len()];
    for log in logs {
        for (at, (flag, class)) in CLASSES.into_iter().enumerate() {
            let r = ranked_with(log, class);
            let has = r.flags.contains(&flag);
            let expected = background(&strategy_highlights(), class).filter(|_| has);
            assert_eq!(r.highlight, expected, "{class:?} after {log:?}");
            stands[at].push(has);
        }
    }
    for (at, one) in stands.iter().enumerate() {
        assert!(one.contains(&true), "{:?} stood", CLASSES[at].0);
        for (other, two) in stands.iter().enumerate().skip(at + 1) {
            let (one_flag, other_flag) = (CLASSES[at].0, CLASSES[other].0);
            assert_ne!(one, two, "{one_flag:?} and {other_flag:?} told apart");
        }
    }
}

/// These highlights with one background for every class.
fn all_on(background: &str, mut highlights: Vec<HighlightEntry>) -> Vec<HighlightEntry> {
    for entry in &mut highlights {
        entry.background = background.into();
    }
    highlights
}

// Factor: base; from the requirement: a contest selected, then ended
// Proves: TC-055-002-P
#[test]
fn selecting_and_ending_a_contest_give_the_latest_period_again() {
    const STRATEGYS: &str = "#11111a";
    const CONTESTS: &str = "#22222b";
    let mut contest = contest(&["20m"]);
    contest.highlights = all_on(CONTESTS, contest.highlights);
    let mut bench = Bench::start(Setup {
        highlights: all_on(STRATEGYS, strategy_highlights()),
        ..Setup::default()
    });
    bench.settings(SettingsAttribute::Contests, |s| s.contests = vec![contest]);
    bench.period(vec![cq("K1ABC", Some("FN42"))]);
    bench.period(vec![cq("JA1XYZ", Some("PM95"))]);

    let mut select = |id: Option<&str>, at: Option<&str>| {
        let before = bench.direct().len();
        {
            // The two values change together, and each change is told.
            let mut settings = bench.settings.borrow_mut();
            settings.selected_contest = id.map(String::from);
            settings.contest_selected_at = at.map(String::from);
        }
        bench.settings(SettingsAttribute::SelectedContest, |_| {});
        bench.settings(SettingsAttribute::ContestSelectedAt, |_| {});
        bench.direct().split_off(before)
    };
    let id = "TESTC";
    for (id, at, expected) in [
        (Some(id), Some(CONTEST_SELECTED_AT), CONTESTS),
        (None, None, STRATEGYS),
    ] {
        let again = select(id, at);
        let last = again.last().expect("given again");
        assert_eq!(last.highlight.as_deref(), Some(expected), "{id:?}");
        for r in &again {
            assert_eq!(r.decoded_message.content, "CQ JA1XYZ PM95", "{id:?}");
        }
    }
}
