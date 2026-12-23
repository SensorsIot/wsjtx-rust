//! TC-024-006 'The special activity chosen' (CL-111-09), in the controls.

use crate::prelude::*;
use wsjt_rust_settings::{contest_table, Activity};

/// The choice of the activity.
fn choice() -> String {
    a(&format!(
        "{} select{}",
        part("controls"),
        act("set_special_activity")
    ))
}

/// The QSO exchange beside it.
fn exchange() -> String {
    a(&format!(
        "{} input{}",
        part("controls"),
        act("set_special_activity")
    ))
}

/// An Activity as the link writes it.
fn linked(activity: Activity) -> Json {
    StationValue::SpecialActivity(activity).json()
}

/// All that the page shows of the choice, for the message of a failure: the choice and the QSO
/// exchange as they stand in the page, the option chosen, the text of the controls, and the errors
/// the page did not catch.
fn shown(page: &mut Page) -> String {
    let seen = page.eval(&format!(
        "(() => {{ const choice = __wsjtRust.one({}); const exchange = __wsjtRust.one({}); \
         return {{ choice: choice && choice.outerHTML, chosen: choice && choice.selectedIndex, \
         exchange: exchange && exchange.outerHTML, controls: __wsjtRust.text({}), \
         sockets: __wsjtRust.records.sockets.length }}; }})()",
        quoted(&choice()),
        quoted(&exchange()),
        quoted(&a(&part("controls")))
    ));
    let uncaught = page.uncaught();
    format!(
        "the page shows {}; errors not caught: {uncaught:?}",
        seen.text()
    )
}

/// The base run: the eight activities offered in their order, None shown, no QSO exchange beside it.
// Proves: TC-024-006-P
#[test]
fn the_choice_offers_the_eight_activities_and_shows_none() {
    let mut page = open_base();
    // The scripts below throw where the choice is not there, and would not say what is.
    assert!(page.exists(&choice()), "no choice: {}", shown(&mut page));
    assert_eq!(
        option_texts(&mut page, &choice()),
        [
            "None",
            "NA VHF",
            "EU VHF",
            "WW Digi",
            "ARRL Digi",
            "Field Day",
            "RTTY Roundup",
            "Hound"
        ],
        "{}",
        shown(&mut page)
    );
    assert_eq!(
        chosen_text(&mut page, &choice()),
        "None",
        "{}",
        shown(&mut page)
    );
    assert!(
        !page.visible(&exchange()),
        "no QSO exchange for None: {}",
        shown(&mut page)
    );
    assert_eq!(
        page.disabled(&choice()),
        Some(false),
        "{}",
        shown(&mut page)
    );
}

// Proves: TC-024-006-P
// Factor: activity=fieldDay
#[test]
fn field_day_gives_set_special_activity_and_its_exchange_stands_beside_it() {
    let mut page = open_base();
    pick(&mut page, &choice(), "Field Day");
    let post = page.one_post();
    assert_eq!(post.name, "set_special_activity");
    assert_eq!(
        post.get("special_activity"),
        Some(&linked(Activity::FieldDay))
    );
    page.station(
        A,
        vec![
            StationValue::SpecialActivity(Activity::FieldDay),
            StationValue::QsoExchange(Some("1B EMA".into())),
        ],
    );
    page.settle();
    assert_eq!(chosen_text(&mut page, &choice()), "Field Day");
    assert!(page.visible(&exchange()), "the exchange beside it");
    assert_eq!(
        control_value(&mut page, &exchange()).as_deref(),
        Some("1B EMA")
    );
}

// Proves: TC-024-006-P
// Factor: activity=hound
#[test]
fn hound_gives_set_special_activity_without_an_exchange() {
    let mut page = open_base();
    pick(&mut page, &choice(), "Hound");
    let post = page.one_post();
    assert_eq!(post.name, "set_special_activity");
    assert_eq!(post.get("special_activity"), Some(&linked(Activity::Hound)));
    assert!(
        matches!(post.get("qso_exchange"), None | Some(Json::Null)),
        "no exchange"
    );
    page.station(A, vec![StationValue::SpecialActivity(Activity::Hound)]);
    page.settle();
    assert!(!page.visible(&exchange()));
}

/// The shack under the first contest, whose activity is in force at the station.
fn under_contest(in_force: Activity, own: Activity) -> Page {
    let contest = contest_table().into_iter().next().expect("a contest");
    let shack = with_shack(
        with_shack(
            shack_base(),
            ShackValue::SelectedContest(Box::new(Some(contest))),
        ),
        ShackValue::ContestSelectedAt(Some("2026-12-20T11:00:00Z".into())),
    );
    let values = with_station(
        with_station(
            base_with(StationValue::ActivityInForce(in_force)),
            StationValue::SpecialActivity(own),
        ),
        StationValue::QsoExchange(Some("1B EMA".into())),
    );
    Page::open(Opening::new(shack, values))
}

// Proves: TC-024-006-N
// Factor: activity=underContest
#[test]
fn under_a_contest_the_choice_is_disabled_and_shows_the_activity_in_force() {
    let mut page = under_contest(Activity::WwDigi, Activity::None);
    assert_eq!(page.disabled(&choice()), Some(true));
    assert_eq!(
        page.help(&choice()).as_deref(),
        Some("The contest's activity is in force")
    );
    assert_eq!(chosen_text(&mut page, &choice()), "WW Digi");
    page.click(&choice());
    page.assert_no_post();
}

// Proves: TC-024-006-P
// Factor: activity=exchangeUnderContest
#[test]
fn under_a_field_day_contest_the_exchange_stays_changeable() {
    let mut page = under_contest(Activity::FieldDay, Activity::None);
    assert!(page.visible(&exchange()));
    assert_eq!(page.disabled(&exchange()), Some(false));
    page.fill(&exchange(), "2A WWA");
    page.key(Key::Enter, 0);
    let post = page.one_post();
    assert_eq!(post.name, "set_special_activity");
    assert_eq!(body_text(&post, "qso_exchange").as_deref(), Some("2A WWA"));
    assert_eq!(
        post.get("special_activity"),
        Some(&linked(Activity::None)),
        "specialActivity unchanged"
    );
}
