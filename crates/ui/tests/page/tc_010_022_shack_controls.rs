//! TC-010-022 'The shack's own controls and its problems' (CL-010-31, CL-010-07, CL-010-16). The
//! texts of the entries are the page's own ERROR_ENTRIES filled in as the requirement says, a value
//! in words the page's `words`; the text of lotwUploadFailed is read from the SysmlModel.

use crate::prelude::*;
use wsjt_rust_radiocontroller::{LevelWarning, MeterReadings, RadioNotReady};
use wsjt_rust_settings::{
    RadioChoice, RadioKind, RenamedStrategy, RunDirectory, SavedPart, SettingChange,
};
use wsjt_rust_shacklog::{
    ImportRefusalReason, ImportRefused, LoTWUploadCause, LoTWUploadFailure, LogFileRead, LogImport,
    LogQSO,
};
use wsjt_rust_shacktime::{CurrentTimeMs, ShackTimeCondition};
use wsjt_rust_ui::{AnswerItem, ShackAct};

/// An entry below the ShackUI's bar.
fn shack_entry(name: &str) -> String {
    shack_at(&entry(name))
}

/// The slice count on the bar.
fn slice_count() -> String {
    shack_at(&act_choice("save_shack", "slice_count"))
}

/// The meters the transmitter twin gives: ALC 10, power 80 %, SWR 1.3.
fn meters(swr_times_ten: i64) -> ShackValue {
    ShackValue::Meters(Some(MeterReadings {
        alc: Some(10),
        po_pct: Some(80),
        swr_times_ten: Some(swr_times_ten),
    }))
}

/// The fixed state of the SWR's colour, on the meters or inside them.
fn swr_state(page: &mut Page) -> Option<String> {
    match page.eval(&format!(
        "(() => {{ const m = __wsjtRust.one({}); if (!m) return null; \
         const e = m.hasAttribute('data-state') ? m : m.querySelector('[data-state]'); \
         return e ? e.getAttribute('data-state') : null; }})()",
        quoted(&shack_at(&value("meters")))
    )) {
        Json::String(state) => Some(state),
        _ => None,
    }
}

/// The page of the base shack with the meters given and these values anew.
fn shack_page(values: Vec<ShackValue>) -> Page {
    let shack = values
        .into_iter()
        .fold(with_shack(shack_base(), meters(13)), with_shack);
    open_shack(shack)
}

/// The base run: the shack time as UTC, the meters with the SWR to one decimal and no colour, no
/// slice count while the radio offers one slice, no problem; the closing offered.
// Proves: TC-010-022-P
#[test]
fn the_bar_shows_the_shack_time_and_the_meters_and_no_problem() {
    let mut page = shack_page(Vec::new());
    assert_eq!(
        page.shown_text(&shack_at(&value("current_time_ms"))),
        utc(T0 + 3_000)
    );
    let meters = page.shown_text(&shack_at(&value("meters")));
    assert!(meters.contains("1.3"), "the SWR: {meters}");
    assert_eq!(swr_state(&mut page), None);
    assert!(!page.visible(&slice_count()), "one slice: no slice count");
    assert_eq!(page.count(&shack_at("[data-entry]")), 0);
    let closing = shack_at(&control("close"));
    assert!(page.visible(&closing));
    assert_eq!(page.shown_text(&closing), "Stop server");
}

/// The shack time given `at` ms, `ms` later on the page's clock; only the heartbeat comes meanwhile.
fn shack_time_after(page: &mut Page, at: i64, ms: u64) -> String {
    page.shack(vec![ShackValue::CurrentTimeMs(CurrentTimeMs(at))]);
    page.settle();
    page.advance_with_heartbeats(ms);
    page.shown_text(&shack_at(&value("current_time_ms")))
}

/// The shack time runs on by the time passed since the last value came, and the next value takes its
/// place at once, also an earlier one.
// Proves: TC-010-022-P
// Factor: seconds=counted
#[test]
fn the_shack_time_runs_on_between_two_values_of_it() {
    let mut page = shack_page(Vec::new());
    assert_eq!(shack_time_after(&mut page, T0, 2_000), utc(T0 + 2_000));
    assert_eq!(shack_time_after(&mut page, T0 + 1_000, 0), utc(T0 + 1_000));
    assert_eq!(
        shack_time_after(&mut page, T0 + 1_000, 61_000),
        utc(T0 + 62_000)
    );
}

