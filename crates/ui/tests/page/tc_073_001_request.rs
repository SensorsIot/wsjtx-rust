//! TC-073-001 'A request taken or refused' (CL-073-01), with the station's operating mode, a
//! request of the controls to the settings; and its second changes, first of the Tx power, then of
//! each other request the requirement names. The operator link's TestFake holds the answer to the
//! first change until `release` or `fail_held`, so the order is certain. In these runs `outcome` is
//! that of the change given last.

use crate::prelude::*;
use crate::tc_039_021_shack_settings::{
    delete_location, first_dial, location, location_control, location_field, new_location, opened,
    save, setting, shack_with, two_locations, type_in, working_frequencies,
};
use crate::tc_097_020_editor as editor;
use wsjt_rust_radiocontroller::LevelWarning;
use wsjt_rust_settings::{
    Activity, CabrilloHeader, LoTWStationLocation, OperatingMode, SaveShack, SettingChange,
    SettingsRefusal, SettingsRefused, SettingsRequest, UDPMessage, UDPTarget, WhatRuns,
};
use wsjt_rust_shacklog::LogWithoutStationLocation;
use wsjt_rust_ui::{
    AnswerItem, OperatingModeRefused, SetLogFields, SetSpecialActivity, ShackAct, StationAct,
    StrategySelectionRefused,
};

fn mode() -> String {
    a(&act("set_operating_mode"))
}

/// The base run: the request is given once; the value shows as changed only once its owner gives
/// it; nothing more shows in the result line.
// Proves: TC-073-001-P
#[test]
fn a_request_taken_is_given_once_and_its_value_shows_once_given() {
    let mut page = open_base();
    page.choose(&mode(), "ft4");
    let post = page.one_post();
    assert_eq!(post.name, "set_operating_mode");
    page.settle();
    assert_eq!(control_value(&mut page, &mode()).as_deref(), Some("ft8"));
    page.station(A, vec![StationValue::OperatingMode(OperatingMode::Ft4)]);
    page.settle();
    assert_eq!(control_value(&mut page, &mode()).as_deref(), Some("ft4"));
    assert_eq!(page.text(&result_a()).unwrap_or_default(), "");
    page.advance_with_heartbeats(60_000);
    assert_eq!(page.count(&entry("link_lost")), 0, "the link is not lost");
    assert_eq!(page.posts().len(), 1, "never given again by itself");
}

// Proves: TC-073-001-N
// Factor: outcome=refused
#[test]
fn a_refused_request_shows_its_refusal_in_the_result_line() {
    let mut page = open_base();
    let refused = AnswerItem::OperatingModeRefused(OperatingModeRefused {
        what_runs: WhatRuns::Qso,
    });
    answer_with(&mut page, "set_operating_mode", &refused);
    page.choose(&mode(), "ft4");
    page.one_post();
    page.wait(
        &format!("__wsjtRust.text({}) !== ''", quoted(&result_a())),
        "the refusal shows",
    );
    let (_, body) = answer_body(&refused);
    let text = page.shown_text(&result_a());
    if let Some(Json::String(message)) = member(&body, "message") {
        assert!(text.contains(message.as_str()), "{text}");
    }
    assert_eq!(control_value(&mut page, &mode()).as_deref(), Some("ft8"));
    assert_eq!(page.posts().len(), 1);
}

// Proves: TC-073-001-N
// Factor: outcome=noAnswer
#[test]
fn a_request_whose_link_fails_shows_no_answer_and_is_not_given_again() {
    let mut page = open_base();
    page.no_answer("set_operating_mode");
    page.choose(&mode(), "ft4");
    page.one_post();
    page.wait(
        &format!("__wsjtRust.text({}) !== ''", quoted(&result_a())),
        "no answer shows",
    );
    assert_eq!(page.shown_text(&result_a()), "No answer from the server");
    page.eval("__wsjtRust.lose()");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.give_opening(&Opening::new(shack_base(), station_base(A)));
    page.settle();
    assert_eq!(
        page.posts().len(),
        1,
        "still one request after a new socket"
    );
    assert_eq!(
        page.shown_text(&result_a()),
        "No answer from the server",
        "until the next request"
    );
}

/// An answer that is none of the operator link's own forms.
// Proves: TC-073-001-N
// Factor: outcome=refused; without a message, from the requirement
#[test]
fn a_refusal_without_a_message_is_told_as_one_of_the_server() {
    let mut page = open_base();
    let body = object(vec![("v", Json::Number("1".into()))]);
    page.answer("set_operating_mode", 500, body);
    page.choose(&mode(), "ft4");
    page.one_post();
    let shown = page.shown_text(&result_a());
    assert!(shown.contains("server"), "{shown}");
    let lower = shown.to_lowercase();
    assert!(!lower.contains("shack") && !lower.contains("program"));
}

// --- A second change while the first waits for its answer -------------------------------------------

/// The next act of this name is taken only when `release` is called, or fails at `fail_held`.
pub fn hold(page: &mut Page, name: &str) {
    page.eval(&format!(
        "__wsjtRust.answer({}, {{ hold: true }})",
        quoted(name)
    ));
}

/// The link of the acts held fails before their answers come.
pub fn fail_held(page: &mut Page) {
    page.eval("__wsjtRust.failHeld()");
    page.settle();
}

/// The page has given exactly this many acts, in order.
#[track_caller]
pub fn given(page: &mut Page, count: usize) -> Vec<Post> {
    page.wait(
        &format!("__wsjtRust.records.posts.length >= {count}"),
        "the page gives the act",
    );
    page.settle();
    let posts = page.posts();
    assert_eq!(posts.len(), count, "{posts:?}");
    posts
}

const NO_ANSWER: &str = "No answer from the server";

/// A place in station A's Settings.
fn in_station_settings(inside: &str) -> String {
    a(&format!("{} {inside}", overlay("settings")))
}

