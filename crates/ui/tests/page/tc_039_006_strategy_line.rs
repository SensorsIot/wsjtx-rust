//! TC-039-006 'The operating strategy line' (CL-039-04), of a StationUI.

use crate::prelude::*;
use crate::tc_073_001_request::{given, hold};
use wsjt_rust_ranking::{
    ContestTally, IgnoreCommand, RankingRefusalReason, RankingRefused, RankingRequest,
};
use wsjt_rust_settings::{
    builtin_operating_strategies, contest_table, Contest, SelectContest, SelectionEnd,
    SettingsRefusal, SettingsRefused, SettingsRequest, SettingsTaken,
};
use wsjt_rust_ui::AnswerItem;

/// The selector of the strategy and the contest, in the controls, by the act it gives: it gives
/// both, so either name finds it (page.mjs, data-act).
fn selector() -> String {
    a(&format!(
        "{} select:is({}, {})",
        part("controls"),
        act("set_operating_strategy"),
        act("select_contest")
    ))
}

/// The texts of the selector's options in their order, with the label of their group.
fn options(page: &mut Page) -> Vec<(String, String)> {
    let found = page.eval(&format!(
        "[...__wsjtRust.one({}).options].map(o => [o.parentElement.label || '', o.text.trim()])",
        quoted(&selector())
    ));
    let Json::Array(pairs) = found else {
        panic!("the selector's options")
    };
    pairs
        .into_iter()
        .map(|pair| match pair {
            Json::Array(two) => (two[0].text_of(), two[1].text_of()),
            other => panic!("an option: {}", other.text()),
        })
        .collect()
}

trait TextOf {
    fn text_of(&self) -> String;
}

impl TextOf for Json {
    fn text_of(&self) -> String {
        match self {
            Json::String(text) => text.clone(),
            other => other.text(),
        }
    }
}

/// The option of the selector with this text is chosen, as the operator chooses it.
fn choose_option(page: &mut Page, text: &str) {
    let chosen = page.eval(&format!(
        "(() => {{ const s = __wsjtRust.one({}); const o = [...s.options].find(o => o.text.trim() === {}); \
         if (!o) return false; s.value = o.value; \
         s.dispatchEvent(new Event('input', {{ bubbles: true }})); \
         s.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()",
        quoted(&selector()),
        quoted(text)
    ));
    assert_eq!(chosen, Json::Bool(true), "the selector offers {text}");
    page.settle();
}

/// The text the selector shows as chosen.
fn chosen(page: &mut Page) -> String {
    page.eval(&format!(
        "(() => {{ const s = __wsjtRust.one({}); return s.options[s.selectedIndex].text.trim(); }})()",
        quoted(&selector())
    ))
    .text_of()
}

/// The first contest of the contest table, the one the tests select.
fn contest() -> Contest {
    contest_table().into_iter().next().expect("a contest")
}

/// A strategy other than Default.
fn other_strategy() -> String {
    builtin_operating_strategies()
        .into_iter()
        .map(|s| s.name)
        .find(|name| name != "Default")
        .expect("a second strategy")
}

/// The shack with the first contest selected at 11:00:00.
fn under_contest() -> Vec<ShackValue> {
    with_shack(
        with_shack(
            shack_base(),
            ShackValue::SelectedContest(Box::new(Some(contest()))),
        ),
        ShackValue::ContestSelectedAt(Some("2026-12-20T11:00:00Z".into())),
    )
}