/// Just before a second has passed the one before still shows; the new one shows while it lasts.
// Proves: TC-010-022-E
// Factor: seconds=counted
#[test]
fn the_shack_time_shows_a_second_once_it_is_whole() {
    let mut page = shack_page(Vec::new());
    assert_eq!(shack_time_after(&mut page, T0, 999), utc(T0));
    assert_eq!(shack_time_after(&mut page, T0, 1_999), utc(T0 + 1_000));
}

// Proves: TC-010-022-N
// Factor: seconds=counted
#[test]
fn a_shack_time_stale_or_not_given_does_not_run() {
    let mut page = shack_page(Vec::new());
    let before = shack_time_after(&mut page, T0, 1_000);
    page.eval("__wsjtRust.lose()");
    page.advance(5_000);
    let time = shack_at(&value("current_time_ms"));
    assert_eq!(page.shown_text(&time), before, "stale");

    let mut shack = shack_base();
    shack.retain(|v| !matches!(v, ShackValue::CurrentTimeMs(_)));
    let mut page = open_shack(shack);
    page.advance(5_000);
    let text = page.shown_text(&time);
    assert!(text.contains("not known"), "{text}");
}

// Proves: TC-010-022-P
// Factor: slicesOffered=2
#[test]
fn two_slices_offered_show_the_slice_count_whose_choice_is_saved() {
    let mut page = shack_page(vec![ShackValue::SlicesOffered(2)]);
    assert_eq!(option_texts(&mut page, &slice_count()), ["1", "2"]);
    assert_eq!(chosen_text(&mut page, &slice_count()), "1");
    pick(&mut page, &slice_count(), "2");
    assert_eq!(
        page.one_post().shack_act(),
        ShackAct::SaveShack(wsjt_rust_settings::SaveShack {
            expected_revision: None,
            changes: vec![SettingChange::SliceCount(2)],
        })
    );
}

/// The closing's question, opened.
#[track_caller]
fn question_opened() -> (Page, String) {
    let mut page = shack_page(Vec::new());
    page.click(&shack_at(&control("close")));
    let question = shack_at(&overlay("shack_close"));
    assert!(page.visible(&question), "the question");
    (page, question)
}

/// The same, with its text and its answers.
#[track_caller]
fn closing_question() -> (Page, String) {
    let (mut page, question) = question_opened();
    let text = page.shown_text(&question);
    assert!(
        text.contains("Stop the server? Every station shuts down."),
        "{text}"
    );
    for (answer, label) in [("yes", "Yes"), ("no", "No")] {
        let answer = format!("{question} {}", control(answer));
        assert_eq!(page.shown_text(&answer), label);
    }
    page.assert_no_post();
    (page, question)
}

// Proves: TC-010-022-P
// Factor: closing=confirmed
#[test]
fn yes_gives_the_shack_close_answer() {
    let (mut page, question) = closing_question();
    page.click(&format!("{question} {}", control("yes")));
    assert_eq!(page.one_post().name, "shack_close_answer");
}

// Proves: TC-010-022-N
// Factor: closing=notConfirmed
#[test]
fn no_closes_the_question_and_gives_nothing() {
    let (mut page, question) = closing_question();
    page.click(&format!("{question} {}", control("no")));
    page.assert_no_post();
    assert!(!page.exists(&question));
}

// Proves: TC-010-022-P
// Factor: barLine=closing
#[test]
fn while_the_shack_closes_the_bar_shows_stopping_and_the_question_goes() {
    let (mut page, question) = question_opened();
    page.shack(vec![ShackValue::ShackClosing(true)]);
    page.settle();
    assert!(!page.exists(&question));
    assert!(!page.visible(&shack_at(&control("close"))));
    let shown = page.shown_text(&shack_at(""));
    assert!(shown.contains("Stopping"), "{shown}");
    assert!(!shown.contains("Closing"), "{shown}");
}

/// No sentence of the text says that a program or the shack closes.
#[track_caller]
fn assert_no_program_closes(text: &str) {
    for sentence in text.to_lowercase().split('.') {
        let of_the_program = sentence.contains("program") || sentence.contains("shack");
        assert!(!(of_the_program && sentence.contains("clos")), "{text}");
    }
}

