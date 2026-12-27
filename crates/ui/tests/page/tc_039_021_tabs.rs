//! TC-039-021 'Every section of the shack's settings' (CL-227-01): the course of a tab, from its
//! opening over the change that waits for its answer to its closing, and the place of a refusal
//! (CL-010-16). The change that waits is held by the operator link's TestFake until `release`.

use crate::prelude::*;
use crate::tc_010_023_radio::{give_radio_list, ic705};
use crate::tc_010_027_new_settings as new_settings;
use crate::tc_039_021_shack_settings::{
    asks_before_leaving, first_dial, new_wanted, not_signed_counts, not_signed_lines,
    not_signed_place, not_signed_qso, opened, refusal, save, section, setting, shack_with,
    two_locations, type_in, wanted, working_frequencies,
};
use crate::tc_073_001_request::{fail_held, given, hold, station_settings, tx_power};
use crate::tc_097_020_editor as editor;
use wsjt_rust_radiocontroller::{LevelMode, SetAudioDrive, SetTxPower};
use wsjt_rust_settings::{
    BandLevel, BandPower, ListAudioEndpoints, ResetFrequencies, SaveShack, SettingChange,
    SettingsFailed, SettingsFailure, SettingsRefusal, SettingsRefused, SettingsRequest,
    SettingsTaken, UDPMessage, UDPTarget, UpdateCountryFile, UpdateMostWanted,
};
use wsjt_rust_shacklog::LogWithoutStationLocation;
use wsjt_rust_ui::{AnswerItem, ShackAct};

/// The change of the callsign the tests wait for.
const TYPED: &str = "HB9XYZ";

fn callsign_request() -> SettingsRequest {
    SettingsRequest::SaveShack(SaveShack {
        expected_revision: None,
        changes: vec![SettingChange::Callsign(TYPED.into())],
    })
}

fn taken() -> AnswerItem {
    AnswerItem::SettingsTaken(SettingsTaken {
        request: callsign_request(),
    })
}

/// A refusal of the settings with this reason, naming this field.
fn refused(reason: SettingsRefusal, field: Option<&str>) -> AnswerItem {
    AnswerItem::SettingsRefused(SettingsRefused {
        request: callsign_request(),
        reason,
        field: field.map(Into::into),
        what_runs: None,
    })
}

fn reason_of(answer: &AnswerItem) -> String {
    answer.message().expect("its reason").to_owned()
}

/// The text of the ShackUI's result line.
pub fn result(page: &mut Page) -> String {
    page.text(&shack_at(&line("result"))).unwrap_or_default()
}

/// The callsign typed and not given yet, in the tab shack.
fn callsign_typed() -> Page {
    let mut page = opened("shack", shack_base());
    page.fill(&setting("callsign"), TYPED);
    page.assert_no_post();
    page
}

/// The tabs asked for that wait for the answer to a change.
pub fn waiting(page: &mut Page) -> Vec<String> {
    match page.eval(&format!(
        "__wsjtRust.all({}).map(e => e.dataset.choice)",
        quoted(&format!(
            "{} {}[data-waiting]",
            drawer(),
            control("section")
        ))
    )) {
        Json::Array(tabs) => tabs
            .into_iter()
            .map(|t| match t {
                Json::String(t) => t,
                other => other.text(),
            })
            .collect(),
        other => panic!("the tabs: {}", other.text()),
    }
}

/// Whether the control shows that its value is not known, and takes no change.
fn is_unknown(page: &mut Page, selector: &str) -> bool {
    let disabled = page.disabled(selector) == Some(true);
    let marked = page.attr(selector, "data-unknown").is_some();
    assert_eq!(disabled, marked, "{selector}: disabled as it is not known");
    marked
}

// --- The values of a tab ----------------------------------------------------------------------------

// Proves: TC-039-021-N
// Factor: course=valuesNotCome
#[test]
fn a_tab_takes_no_change_until_its_values_come() {
    let mut page = open_shack(shack_base());
    page.hold_tabs(true);
    open_tab(&mut page, "shack");
    assert_eq!(page.tabs_asked(), ["settings.shack"]);
    let settings = page.eval(&format!(
        "__wsjtRust.all({}).map(e => e.dataset.setting)",
        quoted(&format!("{} [data-setting]", section("shack")))
    ));
    let Json::Array(settings) = settings else {
        panic!("the settings of the tab");
    };
    assert!(settings.len() >= 9, "each value of the tab: {settings:?}");
    for path in settings {
        let Json::String(path) = path else {
            panic!("a path");
        };
        assert!(is_unknown(&mut page, &setting(&path)), "{path}");
    }
    page.answer_tab();
    assert!(!is_unknown(&mut page, &setting("callsign")));
    assert_eq!(
        control_value(&mut page, &setting("callsign")).as_deref(),
        Some("HB9BLA")
    );
}

/// A collection that is not known takes no new member, and its place says that it is not known; a
/// value given at the opening shows meanwhile.
// Proves: TC-039-021-N
// Factor: section=radio, course=valuesNotCome
#[test]
fn a_collection_takes_no_new_member_until_it_comes() {
    let mut page = open_shack(shack_with(vec![working_frequencies()]));
    page.hold_tabs(true);
    open_tab(&mut page, "radio");
    let add = format!(
        "{} button{}",
        section("radio"),
        act_choice("create_entry", "working_frequencies")
    );
    assert_eq!(page.disabled(&add), Some(true));
    let text = page.shown_text(&section("radio"));
    assert!(text.contains("not known"), "{text}");
    assert!(!page.exists(&first_dial()));
    assert!(
        chosen_text(&mut page, &setting("radio")).contains("IC-7300"),
        "the radio, given at the opening"
    );
    page.answer_tab();
    assert_eq!(page.disabled(&add), Some(false));
    assert!(page.exists(&first_dial()));
}

