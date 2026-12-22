//! TC-039-021 'Every section of the shack's settings' (CL-227-01). An act is read back as the
//! operator link reads it (wsjt_rust_ui::ShackAct::read) and compared with the request the
//! requirement names.

use crate::prelude::*;
use wsjt_rust_radiocontroller::LevelMode;
use wsjt_rust_settings::{
    DisplaySettingChange, OperatingMode, SaveShack, SettingChange, SettingsCollection,
    SettingsRefusal, SettingsRefused, SettingsRequest, Theme, WantedEntry, WhatRuns,
    WorkingFrequency,
};
use wsjt_rust_shacklog::{
    ADIFFile, CabrilloFile, ExportCabrillo, ExportLog, ImportRefusalReason, ImportRefused,
    ImportResult, LogImport,
};
use wsjt_rust_ui::{AnswerItem, ShackAct};

/// The ShackUI's drawer.
fn drawer() -> String {
    shack_at(&overlay("settings"))
}

/// A section of the drawer.
fn section(name: &str) -> String {
    format!("{} [data-section=\"{name}\"]", drawer())
}

/// A setting in the drawer, by its path.
fn setting(path: &str) -> String {
    format!("{} [data-setting=\"{path}\"]", drawer())
}

/// The page of a shack with these values, its drawer open.
fn opened(shack: Vec<ShackValue>) -> Page {
    let mut page = open_shack(shack);
    page.click(&shack_at(&control("settings")));
    page
}

/// The shack's values with these given anew.
fn shack_with(values: Vec<ShackValue>) -> Vec<ShackValue> {
    values.into_iter().fold(shack_base(), with_shack)
}

/// The SaveShack of one change, as the operator gives it: without a revision.
fn save(change: SettingChange) -> ShackAct {
    ShackAct::SaveShack(SaveShack {
        expected_revision: None,
        changes: vec![change],
    })
}

/// Whether the browser would ask before the window closes or reloads now: the page prevents the
/// default of a BeforeUnloadEvent or gives it a returnValue. The event is a real BeforeUnloadEvent,
/// whose returnValue starts empty; that of a plain Event starts true.
fn asks_before_leaving(page: &mut Page) -> bool {
    page.eval(
        "(() => { const e = document.createEvent('BeforeUnloadEvent'); \
         e.initEvent('beforeunload', false, true); window.dispatchEvent(e); \
         return e.defaultPrevented || (e.returnValue !== '' && e.returnValue !== true); })()",
    ) == Json::Bool(true)
}

/// The base run: the drawer over the screen with its eight sections in order, Emergency halt still
/// on screen; the shack's callsign as the settings give it; a change gives one SaveShack of that
/// value alone and shows once the settings give it; with nothing typed and not given no question
/// before leaving; the close control closes the drawer.
// Proves: TC-039-021-P
#[test]
fn a_change_in_the_shack_section_gives_one_save_shack_of_that_value() {
    let mut page = opened(shack_base());
    let sections = page.eval(&format!(
        "__wsjtRust.all({}).map(e => e.getAttribute('data-section'))",
        quoted(&format!("{} [data-section]", drawer()))
    ));
    let names = [
        "shack",
        "radio",
        "operating",
        "wanted_and_contests",
        "files",
        "psk_reporter",
        "strategies",
        "display",
    ];
    assert_eq!(
        sections,
        Json::Array(names.iter().map(|n| string(n)).collect())
    );
    assert!(
        page.visible(&shack_at(&act("emergency_halt_request"))),
        "Emergency halt stays on screen"
    );
    assert_eq!(
        control_value(&mut page, &setting("callsign")).as_deref(),
        Some("HB9BLA")
    );
    assert!(
        !asks_before_leaving(&mut page),
        "no question without a typed change"
    );
    page.fill(&setting("callsign"), "HB9XYZ");
    page.key(Key::Enter, 0);
    let post = page.one_post();
    assert_eq!(
        post.shack_act(),
        save(SettingChange::Callsign("HB9XYZ".into()))
    );
    page.shack(vec![ShackValue::Callsign("HB9XYZ".into())]);
    page.settle();
    assert_eq!(
        control_value(&mut page, &setting("callsign")).as_deref(),
        Some("HB9XYZ")
    );
    page.click(&format!("{} {}", drawer(), control("close")));
    page.settle();
    assert!(!page.visible(&drawer()));
    assert_eq!(page.posts().len(), 1);
}