/// The text says that the server stops, in whatever words, and not that a program or the shack
/// closes.
#[track_caller]
fn assert_says_the_server_stops(text: &str) {
    let says = |sentence: &str| sentence.contains("server") && sentence.contains("stop");
    assert!(
        text.to_lowercase().split('.').any(says),
        "the server stops: {text}"
    );
    assert_no_program_closes(text);
}

/// The text says that the server goes on, or that it does not stop, in whatever words; nothing in
/// it says that something stops, or that a program or the shack closes.
#[track_caller]
fn assert_says_the_server_goes_on(text: &str) {
    let has = |clause: &str, words: &[&str]| words.iter().any(|word| clause.contains(word));
    let denied = |clause: &str| has(clause, &["not", "n't", "never", "no "]);
    let stops = |clause: &str| clause.contains("stop");
    let goes_on = |clause: &str| {
        let words = [
            "keep", "run", "go on", "goes on", "continu", "stay", "remain",
        ];
        has(clause, &words) && !denied(clause)
    };
    let lower = text.to_lowercase();
    let mut clauses = lower.split(['.', ';']);
    assert!(
        !clauses.clone().any(|c| stops(c) && !denied(c)),
        "nothing stops: {text}"
    );
    assert!(
        clauses.any(|c| c.contains("server") && (stops(c) || goes_on(c))),
        "the server goes on: {text}"
    );
    assert_no_program_closes(text);
}

// Proves: TC-010-022-P
// Factor: closing=confirmed
#[test]
fn the_help_of_the_button_and_of_the_answers_is_about_the_server() {
    let (mut page, question) = question_opened();
    let button = page.help(&shack_at(&control("close")));
    assert_says_the_server_stops(&button.expect("the help of the button"));
    let yes = page.help(&format!("{question} {}", control("yes")));
    assert_says_the_server_stops(&yes.expect("the help of Yes"));
    // Only the help of No says that the server goes on.
    let no = page.help(&format!("{question} {}", control("no")));
    assert_says_the_server_goes_on(&no.expect("the help of No"));
}

// Proves: TC-010-022-P
// Factor: barLine=closing
#[test]
fn a_setting_disabled_while_the_shack_closes_says_that_the_server_stops() {
    let mut page = shack_page(Vec::new());
    page.click(&shack_at(&control("settings")));
    let callsign = format!("{} [data-setting=\"callsign\"]", drawer());
    assert_eq!(page.disabled(&callsign), Some(false), "before the closing");
    page.shack(vec![ShackValue::ShackClosing(true)]);
    page.settle();
    assert_eq!(page.disabled(&callsign), Some(true));
    assert_says_the_server_stops(&page.help(&callsign).expect("the reason"));
}

// Proves: TC-010-022-N
// Factor: barLine=closing
#[test]
fn the_refusal_of_a_log_import_while_the_shack_closes_says_that_the_server_stops() {
    let refused = AnswerItem::ImportRefused(ImportRefused {
        log_import: LogImport { file: Vec::new() },
        reason: ImportRefusalReason::ShackClosing,
    });
    assert_says_the_server_stops(refused.message().expect("the message of the refusal"));
}

// Proves: TC-010-022-P
// Factor: barLine=starting
#[test]
fn before_the_log_is_read_the_bar_shows_starting_without_the_closing() {
    let mut page = shack_page(vec![ShackValue::LogFileRead(None)]);
    assert!(!page.visible(&shack_at(&control("close"))));
    assert!(page.shown_text(&shack_at("")).contains("Starting"));
}

// Proves: TC-010-022-P
// Factor: swr=high, problem=swrHigh
#[test]
fn swr_high_shows_the_swr_in_the_error_colour_and_its_entry() {
    let mut page = shack_page(vec![
        meters(25),
        ShackValue::Warnings(vec![LevelWarning::SwrHigh]),
    ]);
    assert_eq!(swr_state(&mut page).as_deref(), Some("error"));
    assert_shack_entry(&mut page, "swr_high", &[]);
}

// Proves: TC-010-022-P
// Factor: swr=fault, problem=swrFault
#[test]
fn swr_fault_shows_the_swr_in_the_error_colour_and_its_entry() {
    let mut page = shack_page(vec![
        meters(40),
        ShackValue::Warnings(vec![LevelWarning::SwrFault]),
    ]);
    assert_eq!(swr_state(&mut page).as_deref(), Some("error"));
    assert_shack_entry(&mut page, "swr_fault", &[]);
}