/// Their number is given at the opening, the QSOs themselves with the tab: until these come nothing
/// is said to be left out of them.
// Proves: TC-039-021-N
// Factor: section=files, notSigned=moreThanShown, course=valuesNotCome
#[test]
fn the_qsos_not_signed_show_as_not_known_until_the_values_of_the_tab_come() {
    let qsos = vec![not_signed_qso("HB9BLA", "K1ABC", Some("20m"))];
    let mut page = open_shack(shack_with(vec![
        not_signed_counts(&[("HB9BLA", 3)]),
        ShackValue::LotwNotSignedQsos(qsos),
    ]));
    page.hold_tabs(true);
    open_tab(&mut page, "files");
    let text = page.shown_text(&not_signed_place());
    assert!(text.contains("not known"), "{text}");
    assert!(!text.contains("more"), "{text}");
    page.answer_tab();
    let text = page.shown_text(&not_signed_place());
    assert!(!text.contains("not known"), "{text}");
    let lines = not_signed_lines(&mut page, "HB9BLA");
    assert!(lines[0].contains("K1ABC"), "{lines:?}");
    assert_eq!(lines[1..], ["and 2 more"]);
}

// Proves: TC-039-021-P
// Factor: course=changedElsewhere
#[test]
fn a_change_another_page_makes_shows_in_the_open_tab() {
    let mut page = opened("shack", shack_base());
    page.shack(vec![ShackValue::Callsign("K1ABC".into())]);
    page.settle();
    assert_eq!(
        control_value(&mut page, &setting("callsign")).as_deref(),
        Some("K1ABC")
    );
    page.assert_no_post();
}

/// Of two tabs opened one after the other the answer for the first comes late: the second shows
/// what it showed before, and takes its own.
// Proves: TC-039-021-N
// Factor: section=radio, course=valuesNotCome
#[test]
fn an_answer_for_a_tab_left_meanwhile_shows_nothing_in_the_tab_now_open() {
    let mut page = open_shack(shack_with(vec![ShackValue::GuiClient(Some(
        "WSJTX-1".into(),
    ))]));
    page.hold_tabs(true);
    open_tab(&mut page, "radio");
    let of_radio = page.eval(
        "(() => { const m = __wsjtRust.records.sent.map(s => JSON.parse(s.text)) \
         .filter(m => m.type === 'settings.radio')[0]; return m.id; })()",
    );
    page.click(&tab("operating"));
    let before = page.shown_text(&section("operating"));
    page.push(&object(vec![
        ("v", Json::Number("1".into())),
        ("type", string("settings.subscription")),
        ("id", of_radio),
        ("section", string("radio")),
        (
            "values",
            object(vec![
                ("gui_client", string("WSJTX-1")),
                ("call_first", Json::Bool(true)),
            ]),
        ),
    ]));
    page.settle();
    assert_eq!(page.shown_text(&section("operating")), before);
    assert!(is_unknown(&mut page, &setting("call_first")));
    assert_eq!(page.uncaught(), Vec::<String>::new());
}

// --- Another tab asked for while a change waits -----------------------------------------------------

/// Leaving the field by the click gives the text; the tab asked for is marked and opens with the
/// answer.
// Proves: TC-039-021-P
// Factor: course=openedWhenAnswered
#[test]
fn another_tab_opens_once_the_change_of_the_field_left_is_answered() {
    let mut page = callsign_typed();
    hold_with(&mut page, "save_shack", &taken());
    page.click(&tab("radio"));
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::Callsign(TYPED.into()))
    );
    assert_eq!(tab_shown(&mut page), "shack", "it stays until the answer");
    assert_eq!(waiting(&mut page), ["radio"]);
    assert_eq!(page.tabs_asked(), ["settings.shack"]);
    release(&mut page);
    assert_eq!(tab_shown(&mut page), "radio");
    assert_eq!(waiting(&mut page), Vec::<String>::new());
    assert_eq!(page.tabs_asked(), ["settings.shack", "settings.radio"]);
    assert_eq!(page.posts().len(), 1);
}

/// The click on a tab after the change of this page has not been taken as said by `answer`: the tab
/// stays with the reason at the field, which shows the settings' value again; the next click opens
/// the other tab and gives nothing.
#[track_caller]
fn assert_kept(page: &mut Page, reason: &str) {
    page.click(&tab("radio"));
    page.one_post();
    page.settle();
    assert_eq!(tab_shown(page), "shack");
    assert_eq!(waiting(page), Vec::<String>::new());
    assert_eq!(page.shown_text(&refusal("callsign")), reason);
    assert_eq!(result(page), "", "at the field alone");
    assert_eq!(
        control_value(page, &setting("callsign")).as_deref(),
        Some("HB9BLA"),
        "the settings' value"
    );
    page.click(&tab("radio"));
    assert_eq!(tab_shown(page), "radio");
    assert_eq!(page.posts().len(), 1, "the next click gives nothing");
}

/// Also where the refusal names no field of the tab, and where the settings fail.
// Proves: TC-039-021-N
// Factor: change=refused, course=keptByRefusal
#[test]
fn a_refused_change_keeps_the_tab_with_its_reason_at_the_field() {
    let failed = AnswerItem::SettingsFailed(SettingsFailed {
        request: callsign_request(),
        reason: SettingsFailure::StorageUnavailable,
        detail: None,
    });
    for answer in [
        refused(SettingsRefusal::InvalidSettings, Some("callsign")),
        refused(SettingsRefusal::RevisionConflict, None),
        refused(SettingsRefusal::InvalidSettings, Some("web_bind")),
        failed,
    ] {
        let mut page = callsign_typed();
        answer_with(&mut page, "save_shack", &answer);
        assert_kept(&mut page, &reason_of(&answer));
    }
}

// Proves: TC-039-021-N
// Factor: change=refused, course=keptByRefusal
#[test]
fn a_change_without_an_answer_keeps_the_tab_and_says_so_at_the_field() {
    let mut page = callsign_typed();
    page.no_answer("save_shack");
    assert_kept(&mut page, "No answer from the server");
}

/// The refusal of a new member shows at its list, that of a member's change at the member's field.
// Proves: TC-039-021-N
// Factor: section=wantedAndContests, change=refused
#[test]
fn a_refusal_that_names_no_field_shows_where_its_change_was_made() {
    let conflict = refused(SettingsRefusal::RevisionConflict, None);
    let mut page = opened("wanted_and_contests", shack_with(vec![wanted()]));
    answer_with(&mut page, "create_entry", &conflict);
    let (field, add) = new_wanted();
    page.fill(&field, "3Y0J");
    page.click(&add);
    page.one_post();
    page.settle();
    assert_eq!(
        page.shown_text(&refusal("wanted_list")),
        reason_of(&conflict)
    );

    let mut page = opened("radio", shack_with(vec![working_frequencies()]));
    answer_with(&mut page, "update_entry", &conflict);
    page.fill(&first_dial(), "14.075000");
    page.key(Key::Enter, 0);
    page.one_post();
    page.settle();
    assert_eq!(
        page.shown_text(&refusal("working_frequencies[1].dial_frequency")),
        reason_of(&conflict)
    );
}