/// The base run: the operating strategies, Default first, and the contests, each grouped, the
/// station's strategy shown; another chosen gives the station its SetOperatingStrategy alone.
// Proves: TC-039-006-P
#[test]
fn a_strategy_chosen_without_a_contest_gives_set_operating_strategy_alone() {
    let mut page = open_base();
    assert_eq!(
        page.tabs_asked(),
        Vec::<String>::new(),
        "no tab of Settings"
    );
    let offered = options(&mut page);
    let strategies = builtin_operating_strategies();
    let contests = contest_table();
    assert_eq!(
        offered.len(),
        strategies.len() + contests.len(),
        "{offered:?}"
    );
    assert_eq!(offered[0], ("Strategy".to_owned(), "Default".to_owned()));
    for strategy in &strategies {
        assert!(
            offered.contains(&("Strategy".to_owned(), strategy.name.clone())),
            "{}",
            strategy.name
        );
    }
    for contest in &contests {
        assert!(
            offered.contains(&("Contest".to_owned(), contest.name.clone())),
            "{}",
            contest.name
        );
    }
    assert_eq!(chosen(&mut page), "Default");
    let other = other_strategy();
    choose_option(&mut page, &other);
    let post = page.one_post();
    assert_eq!(post.name, "set_operating_strategy");
    assert_eq!(post.station.as_deref(), Some("A"));
    assert_eq!(body_text(&post, "name"), Some(other));
    page.settle();
    assert_eq!(page.posts().len(), 1);
    let contest_line = page.text(&a(&line("contest"))).unwrap_or_default();
    assert!(
        contest_line.trim().is_empty(),
        "no contest shows: {contest_line}"
    );
}

/// A strategy another page made is offered too, while Settings was not opened on this one.
// Proves: TC-039-006-P
#[test]
fn a_new_strategy_is_offered_while_settings_is_closed() {
    let mut page = open_base();
    let mut strategies = builtin_operating_strategies();
    let mut own = strategies[0].clone();
    own.name = "My DX".into();
    strategies.push(own);
    page.shack(vec![ShackValue::OperatingStrategies(strategies)]);
    page.settle();
    let offered = options(&mut page);
    assert!(
        offered.contains(&("Strategy".to_owned(), "My DX".to_owned())),
        "{offered:?}"
    );
    assert_eq!(page.tabs_asked(), Vec::<String>::new());
}

// Proves: TC-039-006-P
// Factor: selection=contest
#[test]
fn a_contest_chosen_gives_select_contest_with_its_id_and_the_line_shows_its_tally() {
    let mut page = open_base();
    choose_option(&mut page, &contest().name);
    let post = page.one_post();
    assert_eq!(post.name, "select_contest");
    assert_eq!(body_text(&post, "contest_id"), Some(contest().id));
    page.shack(under_contest());
    let mut list = ranked_list(T0, three_cqs(T0, 1));
    list.tally = Some(ContestTally {
        qsos: 17,
        multipliers: 9,
        points: 34,
        score: 306,
    });
    page.item(A, sourced(StationItem::RankedList(Box::new(list))));
    assert_eq!(
        chosen(&mut page),
        contest().name,
        "the contest selected shows"
    );
    let line = page.shown_text(&a(&line("contest")));
    for part in [
        contest().name,
        "11:00".to_owned(),
        "17".into(),
        "9".into(),
        "306".into(),
    ] {
        assert!(line.contains(&part), "{part} in {line}");
    }
}

// Proves: TC-039-006-P
// Factor: ranked=notYet, selection=contest
#[test]
fn under_a_contest_before_any_ranked_list_the_line_shows_the_contest() {
    let mut page = open_shack(under_contest());
    let line = page.shown_text(&a(&line("contest")));
    assert!(line.contains(&contest().name), "{line}");
    assert!(line.contains("11:00"), "{line}");
}