pub fn tx_power() -> String {
    in_station_settings("[data-setting=\"tx_power\"]")
}

fn propagation_mode() -> String {
    in_station_settings("[data-setting=\"propagation_mode\"]")
}

/// The reason shown at the field of this name in station A's Settings.
fn reason_at(page: &mut Page, name: &str) -> String {
    let place = in_station_settings(&format!("[data-refusal=\"{name}\"]"));
    page.text(&place).unwrap_or_default()
}

fn log_fields(tx_power: &str, propagation_mode: &str) -> StationAct {
    StationAct::SetLogFields(SetLogFields {
        tx_power: Some(tx_power.into()),
        propagation_mode: Some(propagation_mode.into()),
    })
}

fn gives_log_fields(page: &mut Page, tx_power: &str, propagation_mode: &str) {
    page.station(
        A,
        vec![
            StationValue::TxPower(Some(tx_power.into())),
            StationValue::PropagationMode(Some(propagation_mode.into())),
        ],
    );
    page.settle();
}

/// Station A's Settings, open, with the Tx power 100 and the propagation mode F2.
pub fn station_settings() -> Page {
    let values = with_station(
        base_with(StationValue::TxPower(Some("100".into()))),
        StationValue::PropagationMode(Some("F2".into())),
    );
    let mut page = open(values);
    page.click(&a(&control("settings")));
    page
}

/// The first change, the Tx power 50, is given and waits for its answer.
fn power_waits() -> Page {
    let mut page = station_settings();
    hold(&mut page, "set_log_fields");
    type_in(&mut page, &tx_power(), "50");
    assert_eq!(
        page.one_post().station_act(),
        log_fields("50", "F2"),
        "the first change"
    );
    page
}

fn strategy_refused() -> (AnswerItem, String) {
    let refused = AnswerItem::StrategySelectionRefused(StrategySelectionRefused {
        what_runs: WhatRuns::Auto,
    });
    let reason = refused.message().expect("its reason").to_owned();
    (refused, reason)
}

/// The same first change, which the station will refuse; and the reason.
fn power_waits_for_its_refusal() -> (Page, String) {
    let mut page = station_settings();
    let (refused, reason) = strategy_refused();
    hold_with(&mut page, "set_log_fields", &refused);
    type_in(&mut page, &tx_power(), "50");
    page.one_post();
    (page, reason)
}

/// This reason shows at the Tx power; what runs may stand beside it.
#[track_caller]
fn assert_reason(page: &mut Page, reason: &str) {
    let shown = reason_at(page, "tx_power");
    assert!(shown.contains(reason), "{shown}");
}

/// No reason shows at a log field or in the result line.
#[track_caller]
fn assert_no_reason(page: &mut Page) {
    for name in ["tx_power", "propagation_mode"] {
        assert_eq!(reason_at(page, name), "", "{name}");
    }
    assert_eq!(page.text(&result_a()).unwrap_or_default(), "");
}

