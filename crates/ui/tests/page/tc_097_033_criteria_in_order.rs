//! TC-097-033 'The criteria of a strategy and of a contest chosen and put in order' (CL-097-12), on the
//! page.
//! Why: Auto calls the OtherStations in the order of these criteria. A name that stands for another
//! criterion, or an order that is lost or given wrongly, makes it call others than the operator chose.

use crate::prelude::*;
use wsjt_rust_settings::{
    builtin_operating_strategies, contest_table, Contest, ContestKeys, OperatingStrategy,
    QSOValueCriterion, SettingsCollection, UpdateEntry,
};
use wsjt_rust_ui::ShackAct;
use QSOValueCriterion::*;

/// Every criterion of 'FR-069' but Class, by its name in docs/Ranking rules.docx.
const NAMES: [(&str, QSOValueCriterion); 28] = [
    ("New DXCC", NotWorkedBeforeDXCCEntity),
    ("New DXCC on Band", NotWorkedBeforeDXCCEntityBand),
    ("New Continent", NotWorkedBeforeContinent),
    ("New Continent on Band", NotWorkedBeforeContinentBand),
    ("New CQ Zone", NotWorkedBeforeCQZone),
    ("New CQ Zone on Band", NotWorkedBeforeCQZoneBand),
    ("New ITU Zone", NotWorkedBeforeItuZone),
    ("New ITU Zone on Band", NotWorkedBeforeItuZoneBand),
    ("New State", NotWorkedBeforeUSState),
    ("New State on Band", NotWorkedBeforeUSStateBand),
    ("New Grid Field (JN)", NotWorkedBeforeGridField),
    ("New Grid Field on Band", NotWorkedBeforeGridFieldBand),
    ("New Grid (JN47)", NotWorkedBeforeGrid),
    ("New Grid on Band", NotWorkedBeforeGridBand),
    ("New Prefix (DL1)", NotWorkedBeforePrefix),
    ("New Prefix on Band", NotWorkedBeforePrefixBand),
    ("New Call", NotWorkedBeforeCallsign),
    ("New Call on Band", NotWorkedBeforeCallsignBand),
    ("Most wanted DXCC entity", MostWanted),
    ("CQ directives", CqDirectives),
    ("DXCC entities", DxccEntities),
    ("States", States),
    ("Region", Region),
    ("Distance", Distance),
    ("Distance in steps of 3000 km", DistanceSteps3000Km),
    ("Distance in steps of 500 km", DistanceSteps500Km),
    ("Signal", Snr),
    ("Hears us", HearsUs),
];

const STRATEGY: &str = "POTA/SOTA";
const CONTEST: &str = "ww_digi";

fn criterion(name: &str) -> QSOValueCriterion {
    let found = NAMES.iter().find(|(n, _)| *n == name);
    found.unwrap_or_else(|| panic!("no criterion {name}")).1
}

/// What the settings hold, which the test changes as they do when they take a request.
struct Held {
    strategies: Vec<OperatingStrategy>,
    contests: Vec<Contest>,
    /// Of the strategies and of the contests' keys alike.
    revision: i64,
}

impl Held {
    fn values(&self) -> Vec<ShackValue> {
        vec![
            ShackValue::OperatingStrategies(self.strategies.clone()),
            ShackValue::Contests(self.contests.clone()),
            ShackValue::StrategiesRevision(self.revision),
            ShackValue::Revision(self.revision),
        ]
    }

    fn strategy(&mut self) -> &mut OperatingStrategy {
        let found = self.strategies.iter_mut().find(|s| s.name == STRATEGY);
        found.expect("the strategy")
    }

    fn contest(&mut self) -> &mut Contest {
        let found = self.contests.iter_mut().find(|c| c.id == CONTEST);
        found.expect("the contest")
    }

    fn set_order(&mut self, kind: &str, names: &[&str]) {
        let order = names.iter().map(|name| criterion(name)).collect();
        if kind == "strategy" {
            self.strategy().ranking_keys.order = order;
        } else {
            self.contest().ranking_keys.order = order;
        }
        self.revision += 1;
    }

    /// The request that gives the entry as it is held now, made from this revision.
    fn request(&mut self, kind: &str, revision: i64) -> ShackAct {
        let mut update = UpdateEntry {
            collection: SettingsCollection::OperatingStrategies,
            expected_revision: Some(revision),
            key: STRATEGY.into(),
            operating_strategy: None,
            frequency: None,
            station_record: None,
            contest_keys: None,
        };
        if kind == "strategy" {
            update.operating_strategy = Some(self.strategy().clone());
        } else {
            let contest = self.contest().clone();
            update.collection = SettingsCollection::ContestKeys;
            update.key = CONTEST.into();
            update.contest_keys = Some(ContestKeys {
                ranking_keys: contest.ranking_keys,
                auto_keys: contest.auto_keys,
                operator_alert_sound: contest.operator_alert_sound,
                highlights: contest.highlights,
            });
        }
        ShackAct::UpdateEntry(Box::new(update))
    }
}

fn in_settings(inside: &str) -> String {
    shack_at(&format!("{} {inside}", overlay("settings")))
}

fn in_list(inside: &str) -> String {
    in_settings(&format!("[data-setting=\"ranking_keys.order\"] {inside}"))
}