/// The transmitter twin takes no audio drive below its lowest and no power above 100 %, and changes
/// nothing: the request is answered, so the tab opens, and the value before shows again.
// Proves: TC-039-021-P
// Factor: section=radio, levelMode=manual, course=openedWhenAnswered
#[test]
fn a_level_or_a_power_the_twin_does_not_take_holds_back_no_tab() {
    let file = "radiocontroller/RadioController.sysml";
    let too_low = model_integer(file, "AudioDrive", "levelMinDb") - 1;
    let shack = shack_with(vec![
        ShackValue::LevelMode(LevelMode::Manual),
        ShackValue::AudioDrives(vec![BandLevel {
            band: "20m".into(),
            drive_db: -12,
        }]),
        ShackValue::TxPowers(vec![BandPower {
            band: "20m".into(),
            power_pct: 80,
        }]),
    ]);
    let level = ShackAct::SetAudioDrive(SetAudioDrive {
        band: "20m".into(),
        drive_db: too_low,
    });
    let power = ShackAct::SetTxPower(SetTxPower {
        band: "20m".into(),
        power_pct: 101,
    });
    for (path, typed, given, own) in [
        ("audio_drives.20m", too_low.to_string(), level, "-12"),
        ("tx_powers.20m", "101".to_owned(), power, "80"),
    ] {
        let mut page = opened("radio", shack.clone());
        page.fill(&setting(path), &typed);
        page.click(&tab("display"));
        assert_eq!(page.one_post().shack_act(), given);
        page.settle();
        assert_eq!(tab_shown(&mut page), "display", "{path}");
        page.click(&tab("radio"));
        assert_eq!(
            control_value(&mut page, &setting(path)).as_deref(),
            Some(own)
        );
    }
}

/// Enter gives the text, and the click after it gives nothing more, whether the answer has come or
/// not.
// Proves: TC-039-021-P
// Factor: course=openedWhenAnswered
#[test]
fn enter_and_then_a_click_on_a_tab_give_one_request() {
    let mut page = callsign_typed();
    page.key(Key::Enter, 0);
    page.one_post();
    page.click(&tab("radio"));
    assert_eq!(tab_shown(&mut page), "radio");
    assert_eq!(page.posts().len(), 1);

    let mut page = callsign_typed();
    hold_with(&mut page, "save_shack", &taken());
    page.key(Key::Enter, 0);
    page.one_post();
    page.click(&tab("radio"));
    assert_eq!(tab_shown(&mut page), "shack", "the answer is open");
    assert_eq!(page.posts().len(), 1);
    release(&mut page);
    assert_eq!(tab_shown(&mut page), "radio");
    assert_eq!(page.posts().len(), 1);
}

/// The registration port typed as no number, in the tab radio, and what its field says then.
fn port_typed() -> (Page, &'static str) {
    let mut page = opened(
        "radio",
        shack_with(vec![ShackValue::FlexRegisterPort(Some(4994))]),
    );
    page.fill(&setting("flex_register_port"), "49x4");
    (page, "Registration port must be a number")
}

// Proves: TC-039-021-N
// Factor: section=radio, change=notANumber
#[test]
fn a_text_the_field_refused_at_enter_holds_back_no_tab() {
    let (mut page, reason) = port_typed();
    page.key(Key::Enter, 0);
    assert_eq!(page.shown_text(&refusal("flex_register_port")), reason);
    page.click(&tab("display"));
    assert_eq!(tab_shown(&mut page), "display");
    page.assert_no_post();
}

// Proves: TC-039-021-N
// Factor: section=radio, change=notANumber
#[test]
fn a_text_the_field_refuses_at_the_click_keeps_the_tab_until_the_next_click() {
    let (mut page, reason) = port_typed();
    page.click(&tab("display"));
    assert_eq!(tab_shown(&mut page), "radio");
    assert_eq!(page.shown_text(&refusal("flex_register_port")), reason);
    assert_eq!(
        control_value(&mut page, &setting("flex_register_port")).as_deref(),
        Some("4994")
    );
    page.click(&tab("display"));
    assert_eq!(tab_shown(&mut page), "display");
    page.assert_no_post();
}

// Proves: TC-039-021-P
// Factor: course=openedWhenAnswered
#[test]
fn of_two_tabs_asked_for_while_a_change_waits_the_last_opens() {
    let mut page = callsign_typed();
    hold_with(&mut page, "save_shack", &taken());
    page.click(&tab("radio"));
    page.click(&tab("files"));
    assert_eq!(waiting(&mut page), ["files"]);
    release(&mut page);
    assert_eq!(tab_shown(&mut page), "files");
    assert_eq!(page.tabs_asked(), ["settings.shack", "settings.files"]);
}

/// Every change waited for has its answer, not only the first.
// Proves: TC-039-021-N
// Factor: course=openedWhenAnswered
#[test]
fn a_tab_opens_only_when_every_change_has_its_answer() {
    let mut page = callsign_typed();
    hold_with(&mut page, "save_shack", &taken());
    page.key(Key::Enter, 0);
    page.fill(&setting("grid_locator"), "JN36");
    page.click(&tab("radio"));
    page.settle();
    assert_eq!(page.posts().len(), 2);
    assert_eq!(tab_shown(&mut page), "shack", "the first is not answered");
    release(&mut page);
    assert_eq!(tab_shown(&mut page), "radio");
}

/// The callsign given with Enter and held, corrected before its answer, and the tab radio asked for.
#[track_caller]
fn corrected_and_tab_asked_for(page: &mut Page) {
    for callsign in [TYPED, "HB9ABC"] {
        type_in(page, &setting("callsign"), callsign);
    }
    page.click(&tab("radio"));
    given(page, 1);
    assert_eq!(tab_shown(page), "shack");
    assert_eq!(waiting(page), ["radio"]);
}