/// The working frequencies the radio section shows.
fn working_frequencies() -> ShackValue {
    ShackValue::WorkingFrequencies(vec![WorkingFrequency {
        operating_mode: OperatingMode::Ft8,
        band: "20m".into(),
        dial_frequency_hz: 14_074_000,
    }])
}

// Proves: TC-039-021-P
// Factor: section=radio
#[test]
fn the_radio_section_shows_the_radio_and_changes_the_gui_client() {
    let mut page = opened(shack_with(vec![
        ShackValue::GuiClient(None),
        working_frequencies(),
    ]));
    let text = page.shown_text(&section("radio"));
    assert!(text.contains("IC-7300"), "the radio: {text}");
    page.fill(&setting("gui_client"), "WSJTX-1");
    page.key(Key::Enter, 0);
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::GuiClient(Some("WSJTX-1".into())))
    );
}

/// The radio section holds one memory of the levels, that of the Tune levels: no control of a Tx
/// level memory; a click on it gives one SaveShack of rememberTuneLevel.
// Proves: TC-039-021-P
// Factor: section=radio
#[test]
fn the_radio_section_has_the_tune_level_memory_alone() {
    let mut page = opened(shack_with(vec![ShackValue::RememberTuneLevel(false)]));
    let memories = page.eval(&format!(
        "__wsjtRust.all({}).map(e => e.getAttribute('data-setting'))",
        quoted(&format!("{} [data-setting^=\"remember_\"]", drawer()))
    ));
    assert_eq!(memories, Json::Array(vec![string("remember_tune_level")]));
    let in_radio = format!(
        "{} [data-setting=\"remember_tune_level\"]",
        section("radio")
    );
    assert!(page.visible(&in_radio), "in the radio section");
    page.click(&setting("remember_tune_level"));
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::RememberTuneLevel(true))
    );
}

/// The dial field of the first working frequency, by its path.
fn first_dial() -> String {
    setting("working_frequencies[1].dial_frequency")
}

/// The dial frequency in Hz of the one UpdateEntry of the working frequencies the page gave.
fn updated_dial_hz(page: &mut Page) -> Option<i64> {
    match page.one_post().shack_act() {
        ShackAct::UpdateEntry(entry) => {
            assert_eq!(entry.collection, SettingsCollection::WorkingFrequencies);
            entry.frequency.map(|f| f.dial_frequency_hz)
        }
        other => panic!("an UpdateEntry: {other:?}"),
    }
}

/// The dial frequency shows in MHz with six decimals; one typed in MHz gives one UpdateEntry of
/// that row in whole Hz.
// Proves: TC-039-021-P
// Factor: section=radio, change=updateMember
#[test]
fn a_working_frequency_typed_in_mhz_gives_its_own_update_entry_in_hz() {
    let mut page = opened(shack_with(vec![working_frequencies()]));
    assert_eq!(
        control_value(&mut page, &first_dial()).as_deref(),
        Some("14.074000"),
        "in MHz with six decimals"
    );
    page.fill(&first_dial(), "14.075000");
    page.key(Key::Enter, 0);
    assert_eq!(updated_dial_hz(&mut page), Some(14_075_000));
}

/// Rounded to the nearest Hz, at either side of the half: 0.4 Hz rounds down, 0.6 Hz up.
// Proves: TC-039-021-E
// Factor: section=radio, change=updateMember
#[test]
fn a_working_frequency_is_given_rounded_to_the_nearest_hz() {
    for (typed, hz) in [("14.0750004", 14_075_000), ("14.0750006", 14_075_001)] {
        let mut page = opened(shack_with(vec![working_frequencies()]));
        page.fill(&first_dial(), typed);
        page.key(Key::Enter, 0);
        assert_eq!(updated_dial_hz(&mut page), Some(hz), "{typed} MHz");
    }
}