/// The page is open while the band changes, which hides its period. The period's RankedList, given
/// again with the mark hidden, is the latest one, and the line shows its tally.
///
/// A RegressionTest: it fails where the RankedList of a hidden period is withheld from the page or
/// left out of the tally.
// Proves: TC-039-006-P
// Factor: ranked=ofHiddenPeriod, selection=contest
#[test]
fn the_ranked_list_of_a_hidden_period_gives_the_contest_line_its_tally() {
    let with_tally = |qsos, multipliers, points, score| {
        let mut list = ranked_list(T0, three_cqs(T0, 1));
        list.tally = Some(ContestTally {
            qsos,
            multipliers,
            points,
            score,
        });
        list
    };
    let mut page = open_shack(under_contest());
    let before = with_tally(17, 9, 34, 306);
    page.item(A, sourced(StationItem::RankedList(Box::new(before))));
    let line_before = page.shown_text(&a(&line("contest")));
    assert!(line_before.contains("306"), "{line_before}");

    page.station(A, vec![StationValue::Band(Some("40m".into()))]);
    page.settle();
    page.item(A, of_hidden_period(with_tally(28, 23, 56, 1288)));
    let line_after = page.shown_text(&a(&line("contest")));
    for part in ["28", "23", "1288"] {
        assert!(line_after.contains(part), "{part} in {line_after}");
    }
    assert!(
        !line_after.contains("306"),
        "the tally before: {line_after}"
    );
}

/// Two sources have given a period of the same start each. The empty RankedList of a third one is of
/// the later of the two ('CL-057-03'), so its tally is the latest.
// Factor: selection=contest; from the requirement: an empty list of a third source
// Proves: TC-039-006-E
#[test]
fn an_empty_list_of_a_third_source_gives_the_contest_line_its_tally() {
    let given = |source, messages, score| {
        let mut list = ranked_list(T0, messages);
        list.tally = Some(ContestTally {
            qsos: 17,
            multipliers: 9,
            points: 34,
            score,
        });
        SourcedItem {
            source: Some(source),
            ..sourced(StationItem::RankedList(Box::new(list)))
        }
    };
    let mut page = open_shack(under_contest());
    page.item(A, given(1, three_cqs(T0, 1), 306));
    page.item(A, given(2, three_cqs(T0, 1), 412));
    let line_before = page.shown_text(&a(&line("contest")));
    assert!(line_before.contains("412"), "{line_before}");
    page.item(A, given(3, Vec::new(), 1288));
    let line_after = page.shown_text(&a(&line("contest")));
    assert!(line_after.contains("1288"), "{line_after}");
}

// Proves: TC-039-006-P
// Factor: selection=contestEnded
#[test]
fn a_selection_end_shows_that_the_contest_ended() {
    let shack = with_shack(
        shack_base(),
        ShackValue::SelectionEnd(Some(SelectionEnd::ContestLeftOut)),
    );
    let mut page = open_shack(shack);
    let line = page.shown_text(&a(&line("contest")));
    assert!(
        line.contains("Contest ended · not in the contest file"),
        "{line}"
    );
}

fn select_contest_without_id() -> SettingsRequest {
    SettingsRequest::SelectContest(SelectContest { contest_id: None })
}

// Proves: TC-039-006-P
// Factor: selection=strategyAfterContest
#[test]
fn a_strategy_chosen_under_a_contest_first_ends_the_selection_then_sets_the_strategy() {
    let mut page = open_shack(under_contest());
    let taken = AnswerItem::SettingsTaken(SettingsTaken {
        request: select_contest_without_id(),
    });
    hold_with(&mut page, "select_contest", &taken);
    let other = other_strategy();
    choose_option(&mut page, &other);
    let first = page.one_post();
    assert_eq!(first.name, "select_contest");
    assert_eq!(
        first.get("contest_id").cloned().unwrap_or(Json::Null),
        Json::Null,
        "without an id"
    );
    page.settle();
    assert_eq!(page.posts().len(), 1, "nothing before it is taken");
    release(&mut page);
    page.wait(
        "__wsjtRust.records.posts.length >= 2",
        "the strategy follows",
    );
    let posts = page.posts();
    assert_eq!(posts[1].name, "set_operating_strategy");
    assert_eq!(body_text(&posts[1], "name"), Some(other));
}