// Proves: TC-039-021-P
// Factor: course=openedWhenAnswered; a further change of the field waits, from the requirement
#[test]
fn a_tab_opens_only_once_the_change_that_waited_is_answered_too() {
    let mut page = opened("shack", shack_base());
    hold(&mut page, "save_shack");
    hold(&mut page, "save_shack");
    corrected_and_tab_asked_for(&mut page);
    release(&mut page);
    given(&mut page, 2);
    assert_eq!(tab_shown(&mut page), "shack", "the second is not answered");
    assert_eq!(waiting(&mut page), ["radio"]);
    release(&mut page);
    assert_eq!(tab_shown(&mut page), "radio");
    given(&mut page, 2);
}

/// The outcome of the first does not show ('CL-073-01').
// Proves: TC-039-021-P
// Factor: change=refused, course=openedWhenAnswered; a refusal and a missing answer that do not show, from the requirement
#[test]
fn an_outcome_that_does_not_show_holds_back_no_tab() {
    for is_refused in [true, false] {
        let mut page = opened("shack", shack_base());
        let refusal = refused(SettingsRefusal::InvalidSettings, Some("callsign"));
        hold_with(&mut page, "save_shack", &refusal);
        corrected_and_tab_asked_for(&mut page);
        if is_refused {
            release(&mut page);
        } else {
            fail_held(&mut page);
        }
        given(&mut page, 2);
        assert_eq!(tab_shown(&mut page), "radio", "refused: {is_refused}");
        assert_eq!(result(&mut page), "", "refused: {is_refused}");
    }
}

// Proves: TC-039-021-N
// Factor: change=refused, course=keptByRefusal; the change that waited is refused, from the requirement
#[test]
fn a_change_refused_after_it_has_waited_keeps_the_tab() {
    let mut page = opened("shack", shack_base());
    hold(&mut page, "save_shack");
    let answer = refused(SettingsRefusal::InvalidSettings, Some("callsign"));
    answer_with(&mut page, "save_shack", &answer);
    corrected_and_tab_asked_for(&mut page);
    release(&mut page);
    given(&mut page, 2);
    assert_eq!(tab_shown(&mut page), "shack");
    assert_eq!(page.shown_text(&refusal("callsign")), reason_of(&answer));
    page.click(&tab("radio"));
    assert_eq!(tab_shown(&mut page), "radio", "the next click");
    given(&mut page, 2);
}

/// A change given and not answered yet brings no question; one that waits does, typed or chosen.
// Proves: TC-039-021-P
// Factor: change=typedNotGiven; a change that waits, from the requirement
#[test]
fn a_change_that_waits_brings_the_question_before_leaving_until_it_is_given() {
    let typed: Change = |page| type_in(page, &setting("callsign"), TYPED);
    let typed_again: Change = |page| type_in(page, &setting("callsign"), "HB9ABC");
    let chosen: Change = |page| page.choose(&setting("shack_continent"), "na");
    let chosen_again: Change = |page| page.choose(&setting("shack_continent"), "sa");
    for (first, second) in [(typed, typed_again), (chosen, chosen_again)] {
        let mut page = opened("shack", shack_base());
        hold(&mut page, "save_shack");
        first(&mut page);
        given(&mut page, 1);
        assert!(!asks_before_leaving(&mut page), "given, not answered");
        second(&mut page);
        assert!(asks_before_leaving(&mut page), "it waits");
        release(&mut page);
        given(&mut page, 2);
        assert!(!asks_before_leaving(&mut page), "given");
    }
}

/// One in Settings and one in a station's Settings ('CL-010-40').
// Proves: TC-039-021-N
// Factor: change=typedNotGiven; the question for new settings while a change waits, from the requirement
#[test]
fn the_question_for_new_settings_drops_a_change_that_waits() {
    let in_settings = || (opened("shack", shack_base()), setting("callsign"));
    let in_a_stations = || (station_settings(), tx_power());
    type Place<'a> = &'a dyn Fn() -> (Page, String);
    let places: [(&str, Place); 2] = [
        ("save_shack", &in_settings),
        ("set_log_fields", &in_a_stations),
    ];
    for (name, place) in places {
        let (mut page, field) = place();
        hold(&mut page, name);
        for text in ["50", "25"] {
            type_in(&mut page, &field, text);
        }
        given(&mut page, 1);
        new_settings::ask_on_the_open_socket(&mut page);
        assert!(!asks_before_leaving(&mut page), "{name}: dropped");
        release(&mut page);
        given(&mut page, 1);
        new_settings::create(&mut page);
        let posts = given(&mut page, 2);
        assert_eq!(posts[1].name, "create_settings", "{name}");
    }
}

/// Does one change in the page of a tab.
pub type Change = fn(&mut Page);

/// The changes other than a text: a choice, a switch, a member created and deleted, and in the
/// editor a switch, Copy and Factory reset; each with its tab, the name of its request, and how it is
/// done.
const CHANGES: &[(&str, &str, Change)] = &[
    ("shack", "save_shack", |page| {
        page.choose(&setting("shack_continent"), "na");
    }),
    ("shack", "save_shack", |page| {
        page.click(&setting("retain_tx_power"));
    }),
    ("wanted_and_contests", "create_entry", |page| {
        let (field, add) = new_wanted();
        page.fill(&field, "3Y0J");
        page.click(&add);
    }),
    ("wanted_and_contests", "delete_entry", |page| {
        page.click(&format!(
            "{} {}",
            section("wanted_and_contests"),
            act("delete_entry")
        ));
    }),
    ("strategies", "update_entry", |page| {
        editor::choose_entry(page, "Default");
        page.click(&setting("auto_keys.cq_when_idle"));
    }),
    ("strategies", "create_entry", |page| {
        editor::choose_entry(page, "Default");
        page.click(&editor::editor_control("copy"));
    }),
    ("strategies", "delete_entry", |page| {
        editor::choose_entry(page, "Default");
        page.click(&editor::editor_control("factory_reset"));
        page.click(&format!(
            "{} {}",
            overlay("factory_reset"),
            control("factory_reset")
        ));
    }),
];