/// A text that is no number gives no request, and the field's refusal says why.
// Proves: TC-039-021-N
// Factor: section=radio, change=notAFrequency
#[test]
fn a_working_frequency_that_is_no_number_is_not_given_and_the_field_says_why() {
    let mut page = opened(shack_with(vec![working_frequencies()]));
    page.fill(&first_dial(), "14.07x");
    page.key(Key::Enter, 0);
    page.assert_no_post();
    let reason = format!(
        "{} [data-refusal=\"working_frequencies[1].dial_frequency\"]",
        drawer()
    );
    assert_eq!(
        page.shown_text(&reason),
        "Frequency must be a number in MHz"
    );
}

// Proves: TC-039-021-P
// Factor: section=radio, levelMode=manual
#[test]
fn the_level_mode_shows_as_the_transmitter_twin_gives_it() {
    let mut page = opened(shack_with(vec![ShackValue::LevelMode(LevelMode::Manual)]));
    let manual = in_words(&mut page, "level_mode", "manual");
    let text = page.shown_text(&section("radio"));
    assert!(text.contains(&manual), "{manual} in {text}");
}

// Proves: TC-039-021-P
// Factor: section=operating
#[test]
fn the_operating_section_changes_call_first() {
    let mut page = opened(shack_with(vec![ShackValue::CallFirst(true)]));
    page.click(&setting("call_first"));
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::CallFirst(false))
    );
}

fn wanted() -> ShackValue {
    ShackValue::WantedList(vec![WantedEntry {
        pattern: "VP8*".into(),
        added_utc_ms: T0,
    }])
}

// Proves: TC-039-021-P
// Factor: section=wantedAndContests
#[test]
fn the_wanted_and_contests_section_shows_the_wanted_list_and_the_contests() {
    let mut page = opened(shack_with(vec![wanted()]));
    let text = page.shown_text(&section("wanted_and_contests"));
    assert!(text.contains("VP8*"), "{text}");
    page.assert_no_post();
}

// Proves: TC-039-021-P
// Factor: section=wantedAndContests, change=createMember
#[test]
fn an_entry_added_to_the_wanted_list_gives_create_entry() {
    let mut page = opened(shack_with(vec![wanted()]));
    let field = format!(
        "{} input{}",
        section("wanted_and_contests"),
        act("create_entry")
    );
    page.fill(&field, "3Y0J");
    page.key(Key::Enter, 0);
    match page.one_post().shack_act() {
        ShackAct::CreateEntry(entry) => {
            assert_eq!(entry.collection, SettingsCollection::WantedList);
            assert_eq!(entry.wanted.map(|w| w.pattern).as_deref(), Some("3Y0J"));
        }
        other => panic!("a CreateEntry: {other:?}"),
    }
}

// Proves: TC-039-021-P
// Factor: section=wantedAndContests, change=deleteMember
#[test]
fn an_entry_deleted_from_the_wanted_list_gives_delete_entry() {
    let mut page = opened(shack_with(vec![wanted()]));
    page.click(&format!(
        "{} {}",
        section("wanted_and_contests"),
        act("delete_entry")
    ));
    match page.one_post().shack_act() {
        ShackAct::DeleteEntry(entry) => {
            assert_eq!(entry.collection, SettingsCollection::WantedList);
            assert!(entry.key.contains("VP8*"), "{}", entry.key);
        }
        other => panic!("a DeleteEntry: {other:?}"),
    }
}

/// The page whose next save_shack is refused with this reason, field and what runs.
fn refused(field: &str, what_runs: Option<WhatRuns>) -> (Page, SettingsRefused) {
    let mut page = opened(shack_base());
    let refusal = SettingsRefused {
        request: SettingsRequest::SaveShack(SaveShack {
            expected_revision: None,
            changes: vec![SettingChange::Callsign("HB9XYZ".into())],
        }),
        reason: SettingsRefusal::InvalidSettings,
        field: Some(field.into()),
        what_runs,
    };
    answer_with(
        &mut page,
        "save_shack",
        &AnswerItem::SettingsRefused(refusal.clone()),
    );
    page.fill(&setting("callsign"), "HB9XYZ");
    page.key(Key::Enter, 0);
    page.one_post();
    page.settle();
    (page, refusal)
}