// Proves: TC-039-006-N
// Factor: selection=strategyAfterContestRefused
#[test]
fn where_the_end_of_the_selection_is_refused_the_station_gets_no_strategy() {
    let mut page = open_shack(under_contest());
    let refused = AnswerItem::SettingsRefused(SettingsRefused {
        request: select_contest_without_id(),
        reason: SettingsRefusal::InvalidSettings,
        field: None,
        what_runs: None,
    });
    answer_with(&mut page, "select_contest", &refused);
    choose_option(&mut page, &other_strategy());
    page.one_post();
    page.settle();
    let posts = page.posts();
    assert_eq!(posts.len(), 1, "{posts:?}");
    assert!(
        !page.shown_text(&result_a()).is_empty(),
        "the refusal shows"
    );
}

/// The contest is taken before the strategy is given, so the strategy first ends its selection. The
/// answer and the settings' value go two ways: either comes first.
// Proves: TC-039-006-P
// Factor: selection=strategyAfterContest; the contest is not answered yet, from the requirement
#[test]
fn a_strategy_chosen_before_the_contest_is_answered_waits_and_then_ends_the_contest() {
    for is_answer_first in [true, false] {
        let mut page = open_base();
        hold(&mut page, "select_contest");
        choose_option(&mut page, &contest().name);
        let chosen_contest = page.one_post();
        assert_eq!(body_text(&chosen_contest, "contest_id"), Some(contest().id));
        hold(&mut page, "select_contest");
        let other = other_strategy();
        choose_option(&mut page, &other);
        given(&mut page, 1);
        if is_answer_first {
            release(&mut page);
            page.shack(under_contest());
        } else {
            page.shack(under_contest());
            given(&mut page, 1);
            release(&mut page);
        }
        let end = given(&mut page, 2).remove(1);
        assert_eq!(
            end.name, "select_contest",
            "the answer first: {is_answer_first}"
        );
        let id = end.get("contest_id").cloned().unwrap_or(Json::Null);
        assert_eq!(id, Json::Null, "without an id");
        page.shack(shack_base());
        release(&mut page);
        let posts = given(&mut page, 3);
        assert_eq!(posts[2].name, "set_operating_strategy");
        assert_eq!(body_text(&posts[2], "name"), Some(other));
    }
}