/// The names of the lines in their order: those ticked, and the others.
fn lines(page: &mut Page) -> (Vec<String>, Vec<String>) {
    let labels = page.texts(&in_list("[data-criterion] label"));
    let ticks = fit::texts_of(page.eval(&format!(
        "__wsjtRust.all({}).map((e) => String(e.checked))",
        quoted(&in_list(&control("criterion_on")))
    )));
    assert_eq!(labels.len(), ticks.len(), "each criterion has its tick");
    let count = ticks.iter().take_while(|tick| *tick == "true").count();
    assert!(
        ticks[count..].iter().all(|tick| tick == "false"),
        "the criteria ticked stand first: {labels:?} {ticks:?}"
    );
    let mut ticked = labels;
    let others = ticked.split_off(count);
    (ticked, others)
}

/// The list shows these criteria ticked, in this order, and every other one of the file once, without
/// a tick.
#[track_caller]
fn assert_shows(page: &mut Page, expected: &[&str], when: &str) {
    page.settle();
    let (ticked, mut others) = lines(page);
    assert_eq!(ticked, expected, "{when}: the criteria ticked, in order");
    let mut rest: Vec<&str> = NAMES.iter().map(|(name, _)| *name).collect();
    rest.retain(|name| !expected.contains(name));
    rest.sort_unstable();
    others.sort_unstable();
    assert_eq!(others, rest, "{when}: every other criterion is offered");
}

/// The operator uses this control in the line with this name.
#[track_caller]
fn use_control(page: &mut Page, name: &str, of_line: &str) {
    let labels = page.texts(&in_list("[data-criterion] label"));
    let at = labels.iter().position(|label| label == name);
    let at = at.unwrap_or_else(|| panic!("the list offers {name}: {labels:?}"));
    let key = fit::texts_of(page.eval(&format!(
        "[__wsjtRust.all({})[{at}].dataset.criterion]",
        quoted(&in_list("[data-criterion]"))
    )));
    let line = in_list(&format!("[data-criterion=\"{}\"]", key[0]));
    page.click(&format!("{line} {}", control(of_line)));
}

// Auto would call OtherStations than the operator chose if a name stood for another criterion, or
// if the settings got another order than the one he sees.
// Proves: TC-097-033
#[test]
fn criteria_ticked_moved_and_unticked_reach_the_settings_in_the_order_shown() {
    let mut held = Held {
        strategies: builtin_operating_strategies(),
        contests: contest_table(),
        revision: 7,
    };
    // Every criterion ticked, in another order than that of the file: the names show what each is.
    let mut reversed: Vec<&str> = NAMES.iter().map(|(name, _)| *name).collect();
    reversed.reverse();
    for kind in ["strategy", "contest"] {
        held.set_order(kind, &reversed);
    }
    let mut shack = shack_base();
    for value in held.values() {
        shack = with_shack(shack, value);
    }
    let mut page = Page::open(Opening::new(shack, station_base(A)));
    page.click(&shack_at(&control("settings")));
    page.click(&in_settings(&format!(
        "{}[data-choice=\"strategies\"]",
        control("section")
    )));
    page.settle();

    let mut given = 0;
    for (kind, key) in [("strategy", STRATEGY), ("contest", CONTEST)] {
        page.click(&in_settings(&format!(
            "[data-entry=\"{key}\"][data-kind=\"{kind}\"]"
        )));
        assert_shows(&mut page, &reversed, &format!("{kind}, all ticked"));

        let start = ["New Call on Band", "Signal"];
        held.set_order(kind, &start);
        page.shack(held.values());
        assert_shows(&mut page, &start, &format!("{kind}, two ticked"));

        // What the operator does in which line, and the criteria ticked after it.
        let steps: [(&str, &str, &[&str]); 6] = [
            (
                "New Grid (JN47)",
                "criterion_on",
                &["New Call on Band", "Signal", "New Grid (JN47)"],
            ),
            (
                "New Grid (JN47)",
                "criterion_up",
                &["New Call on Band", "New Grid (JN47)", "Signal"],
            ),
            (
                "New Call on Band",
                "criterion_down",
                &["New Grid (JN47)", "New Call on Band", "Signal"],
            ),
            (
                "New Call on Band",
                "criterion_on",
                &["New Grid (JN47)", "Signal"],
            ),
            ("New Grid (JN47)", "criterion_on", &["Signal"]),
            ("Signal", "criterion_on", &[]),
        ];
        for (name, of_line, expected) in steps {
            let when = format!("{kind}, {of_line} of {name}");
            let revision = held.revision;
            use_control(&mut page, name, of_line);
            given += 1;
            page.wait(
                &format!("__wsjtRust.records.posts.length >= {given}"),
                &format!("{when}: the settings are given the change"),
            );
            assert_shows(&mut page, expected, &when);
            let posts = page.posts();
            assert_eq!(posts.len(), given, "{when}: given once: {posts:?}");
            held.set_order(kind, expected);
            assert_eq!(
                posts[given - 1].shack_act(),
                held.request(kind, revision),
                "{when}: the settings get exactly the criteria ticked, in the order shown"
            );
            page.shack(held.values());
            assert_shows(&mut page, expected, &format!("{when}, taken"));
        }
    }
}
