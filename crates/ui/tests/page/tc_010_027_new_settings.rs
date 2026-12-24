//! TC-010-027 'The question for new settings, shown and answered' (CL-010-40). An act is read back
//! as the operator link reads it; the words of a refusal or a failure are those the link gives it.
//! The load of the page is the browser TestFake's record of it; where a run goes on after a load, the
//! page is really loaded again in its window.

use crate::prelude::*;
use wsjt_rust_settings::{
    CreateSettings, SaveShack, SettingChange, SettingsFailed, SettingsFailure, SettingsQuestion,
    SettingsRefusal, SettingsRefused, SettingsRequest, SettingsTaken,
};
use wsjt_rust_shacklog::LogFileRead;
use wsjt_rust_ui::{AnswerItem, ShackAct};

/// questionDirectory while the settings ask.
const DIRECTORY: &str = "C:/Users/op/AppData/Local/wsjt-rust";

/// The directory the operator names.
const OTHER: &str = "D:/WsjtRustSettings";

/// The revision of the settings while they ask.
const REVISION: i64 = 7;

/// A build other than the page's own.
const OTHER_BUILD: &str = "fedcba9876543210";

/// The question for new settings.
fn question() -> String {
    shack_at(&overlay("settings_question"))
}

/// A place in the question.
fn inside(selector: &str) -> String {
    format!("{} {selector}", question())
}

/// The field for the path of another directory.
fn field() -> String {
    inside("[data-setting=\"settings_directory\"]")
}

/// The closing's question.
fn closing_question() -> String {
    shack_at(&overlay("shack_close"))
}

/// The shack's Settings.
fn drawer() -> String {
    shack_at(&overlay("settings"))
}

/// The shack's result line.
fn result_line(page: &mut Page) -> String {
    page.text(&shack_at(&line("result"))).unwrap_or_default()
}

/// What the settings ask, and for which directory.
fn asked(question: SettingsQuestion, directory: &str) -> Vec<ShackValue> {
    vec![
        ShackValue::SettingsQuestion(question),
        ShackValue::QuestionDirectory(Some(directory.into())),
    ]
}

/// The settings are there: nothing is asked any more.
fn created() -> Vec<ShackValue> {
    vec![
        ShackValue::SettingsQuestion(SettingsQuestion::None),
        ShackValue::QuestionDirectory(None),
        ShackValue::Revision(REVISION + 1),
    ]
}

/// The values of a shack whose settings ask this.
fn asking(question: SettingsQuestion, directory: &str) -> Vec<ShackValue> {
    let mut values = asked(question, directory);
    values.push(ShackValue::Revision(REVISION));
    values.into_iter().fold(shack_base(), with_shack)
}

/// The page of a shack that asks for new settings.
fn open_question() -> Page {
    open_shack(asking(SettingsQuestion::Open, DIRECTORY))
}

/// The page of a shack whose operator has named another directory.
fn other_named() -> Page {
    open_shack(asking(SettingsQuestion::OtherDirectoryNamed, OTHER))
}

/// The shack gives these values, and the page has taken them.
fn give(page: &mut Page, values: Vec<ShackValue>) {
    page.shack(values);
    page.settle();
}

/// The question reads as it does while it is open, with its two answers.
#[track_caller]
fn assert_open(page: &mut Page) {
    assert!(page.visible(&question()), "the question shows");
    assert_eq!(
        page.shown_text(&inside(&value("settings_question"))),
        format!("No settings found in {DIRECTORY}. Create new settings?")
    );
    let answers = [
        (inside(&act("create_settings")), "Create new settings"),
        (inside(&control("other_directory")), "Use another directory"),
    ];
    for (answer, label) in answers {
        assert!(page.visible(&answer), "{label}");
        assert_eq!(page.shown_text(&answer), label);
    }
}

/// The question reads as it does once another directory is named, with no answer to give.
#[track_caller]
fn assert_other_named(page: &mut Page) {
    assert!(page.visible(&question()), "the question shows");
    assert_eq!(
        page.shown_text(&inside(&value("settings_question"))),
        format!(
            "Settings directory {OTHER} is used from the next start. Stop the server and start it \
             again."
        )
    );
    for answer in [
        inside(&act("create_settings")),
        inside(&control("other_directory")),
        inside(&control("save")),
        field(),
    ] {
        assert!(!page.visible(&answer), "no answer to give: {answer}");
    }
}

/// The question offers the closing and an Emergency halt.
#[track_caller]
fn assert_closing_and_halt(page: &mut Page) {
    let stop = inside(&control("close"));
    assert!(page.visible(&stop));
    assert_eq!(page.shown_text(&stop), "Stop server");
    assert!(page.visible(&inside(&act("emergency_halt_request"))));
}

/// The question has gone and Settings is not open.
#[track_caller]
fn assert_gone_without_settings(page: &mut Page) {
    assert!(!page.exists(&question()), "the question goes");
    assert!(!page.exists(&drawer()), "Settings does not open");
}