/// The station gives the first value only after the second change is given: that takes nothing back.
// Proves: TC-073-001-P
// Factor: secondChange=sameValueAgain
#[test]
fn a_value_changed_again_is_given_once_the_first_change_is_answered_and_holds() {
    let mut page = power_waits();
    type_in(&mut page, &tx_power(), "25");
    given(&mut page, 1);
    release(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(posts[1].station_act(), log_fields("25", "F2"));
    gives_log_fields(&mut page, "50", "F2");
    gives_log_fields(&mut page, "25", "F2");
    let shown = control_value(&mut page, &tx_power());
    assert_eq!(shown.as_deref(), Some("25"));
    page.advance_with_heartbeats(60_000);
    given(&mut page, 2);
    assert_no_reason(&mut page);
}

// Proves: TC-073-001-P
// Factor: secondChange=otherLogField
#[test]
fn the_other_log_field_changed_meanwhile_is_given_with_both_changes() {
    let mut page = power_waits();
    page.choose(&propagation_mode(), "TEP");
    given(&mut page, 1);
    release(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(posts[1].station_act(), log_fields("50", "TEP"));
    gives_log_fields(&mut page, "50", "TEP");
    given(&mut page, 2);
    assert_no_reason(&mut page);
}

/// The station's value comes on the socket before the answer: the second change is made on it.
// Proves: TC-073-001-E
// Factor: secondChange=otherLogField
#[test]
fn the_first_value_given_before_its_answer_leaves_both_changes() {
    let mut page = power_waits();
    page.choose(&propagation_mode(), "TEP");
    gives_log_fields(&mut page, "50", "F2");
    given(&mut page, 1);
    release(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(posts[1].station_act(), log_fields("50", "TEP"));
}

// Proves: TC-073-001-N
// Factor: secondChange=firstRefused
#[test]
fn a_refused_change_is_not_carried_on_and_its_reason_stays() {
    let (mut page, reason) = power_waits_for_its_refusal();
    page.choose(&propagation_mode(), "TEP");
    given(&mut page, 1);
    release(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(posts[1].station_act(), log_fields("100", "TEP"));
    assert_reason(&mut page, &reason);
    gives_log_fields(&mut page, "100", "TEP");
    assert_reason(&mut page, &reason);
    assert_eq!(reason_at(&mut page, "propagation_mode"), "");
}

// Proves: TC-073-001-N
// Factor: secondChange=firstRefusedOvertaken
#[test]
fn a_refused_change_that_was_made_again_shows_no_reason_and_the_second_holds() {
    let (mut page, _) = power_waits_for_its_refusal();
    type_in(&mut page, &tx_power(), "25");
    given(&mut page, 1);
    release(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(posts[1].station_act(), log_fields("25", "F2"));
    assert_no_reason(&mut page);
    gives_log_fields(&mut page, "25", "F2");
    let shown = control_value(&mut page, &tx_power());
    assert_eq!(shown.as_deref(), Some("25"));
    assert_no_reason(&mut page);
}

// Proves: TC-073-001-N
// Factor: secondChange=sameValueAgain; the second is refused, from the requirement
#[test]
fn a_second_change_refused_shows_its_reason_and_the_stations_value() {
    let mut page = power_waits();
    let (refused, reason) = strategy_refused();
    answer_with(&mut page, "set_log_fields", &refused);
    type_in(&mut page, &tx_power(), "25");
    given(&mut page, 1);
    release(&mut page);
    given(&mut page, 2);
    gives_log_fields(&mut page, "50", "F2");
    assert_reason(&mut page, &reason);
    page.key(Key::Tab, 0);
    let shown = control_value(&mut page, &tx_power());
    assert_eq!(shown.as_deref(), Some("50"), "the station's value");
    given(&mut page, 2);
}

// Proves: TC-073-001-E
// Factor: secondChange=sameValueAgain; more than one change waits, from the requirement
#[test]
fn of_several_changes_that_wait_only_the_last_is_given() {
    let mut page = power_waits();
    for typed in ["25", "10", "5"] {
        type_in(&mut page, &tx_power(), typed);
    }
    given(&mut page, 1);
    release(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(posts[1].station_act(), log_fields("5", "F2"));
    gives_log_fields(&mut page, "50", "F2");
    gives_log_fields(&mut page, "5", "F2");
    given(&mut page, 2);
}

/// The first change is left without an answer. Made again, it says nothing; else that no answer came
/// stays at its field, and the change is not carried on.
// Proves: TC-073-001-N
// Factor: secondChange=firstRefusedOvertaken; the first gets no answer, from the requirement
// Factor: secondChange=firstRefused; the first gets no answer, from the requirement
#[test]
fn a_change_that_waits_is_given_when_the_link_of_the_first_fails() {
    let mut page = power_waits();
    type_in(&mut page, &tx_power(), "25");
    fail_held(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(posts[1].station_act(), log_fields("25", "F2"));
    assert_no_reason(&mut page);
    drop(page);

    let mut page = power_waits();
    page.choose(&propagation_mode(), "TEP");
    fail_held(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(posts[1].station_act(), log_fields("100", "TEP"));
    assert_eq!(reason_at(&mut page, "tx_power"), NO_ANSWER);
}

/// Neither the answer nor the value given takes the text away; finished, it is given.
// Proves: TC-073-001-E
// Factor: secondChange=sameValueAgain; the text is not finished when the answer comes, from the requirement
#[test]
fn a_text_typed_while_the_answer_arrives_stays_and_is_given_once_finished() {
    let mut page = power_waits();
    page.fill(&tx_power(), "25");
    release(&mut page);
    let typed = control_value(&mut page, &tx_power());
    assert_eq!(typed.as_deref(), Some("25"), "after the answer");
    gives_log_fields(&mut page, "50", "F2");
    let typed = control_value(&mut page, &tx_power());
    assert_eq!(typed.as_deref(), Some("25"), "after the value");
    given(&mut page, 1);
    page.key(Key::Enter, 0);
    let posts = given(&mut page, 2);
    assert_eq!(posts[1].station_act(), log_fields("25", "F2"));
}

/// A text not finished is no further change: it hides neither a refusal nor a missing answer.
// Proves: TC-073-001-N
// Factor: secondChange=firstRefused; a text of the same field is not finished, from the requirement
#[test]
fn the_refusal_of_the_first_shows_while_a_text_is_not_finished() {
    for is_refused in [true, false] {
        let (mut page, reason) = if is_refused {
            power_waits_for_its_refusal()
        } else {
            (power_waits(), NO_ANSWER.to_owned())
        };
        page.fill(&tx_power(), "25");
        if is_refused {
            release(&mut page);
        } else {
            fail_held(&mut page);
        }
        assert_reason(&mut page, &reason);
        let typed = control_value(&mut page, &tx_power());
        assert_eq!(typed.as_deref(), Some("25"), "{reason}: the text stays");
        given(&mut page, 1);
    }
}

// --- The other requests that carry several fields --------------------------------------------------

/// The choice of the activity, a select, or the QSO exchange beside it, an input.
fn activity(kind: &str) -> String {
    a(&format!(
        "{} {kind}{}",
        part("controls"),
        act("set_special_activity")
    ))
}

fn set_activity(special_activity: Activity, qso_exchange: &str) -> StationAct {
    StationAct::SetSpecialActivity(SetSpecialActivity {
        special_activity,
        qso_exchange: Some(qso_exchange.into()),
    })
}

/// Field Day with the exchange 1B EMA; this first change is given and waits for its answer.
fn activity_waits(first: impl FnOnce(&mut Page)) -> Page {
    let mut page = open(with_station(
        base_with(StationValue::SpecialActivity(Activity::FieldDay)),
        StationValue::QsoExchange(Some("1B EMA".into())),
    ));
    hold(&mut page, "set_special_activity");
    first(&mut page);
    page.one_post();
    page
}

fn type_exchange(page: &mut Page, text: &str) {
    type_in(page, &activity("input"), text);
}

fn choose_rtty(page: &mut Page) {
    pick(page, &activity("select"), "RTTY Roundup");
}

// Proves: TC-073-001-P
// Factor: secondChange=otherLogField; of the activity and its QSO exchange, from the requirement
// Factor: secondChange=sameValueAgain; of the QSO exchange, from the requirement
#[test]
fn the_activity_and_its_exchange_do_not_take_each_other_back() {
    type Change = fn(&mut Page);
    let runs: [(Change, Change, StationAct); 3] = [
        (
            |page| type_exchange(page, "2A WWA"),
            choose_rtty,
            set_activity(Activity::Rtty, "2A WWA"),
        ),
        (
            choose_rtty,
            |page| type_exchange(page, "579 NH"),
            set_activity(Activity::Rtty, "579 NH"),
        ),
        (
            |page| type_exchange(page, "3A ORG"),
            |page| type_exchange(page, "2A WWA"),
            set_activity(Activity::FieldDay, "2A WWA"),
        ),
    ];
    for (first, second, both) in runs {
        let mut page = activity_waits(first);
        second(&mut page);
        given(&mut page, 1);
        release(&mut page);
        assert_eq!(given(&mut page, 2)[1].station_act(), both);
    }
}

/// A halt waits for nothing, and the change that waits is still given after it.
// Proves: TC-073-001-P
// Factor: secondChange=sameValueAgain; a halt while the second waits, from the requirement
#[test]
fn a_halt_is_given_at_once_while_a_change_waits() {
    for halt in [
        a(&act("halt_qso")),
        shack_at(&act("emergency_halt_request")),
    ] {
        let mut page = activity_waits(|page| type_exchange(page, "3A ORG"));
        type_exchange(&mut page, "2A WWA");
        given(&mut page, 1);
        page.click(&halt);
        let posts = given(&mut page, 2);
        assert!(posts[1].name.contains("halt"), "{}", posts[1].name);
        release(&mut page);
        let posts = given(&mut page, 3);
        assert_eq!(
            posts[2].station_act(),
            set_activity(Activity::FieldDay, "2A WWA")
        );
    }
}

/// A band, and the OperatingMode chosen back to the one the settings still give.
// Proves: TC-073-001-P
// Factor: secondChange=sameValueAgain; of the band and the OperatingMode, from the requirement
#[test]
fn a_band_or_a_mode_chosen_again_waits_for_the_first_choice() {
    for (name, member, first, second) in [
        ("choose_band", "band", "40m", "15m"),
        ("set_operating_mode", "operating_mode", "ft4", "ft8"),
    ] {
        let mut page = open_base();
        hold(&mut page, name);
        page.choose(&a(&act(name)), first);
        page.one_post();
        page.choose(&a(&act(name)), second);
        given(&mut page, 1);
        release(&mut page);
        let posts = given(&mut page, 2);
        assert_eq!(posts[1].name, name);
        assert_eq!(body_text(&posts[1], member).as_deref(), Some(second));
    }
}

/// The tab of this section of the shack whose first SaveShack is given and waits for its answer.
fn shack_change_waits(section: &str, value: ShackValue, first: impl FnOnce(&mut Page)) -> Page {
    let mut page = opened(section, shack_with(vec![value]));
    hold(&mut page, "save_shack");
    first(&mut page);
    page.one_post();
    page
}

/// The second change is given once the first is answered; the act.
#[track_caller]
fn second_given(page: &mut Page, second: impl FnOnce(&mut Page)) -> ShackAct {
    second(page);
    given(page, 1);
    release(page);
    given(page, 2)[1].shack_act()
}

fn header(club: Option<&str>, operators: Option<&str>) -> Box<CabrilloHeader> {
    Box::new(CabrilloHeader {
        location: None,
        contest_name: None,
        header_callsign: None,
        category_operator: None,
        category_transmitter: None,
        category_power: None,
        category_assisted: None,
        category_band: None,
        claimed_score: None,
        operators: operators.map(str::to_owned),
        club: club.map(str::to_owned),
        operator_name: None,
        address1: None,
        address2: None,
    })
}

// Proves: TC-073-001-P
// Factor: secondChange=otherLogField; of the Cabrillo header, from the requirement
// Factor: secondChange=sameValueAgain; of the Cabrillo header, from the requirement
#[test]
fn two_fields_of_the_cabrillo_header_do_not_take_each_other_back() {
    let club = setting("cabrillo_header.club");
    for (field, text, both) in [
        (
            "cabrillo_header.operators",
            "HB9ABC",
            header(Some("USKA"), Some("HB9ABC")),
        ),
        ("cabrillo_header.club", "DARC", header(Some("DARC"), None)),
    ] {
        let value = ShackValue::CabrilloHeader(header(None, None));
        let mut page = shack_change_waits("files", value, |page| type_in(page, &club, "USKA"));
        let act = second_given(&mut page, |page| type_in(page, &setting(field), text));
        assert_eq!(act, save(SettingChange::CabrilloHeader(both)), "{field}");
    }
}

fn external_log(address: &str) -> UDPTarget {
    UDPTarget {
        address: address.into(),
        port: 2237,
        enabled: true,
        messages: vec![UDPMessage::QsoLogged],
        multicast_ttl: 1,
        multicast_interface: None,
    }
}

/// The addresses of the external logs the act gives, in their order.
#[track_caller]
fn log_addresses(act: ShackAct) -> Vec<String> {
    let ShackAct::SaveShack(save) = act else {
        panic!("a SaveShack: {act:?}");
    };
    match save.changes.as_slice() {
        [SettingChange::UdpTargets(logs)] => logs.iter().map(|log| log.address.clone()).collect(),
        other => panic!("one change of udpTargets: {other:?}"),
    }
}

/// An external log is added, at the values its Add gives it.
pub fn add_log(page: &mut Page) {
    page.click(&format!(
        "{} [data-section=\"files\"] {}",
        drawer(),
        control("save")
    ));
}

/// The delete control in the row of the external log at this place is pressed.
fn delete_log(page: &mut Page, at: usize) {
    page.eval(&format!(
        "(() => {{ let row = __wsjtRust.one({}); const remove = '[data-control=\"delete\"]'; \
         while (!row.querySelector(remove)) row = row.parentElement; \
         row.querySelector(remove).click(); }})()",
        quoted(&setting(&format!("udp_targets[{at}].address")))
    ));
    page.settle();
}

/// The first change is the address of the first of two logs, or an Add; the second changes the other
/// row, adds one or deletes one. An added one stands at 127.0.0.1.
// Proves: TC-073-001-P
// Factor: secondChange=otherLogField; of the external logs, from the requirement
#[test]
fn changes_of_the_external_logs_do_not_take_each_other_back() {
    let address = |at: usize| setting(&format!("udp_targets[{at}].address"));
    let logs = || ShackValue::UdpTargets(vec![external_log("10.0.0.1"), external_log("10.0.0.2")]);
    let changed = || {
        shack_change_waits("files", logs(), |page| {
            type_in(page, &address(1), "10.0.0.7");
        })
    };
    let mut page = changed();
    let act = second_given(&mut page, |page| type_in(page, &address(2), "10.0.0.8"));
    assert_eq!(log_addresses(act), ["10.0.0.7", "10.0.0.8"], "changed");
    drop(page);

    let mut page = changed();
    let act = second_given(&mut page, add_log);
    assert_eq!(
        log_addresses(act),
        ["10.0.0.7", "10.0.0.2", "127.0.0.1"],
        "added"
    );
    drop(page);

    let mut page = changed();
    let act = second_given(&mut page, |page| delete_log(page, 2));
    assert_eq!(log_addresses(act), ["10.0.0.7"], "deleted");
    drop(page);

    let mut page = shack_change_waits("files", logs(), add_log);
    let act = second_given(&mut page, add_log);
    assert_eq!(
        log_addresses(act),
        ["10.0.0.1", "10.0.0.2", "127.0.0.1", "127.0.0.1"],
        "each of two added"
    );
}

/// The name of the first location is given, and before its answer the second row is changed or
/// deleted, or a third location added.
// Proves: TC-073-001-P
// Factor: secondChange=otherLogField; of the LoTWStationLocations, from the requirement
#[test]
fn changes_of_the_station_locations_do_not_take_each_other_back() {
    let new = location("DL/HB9BLA", "Black Forest");
    let with = |change: &dyn Fn(&mut Vec<LoTWStationLocation>)| {
        let mut all = two_locations();
        all[0].name = "Bern".into();
        change(&mut all);
        save(SettingChange::LotwStationLocations(all))
    };
    type Second = fn(&mut Page);
    let runs: [(&str, Second, ShackAct); 3] = [
        (
            "changed",
            |page| type_in(page, &location_field(2, "name"), "Jura"),
            with(&|all| all[1].name = "Jura".into()),
        ),
        (
            "added",
            |page| {
                page.fill(&new_location("Callsign"), "DL/HB9BLA");
                page.fill(&new_location("Name"), "Black Forest");
                page.click(&location_control("add"));
            },
            with(&|all| all.push(new.clone())),
        ),
        (
            "deleted",
            |page| delete_location(page, 2),
            with(&|all| {
                all.remove(1);
            }),
        ),
    ];
    for (what, second, both) in runs {
        let value = ShackValue::LotwStationLocations(two_locations());
        let mut page = shack_change_waits("files", value, |page| {
            type_in(page, &location_field(1, "name"), "Bern");
        });
        assert_eq!(second_given(&mut page, second), both, "{what}");
    }
}

/// The first change is refused: the list given then holds the settings' own first row.
// Proves: TC-073-001-N
// Factor: secondChange=firstRefused; of the LoTWStationLocations, from the requirement
#[test]
fn a_refused_change_of_a_station_location_is_not_carried_on() {
    let value = ShackValue::LotwStationLocations(two_locations());
    let mut page = opened("files", shack_with(vec![value]));
    let mut asked = two_locations();
    asked[0].name = "Bern".into();
    let refused = AnswerItem::SettingsRefused(SettingsRefused {
        request: SettingsRequest::SaveShack(SaveShack {
            expected_revision: None,
            changes: vec![SettingChange::LotwStationLocations(asked)],
        }),
        reason: SettingsRefusal::InvalidSettings,
        field: Some("lotwStationLocations[1].name".into()),
        what_runs: None,
    });
    hold_with(&mut page, "save_shack", &refused);
    type_in(&mut page, &location_field(1, "name"), "Bern");
    page.one_post();
    let act = second_given(&mut page, |page| {
        type_in(page, &location_field(2, "name"), "Jura");
    });
    let mut all = two_locations();
    all[1].name = "Jura".into();
    assert_eq!(act, save(SettingChange::LotwStationLocations(all)));
}

/// The operator detaches a station's StationUI by its tab's control.
pub fn detach(page: &mut Page, station: &str) {
    page.eval(&format!(
        "__wsjtRust.one({}).click()",
        quoted(&shack_at(&format!(
            "{}[data-station=\"{station}\"]",
            control("detach")
        )))
    ));
    page.settle();
}

/// The base shack with stations A and B active.
pub fn two_stations(shack: Vec<ShackValue>) -> Opening {
    let letters = ShackValue::AttachedLetters(vec!["A".into(), "B".into()]);
    let mut opening = Opening::new(with_shack(shack, letters), station_base(A));
    let b = StationLetter::B;
    opening.stations.push((b, station_base(b), Vec::new()));
    opening
}

// Proves: TC-073-001-P
// Factor: secondChange=otherLogField; of the places of the StationUIs, from the requirement
#[test]
fn two_station_uis_detached_in_quick_succession_both_keep_their_place() {
    let mut page = Page::open(two_stations(shack_base()));
    hold(&mut page, "save_shack");
    detach(&mut page, "A");
    page.one_post();
    let act = second_given(&mut page, |page| detach(page, "B"));
    let ShackAct::SaveShack(save) = act else {
        panic!("a SaveShack: {act:?}");
    };
    let [SettingChange::StationUIPlaces(places)] = save.changes.as_slice() else {
        panic!("one change of stationUIPlaces: {:?}", save.changes);
    };
    for station in ["A", "B"] {
        assert!(
            places
                .iter()
                .any(|one| one.station_letter == station && one.detached),
            "{station} in {places:?}"
        );
    }
}

// --- A single setting and its revision -------------------------------------------------------------

/// The settings' revision before the first change.
const REVISION: i64 = 7;

/// The revision the act expects; none where it names none.
fn expected(post: &Post) -> Option<i64> {
    match post.shack_act() {
        ShackAct::SaveShack(save) => save.expected_revision,
        other => panic!("a SaveShack: {other:?}"),
    }
}

/// The one change of the act.
fn change(post: &Post) -> SettingChange {
    match post.shack_act() {
        ShackAct::SaveShack(mut save) if save.changes.len() == 1 => save.changes.remove(0),
        other => panic!("a SaveShack of one change: {other:?}"),
    }
}

/// The settings take the first change and count it. The answer and the new values go two ways, so
/// either can come first: the second change never goes with the revision before the first.
// Proves: TC-073-001-P
// Factor: secondChange=sameValueAgain; of a single setting, from the requirement
#[test]
fn a_setting_changed_twice_is_not_given_with_the_revision_before_the_first() {
    for is_answer_first in [true, false] {
        let mut page = opened("shack", shack_with(vec![ShackValue::Revision(REVISION)]));
        hold(&mut page, "save_shack");
        type_in(&mut page, &setting("callsign"), "HB9XYZ");
        assert_eq!(expected(&page.one_post()), Some(REVISION));
        type_in(&mut page, &setting("callsign"), "HB9ABC");
        given(&mut page, 1);
        let taken = vec![
            ShackValue::Callsign("HB9XYZ".into()),
            ShackValue::Revision(REVISION + 1),
        ];
        if is_answer_first {
            release(&mut page);
            page.shack(taken);
        } else {
            page.shack(taken);
            given(&mut page, 1);
            release(&mut page);
        }
        let posts = given(&mut page, 2);
        assert_eq!(change(&posts[1]), SettingChange::Callsign("HB9ABC".into()));
        assert_ne!(
            expected(&posts[1]),
            Some(REVISION),
            "the answer first: {is_answer_first}"
        );
    }
}

/// The settings give the switch as on before the first change is answered, so the second click
/// switches it off.
// Proves: TC-073-001-P
// Factor: secondChange=sameValueAgain; of a switch, from the requirement
#[test]
fn a_switch_changed_twice_waits_and_goes_with_the_revision_after_the_first() {
    let shack = vec![
        ShackValue::Revision(REVISION),
        ShackValue::RetainTxPower(false),
    ];
    let mut page = opened("shack", shack_with(shack));
    hold(&mut page, "save_shack");
    page.click(&setting("retain_tx_power"));
    assert_eq!(change(&page.one_post()), SettingChange::RetainTxPower(true));
    page.shack(vec![
        ShackValue::RetainTxPower(true),
        ShackValue::Revision(REVISION + 1),
    ]);
    page.settle();
    page.click(&setting("retain_tx_power"));
    given(&mut page, 1);
    release(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(change(&posts[1]), SettingChange::RetainTxPower(false));
    assert_ne!(expected(&posts[1]), Some(REVISION));
}

// --- Settings closed, and opened again, while a change waits ----------------------------------------

/// A shack at `REVISION` with these values, and the problem entries that open Settings at files and at
/// radio, whichever change is awaited there; that of files shows only beside a station location.
fn shack_with_entries(values: Vec<ShackValue>) -> Vec<ShackValue> {
    let log = LogWithoutStationLocation {
        callsign: "DL/HB9BLA".into(),
        not_sent: 1,
    };
    let mut all = vec![
        ShackValue::Revision(REVISION),
        ShackValue::LotwStationLocations(two_locations()),
        ShackValue::LogsWithoutStationLocation(vec![log]),
        ShackValue::Warnings(vec![LevelWarning::AlcHigh]),
    ];
    all.extend(values);
    shack_with(all)
}

fn close_settings(page: &mut Page) {
    page.key(Key::Escape, 0);
    assert!(!page.exists(&drawer()), "Settings is closed");
}

/// Settings is closed and opened again at the tab of this problem.
fn reopen_at(page: &mut Page, problem: &str) {
    close_settings(page);
    page.click(&shack_at(&entry(problem)));
    assert!(page.visible(&drawer()), "Settings is open again");
}

/// The socket is lost, and a new one gives this shack.
fn new_socket_with(page: &mut Page, shack: Vec<ShackValue>) {
    page.eval("__wsjtRust.lose()");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.give_opening(&Opening::new(shack, station_base(A)));
}

fn full_header(club: Option<&str>, operators: Option<&str>) -> Box<CabrilloHeader> {
    Box::new(CabrilloHeader {
        location: Some("AG".into()),
        operator_name: Some("Hans Muster".into()),
        address1: Some("Musterweg 1".into()),
        ..*header(club, operators)
    })
}

/// The new socket gives no value of a closed tab. The header given is the last one known, with the
/// revision it was of: where the settings have counted another change since, they refuse it.
// Proves: TC-073-001-N
// Factor: secondChange=firstRefused; of the Cabrillo header with Settings closed and a new socket, from the requirement
#[test]
fn a_header_field_that_waits_over_a_new_socket_leaves_the_other_fields_as_they_were() {
    for revision in [REVISION, REVISION + 1] {
        let shack = |revision| {
            let given = ShackValue::CabrilloHeader(full_header(None, None));
            with_shack(shack_with(vec![given]), ShackValue::Revision(revision))
        };
        let mut page = opened("files", shack(REVISION));
        hold(&mut page, "save_shack");
        type_in(&mut page, &setting("cabrillo_header.club"), "USKA");
        type_in(&mut page, &setting("cabrillo_header.operators"), "HB9ABC");
        given(&mut page, 1);
        close_settings(&mut page);
        new_socket_with(&mut page, shack(revision));
        fail_held(&mut page);
        let posts = given(&mut page, 2);
        let whole = full_header(None, Some("HB9ABC"));
        assert_eq!(change(&posts[1]), SettingChange::CabrilloHeader(whole));
        assert_eq!(expected(&posts[1]), Some(REVISION), "given: {revision}");
    }
}

/// The first is taken: the second carries it, with the revision after it.
// Proves: TC-073-001-P
// Factor: secondChange=otherLogField; of the Cabrillo header with Settings closed and a new socket, from the requirement
#[test]
fn a_header_field_that_waits_over_a_new_socket_carries_the_one_taken_meanwhile() {
    let shack = shack_with_entries(vec![ShackValue::CabrilloHeader(full_header(None, None))]);
    let mut page = opened("files", shack.clone());
    hold(&mut page, "save_shack");
    type_in(&mut page, &setting("cabrillo_header.club"), "USKA");
    type_in(&mut page, &setting("cabrillo_header.operators"), "HB9ABC");
    close_settings(&mut page);
    new_socket_with(&mut page, shack);
    release(&mut page);
    let posts = given(&mut page, 2);
    let whole = full_header(Some("USKA"), Some("HB9ABC"));
    assert_eq!(change(&posts[1]), SettingChange::CabrilloHeader(whole));
    assert_eq!(expected(&posts[1]), Some(REVISION + 1));
}

/// Another page changes the header while Settings is closed, which only the revision tells: the
/// change goes with the revision it was made from, so that the settings refuse it.
// Proves: TC-073-001-N
// Factor: secondChange=firstRefused; another page changes the header while Settings is closed, from the requirement
#[test]
fn a_header_field_that_waits_overwrites_no_change_of_another_page() {
    let header = ShackValue::CabrilloHeader(full_header(None, None));
    let mut page = opened("files", shack_with_entries(vec![header]));
    hold(&mut page, "save_shack");
    type_in(&mut page, &setting("cabrillo_header.club"), "USKA");
    type_in(&mut page, &setting("cabrillo_header.operators"), "HB9ABC");
    close_settings(&mut page);
    page.shack(vec![ShackValue::Revision(REVISION + 1)]);
    fail_held(&mut page);
    let posts = given(&mut page, 2);
    assert_eq!(expected(&posts[1]), Some(REVISION));
}

/// While a change of the strategies' editor waits, the tab files opened again shows the external logs
/// it had, and only the revision tells that another page has changed them. A change made then goes
/// with the revision of the list it was made from, so that the settings refuse it, or with the new
/// list.
// Proves: TC-073-001-N
// Factor: secondChange=firstRefused; another page changes the external logs while the editor keeps the tab files from being asked for, from the requirement
#[test]
fn a_change_of_an_external_log_shown_from_before_overwrites_no_change_of_another_page() {
    let address = |at: usize| setting(&format!("udp_targets[{at}].address"));
    let logs =
        |second| ShackValue::UdpTargets(vec![external_log("10.0.0.1"), external_log(second)]);
    let mut settings = editor::Settings::with_own();
    let shack = settings.in_shack(shack_with_entries(vec![logs("10.0.0.2")]));
    let mut page = opened("files", shack);
    page.click(&tab("strategies"));
    editor::choose_entry(&mut page, editor::OWN);
    hold_with(&mut page, "update_entry", &editor::taken());
    editor::enter(&mut page, "auto_keys.retry_minutes", "12");
    editor::enter(&mut page, "auto_keys.cq_calls", "7");
    let first = given(&mut page, 1)[0].shack_act();
    close_settings(&mut page);
    page.shack(vec![logs("10.0.0.9"), ShackValue::Revision(REVISION + 1)]);
    page.settle();
    page.click(&shack_at(&entry("lotw_station_location_missing")));
    assert_eq!(tab_shown(&mut page), "files");
    let asked = page.tabs_asked();
    assert_eq!(
        asked.last().map(String::as_str),
        Some("settings.strategies"),
        "inconclusive: the tab files is asked for already"
    );
    let shown = control_value(&mut page, &address(2));
    assert_eq!(shown.as_deref(), Some("10.0.0.2"), "from before");

    type_in(&mut page, &address(1), "10.0.0.7");
    settings.keep(first);
    release(&mut page);
    // The other page's change counts in the revision, which this TestFake does not know.
    let mut values = settings.values();
    values.retain(|value| !matches!(value, ShackValue::Revision(_)));
    page.shack(values);
    page.settle();
    let posts = page.posts();
    let saves: Vec<&Post> = posts.iter().filter(|p| p.name == "save_shack").collect();
    assert_eq!(saves.len(), 1, "given once: {posts:?}");
    let given_logs = log_addresses(saves[0].shack_act());
    match expected(saves[0]) {
        Some(REVISION) => assert_eq!(given_logs, ["10.0.0.7", "10.0.0.2"], "refused"),
        Some(revision) => {
            assert_eq!(revision, REVISION + 1);
            assert_eq!(given_logs, ["10.0.0.7", "10.0.0.9"], "the new list");
        }
        None => panic!("no revision, with {given_logs:?}"),
    }
}

/// The name of the first location is given, that of the second may wait, and after Settings was
/// closed and opened again the second callsign is changed.
// Proves: TC-073-001-P
// Factor: secondChange=otherLogField; of the LoTWStationLocations with Settings opened again, from the requirement
#[test]
fn changes_of_the_station_locations_hold_over_settings_opened_again() {
    for has_second in [false, true] {
        let value = ShackValue::LotwStationLocations(two_locations());
        let mut page = opened("files", shack_with_entries(vec![value]));
        hold(&mut page, "save_shack");
        type_in(&mut page, &location_field(1, "name"), "Bern");
        let mut all = two_locations();
        all[0].name = "Bern".into();
        if has_second {
            type_in(&mut page, &location_field(2, "name"), "Jura");
            all[1].name = "Jura".into();
        }
        reopen_at(&mut page, "lotw_station_location_missing");
        type_in(&mut page, &location_field(2, "callsign"), "HB9BLA/M");
        all[1].callsign = "HB9BLA/M".into();
        given(&mut page, 1);
        release(&mut page);
        let posts = given(&mut page, 2);
        assert_eq!(
            change(&posts[1]),
            SettingChange::LotwStationLocations(all),
            "a second waits: {has_second}"
        );
        assert_eq!(expected(&posts[1]), Some(REVISION + 1));
    }
}

/// The settings have taken the first name, and the tab opened again still gives the list and the
/// revision from before it.
// Proves: TC-073-001-E
// Factor: secondChange=otherLogField; of the LoTWStationLocations, the first taken and not given back at the reopening, from the requirement
#[test]
fn a_location_taken_and_not_given_back_is_carried_after_settings_is_opened_again() {
    let value = ShackValue::LotwStationLocations(two_locations());
    let mut page = opened("files", shack_with_entries(vec![value]));
    type_in(&mut page, &location_field(1, "name"), "Bern");
    given(&mut page, 1);
    reopen_at(&mut page, "lotw_station_location_missing");
    type_in(&mut page, &location_field(2, "name"), "Jura");
    let mut all = two_locations();
    all[0].name = "Bern".into();
    all[1].name = "Jura".into();
    let posts = given(&mut page, 2);
    assert_eq!(change(&posts[1]), SettingChange::LotwStationLocations(all));
}

/// An address changed, one that waits, and after the reopening an Add; an Add before the closing
/// that waits counts beside the one after it.
// Proves: TC-073-001-P
// Factor: secondChange=otherLogField; of the external logs with Settings opened again, from the requirement
#[test]
fn changes_of_the_external_logs_hold_over_settings_opened_again() {
    let address = |at: usize| setting(&format!("udp_targets[{at}].address"));
    let logs = ShackValue::UdpTargets(vec![external_log("10.0.0.1"), external_log("10.0.0.2")]);
    let mut page = opened("files", shack_with_entries(vec![logs]));
    hold(&mut page, "save_shack");
    type_in(&mut page, &address(1), "10.0.0.7");
    type_in(&mut page, &address(2), "10.0.0.8");
    add_log(&mut page);
    reopen_at(&mut page, "lotw_station_location_missing");
    add_log(&mut page);
    given(&mut page, 1);
    release(&mut page);
    let act = given(&mut page, 2)[1].shack_act();
    assert_eq!(
        log_addresses(act),
        ["10.0.0.7", "10.0.0.8", "127.0.0.1", "127.0.0.1"]
    );
}

/// The second change of the dial names the working frequency by its key after the first.
// Proves: TC-073-001-P
// Factor: secondChange=sameValueAgain; of a working frequency with Settings opened again, from the requirement
#[test]
fn a_working_frequency_changed_again_after_settings_is_opened_again_is_named_as_it_is_then() {
    let mut page = opened("radio", shack_with_entries(vec![working_frequencies()]));
    hold(&mut page, "update_entry");
    type_in(&mut page, &first_dial(), "14.075");
    page.one_post();
    reopen_at(&mut page, "alc_high");
    type_in(&mut page, &first_dial(), "14.076");
    given(&mut page, 1);
    release(&mut page);
    let ShackAct::UpdateEntry(update) = given(&mut page, 2)[1].shack_act() else {
        panic!("an UpdateEntry");
    };
    assert_eq!(update.key, "FT8 20m 14075000");
    assert_eq!(update.expected_revision, Some(REVISION + 1));
    let dial = update.frequency.map(|one| one.dial_frequency_hz);
    assert_eq!(dial, Some(14_076_000));
}

/// The reason shows at the field, in the tab that is open again ('CL-010-16').
// Proves: TC-073-001-N
// Factor: outcome=refused; of a setting with Settings opened again, from the requirement
#[test]
fn a_change_refused_once_settings_is_open_again_shows_at_its_field() {
    let value = ShackValue::LotwStationLocations(two_locations());
    let mut page = opened("files", shack_with_entries(vec![value]));
    hold(&mut page, "save_shack");
    type_in(&mut page, &location_field(2, "name"), "Jura");
    page.one_post();
    reopen_at(&mut page, "lotw_station_location_missing");
    fail_held(&mut page);
    let at_field = format!(
        "{} [data-refusal=\"lotw_station_locations[2].name\"]",
        drawer()
    );
    assert_eq!(page.shown_text(&at_field), NO_ANSWER);
    let line = page.text(&shack_at(&line("result"))).unwrap_or_default();
    assert_eq!(line, "", "at the field alone");
}

/// The settings may have taken the first unseen, or not: the second goes with the revision they have
/// given by then.
// Proves: TC-073-001-N
// Factor: secondChange=sameValueAgain; the first gets no answer, from the requirement
#[test]
fn after_a_change_without_an_answer_the_second_goes_with_the_revision_given_by_then() {
    for revision in [REVISION, REVISION + 1] {
        let mut page = opened("shack", shack_with(vec![ShackValue::Revision(REVISION)]));
        hold(&mut page, "save_shack");
        type_in(&mut page, &setting("callsign"), "HB9XYZ");
        page.one_post();
        type_in(&mut page, &setting("callsign"), "HB9ABC");
        page.shack(vec![ShackValue::Revision(revision)]);
        fail_held(&mut page);
        let posts = given(&mut page, 2);
        assert_eq!(change(&posts[1]), SettingChange::Callsign("HB9ABC".into()));
        assert_eq!(expected(&posts[1]), Some(revision));
    }
}