/// No contest is selected when the strategy is given, and the reason of the choice made again does
/// not show.
// Proves: TC-039-006-N
// Factor: selection=strategyAfterContest; the contest is refused before the strategy is given, from the requirement
#[test]
fn a_strategy_that_waited_for_a_refused_contest_is_given_alone() {
    let mut page = open_base();
    let refused = AnswerItem::SettingsRefused(SettingsRefused {
        request: SettingsRequest::SelectContest(SelectContest {
            contest_id: Some(contest().id),
        }),
        reason: SettingsRefusal::InvalidSettings,
        field: None,
        what_runs: None,
    });
    hold_with(&mut page, "select_contest", &refused);
    choose_option(&mut page, &contest().name);
    page.one_post();
    let other = other_strategy();
    choose_option(&mut page, &other);
    given(&mut page, 1);
    release(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(posts[1].name, "set_operating_strategy");
    assert_eq!(body_text(&posts[1], "name"), Some(other));
    assert_eq!(page.text(&result_a()).unwrap_or_default(), "");
}

/// The ignore list opened, with these entries.
fn ignored(entries: &[&str]) -> Page {
    let list = entries.iter().map(|e| (*e).to_owned()).collect();
    let mut page = open(base_with(StationValue::IgnoreList(list)));
    page.click(&a(&control("ignored")));
    page
}

fn ignore_list() -> String {
    a(&overlay("ignored"))
}

// Proves: TC-039-006-P
// Factor: ignore=added
#[test]
fn an_entry_added_gives_an_ignore_command_with_ignore_true() {
    let mut page = ignored(&["K1ABC", "DL*"]);
    let text = page.shown_text(&ignore_list());
    let k1 = text.find("K1ABC").expect("K1ABC listed");
    let dl = text.find("DL*").expect("DL* listed");
    assert!(k1 < dl, "in their order: {text}");
    page.fill(&format!("{} input", ignore_list()), "JA1AAA");
    page.key(Key::Enter, 0);
    let post = page.one_post();
    assert_eq!(post.name, "ignore_command");
    assert_eq!(body_text(&post, "ignore_entry").as_deref(), Some("JA1AAA"));
    assert_eq!(body_text(&post, "ignore").as_deref(), Some("true"));
}

// Proves: TC-039-006-P
// Factor: ignore=removed
#[test]
fn an_entry_removed_gives_an_ignore_command_with_ignore_false() {
    let mut page = ignored(&["K1ABC", "DL*"]);
    page.click(&format!(
        "{} {}",
        ignore_list(),
        act_choice("ignore_command", "DL*")
    ));
    let post = page.one_post();
    assert_eq!(post.name, "ignore_command");
    assert_eq!(body_text(&post, "ignore_entry").as_deref(), Some("DL*"));
    assert_eq!(body_text(&post, "ignore").as_deref(), Some("false"));
}

// Proves: TC-039-006-P
// Factor: ignore=cleared
#[test]
fn clear_gives_clear_ignore_list() {
    let mut page = ignored(&["K1ABC"]);
    page.click(&format!("{} {}", ignore_list(), act("clear_ignore_list")));
    assert_eq!(page.one_post().name, "clear_ignore_list");
}

/// The refusal of the entry K1A?C** by ranking, and its reason in words.
fn entry_refused() -> (AnswerItem, String) {
    let refused = AnswerItem::RankingRefused(RankingRefused {
        request: RankingRequest::IgnoreCommand(IgnoreCommand {
            ignore_entry: "K1A?C**".into(),
            ignore: true,
        }),
        refusal_reason: RankingRefusalReason::InvalidEntry,
    });
    let reason = refused.message().expect("its reason").to_owned();
    (refused, reason)
}

/// The reason shows in the list, not in the result line, until the next request given in the list.
// Proves: TC-039-006-N
// Factor: ignore=refused
#[test]
fn a_refused_entry_shows_its_reason_in_the_list_until_the_next_request_there() {
    let mut page = ignored(&["K1ABC"]);
    let (refused, reason) = entry_refused();
    answer_with(&mut page, "ignore_command", &refused);
    page.fill(&format!("{} input", ignore_list()), "K1A?C**");
    page.key(Key::Enter, 0);
    page.one_post();
    page.settle();
    let text = page.shown_text(&ignore_list());
    assert!(text.contains(&reason), "{text}");
    assert_eq!(page.text(&result_a()).unwrap_or_default(), "");

    page.click(&format!("{} {}", ignore_list(), act("clear_ignore_list")));
    let text = page.shown_text(&ignore_list());
    assert!(!text.contains(&reason), "{text}");
}

// Proves: TC-039-006-N
// Factor: ignore=refused
#[test]
fn an_entry_refused_after_the_list_is_closed_shows_its_reason_in_the_result_line() {
    let mut page = ignored(&[]);
    let (refused, reason) = entry_refused();
    hold_with(&mut page, "ignore_command", &refused);
    page.fill(&format!("{} input", ignore_list()), "K1A?C**");
    page.key(Key::Enter, 0);
    page.one_post();
    page.click(&format!("{} {}", ignore_list(), control("close")));
    assert!(!page.exists(&ignore_list()), "closed");
    release(&mut page);
    assert_eq!(page.shown_text(&result_a()), reason);
}

// Proves: TC-039-006-P
// Factor: continentGiven=false
#[test]
fn without_an_own_continent_the_line_asks_for_it() {
    let mut page = open(base_with(StationValue::OwnContinent(None)));
    let text = page.shown_text(&a(&line("strategy")));
    assert!(text.contains("Set the station's continent"), "{text}");
}