// Proves: TC-039-021-N
// Factor: change=refused
#[test]
fn a_refusal_shows_its_reason_at_the_field_it_names() {
    let (mut page, refusal) = refused("callsign", None);
    let reason = format!("{} [data-refusal=\"callsign\"]", drawer());
    let (_, body) = answer_body(&AnswerItem::SettingsRefused(refusal));
    let text = page.shown_text(&reason);
    match member(&body, "message") {
        Some(Json::String(message)) => assert!(text.contains(message.as_str()), "{text}"),
        _ => assert!(!text.is_empty(), "the reason shows"),
    }
}

// Proves: TC-039-021-N
// Factor: change=refusedWhileUsed
#[test]
fn a_change_refused_while_its_value_is_used_says_what_runs() {
    let (mut page, _) = refused("callsign", Some(WhatRuns::Auto));
    let runs = in_words(&mut page, "what_runs", "auto");
    let text = page.shown_text(&format!("{} [data-refusal=\"callsign\"]", drawer()));
    assert!(text.contains(&runs), "{runs} in {text}");
}

// Proves: TC-039-021-P
// Factor: change=typedNotGiven
#[test]
fn a_typed_change_not_given_brings_the_question_before_leaving() {
    let mut page = opened(shack_base());
    page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({}); e.focus(); e.value = 'HB9X'; \
         e.dispatchEvent(new Event('input', {{ bubbles: true }})); }})()",
        quoted(&setting("callsign"))
    ));
    page.settle();
    page.assert_no_post();
    assert!(asks_before_leaving(&mut page));
}

// Proves: TC-039-021-P
// Factor: section=files, change=settingsDirectory
#[test]
fn the_settings_directory_changed_takes_effect_at_the_next_start() {
    let mut page = opened(shack_with(vec![ShackValue::SettingsDirectory(None)]));
    let text = page.shown_text(&section("files"));
    assert!(
        text.contains("Takes effect at the next start of the program"),
        "{text}"
    );
    assert!(
        text.contains("Without a station location nothing is uploaded"),
        "{text}"
    );
    page.fill(&setting("settings_directory"), "D:/WsjtRustSettings");
    page.key(Key::Enter, 0);
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::SettingsDirectory(Some(
            "D:/WsjtRustSettings".into()
        )))
    );
}

/// A log file chosen in the import of the files section.
fn import_a_file(page: &mut Page) {
    page.eval(&format!(
        "(() => {{ const input = __wsjtRust.one({}); const data = new DataTransfer(); \
         data.items.add(new File(['<EOH>'], 'old.adi')); input.files = data.files; \
         input.dispatchEvent(new Event('change', {{ bubbles: true }})); }})()",
        quoted(&format!(
            "{} input[type=\"file\"]{}, {} {} input[type=\"file\"]",
            section("files"),
            control("import_log"),
            section("files"),
            control("import_log")
        ))
    ));
    page.wait(
        "__wsjtRust.records.posts.some(p => p.name === 'log_import')",
        "the import is given",
    );
    page.settle();
}

// Proves: TC-039-021-P
// Factor: section=files, logFile=importTaken
#[test]
fn an_import_taken_shows_the_records_added_present_and_confirmed() {
    let mut page = opened(shack_base());
    let result = AnswerItem::ImportResult(ImportResult {
        log_import: LogImport { file: Vec::new() },
        added: 12,
        present: 3,
        confirmed: 5,
    });
    answer_with(&mut page, "log_import", &result);
    import_a_file(&mut page);
    let text = page.shown_text(&section("files"));
    for count in ["12", "3", "5"] {
        assert!(text.contains(count), "{count} in {text}");
    }
}