/// Settings is open at the section shack.
#[track_caller]
fn assert_settings_at_shack(page: &mut Page) {
    assert!(!page.exists(&question()), "the question goes");
    assert!(page.visible(&drawer()), "Settings opens");
    let [_, top, _, _] = place(page, &format!("{} [data-section=\"shack\"]", drawer()));
    assert!(
        (0.0..f64::from(layout::min_height_px())).contains(&top),
        "at shack: {top}"
    );
}

/// The field is shown and this path typed in it.
fn type_path(page: &mut Page, path: &str) {
    page.click(&inside(&control("other_directory")));
    assert!(page.visible(&field()), "the field for the path");
    page.fill(&field(), path);
}

/// The path typed is confirmed.
fn confirm(page: &mut Page) {
    page.click(&inside(&control("save")));
}

/// The SaveShack of settingsDirectory the question gives for this path.
fn save_of(path: &str) -> SaveShack {
    SaveShack {
        expected_revision: Some(REVISION),
        changes: vec![SettingChange::SettingsDirectory(Some(path.into()))],
    }
}

/// The same for the directory the operator names.
fn save_directory() -> SaveShack {
    save_of(OTHER)
}

fn create_request() -> SettingsRequest {
    SettingsRequest::CreateSettings(CreateSettings)
}

fn save_request() -> SettingsRequest {
    SettingsRequest::SaveShack(save_directory())
}

/// The settings' failure of a request.
fn failed(request: SettingsRequest, reason: SettingsFailure) -> AnswerItem {
    AnswerItem::SettingsFailed(SettingsFailed {
        request,
        reason,
        detail: None,
    })
}

/// The settings' refusal of the SaveShack.
fn refused(reason: SettingsRefusal, field: Option<&str>) -> AnswerItem {
    AnswerItem::SettingsRefused(SettingsRefused {
        request: save_request(),
        reason,
        field: field.map(Into::into),
        what_runs: None,
    })
}

/// How many acts the page gave.
#[track_caller]
fn assert_posts(page: &mut Page, names: &[&str]) {
    page.settle();
    let given: Vec<String> = page.posts().into_iter().map(|post| post.name).collect();
    assert_eq!(given, names);
}

/// This shows in the question, which stays, and not in the result line; Settings stays shut.
#[track_caller]
fn assert_told_in_the_question(page: &mut Page, words: &str) {
    let reason = inside("[data-refusal=\"settings_question\"]");
    page.wait(
        &format!("__wsjtRust.text({}) !== ''", quoted(&reason)),
        "the reason shows",
    );
    assert!(page.visible(&reason));
    let shown = page.shown_text(&reason);
    assert!(shown.contains(words), "{words} in {shown}");
    assert_eq!(result_line(page), "", "not in the result line");
    assert_open(page);
    assert!(!page.exists(&drawer()));
}

/// This shows in the result line, the question having gone.
#[track_caller]
fn assert_told_in_the_result_line(page: &mut Page, answer: &AnswerItem) {
    let words = answer.message().expect("its words");
    let shown = result_line(page);
    assert!(shown.contains(words), "{words} in {shown}");
    assert_gone_without_settings(page);
}

/// How often the page has loaded itself.
fn loads(page: &mut Page) -> f64 {
    number(&page.records("reloads"))
}

/// The page is loaded again in its window and given this opening on its new socket.
fn load_again(page: &mut Page, opening: &Opening) {
    let Json::String(url) = page.eval("location.href") else {
        panic!("the address of the page");
    };
    let load = page.browser.navigate(&url);
    page.browser.wait_loaded(&load);
    page.eval("__wsjtRust.start()");
    page.eval("__wsjtRust.open()");
    page.give_opening(opening);
}

/// The socket is lost, and the page's next one is given this opening without a load of the page.
fn new_socket(page: &mut Page, opening: &Opening) {
    page.eval("__wsjtRust.lose()");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.give_opening(opening);
}

/// The opening of a shack with these values.
fn opening(shack: Vec<ShackValue>) -> Opening {
    Opening::new(shack, station_base(A))
}

/// The same by a program of another build.
fn opening_of_other_build(shack: Vec<ShackValue>) -> Opening {
    Opening {
        build: OTHER_BUILD.into(),
        ..opening(shack)
    }
}

/// The next second of the shack time comes, a value like any other.
fn time_goes_on(page: &mut Page) {
    use wsjt_rust_shacktime::CurrentTimeMs;
    give(
        page,
        vec![ShackValue::CurrentTimeMs(CurrentTimeMs(T0 + 4_000))],
    );
}

// --- Its answers.