// Proves: TC-039-021-P
// Factor: course=openedWhenAnswered
#[test]
fn a_tab_waits_for_every_kind_of_change() {
    for (of, name, change) in CHANGES {
        let shack = shack_with(vec![ShackValue::RetainTxPower(false), wanted()]);
        let mut page = opened(of, shack);
        hold_with(&mut page, name, &taken());
        change(&mut page);
        assert_eq!(page.one_post().name, *name);
        page.click(&tab("display"));
        assert_eq!(tab_shown(&mut page), *of, "{name} of {of} waits");
        release(&mut page);
        assert_eq!(tab_shown(&mut page), "display", "{name} of {of}");
        assert_eq!(page.posts().len(), 1);
    }
}

// --- The editor of the strategies --------------------------------------------------------------------

const RETRY: &str = "auto_keys.retry_minutes";
const CQ_CALLS: &str = "auto_keys.cq_calls";

/// The page at the own strategy with one change given and held as taken, and another that waits for
/// it.
fn editor_waiting(settings: &editor::Settings) -> Page {
    let mut page = settings.open_at_own();
    hold_with(&mut page, "update_entry", &taken());
    editor::enter(&mut page, RETRY, "12");
    editor::enter(&mut page, CQ_CALLS, "7");
    editor::given(&mut page, 1);
    page
}

/// The first change is kept and answered; its values are not given yet.
fn first_taken(page: &mut Page, settings: &mut editor::Settings) {
    settings.keep(editor::given(page, 1).shack_act());
    release(page);
    editor::given(page, 1);
}

/// The tabs asked for at the socket until the editor shows.
const TO_THE_EDITOR: [&str; 2] = ["settings.shack", "settings.strategies"];

/// The tab opens with the answer to the last change, and is asked for at the socket only then.
// Proves: TC-039-021-P
// Factor: section=strategies, course=openedWhenAnswered
#[test]
fn another_tab_opens_once_every_change_of_the_editor_is_taken() {
    let mut settings = editor::Settings::with_own();
    let mut page = editor_waiting(&settings);
    hold_with(&mut page, "update_entry", &taken());
    page.click(&tab("operating"));
    assert_eq!(waiting(&mut page), ["operating"]);
    first_taken(&mut page, &mut settings);
    settings.give(&mut page);
    let second = editor::given(&mut page, 2).shack_act();
    assert_eq!(tab_shown(&mut page), "strategies", "the second waits");
    assert_eq!(page.tabs_asked(), TO_THE_EDITOR);
    settings.keep(second);
    release(&mut page);
    assert_eq!(tab_shown(&mut page), "operating");
    let asked = [&TO_THE_EDITOR[..], &["settings.operating"]].concat();
    assert_eq!(page.tabs_asked(), asked);
    editor::given(&mut page, 2);
}

/// The value is changed again before the first change of it has its outcome, which then shows nowhere:
/// the tab asked for meanwhile opens by itself once the second is taken.
// Proves: TC-039-021-P
// Factor: section=strategies, change=refused, course=openedWhenAnswered; an outcome that does not show, from the requirement
#[test]
fn an_outcome_of_the_editor_that_does_not_show_holds_back_no_tab() {
    for (answer, reason) in editor::not_taken(editor::refused_at("autoKeys.retryMinutes")) {
        let mut settings = editor::Settings::with_own();
        let mut page = settings.open_at_own();
        hold_with(
            &mut page,
            "update_entry",
            answer.as_ref().unwrap_or(&taken()),
        );
        hold_with(&mut page, "update_entry", &taken());
        editor::enter(&mut page, RETRY, "0");
        editor::enter(&mut page, RETRY, "12");
        page.click(&tab("operating"));
        editor::given(&mut page, 1);
        assert_eq!(waiting(&mut page), ["operating"]);

        if answer.is_some() {
            release(&mut page);
        } else {
            fail_held(&mut page);
        }
        let second = settings.assert_asked(&mut page, 2, &editor::own(), |k| {
            k.auto_keys.retry_minutes = 12;
        });
        assert_eq!(tab_shown(&mut page), "strategies", "{reason}: the second");
        assert_eq!(waiting(&mut page), ["operating"], "{reason}");
        assert_eq!(editor::reason_at(&mut page, RETRY), "", "{reason}");
        assert_eq!(result(&mut page), "", "{reason}");

        settings.keep(second);
        release(&mut page);
        settings.give(&mut page);
        assert_eq!(tab_shown(&mut page), "operating", "{reason}");
        assert_eq!(result(&mut page), "", "{reason}");
        editor::given(&mut page, 2);
    }
}

/// Unlike the field of a setting, the editor's keeps the text that was not taken; it goes, with its
/// reason, as the other tab opens.
// Proves: TC-039-021-N
// Factor: section=strategies, change=refused, course=keptByRefusal
#[test]
fn a_change_of_the_editor_not_taken_keeps_the_tab_and_stays_in_its_field() {
    let mut cases: Vec<_> = editor::not_taken(editor::refused_at("autoKeys.retryMinutes"))
        .into_iter()
        .map(|(answer, reason)| ("0", 1, answer, reason))
        .collect();
    let of_the_field = "Retry after minutes must be a number".to_owned();
    cases.push(("1x", 0, None, of_the_field));
    for (text, posts, answer, reason) in cases {
        let mut page = editor::Settings::with_own().open_at_own();
        let own = control_value(&mut page, &setting(RETRY)).expect("a value");
        if posts == 1 {
            editor::answer_so(&mut page, "update_entry", answer.as_ref());
        }
        page.fill(&setting(RETRY), text);
        page.click(&tab("display"));
        page.settle();
        assert_eq!(page.posts().len(), posts, "{reason}");
        assert_eq!(tab_shown(&mut page), "strategies", "{reason}");
        assert_eq!(waiting(&mut page), Vec::<String>::new());
        editor::assert_shows(&mut page, RETRY, text);
        assert_eq!(page.shown_text(&refusal(RETRY)), reason);
        assert_eq!(result(&mut page), "", "at the field alone");

        page.click(&tab("display"));
        assert_eq!(tab_shown(&mut page), "display", "{reason}");
        page.click(&tab("strategies"));
        editor::choose_entry(&mut page, editor::OWN);
        editor::assert_shows(&mut page, RETRY, &own);
        assert_eq!(page.shown_text(&refusal(RETRY)), "");
        assert_eq!(page.posts().len(), posts, "nothing more is given");
    }
}

