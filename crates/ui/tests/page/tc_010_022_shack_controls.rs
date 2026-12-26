//! TC-010-022 'The shack's own controls and its problems' (CL-010-31, CL-010-07, CL-010-16). The
//! texts of the entries are the page's own ERROR_ENTRIES filled in as the requirement says, a value
//! in words the page's `words`; the texts of the entries of the callsign logs and the order of all
//! entries are read from the SysmlModel.

use crate::prelude::fit::{scroll_bars, texts_of, NO_BARS};
use crate::prelude::*;
use wsjt_rust_radiocontroller::{LevelWarning, MeterReadings, RadioNotReady};
use wsjt_rust_settings::{
    LoTWStationLocation, RadioChoice, RadioKind, RenamedStrategy, RunDirectory, SavedPart,
    SettingChange,
};
use wsjt_rust_shacklog::{
    ImportRefusalReason, ImportRefused, LoTWNotSigned, LoTWUploadCause, LoTWUploadFailure,
    LogFileRead, LogImport, LogQSO, LogWithoutStationLocation,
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
        callsign_log_counts: Vec::new(),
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

/// The problem shown before goes: what the shack gave is stale.
// Proves: TC-010-022-P
// Factor: problem=linkLost
#[test]
fn a_lost_link_stands_alone_in_the_shacks_block_without_a_scroll_bar() {
    let mut page = shack_page(vec![no_log_file()]);
    assert_eq!(entries_of_bar(&mut page), ["no_log_file"]);
    page.eval("__wsjtRust.lose()");
    page.settle();
    assert_eq!(entries_of_bar(&mut page), ["link_lost"]);
    let shown = "[data-ui=\"shack\"] .below-bar [data-entry=\"link_lost\"]";
    let (severity, text) = error_entry(&mut page, "link_lost");
    assert_eq!(page.shown_text(shown), text);
    assert_eq!(page.attr(shown, "data-severity"), Some(severity));
    assert_eq!(scroll_bars(&mut page, shown), NO_BARS);
}

/// The names of the entries below the bar, without those of a StationUI.
fn entries_of_bar(page: &mut Page) -> Vec<String> {
    let names = page.eval(
        "__wsjtRust.all('[data-ui=\"shack\"] [data-entry]') \
         .filter((e) => !e.closest('[data-ui=\"station\"]')).map((e) => e.dataset.entry)",
    );
    texts_of(names)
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

/// The text of the SysmlModel's file after this head, which it has.
fn model_after(head: &str) -> String {
    let path = format!(
        "{}/../../docs/sysml/ui/UIRequirements.sysml",
        env!("CARGO_MANIFEST_DIR")
    );
    let model = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    match model.split_once(head) {
        Some((_, rest)) => rest.to_owned(),
        None => panic!("{head} in {path}"),
    }
}

/// The text up to the end of its first doc, on one line.
fn doc_of(text: &str) -> String {
    let (doc, _) = text.split_once("*/").expect("the end of the doc");
    doc.split_whitespace().collect::<Vec<_>>().join(" ")
}

const ERROR_ENTRY: &str = "enum def ErrorEntry {";

/// The doc of an ErrorEntry in the SysmlModel, on one line.
fn model_doc(name: &str) -> String {
    let entries = model_after(ERROR_ENTRY);
    let (_, entry) = entries
        .split_once(&format!("enum {name} {{"))
        .unwrap_or_else(|| panic!("the ErrorEntry {name}"));
    doc_of(entry)
}

/// The severity and the text of an ErrorEntry, from its doc in the SysmlModel:
/// `<source>; <severity>; one entry for each, in their order: '<text>'`.
fn model_entry(name: &str) -> (String, String) {
    let doc = model_doc(name);
    let (_, rest) = doc.split_once("; ").expect("the end of its source");
    let (severity, rest) = rest.split_once("; ").expect("its severity");
    let (_, quoted) = rest.split_once('\'').expect("its text");
    let (text, _) = quoted.split_once('\'').expect("the end of its text");
    (severity.to_owned(), text.to_owned())
}

/// The page shows exactly one entry for each of these rows, in their order, with the text and the
/// severity the SysmlModel gives them.
#[track_caller]
fn assert_model_entries(page: &mut Page, model: &str, name: &str, rows: &[&[&str]]) {
    let (severity, template) = model_entry(model);
    let expected: Vec<String> = rows.iter().map(|parts| filled(&template, parts)).collect();
    assert_eq!(page.texts(&shack_entry(name)), expected);
    let other = format!("{}:not([data-severity=\"{severity}\"])", shack_entry(name));
    assert_eq!(page.count(&other), 0, "each is of severity {severity}");
}

/// The callsign of the shack and the same with an addition, in the order the shack log gives them.
const TWO_CALLSIGNS: [&str; 2] = ["HB9BLA", "HB9BLA/P"];

/// The last upload of this callsign's log failed.
fn upload_failure(callsign: &str, cause: LoTWUploadCause, not_sent: usize) -> LoTWUploadFailure {
    LoTWUploadFailure {
        callsign: callsign.into(),
        cause,
        not_sent,
    }
}

fn upload_failed(cause: LoTWUploadCause, not_sent: usize) -> ShackValue {
    ShackValue::LotwUploadFailures(vec![upload_failure(TWO_CALLSIGNS[0], cause, not_sent)])
}

// Proves: TC-010-022-P
// Factor: problem=lotwUploadFailed
#[test]
fn a_failed_upload_to_lotw_shows_what_was_not_sent_and_why() {
    let mut page = shack_page(vec![upload_failed(LoTWUploadCause::TqslNotFound, 4)]);
    let cause = in_words(&mut page, "lotw_upload_failure", "tqsl_not_found");
    assert_model_entries(
        &mut page,
        "lotwUploadFailed",
        "lotw_upload_failed",
        &[&["HB9BLA", "4", &cause]],
    );
}

/// Each callsign log whose upload failed has its own entry, with its own number and cause.
// Proves: TC-010-022-E
// Factor: problem=lotwUploadFailed
#[test]
fn two_failed_uploads_show_one_entry_for_each_callsign_in_their_order() {
    let mut page = shack_page(vec![ShackValue::LotwUploadFailures(vec![
        upload_failure(TWO_CALLSIGNS[0], LoTWUploadCause::TimeLimit, 12),
        upload_failure(TWO_CALLSIGNS[1], LoTWUploadCause::FileNotWritten, 3),
    ])]);
    let time_limit = in_words(&mut page, "lotw_upload_failure", "time_limit");
    let not_written = in_words(&mut page, "lotw_upload_failure", "file_not_written");
    assert_model_entries(
        &mut page,
        "lotwUploadFailed",
        "lotw_upload_failed",
        &[
            &["HB9BLA", "12", &time_limit],
            &["HB9BLA/P", "3", &not_written],
        ],
    );
}

/// The files of two other callsigns; `$&` has a meaning of its own in a replacement of JavaScript.
const UNREADABLE_PATHS: [&str; 2] = ["C:\\Logs\\DL_HB9BLA.adi", "C:\\Logs $& more\\HB9BLA_P.adi"];

/// The two files could not be used.
fn unreadable_logs() -> ShackValue {
    ShackValue::UnreadableCallsignLogs(UNREADABLE_PATHS.map(String::from).to_vec())
}

// Proves: TC-010-022-P
// Factor: problem=callsignLogUnreadable
#[test]
fn each_unreadable_log_of_another_callsign_shows_its_path() {
    let mut page = shack_page(vec![unreadable_logs()]);
    assert_model_entries(
        &mut page,
        "callsignLogUnreadable",
        "callsign_log_unreadable",
        &[&[UNREADABLE_PATHS[0]], &[UNREADABLE_PATHS[1]]],
    );
}

/// Two callsign logs without a LoTWStationLocation, with records not yet sent.
fn logs_without_location() -> ShackValue {
    let log = |callsign: &str, not_sent| LogWithoutStationLocation {
        callsign: callsign.into(),
        not_sent,
    };
    ShackValue::LogsWithoutStationLocation(vec![
        log(TWO_CALLSIGNS[0], 1),
        log(TWO_CALLSIGNS[1], 27),
    ])
}

/// The settings name one station location, that of a third callsign.
fn one_location() -> ShackValue {
    ShackValue::LotwStationLocations(vec![LoTWStationLocation {
        callsign: "DL/HB9BLA".into(),
        name: "Black Forest".into(),
    }])
}

#[track_caller]
fn assert_locations_missing(page: &mut Page) {
    assert_model_entries(
        page,
        "lotwStationLocationMissing",
        "lotw_station_location_missing",
        &[&["HB9BLA", "1"], &["HB9BLA/P", "27"]],
    );
}

// Proves: TC-010-022-P
// Factor: problem=lotwStationLocationMissing
#[test]
fn each_log_without_a_station_location_shows_its_callsign_and_number() {
    let mut page = shack_page(vec![logs_without_location(), one_location()]);
    assert_locations_missing(&mut page);
}

/// Without any station location the operator uploads nothing and is not warned; the first one named
/// brings the entries, and the last one deleted takes them away.
// Proves: TC-010-022-N
// Factor: problem=lotwStationLocationMissing
#[test]
fn while_no_callsign_has_a_station_location_there_is_no_warning() {
    let mut page = shack_page(vec![logs_without_location()]);
    assert_eq!(page.count(&shack_at("[data-entry]")), 0, "none is named");
    page.shack(vec![one_location()]);
    page.settle();
    assert_locations_missing(&mut page);
    page.shack(vec![ShackValue::LotwStationLocations(Vec::new())]);
    page.settle();
    assert_eq!(page.count(&shack_at("[data-entry]")), 0, "none any more");
}

/// So many QSOs of this callsign's log that TQSL cannot sign.
fn not_signed(callsign: &str, count: usize) -> LoTWNotSigned {
    LoTWNotSigned {
        callsign: callsign.into(),
        count,
    }
}

// Proves: TC-010-022-P
// Factor: problem=lotwQSOsNotSigned
#[test]
fn each_log_with_qsos_tqsl_cannot_sign_shows_its_number_and_callsign() {
    let logs = vec![
        not_signed(TWO_CALLSIGNS[0], 1),
        not_signed(TWO_CALLSIGNS[1], 27),
    ];
    let mut page = shack_page(vec![ShackValue::LotwNotSigned(logs)]);
    assert_model_entries(
        &mut page,
        "lotwQSOsNotSigned",
        "lotw_qs_os_not_signed",
        &[&["1", "HB9BLA"], &["27", "HB9BLA/P"]],
    );
    page.shack(vec![ShackValue::LotwNotSigned(Vec::new())]);
    page.settle();
    assert_eq!(page.count(&shack_at("[data-entry]")), 0, "none any more");
}

/// The whole text, so an exit code would show.
// Proves: TC-010-022-E
// Factor: problem=lotwUploadFailed
#[test]
fn an_upload_whose_signed_file_cannot_be_read_says_so_in_words_without_an_exit_code() {
    let mut page = shack_page(vec![upload_failed(
        LoTWUploadCause::SignedFileUnreadable,
        3,
    )]);
    let name = "signed_file_unreadable";
    let cause = in_words(&mut page, "lotw_upload_failure", name);
    // A literal without words of its own shows as its name with spaces for the underscores.
    assert_ne!(cause.trim().replace(' ', "_"), name, "no words of its own");
    assert_model_entries(
        &mut page,
        "lotwUploadFailed",
        "lotw_upload_failed",
        &[&["HB9BLA", "3", &cause]],
    );
}

// Proves: TC-010-022-P
// Factor: problem=lotwUploadFailed
#[test]
fn an_upload_tqsl_failed_shows_its_exit_code() {
    let cause = LoTWUploadCause::TqslFailed { exit_code: 11 };
    let mut page = shack_page(vec![upload_failed(cause, 4)]);
    let words = in_words(&mut page, "lotw_upload_failure", "tqsl_failed");
    let (_, template) = model_entry("lotwUploadFailed");
    let with_number = filled(&template, &["HB9BLA", "4"]);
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

fn not_logged() -> ShackValue {
    ShackValue::NotLoggedQsos(vec![LogQSO {
        contact_id: "c-1".into(),
        station_letter: "A".into(),
        call: "K1ABC".into(),
        qso_date: "20261220".into(),
        time_on: "120130".into(),
    }])
}

fn no_log_file() -> ShackValue {
    ShackValue::LogFileRead(Some(LogFileRead::NoLogFile))
}

fn warned(warning: LevelWarning) -> ShackValue {
    ShackValue::Warnings(vec![warning])
}

/// The names of the problems 'CL-010-31' says the ShackUI lists, on the link, in the order of the
/// ErrorEntries of the SysmlModel, which is the order shown.
fn listed_problems() -> Vec<String> {
    let requirement = doc_of(&model_after("requirement <'CL-010-31'>"));
    let (_, listed) = requirement
        .split_once("as the controls list theirs (CL-037-02): ")
        .expect("the problems of the ShackUI");
    let (listed, _) = listed
        .split_once(" and the operator link's entries")
        .expect("the end of the problems");
    let listed: Vec<&str> = listed.split(", ").collect();

    let entries = model_after(ERROR_ENTRY);
    let (entries, _) = entries
        .split_once("verification <")
        .expect("the end of the ErrorEntries");
    let ordered: Vec<&str> = entries
        .lines()
        .filter_map(|line| line.trim().strip_prefix("enum ")?.split(' ').next())
        .filter(|name| listed.contains(name))
        .collect();
    assert_eq!(ordered.len(), listed.len(), "{listed:?} in {ordered:?}");
    // A word begins at a capital after a small letter, or before one: lotwQSOs is lotw_qs_os.
    let on_link = |name: &str| {
        let letters: Vec<char> = name.chars().collect();
        let small = |at: usize| letters.get(at).is_some_and(char::is_ascii_lowercase);
        let mut out = String::new();
        for (at, letter) in letters.iter().enumerate() {
            if letter.is_ascii_uppercase() && at > 0 && (small(at - 1) || small(at + 1)) {
                out.push('_');
            }
            out.push(letter.to_ascii_lowercase());
        }
        out
    };
    ordered.into_iter().map(on_link).collect()
}

/// The names of the entries below the bar, from the top.
fn entries_shown(page: &mut Page) -> Vec<String> {
    let names = page.eval(&format!(
        "__wsjtRust.all({}).map(e => e.getAttribute('data-entry'))",
        quoted(&shack_at("[data-entry]"))
    ));
    match names {
        Json::Array(names) => names
            .into_iter()
            .map(|name| match name {
                Json::String(name) => name,
                other => other.text(),
            })
            .collect(),
        other => panic!("the entries: {}", other.text()),
    }
}

/// Every problem at once, the warnings given in another order than shown. Saved data not usable
/// shows only while the settings directory is there, so these two take turns.
// Proves: TC-010-022-E
// Factor: problem=settingsDirectoryMissing
#[test]
fn all_problems_at_once_stand_in_the_order_of_the_entries() {
    let one_log_without = ShackValue::LogsWithoutStationLocation(vec![LogWithoutStationLocation {
        callsign: TWO_CALLSIGNS[1].into(),
        not_sent: 27,
    }]);
    let mut page = shack_page(vec![
        renamed(),
        not_usable(),
        one_location(),
        one_log_without,
        ShackValue::LotwNotSigned(vec![not_signed(TWO_CALLSIGNS[0], 2)]),
        upload_failed(LoTWUploadCause::TqslNotFound, 4),
        not_logged(),
        ShackValue::UnreadableCallsignLogs(vec![UNREADABLE_PATHS[0].into()]),
        no_log_file(),
        ShackValue::Warnings(vec![
            LevelWarning::SwrFault,
            LevelWarning::SwrHigh,
            LevelWarning::PowerNotReached,
            LevelWarning::PoLow,
            LevelWarning::AlcHigh,
        ]),
        ShackValue::RadioDiffers(true),
        ShackValue::TimeCondition(ShackTimeCondition::Unsynchronized),
        ShackValue::RadioNotReady(vec![RadioNotReady::LinkMissing]),
    ]);
    let without = |name: &str| {
        let mut names = listed_problems();
        names.retain(|one| one != name);
        names
    };
    assert_eq!(
        entries_shown(&mut page),
        without("settings_directory_missing")
    );
    page.shack(vec![directory_missing()]);
    page.settle();
    assert_eq!(entries_shown(&mut page), without("saved_not_usable"));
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

// Proves: TC-010-022-P
// Factor: problem=lotwUploadFailed, clicked=opensFiles
#[test]
fn a_click_on_lotw_upload_failed_opens_settings_at_files() {
    let failed = upload_failed(LoTWUploadCause::TqslNotFound, 4);
    assert_opens_at(vec![failed], "lotw_upload_failed", "files");
}

// Proves: TC-010-022-P
// Factor: problem=lotwQSOsNotSigned, clicked=opensFilesForNotSigned
#[test]
fn a_click_on_lotw_qsos_not_signed_opens_settings_at_files() {
    let logs = ShackValue::LotwNotSigned(vec![not_signed(TWO_CALLSIGNS[0], 2)]);
    assert_opens_at(vec![logs], "lotw_qs_os_not_signed", "files");
}

// Proves: TC-010-022-P
// Factor: problem=lotwStationLocationMissing, clicked=opensFiles
#[test]
fn a_click_on_lotw_station_location_missing_opens_settings_at_files() {
    assert_opens_at(
        vec![logs_without_location(), one_location()],
        "lotw_station_location_missing",
        "files",
    );
}

/// The other entries of the radio.
// Proves: TC-010-022-P
// Factor: clicked=opensRadio
#[test]
fn a_click_on_each_entry_of_the_radio_opens_settings_at_radio() {
    for (value, name) in [
        (ShackValue::RadioDiffers(true), "other_radio_found"),
        (warned(LevelWarning::AlcHigh), "alc_high"),
        (warned(LevelWarning::PoLow), "po_low"),
        (warned(LevelWarning::PowerNotReached), "power_not_reached"),
        (warned(LevelWarning::SwrHigh), "swr_high"),
        (warned(LevelWarning::SwrFault), "swr_fault"),
    ] {
        assert_opens_at(vec![value], name, "radio");
    }
}

/// A click on the entry opens nothing and gives nothing.
#[track_caller]
fn assert_does_nothing(value: ShackValue, name: &str) {
    let mut page = shack_page(vec![value]);
    page.click(&shack_entry(name));
    page.settle();
    assert!(!page.exists(&shack_at("[data-overlay]")), "{name}");
    page.assert_no_post();
}

// Proves: TC-010-022-N
// Factor: problem=savedNotUsable, clicked=doesNothing
#[test]
fn a_click_on_saved_not_usable_does_nothing() {
    assert_does_nothing(not_usable(), "saved_not_usable");
}

// Proves: TC-010-022-N
// Factor: problem=callsignLogUnreadable, clicked=doesNothing
#[test]
fn a_click_on_callsign_log_unreadable_does_nothing() {
    assert_does_nothing(unreadable_logs(), "callsign_log_unreadable");
}

/// The other entries of the shack log.
// Proves: TC-010-022-N
// Factor: clicked=doesNothing
#[test]
fn a_click_on_no_log_file_and_on_log_write_error_does_nothing() {
    assert_does_nothing(no_log_file(), "no_log_file");
    assert_does_nothing(not_logged(), "log_write_error");
}