/// The base run: the question over the screen with its two answers, the closing and an Emergency
/// halt; 'Create new settings' gives one CreateSettings; the question stays until the value goes, and
/// Settings opens at shack.
// Proves: TC-010-027-P
#[test]
fn create_new_settings_gives_one_create_settings_and_opens_settings_at_shack() {
    let mut page = open_question();
    assert_open(&mut page);
    assert_closing_and_halt(&mut page);
    page.assert_no_post();
    page.click(&inside(&act("create_settings")));
    let post = page.one_post();
    assert_eq!(post.shack_act(), ShackAct::CreateSettings(CreateSettings));
    assert!(page.exists(&question()), "only the value closes it");
    give(&mut page, created());
    assert_settings_at_shack(&mut page);
    assert_posts(&mut page, &["create_settings"]);
}

/// The value goes before the answer comes.
// Proves: TC-010-027-E
// Factor: question=open, course=created
#[test]
fn settings_opens_at_shack_also_when_the_answer_comes_after_the_value() {
    let mut page = open_question();
    let taken = AnswerItem::SettingsTaken(SettingsTaken {
        request: create_request(),
    });
    hold_with(&mut page, "create_settings", &taken);
    page.click(&inside(&act("create_settings")));
    page.one_post();
    give(&mut page, created());
    assert_gone_without_settings(&mut page);
    release(&mut page);
    assert_settings_at_shack(&mut page);
}

// Proves: TC-010-027-N
// Factor: question=open, course=createFails
#[test]
fn a_failure_of_create_settings_shows_in_the_question_which_stays() {
    let mut page = open_question();
    let failure = failed(create_request(), SettingsFailure::StorageUnavailable);
    answer_with(&mut page, "create_settings", &failure);
    page.click(&inside(&act("create_settings")));
    page.one_post();
    assert_told_in_the_question(&mut page, failure.message().expect("its words"));
    // The question can be answered again.
    page.click(&inside(&act("create_settings")));
    assert_posts(&mut page, &["create_settings", "create_settings"]);
    give(&mut page, created());
    assert_settings_at_shack(&mut page);
}

// Proves: TC-010-027-N
// Factor: question=open, course=createFails
#[test]
fn create_settings_without_an_answer_shows_so_in_the_question_and_is_not_given_again() {
    let mut page = open_question();
    page.no_answer("create_settings");
    page.click(&inside(&act("create_settings")));
    page.one_post();
    assert_told_in_the_question(&mut page, "No answer from the shack");
    new_socket(
        &mut page,
        &opening(asking(SettingsQuestion::Open, DIRECTORY)),
    );
    assert_open(&mut page);
    assert_posts(&mut page, &["create_settings"]);
}

// Proves: TC-010-027-P
// Factor: question=open, course=directoryGiven
#[test]
fn another_directory_gives_one_save_shack_of_its_path_with_the_revision() {
    let mut page = open_question();
    assert!(!page.visible(&field()), "no field before it is asked for");
    page.click(&inside(&control("other_directory")));
    assert!(page.visible(&field()));
    let confirmation = inside(&control("save"));
    assert!(page.visible(&confirmation));
    assert_eq!(page.shown_text(&confirmation), "Use this directory");
    confirm(&mut page);
    page.assert_no_post();
    page.fill(&field(), "   ");
    confirm(&mut page);
    page.assert_no_post();
    page.fill(&field(), OTHER);
    page.assert_no_post();
    confirm(&mut page);
    assert_eq!(
        page.one_post().shack_act(),
        ShackAct::SaveShack(save_directory())
    );
    give(
        &mut page,
        asked(SettingsQuestion::OtherDirectoryNamed, OTHER),
    );
    assert_other_named(&mut page);
    assert_closing_and_halt(&mut page);
    assert!(!page.exists(&drawer()));
    assert_posts(&mut page, &["save_shack"]);
}

// Proves: TC-010-027-N
// Factor: question=open, course=directoryRefused
#[test]
fn a_directory_not_taken_shows_its_reason_in_the_question_which_stays() {
    let mut page = open_question();
    page.click(&inside(&control("other_directory")));
    let answers = [
        failed(save_request(), SettingsFailure::DirectoryNotFound),
        refused(SettingsRefusal::InvalidSettings, Some("settingsDirectory")),
        refused(SettingsRefusal::RevisionConflict, None),
    ];
    for (at, answer) in answers.iter().enumerate() {
        answer_with(&mut page, "save_shack", answer);
        page.fill(&field(), OTHER);
        confirm(&mut page);
        assert_told_in_the_question(&mut page, answer.message().expect("its words"));
        assert_eq!(page.posts().len(), at + 1, "given once");
        assert_eq!(control_value(&mut page, &field()).as_deref(), Some(OTHER));
    }
    assert_path_stays_and_holds_no_load(&mut page);
}