/// The tab strategies stays open at the socket while a change waits, on a new one too, since its
/// values are what the change waits for.
// Proves: TC-039-021-P
// Factor: section=strategies, course=closed
#[test]
fn the_tab_strategies_is_closed_at_the_socket_once_no_change_of_the_editor_waits() {
    for is_on_a_new_socket in [false, true] {
        let mut settings = editor::Settings::with_own();
        let mut page = editor_waiting(&settings);
        editor::close_settings(&mut page);
        assert_eq!(page.tabs_asked(), TO_THE_EDITOR);
        first_taken(&mut page, &mut settings);
        assert_eq!(page.tabs_asked(), TO_THE_EDITOR, "the second waits");
        let mut asked = TO_THE_EDITOR.to_vec();
        if is_on_a_new_socket {
            page.eval("__wsjtRust.lose()");
            settings.give_on_a_new_socket(&mut page);
            asked.push("settings.strategies");
        } else {
            settings.give(&mut page);
        }
        settings.take(&mut page, 2, &editor::own(), |k| k.auto_keys.cq_calls = 7);
        asked.push("settings.off");
        assert_eq!(page.tabs_asked(), asked);
        assert!(!page.exists(&drawer()));
    }
}

/// Settings is opened again, at the tab shack, before the change was given: that tab is asked for at
/// the socket once none waits.
// Proves: TC-039-021-E
// Factor: section=strategies, course=closed; opened again while a change waits, from the requirement
#[test]
fn a_tab_opened_while_a_change_of_the_editor_waits_is_asked_for_once_none_does() {
    let mut settings = editor::Settings::with_own();
    let mut page = editor_waiting(&settings);
    editor::close_settings(&mut page);
    page.click(&shack_at(&control("settings")));
    assert_eq!(tab_shown(&mut page), "shack");
    assert_eq!(page.tabs_asked(), TO_THE_EDITOR);
    first_taken(&mut page, &mut settings);
    settings.give(&mut page);
    settings.take(&mut page, 2, &editor::own(), |k| k.auto_keys.cq_calls = 7);
    assert_eq!(
        page.tabs_asked(),
        [&TO_THE_EDITOR[..], &["settings.shack"]].concat()
    );
    assert!(!is_unknown(&mut page, &setting("callsign")), "it has come");
}

/// The settings' revision before the other page's change.
const REVISION: i64 = 7;

/// An own strategy and two external logs, the second at this address, at `REVISION`, with the problem
/// entry that opens Settings at files.
fn shack_with_logs(settings: &editor::Settings, second: &str) -> Vec<ShackValue> {
    let shack = settings.in_shack(shack_with(vec![
        ShackValue::LotwStationLocations(two_locations()),
        ShackValue::LogsWithoutStationLocation(vec![LogWithoutStationLocation {
            callsign: "DL/HB9BLA".into(),
            not_sent: 1,
        }]),
        external_logs(second),
    ]));
    with_shack(shack, ShackValue::Revision(REVISION))
}

/// Two external logs, the second at this address.
fn external_logs(second: &str) -> ShackValue {
    let log = |address: &str| UDPTarget {
        address: address.into(),
        port: 2237,
        enabled: true,
        messages: vec![UDPMessage::QsoLogged],
        multicast_ttl: 1,
        multicast_interface: None,
    };
    ShackValue::UdpTargets(vec![log("10.0.0.1"), log(second)])
}

/// The revision the SaveShack expects, and the addresses of the external logs it gives, its one
/// change.
#[track_caller]
fn logs_saved(post: &Post) -> (Option<i64>, Vec<String>) {
    let ShackAct::SaveShack(save) = post.shack_act() else {
        panic!("a SaveShack: {post:?}");
    };
    let [SettingChange::UdpTargets(logs)] = save.changes.as_slice() else {
        panic!("one change of udpTargets: {:?}", save.changes);
    };
    let addresses = logs.iter().map(|log| log.address.clone()).collect();
    (save.expected_revision, addresses)
}

/// While a change of the editor waits, the tab files opened again shows the external logs it had, and
/// only the revision tells that another page has changed them. A change made then goes with the
/// revision of the list it was made from, so that the settings refuse it, or with the new list.
// Proves: TC-073-001-N
// Factor: secondChange=firstRefused; another page changes the external logs while the editor keeps the tab files from being asked for, from the requirement
#[test]
fn a_change_of_an_external_log_shown_from_before_overwrites_no_change_of_another_page() {
    let address = |at: usize| setting(&format!("udp_targets[{at}].address"));
    let mut settings = editor::Settings::with_own();
    let mut page = opened("files", shack_with_logs(&settings, "10.0.0.2"));
    page.click(&tab("strategies"));
    editor::choose_entry(&mut page, editor::OWN);
    hold_with(&mut page, "update_entry", &taken());
    editor::enter(&mut page, RETRY, "12");
    editor::enter(&mut page, CQ_CALLS, "7");
    let first = editor::given(&mut page, 1).shack_act();
    page.key(Key::Escape, 0);
    assert!(!page.exists(&drawer()), "Settings is closed");
    page.shack(vec![
        external_logs("10.0.0.9"),
        ShackValue::Revision(REVISION + 1),
    ]);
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
    let (revision, given_logs) = logs_saved(saves[0]);
    match revision {
        Some(REVISION) => assert_eq!(given_logs, ["10.0.0.7", "10.0.0.2"], "refused"),
        Some(revision) => {
            assert_eq!(revision, REVISION + 1);
            assert_eq!(given_logs, ["10.0.0.7", "10.0.0.9"], "the new list");
        }
        None => panic!("no revision, with {given_logs:?}"),
    }
}

// Proves: TC-039-021-N
// Factor: section=strategies, change=notANumber, course=closed
#[test]
fn a_text_the_editor_refuses_when_settings_closes_shows_in_the_result_line() {
    for (way, close) in CLOSINGS {
        let mut page = editor::Settings::with_own().open_at_own();
        page.fill(&setting(RETRY), "1x");
        close(&mut page);
        assert!(!page.exists(&drawer()), "{way} closes");
        assert_eq!(result(&mut page), "Retry after minutes must be a number");
        page.assert_no_post();
    }
}