// Proves: TC-010-022-P
// Factor: swr=notGiven
#[test]
fn meters_not_given_show_as_not_known() {
    let mut page = shack_page(vec![ShackValue::Meters(None)]);
    let text = page.shown_text(&shack_at(&value("meters")));
    assert!(text.contains("not known"), "{text}");
}

/// The entry shows with its severity and its template filled in with these texts.
#[track_caller]
fn assert_shack_entry(page: &mut Page, name: &str, parts: &[&str]) {
    let (severity, template) = error_entry(page, name);
    let selector = shack_entry(name);
    let text = page.shown_text(&selector);
    assert!(
        text.starts_with(&filled(&template, parts)),
        "{text} for {template}"
    );
    assert_eq!(page.attr(&selector, "data-severity"), Some(severity));
}

// Proves: TC-010-022-P
// Factor: problem=radioNotReady
#[test]
fn radio_not_ready_shows_its_reasons_in_words() {
    let mut page = shack_page(vec![
        ShackValue::RadioNotReady(vec![RadioNotReady::LinkMissing]),
        ShackValue::RetryAfterMs(Some(5_000)),
    ]);
    let reason = in_words(&mut page, "radio_not_ready", "link_missing");
    assert_shack_entry(&mut page, "radio_not_ready", &[&reason]);
}

// Proves: TC-010-022-P
// Factor: problem=radioNotReady
#[test]
fn a_missing_audio_input_shows_in_words_and_not_as_its_name() {
    let reasons = vec![RadioNotReady::AudioInputMissing];
    let mut page = shack_page(vec![ShackValue::RadioNotReady(reasons)]);
    let name = "audio_input_missing";
    let reason = in_words(&mut page, "radio_not_ready", name);
    assert!(!reason.trim().is_empty());
    // A literal without words of its own shows as its name with spaces for the underscores.
    assert_ne!(reason.trim().replace(' ', "_"), name, "no words of its own");
    assert_shack_entry(&mut page, "radio_not_ready", &[&reason]);
    let text = page.shown_text(&shack_entry("radio_not_ready"));
    assert!(!text.contains(name), "{text}");
}

// Proves: TC-010-022-P
// Factor: problem=shackTimeOff
#[test]
fn an_unsynchronized_shack_time_blocks_tx() {
    let mut page = shack_page(vec![ShackValue::TimeCondition(
        ShackTimeCondition::Unsynchronized,
    )]);
    let condition = in_words(&mut page, "time_condition", "unsynchronized");
    assert_shack_entry(&mut page, "shack_time_off", &[&condition]);
}

// Proves: TC-010-022-P
// Factor: problem=otherRadioFound
#[test]
fn another_radio_found_names_both_models() {
    let mut page = shack_page(vec![
        ShackValue::RadioDiffers(true),
        ShackValue::RadioFound(Some(RadioChoice {
            model: "IC-705".into(),
            kind: RadioKind::Cat,
            slices_offered: 1,
        })),
    ]);
    assert_shack_entry(&mut page, "other_radio_found", &["IC-705", "IC-7300"]);
}

// Proves: TC-010-022-P
// Factor: problem=alcHigh
#[test]
fn alc_high_shows_its_entry() {
    let mut page = shack_page(vec![ShackValue::Warnings(vec![LevelWarning::AlcHigh])]);
    assert_shack_entry(&mut page, "alc_high", &[]);
    assert_eq!(swr_state(&mut page), None, "the SWR keeps its colour");
}

// Proves: TC-010-022-P
// Factor: problem=poLow
#[test]
fn po_low_shows_its_entry() {
    let mut page = shack_page(vec![ShackValue::Warnings(vec![LevelWarning::PoLow])]);
    assert_shack_entry(&mut page, "po_low", &[]);
}

// Proves: TC-010-022-P
// Factor: problem=powerNotReached
#[test]
fn power_not_reached_shows_its_entry() {
    let warning = LevelWarning::PowerNotReached;
    let mut page = shack_page(vec![ShackValue::Warnings(vec![warning])]);
    assert_shack_entry(&mut page, "power_not_reached", &[]);
    assert_eq!(swr_state(&mut page), None, "the SWR keeps its colour");
}

// Proves: TC-010-022-P
// Factor: problem=noLogFile
#[test]
fn no_log_file_shows_its_entry() {
    let mut page = shack_page(vec![ShackValue::LogFileRead(Some(LogFileRead::NoLogFile))]);
    assert_shack_entry(&mut page, "no_log_file", &[]);
}