// Proves: TC-010-027-N
// Factor: question=open, course=directoryRefused
#[test]
fn a_path_that_failed_stays_in_the_field_and_holds_no_load() {
    let mut page = open_question();
    let failure = failed(save_request(), SettingsFailure::DirectoryNotFound);
    answer_with(&mut page, "save_shack", &failure);
    type_path(&mut page, OTHER);
    confirm(&mut page);
    assert_told_in_the_question(&mut page, failure.message().expect("its words"));
    assert_path_stays_and_holds_no_load(&mut page);
    assert_posts(&mut page, &["save_shack"]);
}

// Proves: TC-010-027-N
// Factor: question=open, course=directoryRefused
#[test]
fn a_directory_given_without_an_answer_shows_so_in_the_question() {
    let mut page = open_question();
    page.no_answer("save_shack");
    type_path(&mut page, OTHER);
    confirm(&mut page);
    page.one_post();
    assert_told_in_the_question(&mut page, "No answer from the shack");
    // It is awaited no longer, so the operator can give the path again.
    page.no_answer("save_shack");
    confirm(&mut page);
    assert_posts(&mut page, &["save_shack", "save_shack"]);
    assert_told_in_the_question(&mut page, "No answer from the shack");
    assert_path_stays_and_holds_no_load(&mut page);
    assert_posts(&mut page, &["save_shack", "save_shack"]);
}

/// Only the blanks at its ends go; one inside it is part of the path.
// Proves: TC-010-027-E
// Factor: question=open, course=directoryGiven
#[test]
fn a_path_is_given_without_the_blanks_at_its_ends() {
    let mut page = open_question();
    type_path(&mut page, "  D:/Wsjt Rust Settings  ");
    confirm(&mut page);
    assert_eq!(
        page.one_post().shack_act(),
        ShackAct::SaveShack(save_of("D:/Wsjt Rust Settings"))
    );
}

/// No key gives a request of its own ('CL-010-08'): Enter presses the control that has the focus.
// Proves: TC-010-027-E
// Factor: question=open, course=directoryGiven
#[test]
fn enter_gives_nothing_in_the_path_field_and_the_path_on_its_confirmation() {
    let mut page = open_question();
    type_path(&mut page, OTHER);
    page.key(Key::Enter, 0);
    page.assert_no_post();
    assert_open(&mut page);
    assert_eq!(control_value(&mut page, &field()).as_deref(), Some(OTHER));
    page.key(Key::Tab, 0);
    let focused = page.eval(&format!(
        "document.activeElement === __wsjtRust.one({})",
        quoted(&inside(&control("save")))
    ));
    assert_eq!(focused, Json::Bool(true), "Tab leads to the confirmation");
    page.key(Key::Enter, 0);
    assert_eq!(
        page.one_post().shack_act(),
        ShackAct::SaveShack(save_directory())
    );
}

// --- While an answer is awaited.

/// 'Create new settings' and the confirmation of the path are pressed, by pointer and by keyboard.
fn press_both(page: &mut Page) {
    for answer in [inside(&act("create_settings")), inside(&control("save"))] {
        page.click(&answer);
        page.eval(&format!("__wsjtRust.one({}).focus()", quoted(&answer)));
        page.key(Key::Enter, 0);
    }
}

/// The page with a path typed whose operator has pressed this answer, which is awaited until
/// `release` and is then this failure.
#[track_caller]
fn awaited(pressed: &str, name: &str, failure: &AnswerItem) -> Page {
    let mut page = open_question();
    hold_with(&mut page, name, failure);
    type_path(&mut page, OTHER);
    page.click(&inside(pressed));
    assert_eq!(page.one_post().name, name);
    page
}

/// While this answer is awaited neither answer is given; once it has failed, each can be again.
#[track_caller]
fn assert_awaited_alone(pressed: &str, name: &str, failure: &AnswerItem) {
    let mut page = awaited(pressed, name, failure);
    press_both(&mut page);
    assert_posts(&mut page, &[name]);
    release(&mut page);
    assert_told_in_the_question(&mut page, failure.message().expect("its words"));
    // What was pressed meanwhile is not given later either.
    assert_posts(&mut page, &[name]);

    let failure = failed(save_request(), SettingsFailure::DirectoryNotFound);
    answer_with(&mut page, "save_shack", &failure);
    confirm(&mut page);
    assert_posts(&mut page, &[name, "save_shack"]);
    assert_told_in_the_question(&mut page, failure.message().expect("its words"));
    page.click(&inside(&act("create_settings")));
    assert_posts(&mut page, &[name, "save_shack", "create_settings"]);
}

/// While this answer is awaited the Emergency halt and the closing act as ever.
#[track_caller]
fn assert_halt_and_closing_while_awaited(pressed: &str, name: &str, failure: &AnswerItem) {
    let mut page = awaited(pressed, name, failure);
    page.click(&inside(&act("emergency_halt_request")));
    assert_posts(&mut page, &[name, "emergency_halt_request"]);
    page.click(&inside(&control("close")));
    page.click(&format!("{} {}", closing_question(), control("no")));
    assert!(!page.exists(&closing_question()), "No leads back");
    assert_open(&mut page);
    page.click(&inside(&control("close")));
    page.click(&format!("{} {}", closing_question(), control("yes")));
    assert_posts(
        &mut page,
        &[name, "emergency_halt_request", "shack_close_answer"],
    );
}