/// An Update, the Reset of the working frequencies and a Refresh still running hold back no tab.
// Proves: TC-039-021-P
// Factor: section=wantedAndContests, course=openedWhenAnswered
#[test]
fn a_tab_waits_for_no_update_reset_or_refresh() {
    for (of, name, given) in [
        (
            "wanted_and_contests",
            "update_most_wanted",
            ShackAct::UpdateMostWanted(UpdateMostWanted),
        ),
        (
            "files",
            "update_country_file",
            ShackAct::UpdateCountryFile(UpdateCountryFile),
        ),
        (
            "radio",
            "reset_frequencies",
            ShackAct::ResetFrequencies(ResetFrequencies {
                expected_revision: None,
            }),
        ),
        (
            "radio",
            "list_audio_endpoints",
            ShackAct::ListAudioEndpoints(ListAudioEndpoints),
        ),
    ] {
        let mut page = opened(of, shack_with(vec![working_frequencies()]));
        hold_with(&mut page, name, &taken());
        page.click(&format!("{} {}", section(of), act(name)));
        assert_eq!(page.one_post().shack_act(), given);
        page.click(&tab("display"));
        assert_eq!(tab_shown(&mut page), "display", "{name}");
    }
}

/// A contest file chosen holds back no tab either.
// Proves: TC-039-021-P
// Factor: section=wantedAndContests, course=openedWhenAnswered
#[test]
fn a_tab_waits_for_no_file_chosen() {
    let mut page = opened("wanted_and_contests", shack_base());
    hold_with(&mut page, "replace_contest_file", &taken());
    page.eval(&format!(
        "(() => {{ const input = __wsjtRust.one({}); const data = new DataTransfer(); \
         data.items.add(new File(['{{\"contests\":[]}}'], 'contests.json')); \
         input.files = data.files; \
         input.dispatchEvent(new Event('change', {{ bubbles: true }})); }})()",
        quoted(&format!(
            "{} input[type=\"file\"]",
            section("wanted_and_contests")
        ))
    ));
    assert_eq!(page.one_post().name, "replace_contest_file");
    page.click(&tab("display"));
    assert_eq!(tab_shown(&mut page), "display");
}

/// A new member is created with its Add alone.
// Proves: TC-039-021-N
// Factor: section=wantedAndContests, change=createMember
#[test]
fn a_text_for_a_new_member_is_not_given_when_the_field_is_left() {
    let mut page = opened("wanted_and_contests", shack_with(vec![wanted()]));
    let (field, _) = new_wanted();
    page.fill(&field, "3Y0J");
    page.click(&tab("display"));
    assert_eq!(tab_shown(&mut page), "display");
    page.assert_no_post();
}

/// The change of the GUIClient given with Enter in the tab radio and not answered yet, held with this
/// answer, while the question for new settings came and was answered on this page (CL-010-40): the
/// ShackUI itself asks for the tab shack.
#[track_caller]
fn shack_asked_for_by_the_shack_ui(answer: &AnswerItem) -> Page {
    let mut page = opened("radio", shack_with(vec![ShackValue::GuiClient(None)]));
    hold_with(&mut page, "save_shack", answer);
    page.fill(&setting("gui_client"), "WSJTX-1");
    page.key(Key::Enter, 0);
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::GuiClient(Some("WSJTX-1".into())))
    );
    new_settings::ask_on_the_open_socket(&mut page);
    new_settings::create(&mut page);
    assert!(!page.exists(&new_settings::question()), "answered");
    assert_eq!(tab_shown(&mut page), "radio", "the change waits");
    page
}

// Proves: TC-039-021-P
// Factor: section=radio, course=openedWhenAnswered
#[test]
fn a_tab_the_shack_ui_asks_for_itself_opens_once_the_change_is_taken() {
    let mut page = shack_asked_for_by_the_shack_ui(&taken());
    release(&mut page);
    assert_eq!(tab_shown(&mut page), "shack");
    assert_eq!(
        page.tabs_asked(),
        ["settings.shack", "settings.radio", "settings.shack"],
        "opened at shack, then radio, then shack again"
    );
    assert_eq!(page.posts().len(), 2, "the change and the CreateSettings");
}

/// After a refusal, a failure and no answer alike the next click opens the other tab.
// Proves: TC-039-021-N
// Factor: section=radio, change=refused, course=keptByRefusal
#[test]
fn a_change_not_taken_keeps_the_tab_where_the_shack_ui_asks_for_another() {
    let refused = refused(SettingsRefusal::InvalidSettings, Some("gui_client"));
    let failed = AnswerItem::SettingsFailed(SettingsFailed {
        request: callsign_request(),
        reason: SettingsFailure::StorageUnavailable,
        detail: None,
    });
    let no_answer = "No answer from the server".to_owned();
    for (answer, reason) in [
        (Some(&refused), reason_of(&refused)),
        (Some(&failed), reason_of(&failed)),
        (None, no_answer),
    ] {
        let mut page = shack_asked_for_by_the_shack_ui(answer.unwrap_or(&taken()));
        match answer {
            Some(_) => release(&mut page),
            None => {
                page.eval("__wsjtRust.failHeld()");
                page.settle();
            }
        }
        assert_eq!(tab_shown(&mut page), "radio", "{reason}");
        assert_eq!(page.shown_text(&refusal("gui_client")), reason);
        page.click(&tab("shack"));
        assert_eq!(tab_shown(&mut page), "shack", "{reason}");
        assert_eq!(page.posts().len(), 2, "{reason}");
    }
}

// --- The closing --------------------------------------------------------------------------------

/// The three ways to close Settings: its close control, a click outside and Esc.
const CLOSINGS: [(&str, Change); 3] = [
    ("the close control", |page| {
        page.click(&format!("{} {}", drawer(), control("close")));
    }),
    ("a click outside", |page| page.click_outside(&drawer())),
    ("Esc", |page| page.key(Key::Escape, 0)),
];

// Proves: TC-039-021-P
// Factor: course=closed
#[test]
fn closing_settings_closes_its_tab_at_the_socket() {
    for (way, close) in CLOSINGS {
        let mut page = opened("shack", shack_base());
        close(&mut page);
        assert!(!page.exists(&drawer()), "{way} closes");
        assert_eq!(
            page.tabs_asked(),
            ["settings.shack", "settings.off"],
            "{way}"
        );
        page.assert_no_post();
    }
}