// Proves: TC-039-021-N
// Factor: section=files, logFile=importRefused
#[test]
fn an_import_refused_shows_why() {
    let mut page = opened(shack_base());
    let refused = AnswerItem::ImportRefused(ImportRefused {
        log_import: LogImport { file: Vec::new() },
        reason: ImportRefusalReason::AutoOn,
    });
    answer_with(&mut page, "log_import", &refused);
    let before = page.shown_text(&section("files"));
    import_a_file(&mut page);
    let after = page.shown_text(&section("files"));
    assert_ne!(after, before, "why it was refused shows");
}

/// The names of the files the browser was given.
fn files(page: &mut Page) -> Vec<String> {
    match page.eval("__wsjtRust.records.files.map(f => f.name)") {
        Json::Array(names) => names.into_iter().map(|n| n.text()).collect(),
        other => panic!("the files: {}", other.text()),
    }
}

// Proves: TC-039-021-P
// Factor: section=files, logFile=adifExported
#[test]
fn export_adif_gives_export_log_and_the_file_as_a_download() {
    let mut page = opened(shack_base());
    let file = AnswerItem::AdifFile(ADIFFile {
        export_log: ExportLog,
        text: "<EOH>\n".into(),
    });
    answer_with(&mut page, "export_log", &file);
    page.click(&format!("{} {}", section("files"), control("export_adif")));
    assert_eq!(page.one_post().shack_act(), ShackAct::ExportLog(ExportLog));
    page.settle();
    let name = page.word("EXPORT_FILES", "ADIF");
    assert_eq!(files(&mut page), vec![quoted(&name)]);
}

// Proves: TC-039-021-P
// Factor: section=files, logFile=cabrilloExported
#[test]
fn export_cabrillo_of_the_contest_chosen_gives_the_file_as_a_download() {
    let contest = wsjt_rust_settings::contest_table()
        .into_iter()
        .next()
        .expect("a contest");
    let mut page = opened(shack_base());
    let request = ExportCabrillo {
        contest_id: contest.id.clone(),
    };
    let file = AnswerItem::CabrilloFile(CabrilloFile {
        export_cabrillo: request.clone(),
        text: "START-OF-LOG: 3.0\n".into(),
    });
    answer_with(&mut page, "export_cabrillo", &file);
    pick(
        &mut page,
        &format!("{} select", section("files")),
        &contest.name,
    );
    page.click(&format!(
        "{} {}",
        section("files"),
        control("export_cabrillo")
    ));
    assert_eq!(
        page.one_post().shack_act(),
        ShackAct::ExportCabrillo(request)
    );
    page.settle();
    let name = page.word("EXPORT_FILES", "CABRILLO");
    assert_eq!(files(&mut page), vec![quoted(&name)]);
}

// Proves: TC-039-021-P
// Factor: section=pskReporter
#[test]
fn the_psk_reporter_section_changes_listen_to_spots() {
    let mut page = opened(shack_with(vec![ShackValue::PskSpotsRead(false)]));
    page.click(&setting("psk_spots_read"));
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::PskSpotsRead(true))
    );
}

// Proves: TC-039-021-P
// Factor: section=strategies
#[test]
fn the_strategies_section_holds_the_editor_of_the_strategies() {
    let mut page = opened(shack_base());
    let text = page.shown_text(&section("strategies"));
    for strategy in wsjt_rust_settings::builtin_operating_strategies() {
        assert!(text.contains(&strategy.name), "{} in {text}", strategy.name);
    }
}

// Proves: TC-039-021-P
// Factor: section=display
#[test]
fn a_display_setting_is_named_by_its_path() {
    let mut page = opened(shack_base());
    let select = setting("display_settings.theme");
    page.eval(&format!(
        "(() => {{ const s = __wsjtRust.one({}); s.value = 'day'; \
         s.dispatchEvent(new Event('change', {{ bubbles: true }})); }})()",
        quoted(&select)
    ));
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::DisplaySetting(DisplaySettingChange::Theme(
            Theme::Day
        )))
    );
}