// Proves: TC-010-027-N
// Factor: question=open, course=createFails
#[test]
fn while_create_settings_is_awaited_neither_answer_is_given_until_it_failed() {
    let failure = failed(create_request(), SettingsFailure::StorageUnavailable);
    assert_awaited_alone(&act("create_settings"), "create_settings", &failure);
}

// Proves: TC-010-027-N
// Factor: question=open, course=directoryRefused
#[test]
fn while_the_path_given_is_awaited_neither_answer_is_given_until_it_failed() {
    let failure = failed(save_request(), SettingsFailure::DirectoryNotFound);
    assert_awaited_alone(&control("save"), "save_shack", &failure);
}

// Proves: TC-010-027-P
// Factor: question=open, course=closingAsked
#[test]
fn the_emergency_halt_and_the_closing_act_while_create_settings_is_awaited() {
    let failure = failed(create_request(), SettingsFailure::StorageUnavailable);
    assert_halt_and_closing_while_awaited(&act("create_settings"), "create_settings", &failure);
}

// Proves: TC-010-027-P
// Factor: question=open, course=closingAsked
#[test]
fn the_emergency_halt_and_the_closing_act_while_the_path_given_is_awaited() {
    let failure = failed(save_request(), SettingsFailure::DirectoryNotFound);
    assert_halt_and_closing_while_awaited(&control("save"), "save_shack", &failure);
}

// --- Answered on another page.

// Proves: TC-010-027-P
// Factor: question=open, course=answeredOnOtherPage
#[test]
fn a_question_answered_on_another_page_goes_and_settings_does_not_open() {
    let mut page = open_question();
    give(&mut page, created());
    assert_gone_without_settings(&mut page);
    page.assert_no_post();
    // The page takes acts again.
    page.click(&shack_at(&control("settings")));
    assert!(page.visible(&drawer()));
}

// Proves: TC-010-027-N
// Factor: question=open, course=directoryGivenAfterOtherPageCreated
#[test]
fn a_path_confirmed_as_another_page_created_the_settings_is_refused_in_the_result_line() {
    let mut page = open_question();
    let conflict = refused(SettingsRefusal::RevisionConflict, None);
    hold_with(&mut page, "save_shack", &conflict);
    type_path(&mut page, OTHER);
    confirm(&mut page);
    page.one_post();
    give(&mut page, created());
    release(&mut page);
    assert_told_in_the_result_line(&mut page, &conflict);
    assert_posts(&mut page, &["save_shack"]);
}

/// The CreateSettings of two pages cross: the second fails, and that page opens no Settings.
// Proves: TC-010-027-E
// Factor: question=open, course=answeredOnOtherPage
#[test]
fn a_create_settings_that_fails_after_the_question_went_shows_in_the_result_line() {
    let mut page = open_question();
    let found = failed(create_request(), SettingsFailure::SettingsFound);
    hold_with(&mut page, "create_settings", &found);
    page.click(&inside(&act("create_settings")));
    page.one_post();
    give(&mut page, created());
    release(&mut page);
    assert_told_in_the_result_line(&mut page, &found);
}

// --- A load, a new socket, Esc and a click outside.

// Proves: TC-010-027-P
// Factor: question=open, course=reloaded
#[test]
fn after_a_reload_the_question_shows_as_before() {
    let mut page = open_question();
    load_again(
        &mut page,
        &opening(asking(SettingsQuestion::Open, DIRECTORY)),
    );
    assert_open(&mut page);
    assert_closing_and_halt(&mut page);
    page.assert_no_post();
}

// Proves: TC-010-027-N
// Factor: question=notAsked, course=reloaded
#[test]
fn a_shack_with_settings_asks_nothing_also_after_a_reload() {
    let shack = || created().into_iter().fold(shack_base(), with_shack);
    let mut page = open_shack(shack());
    assert_gone_without_settings(&mut page);
    load_again(&mut page, &opening(shack()));
    assert_gone_without_settings(&mut page);
    page.assert_no_post();
}

// Proves: TC-010-027-P
// Factor: question=otherDirectoryNamed, course=reloaded
#[test]
fn a_named_directory_shows_without_an_answer_to_give_also_after_a_reload() {
    let mut page = other_named();
    assert_other_named(&mut page);
    assert_closing_and_halt(&mut page);
    load_again(
        &mut page,
        &opening(asking(SettingsQuestion::OtherDirectoryNamed, OTHER)),
    );
    assert_other_named(&mut page);
    assert_closing_and_halt(&mut page);
    page.assert_no_post();
}