// Proves: TC-010-022-P
// Factor: problem=logWriteError
#[test]
fn each_qso_not_logged_shows_one_entry() {
    let qso = |call: &str, time_on: &str| LogQSO {
        contact_id: format!("c-{call}"),
        station_letter: "A".into(),
        call: call.into(),
        qso_date: "20261220".into(),
        time_on: time_on.into(),
    };
    let mut page = shack_page(vec![ShackValue::NotLoggedQsos(vec![
        qso("K1ABC", "120130"),
        qso("DL1XYZ", "120415"),
    ])]);
    let (_, template) = error_entry(&mut page, "log_write_error");
    assert_eq!(
        page.texts(&shack_entry("log_write_error")),
        vec![
            filled(&template, &["A", "K1ABC", "20261220", "120130"]),
            filled(&template, &["A", "DL1XYZ", "20261220", "120415"]),
        ],
        "the oldest first"
    );
}

/// The doc of an ErrorEntry in the SysmlModel, on one line.
fn model_doc(name: &str) -> String {
    let path = format!(
        "{}/../../docs/sysml/ui/UIRequirements.sysml",
        env!("CARGO_MANIFEST_DIR")
    );
    let model = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let after = |text: &str, head: &str| match text.split_once(head) {
        Some((_, rest)) => rest.to_owned(),
        None => panic!("{head} in {path}"),
    };
    let entry = after(
        &after(&model, "enum def ErrorEntry {"),
        &format!("enum {name} {{"),
    );
    let (doc, _) = entry.split_once("*/").expect("the end of its doc");
    doc.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The severity and the text of an ErrorEntry, from its doc in the SysmlModel:
/// `<source>; <severity>; '<text>'.`
fn model_entry(name: &str) -> (String, String) {
    let doc = model_doc(name);
    let (before, quoted) = doc.split_once("; '").expect("its text");
    let (_, severity) = before.rsplit_once("; ").expect("its severity");
    let (text, _) = quoted.rsplit_once('\'').expect("the end of its text");
    (severity.to_owned(), text.to_owned())
}

// Proves: TC-010-022-P
// Factor: problem=lotwUploadFailed
#[test]
fn a_failed_upload_to_lotw_shows_what_was_not_sent_and_why() {
    let mut page = shack_page(vec![ShackValue::LotwUploadFailure(Some(
        LoTWUploadFailure {
            cause: LoTWUploadCause::TqslNotFound,
            not_sent: 4,
        },
    ))]);
    let cause = in_words(&mut page, "lotw_upload_failure", "tqsl_not_found");
    let (severity, template) = model_entry("lotwUploadFailed");
    let entry = shack_entry("lotw_upload_failed");
    assert_eq!(page.shown_text(&entry), filled(&template, &["4", &cause]));
    assert_eq!(page.attr(&entry, "data-severity"), Some(severity));
}

// Proves: TC-010-022-P
// Factor: problem=lotwQSOsSkipped
#[test]
fn an_upload_with_skipped_qsos_shows_their_number_and_no_exit_code() {
    let mut page = shack_page(vec![ShackValue::LotwUploadFailure(Some(
        LoTWUploadFailure {
            cause: LoTWUploadCause::TqslSkippedQSOs,
            not_sent: 3,
        },
    ))]);
    let doc = model_doc("lotwUploadFailed");
    let (_, reads) = doc
        .split_once("tqslSkippedQSOs reads '")
        .expect("the words of the cause");
    let (cause, _) = reads.split_once('\'').expect("the end of the words");
    let (severity, template) = model_entry("lotwUploadFailed");
    let entry = shack_entry("lotw_upload_failed");
    // The whole text, so an exit code would show.
    assert_eq!(page.shown_text(&entry), filled(&template, &["3", cause]));
    assert_eq!(page.attr(&entry, "data-severity"), Some(severity));
}

// Proves: TC-010-022-P
// Factor: problem=lotwUploadFailed
#[test]
fn an_upload_tqsl_failed_shows_its_exit_code() {
    let mut page = shack_page(vec![ShackValue::LotwUploadFailure(Some(
        LoTWUploadFailure {
            cause: LoTWUploadCause::TqslFailed { exit_code: 11 },
            not_sent: 4,
        },
    ))]);
    let words = in_words(&mut page, "lotw_upload_failure", "tqsl_failed");
    let (_, template) = model_entry("lotwUploadFailed");
    let with_number = filled(&template, &["4"]);
    let (before, rest) = with_number.split_once('<').expect("the place of the cause");
    let (_, after) = rest.split_once('>').expect("its end");
    let shown = page.shown_text(&shack_entry("lotw_upload_failed"));
    let cause = shown
        .strip_prefix(before)
        .and_then(|text| text.strip_suffix(after))
        .unwrap_or_else(|| panic!("{shown} reads {with_number}"));
    assert!(cause.contains(&words), "{cause}");
    let numbers: Vec<&str> = cause
        .split(|c: char| !c.is_ascii_digit())
        .filter(|n| !n.is_empty())
        .collect();
    assert_eq!(numbers, ["11"], "the exit code: {cause}");
}

fn directory_missing() -> ShackValue {
    ShackValue::RunDirectory(RunDirectory {
        path: Some("D:/WsjtRustSettings".into()),
        missing: true,
    })
}

// Proves: TC-010-022-P
// Factor: problem=settingsDirectoryMissing
#[test]
fn a_missing_settings_directory_shows_its_path() {
    let mut page = shack_page(vec![directory_missing()]);
    assert_shack_entry(
        &mut page,
        "settings_directory_missing",
        &["D:/WsjtRustSettings"],
    );
}

fn not_usable() -> ShackValue {
    ShackValue::UnusableSaved(vec![SavedPart::WantedList])
}

// Proves: TC-010-022-P
// Factor: problem=savedNotUsable
#[test]
fn saved_data_not_usable_shows_its_parts_in_words() {
    let mut page = shack_page(vec![not_usable()]);
    let part = in_words(&mut page, "unusable_saved", "wanted_list");
    assert_shack_entry(&mut page, "saved_not_usable", &[&part]);
}

fn renamed() -> ShackValue {
    ShackValue::RenamedStrategies(vec![RenamedStrategy {
        saved_name: "DX hunt".into(),
        read_name: "DX hunt (2)".into(),
    }])
}

// Proves: TC-010-022-P
// Factor: problem=strategyRenamed
#[test]
fn a_renamed_strategy_shows_both_names() {
    let mut page = shack_page(vec![renamed()]);
    assert_shack_entry(&mut page, "strategy_renamed", &["DX hunt", "DX hunt (2)"]);
}

/// A click on the entry opens the shack's Settings at this section, in view.
#[track_caller]
fn assert_opens_at(values: Vec<ShackValue>, name: &str, section: &str) {
    let mut page = shack_page(values);
    page.click(&shack_entry(name));
    assert!(page.visible(&drawer()), "Settings opens");
    assert_eq!(tab_shown(&mut page), section);
    let at = format!("{} [data-section=\"{section}\"]", drawer());
    let in_view = page.eval(&format!(
        "(() => {{ const b = __wsjtRust.one({}).getBoundingClientRect(); \
         return b.top >= 0 && b.top < innerHeight; }})()",
        quoted(&at)
    ));
    assert_eq!(in_view, Json::Bool(true), "at {section}");
    page.assert_no_post();
}

// Proves: TC-010-022-P
// Factor: problem=settingsDirectoryMissing, clicked=opensFiles
#[test]
fn a_click_on_settings_directory_missing_opens_settings_at_files() {
    assert_opens_at(
        vec![directory_missing()],
        "settings_directory_missing",
        "files",
    );
}

// Proves: TC-010-022-P
// Factor: problem=strategyRenamed, clicked=opensStrategies
#[test]
fn a_click_on_strategy_renamed_opens_settings_at_strategies() {
    assert_opens_at(vec![renamed()], "strategy_renamed", "strategies");
}

// Proves: TC-010-022-P
// Factor: problem=radioNotReady, clicked=opensRadio
#[test]
fn a_click_on_radio_not_ready_opens_settings_at_radio() {
    assert_opens_at(
        vec![ShackValue::RadioNotReady(vec![RadioNotReady::LinkMissing])],
        "radio_not_ready",
        "radio",
    );
}

// Proves: TC-010-022-N
// Factor: problem=savedNotUsable, clicked=doesNothing
#[test]
fn a_click_on_saved_not_usable_does_nothing() {
    let mut page = shack_page(vec![not_usable()]);
    page.click(&shack_entry("saved_not_usable"));
    page.settle();
    assert!(!page.exists(&shack_at(&overlay("settings"))));
    page.assert_no_post();
}