/// Closing leaves the field, so the text typed is given, once.
// Proves: TC-039-021-P
// Factor: course=closed
#[test]
fn a_text_typed_is_given_once_when_settings_closes() {
    for (way, close) in CLOSINGS {
        let mut page = callsign_typed();
        close(&mut page);
        assert!(!page.exists(&drawer()), "{way} closes");
        assert_eq!(
            page.one_post().shack_act(),
            save(SettingChange::Callsign(TYPED.into())),
            "{way}"
        );
    }
}

// --- The place of a refusal whose field is not shown ------------------------------------------------

// Proves: TC-039-021-N
// Factor: change=refused, course=closed
#[test]
fn a_change_refused_after_settings_is_closed_shows_in_the_result_line() {
    let mut page = callsign_typed();
    let answer = refused(SettingsRefusal::InvalidSettings, Some("callsign"));
    hold_with(&mut page, "save_shack", &answer);
    page.key(Key::Enter, 0);
    page.one_post();
    page.click(&format!("{} {}", drawer(), control("close")));
    assert_eq!(result(&mut page), "");
    release(&mut page);
    assert_eq!(result(&mut page), reason_of(&answer));
}

/// The field refuses the text itself with the very act that closes its place.
// Proves: TC-039-021-N
// Factor: section=radio, change=notANumber, course=closed
#[test]
fn a_text_the_field_refuses_when_settings_closes_shows_in_the_result_line() {
    for (way, close) in CLOSINGS {
        let (mut page, reason) = port_typed();
        close(&mut page);
        assert!(!page.exists(&drawer()), "{way} closes");
        assert_eq!(result(&mut page), reason, "{way}");
        page.assert_no_post();
    }
}

// Proves: TC-039-021-N
// Factor: section=wantedAndContests, change=refused
#[test]
fn an_update_refused_while_another_tab_is_open_shows_in_the_result_line() {
    let mut page = opened("wanted_and_contests", shack_base());
    let failed = AnswerItem::SettingsFailed(SettingsFailed {
        request: SettingsRequest::UpdateMostWanted(UpdateMostWanted),
        reason: SettingsFailure::DownloadFailed,
        detail: None,
    });
    hold_with(&mut page, "update_most_wanted", &failed);
    page.click(&format!(
        "{} {}",
        section("wanted_and_contests"),
        act("update_most_wanted")
    ));
    page.one_post();
    page.click(&tab("display"));
    release(&mut page);
    assert_eq!(result(&mut page), reason_of(&failed));
    let text = page.shown_text(&section("display"));
    assert!(!text.contains(&reason_of(&failed)), "{text}");
}

// --- The list of radios -----------------------------------------------------------------------------

/// How often the page asked for the list of radios.
fn lists_asked(page: &mut Page) -> usize {
    let gets =
        page.eval("__wsjtRust.records.gets.filter(path => path === '/shack/radio_list').length");
    number(&gets) as usize
}

// Proves: TC-039-021-P
// Factor: section=radio
#[test]
fn the_list_of_radios_is_asked_at_each_opening_of_the_tab_radio_alone() {
    let mut page = opened("shack", shack_base());
    for (name, _) in tabs().iter().filter(|(name, _)| name != "radio") {
        page.click(&tab(name));
    }
    assert_eq!(lists_asked(&mut page), 0, "at no other tab");
    page.click(&tab("radio"));
    assert_eq!(lists_asked(&mut page), 1);
    page.click(&tab("display"));
    page.click(&tab("radio"));
    assert_eq!(lists_asked(&mut page), 2);

    page.eval("__wsjtRust.lose()");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.give_opening(&Opening::new(shack_base(), station_base(A)));
    assert_eq!(lists_asked(&mut page), 3, "again on a new socket");
    assert_eq!(
        page.tabs_asked().last().map(String::as_str),
        Some("settings.radio")
    );
}

/// The tab radio whose list of radios is answered as `answer` says.
fn radio_list_answered(answer: &str) -> Page {
    let mut page = open_shack(shack_with(vec![ShackValue::GuiClient(None)]));
    give_radio_list(&mut page, &[ic705(), ic7300()]);
    page.eval(&format!("__wsjtRust.answer('radio_list', {answer})"));
    open_tab(&mut page, "radio");
    page
}

// Proves: TC-039-021-N
// Factor: section=radio
#[test]
fn until_the_list_of_radios_comes_the_choice_of_the_radio_alone_takes_no_change() {
    let mut page =
        radio_list_answered("{hold: true, then: {status: 200, body: __wsjtRust.radioList}}");
    let radio = setting("radio");
    assert_eq!(page.disabled(&radio), Some(true));
    assert!(chosen_text(&mut page, &radio).contains("IC-7300"));
    assert_eq!(page.disabled(&setting("gui_client")), Some(false));
    release(&mut page);
    assert_eq!(page.disabled(&radio), Some(false));
    assert!(chosen_text(&mut page, &radio).contains("IC-7300"));
    let offered = option_texts(&mut page, &radio);
    assert!(offered.iter().any(|o| o.contains("IC-705")), "{offered:?}");
}

/// Away from its field, the text names the tab it is about, by the name the tab itself shows.
// Proves: TC-039-021-N
// Factor: section=radio
#[test]
fn a_list_of_radios_that_fails_while_another_tab_is_open_names_its_tab_in_the_result_line() {
    let mut page = radio_list_answered("{hold: true}");
    let name = page.shown_text(&tab("radio"));
    page.click(&tab("display"));
    assert_eq!(result(&mut page), "", "the answer is open");
    page.eval("__wsjtRust.failHeld()");
    page.settle();
    assert_eq!(tab_shown(&mut page), "display");
    let text = result(&mut page);
    assert!(
        text.split(|c: char| !c.is_alphanumeric())
            .any(|word| word == name),
        "{name} in {text:?}"
    );
}

// Proves: TC-039-021-N
// Factor: section=radio
#[test]
fn where_the_list_of_radios_cannot_be_read_the_field_says_so() {
    for answer in [
        "{fail: true}",
        "{status: 503, body: {v: 1, code: 'storageUnavailable', message: 'x'}}",
    ] {
        let mut page = radio_list_answered(answer);
        page.settle();
        assert!(
            !page.shown_text(&refusal("radio")).is_empty(),
            "{answer}: the field says so"
        );
        assert_eq!(page.disabled(&setting("radio")), Some(true));
        assert!(chosen_text(&mut page, &setting("radio")).contains("IC-7300"));
    }
}