// Proves: TC-010-027-E
// Factor: question=open, course=reloaded
#[test]
fn a_new_socket_leaves_the_question_open() {
    let mut page = open_question();
    page.eval("__wsjtRust.lose()");
    page.settle();
    assert!(page.visible(&question()), "while the link is lost");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.give_opening(&opening(asking(SettingsQuestion::Open, DIRECTORY)));
    assert_open(&mut page);
    page.assert_no_post();
}

/// The page that has Settings open when the shack, started anew, asks this.
fn asked_over_settings(question: SettingsQuestion, directory: &str) -> Page {
    let mut page = open_base();
    page.click(&shack_at(&control("settings")));
    assert!(page.visible(&drawer()));
    give(&mut page, asked(question, directory));
    page
}

// Proves: TC-010-027-N
// Factor: question=open, course=escPressed
#[test]
fn esc_closes_neither_the_question_nor_what_is_behind_it() {
    let mut page = asked_over_settings(SettingsQuestion::Open, DIRECTORY);
    page.key(Key::Escape, 0);
    assert_open(&mut page);
    assert!(page.exists(&drawer()), "Settings stays behind it");
    // Also from the field.
    page.click(&inside(&control("other_directory")));
    page.key(Key::Escape, 0);
    assert_open(&mut page);
    assert!(page.exists(&drawer()));
    page.assert_no_post();
}

// Proves: TC-010-027-N
// Factor: question=otherDirectoryNamed, course=escPressed
#[test]
fn esc_does_not_close_the_question_once_a_directory_is_named() {
    let mut page = asked_over_settings(SettingsQuestion::OtherDirectoryNamed, OTHER);
    page.key(Key::Escape, 0);
    assert_other_named(&mut page);
    assert!(page.exists(&drawer()), "Settings stays behind it");
}

// Proves: TC-010-027-N
// Factor: question=open, course=escPressed
#[test]
fn a_click_outside_closes_neither_the_question_nor_what_is_behind_it() {
    let mut page = asked_over_settings(SettingsQuestion::Open, DIRECTORY);
    let [left, top, right, bottom] = place(&mut page, &inside(".question"));
    let (width, height) = (
        f64::from(layout::min_width_px()),
        f64::from(layout::min_height_px()),
    );
    let corners = [
        (2.0, 2.0),
        (width - 30.0, 2.0),
        (2.0, height - 2.0),
        (width - 30.0, height - 2.0),
    ];
    for (x, y) in corners {
        assert!(
            !((left..=right).contains(&x) && (top..=bottom).contains(&y)),
            "inconclusive: {x}, {y} is in the question"
        );
        page.click_at(x, y, "left", 0);
        assert_open(&mut page);
        assert!(page.exists(&drawer()));
    }
    page.assert_no_post();
}

/// Neither the pointer nor the keyboard reaches a control behind the question.
// Proves: TC-010-027-N
// Factor: question=open, course=escPressed
#[test]
fn nothing_else_of_the_page_takes_an_act_while_the_question_shows() {
    let mut page = open_base();
    let behind = [
        shack_at(&control("settings")),
        shack_at(&control("close")),
        shack_at(&act("emergency_halt_request")),
        shack_at(&control("detach")),
        a(&control("settings")),
        a(&act("set_auto")),
        a(&act("set_tune")),
    ];
    // Where they stand before the question covers them.
    let places: Vec<[f64; 4]> = behind
        .iter()
        .map(|selector| {
            assert!(page.visible(selector), "inconclusive: no {selector}");
            place(&mut page, selector)
        })
        .collect();
    give(&mut page, asked(SettingsQuestion::Open, DIRECTORY));
    let [left, top, right, bottom] = place(&mut page, &inside(".question"));
    let mut pressed = 0;
    for place in places {
        let (x, y) = ((place[0] + place[2]) / 2.0, (place[1] + place[3]) / 2.0);
        if !((left..=right).contains(&x) && (top..=bottom).contains(&y)) {
            page.click_at(x, y, "left", 0);
            pressed += 1;
        }
    }
    assert!(pressed > 3, "inconclusive: the question lies on them");
    page.assert_no_post();
    assert!(!page.exists("[data-overlay=\"settings\"]"));
    assert!(!page.exists(&closing_question()));
    assert_open(&mut page);

    // The keyboard's focus stays in the question, once around and further.
    for _ in 0..12 {
        page.key(Key::Tab, 0);
        let outside = page.eval(&format!(
            "(() => {{ const e = document.activeElement; \
             return e === document.body || e.closest({}) ? null : e.outerHTML; }})()",
            quoted("[data-overlay=\"settings_question\"]")
        ));
        assert_eq!(outside, Json::Null, "the focus is behind the question");
    }
    page.assert_no_post();
}

// --- The closing and the Emergency halt.

// Proves: TC-010-027-P
// Factor: question=open, course=closingAsked
#[test]
fn the_closing_asks_over_the_question_no_leads_back_and_yes_gives_the_close_answer() {
    let mut page = open_question();
    page.click(&inside(&control("close")));
    assert!(page.visible(&closing_question()));
    let text = page.shown_text(&closing_question());
    assert!(
        text.contains("Stop the server? Every station shuts down."),
        "{text}"
    );
    page.click(&format!("{} {}", closing_question(), control("no")));
    assert!(!page.exists(&closing_question()));
    assert_open(&mut page);
    page.assert_no_post();

    page.click(&inside(&control("close")));
    page.click(&format!("{} {}", closing_question(), control("yes")));
    assert_eq!(page.one_post().name, "shack_close_answer");
    assert!(!page.exists(&closing_question()), "Yes takes it away");
    give(&mut page, vec![ShackValue::ShackClosing(true)]);
    assert_gone_without_settings(&mut page);
}

// Proves: TC-010-027-P
// Factor: question=otherDirectoryNamed, course=closingAsked
#[test]
fn the_server_is_stopped_from_the_question_once_a_directory_is_named() {
    let mut page = other_named();
    page.click(&inside(&control("close")));
    page.click(&format!("{} {}", closing_question(), control("no")));
    assert_other_named(&mut page);
    page.click(&inside(&control("close")));
    page.click(&format!("{} {}", closing_question(), control("yes")));
    assert_eq!(page.one_post().name, "shack_close_answer");
}

// Proves: TC-010-027-E
// Factor: question=open, course=closingAsked
#[test]
fn while_the_log_is_read_the_question_offers_no_closing() {
    let shack = with_shack(
        asking(SettingsQuestion::Open, DIRECTORY),
        ShackValue::LogFileRead(None),
    );
    let mut page = open_shack(shack);
    assert_open(&mut page);
    assert!(!page.visible(&inside(&control("close"))), "as on the bar");
    assert!(page.visible(&inside(&act("emergency_halt_request"))));
    let read = ShackValue::LogFileRead(Some(LogFileRead::NoLogFile));
    give(&mut page, vec![read]);
    assert_closing_and_halt(&mut page);
}

// Proves: TC-010-027-N
// Factor: question=open, course=closingAsked
#[test]
fn a_page_opened_while_the_shack_closes_shows_no_question() {
    let shack = with_shack(
        asking(SettingsQuestion::Open, DIRECTORY),
        ShackValue::ShackClosing(true),
    );
    let mut page = open_shack(shack);
    assert_gone_without_settings(&mut page);
}

// Proves: TC-010-027-P
// Factor: question=open, course=closingAsked
#[test]
fn the_emergency_halt_in_the_question_is_given_at_once_and_the_question_stays() {
    let mut page = open_question();
    page.click(&inside(&act("emergency_halt_request")));
    let post = page.one_post();
    assert_eq!(post.name, "emergency_halt_request");
    assert_eq!(post.station, None);
    assert_open(&mut page);
    assert!(!page.exists(&closing_question()), "it asks nothing");
}

// --- A new build.

// Proves: TC-010-027-P
// Factor: question=open, course=newBuildSeen
#[test]
fn a_new_build_loads_the_page_and_the_question_shows_after_it() {
    let asks = || opening_of_other_build(asking(SettingsQuestion::Open, DIRECTORY));
    let mut page = open_question();
    assert_eq!(loads(&mut page), 0.0);
    new_socket(&mut page, &asks());
    assert_eq!(loads(&mut page), 1.0, "the question holds no load");
    load_again(&mut page, &asks());
    assert_open(&mut page);
    page.assert_no_post();
}

// Proves: TC-010-027-P
// Factor: question=otherDirectoryNamed, course=newBuildSeen
#[test]
fn a_new_build_loads_the_page_also_once_a_directory_is_named() {
    let named = asking(SettingsQuestion::OtherDirectoryNamed, OTHER);
    let mut page = other_named();
    new_socket(&mut page, &opening_of_other_build(named.clone()));
    assert_eq!(loads(&mut page), 1.0);
    load_again(&mut page, &opening_of_other_build(named));
    assert_other_named(&mut page);
}

/// The program of another build comes while the settings still ask.
fn new_build_seen(page: &mut Page) {
    let asks = opening_of_other_build(asking(SettingsQuestion::Open, DIRECTORY));
    new_socket(page, &asks);
}

/// The path given and not taken is still in the field, and a new build seen now loads the page at
/// once.
#[track_caller]
fn assert_path_stays_and_holds_no_load(page: &mut Page) {
    assert_eq!(control_value(page, &field()).as_deref(), Some(OTHER));
    assert_eq!(loads(page), 0.0);
    new_build_seen(page);
    assert_eq!(loads(page), 1.0, "a path given holds no load");
}

/// The page with a path typed and not given, which has then seen another build and holds its load.
#[track_caller]
fn typed_and_new_build_seen() -> Page {
    let mut page = open_question();
    type_path(&mut page, OTHER);
    let asks = opening_of_other_build(asking(SettingsQuestion::Open, DIRECTORY));
    new_socket(&mut page, &asks);
    time_goes_on(&mut page);
    assert_eq!(loads(&mut page), 0.0, "the typed path holds the load");
    assert_eq!(control_value(&mut page, &field()).as_deref(), Some(OTHER));
    page.assert_no_post();
    page
}

// Proves: TC-010-027-E
// Factor: question=open, course=newBuildWhileTyped
#[test]
fn a_path_typed_holds_the_load_of_a_new_build_until_it_is_given() {
    let mut page = typed_and_new_build_seen();
    confirm(&mut page);
    assert_eq!(
        page.one_post().shack_act(),
        ShackAct::SaveShack(save_directory())
    );
    time_goes_on(&mut page);
    assert_eq!(loads(&mut page), 1.0);
}

/// What is in a field that holds no path.
const NO_PATH: [&str; 2] = ["", "   "];

/// The field is left with no path in it.
#[track_caller]
fn take_path_away(page: &mut Page, left: &str) {
    page.fill(&field(), left);
    assert_eq!(
        control_value(page, &field()).as_deref(),
        Some(left),
        "inconclusive: the field still holds a path"
    );
}

// Proves: TC-010-027-E
// Factor: question=open, course=newBuildSeen
#[test]
fn a_field_emptied_or_of_blanks_only_holds_no_load() {
    for left in NO_PATH {
        let mut page = open_question();
        type_path(&mut page, OTHER);
        take_path_away(&mut page, left);
        new_build_seen(&mut page);
        assert_eq!(loads(&mut page), 1.0, "{left:?} holds no load");
        page.assert_no_post();
    }
}

// Proves: TC-010-027-E
// Factor: question=open, course=newBuildWhileTyped
#[test]
fn a_path_typed_holds_the_load_only_until_the_field_is_emptied() {
    for left in NO_PATH {
        let mut page = typed_and_new_build_seen();
        take_path_away(&mut page, left);
        time_goes_on(&mut page);
        assert_eq!(loads(&mut page), 1.0, "{left:?} holds no load");
        page.assert_no_post();
    }
}

/// After a refusal another path typed holds the load as the first did; an emptied field does not.
// Proves: TC-010-027-E
// Factor: question=open, course=directoryRefused
#[test]
fn after_a_refused_path_only_another_path_typed_holds_the_load() {
    let refusal = refused(SettingsRefusal::InvalidSettings, Some("settingsDirectory"));
    let refused_page = || {
        let mut page = open_question();
        answer_with(&mut page, "save_shack", &refusal);
        type_path(&mut page, OTHER);
        confirm(&mut page);
        assert_told_in_the_question(&mut page, refusal.message().expect("its words"));
        page
    };
    for left in NO_PATH {
        let mut page = refused_page();
        take_path_away(&mut page, left);
        new_build_seen(&mut page);
        assert_eq!(loads(&mut page), 1.0, "{left:?} holds no load");
    }
    let mut page = refused_page();
    page.fill(&field(), "D:/Another");
    new_build_seen(&mut page);
    time_goes_on(&mut page);
    assert_eq!(loads(&mut page), 0.0, "another path, not yet given");
    assert_posts(&mut page, &["save_shack"]);
}

/// The path is dropped with the question: it holds no load any more and is never given.
// Proves: TC-010-027-E
// Factor: question=open, course=answeredOnOtherPage
#[test]
fn a_path_typed_is_dropped_when_another_page_creates_the_settings() {
    let mut page = typed_and_new_build_seen();
    give(&mut page, created());
    time_goes_on(&mut page);
    assert_gone_without_settings(&mut page);
    assert_eq!(loads(&mut page), 1.0);
    page.assert_no_post();
}

/// The same when another page names a directory: the question stays and has no answer to give.
// Proves: TC-010-027-E
// Factor: question=open, course=answeredOnOtherPage
#[test]
fn a_path_typed_is_dropped_when_another_page_names_a_directory() {
    let mut page = typed_and_new_build_seen();
    give(
        &mut page,
        asked(SettingsQuestion::OtherDirectoryNamed, OTHER),
    );
    time_goes_on(&mut page);
    assert_other_named(&mut page);
    assert_eq!(loads(&mut page), 1.0);
    page.assert_no_post();
}

// Proves: TC-010-027-E
// Factor: question=open, course=closingAsked
#[test]
fn the_closings_question_over_it_holds_the_load_of_a_new_build() {
    let mut page = open_question();
    page.click(&inside(&control("close")));
    let asks = opening_of_other_build(asking(SettingsQuestion::Open, DIRECTORY));
    new_socket(&mut page, &asks);
    time_goes_on(&mut page);
    assert!(page.visible(&closing_question()), "it stays");
    assert_eq!(loads(&mut page), 0.0);
    page.click(&format!("{} {}", closing_question(), control("no")));
    time_goes_on(&mut page);
    assert_eq!(loads(&mut page), 1.0);
}
