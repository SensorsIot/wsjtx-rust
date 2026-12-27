//! TC-039-021 'Every section of the shack's settings' (CL-227-01). An act is read back as the
//! operator link reads it (wsjt_rust_ui::ShackAct::read) and compared with the request the
//! requirement names.

mod over_new_start;

use crate::prelude::*;
use crate::tc_039_021_tabs::{result, Change};
use crate::tc_097_020_editor as editor;
use wsjt_rust_radiocontroller::{LevelMode, SetAudioDrive, SetTxPower};
use wsjt_rust_settings::{
    BandLevel, BandPower, DisplaySettingChange, LoTWStationLocation, OperatingMode, SaveShack,
    SettingChange, SettingsCollection, SettingsRefusal, SettingsRefused, SettingsRequest, Theme,
    UDPTarget, WantedEntry, WhatRuns, WorkingFrequency,
};
use wsjt_rust_shacklog::{
    ADIFFile, ADIFault, ADIFaultKind, CabrilloFile, CallsignLogCount, ExportCabrillo, ExportLog,
    ImportRefusalReason, ImportRefused, ImportResult, LoTWNotSigned, LoTWNotSignedQSO, LogImport,
    LogWithoutStationLocation,
};
use wsjt_rust_ui::{AnswerItem, ShackAct};

/// A section of the drawer.
pub fn section(name: &str) -> String {
    format!("{} [data-section=\"{name}\"]", drawer())
}

/// A setting in the drawer, by its path.
pub fn setting(path: &str) -> String {
    format!("{} [data-setting=\"{path}\"]", drawer())
}

/// Where the drawer shows the refusal of the field or the list of this path.
pub fn refusal(path: &str) -> String {
    format!("{} [data-refusal=\"{path}\"]", drawer())
}

/// The page of a shack with these values, its drawer open at the tab of this section.
pub fn opened(section: &str, shack: Vec<ShackValue>) -> Page {
    at_tab(open_shack(shack), section)
}

/// This page with its drawer open at the tab of this section.
fn at_tab(mut page: Page, section: &str) -> Page {
    open_tab(&mut page, section);
    page
}

/// The shack's values with these given anew.
pub fn shack_with(values: Vec<ShackValue>) -> Vec<ShackValue> {
    values.into_iter().fold(shack_base(), with_shack)
}

/// The SaveShack of one change, as the operator gives it: without a revision.
pub fn save(change: SettingChange) -> ShackAct {
    ShackAct::SaveShack(SaveShack {
        expected_revision: None,
        changes: vec![change],
    })
}

/// Whether the browser would ask before the window closes or reloads now: the page prevents the
/// default of a BeforeUnloadEvent or gives it a returnValue. The event is a real BeforeUnloadEvent,
/// whose returnValue starts empty; that of a plain Event starts true.
pub fn asks_before_leaving(page: &mut Page) -> bool {
    page.eval(
        "(() => { const e = document.createEvent('BeforeUnloadEvent'); \
         e.initEvent('beforeunload', false, true); window.dispatchEvent(e); \
         return e.defaultPrevented || (e.returnValue !== '' && e.returnValue !== true); })()",
    ) == Json::Bool(true)
}

/// The settings ShackSettingsSection::operating names, by their paths in the order of the alphabet.
const OPERATING_SETTINGS: [&str; 6] = [
    "decode_depth",
    "display_settings.show_fox_codes",
    "enable_ap",
    "fox_verification_url",
    "hold_tx",
    "super_fox_tolerance",
];

/// The paths of the settings this section shows, in the order of the alphabet.
fn settings_of(page: &mut Page, name: &str) -> Vec<String> {
    let paths = page.eval(&format!(
        "[...new Set(__wsjtRust.all({}).map(e => e.dataset.setting))].sort()",
        quoted(&format!("{} [data-setting]", section(name)))
    ));
    fit::texts_of(paths)
}

/// The tabs stand in the order of ShackSettingsSection, one shows at a time, each is asked for when
/// it opens, and a change of the tab gives no owner a request. The section operating shows the
/// settings it names and no other.
// Proves: TC-039-021
#[test]
fn the_eight_tabs_stand_in_their_order_and_one_shows_at_a_time() {
    let mut page = opened("shack", shack_base());
    let shown = page.eval(&format!(
        "__wsjtRust.all({}).filter(e => e.getAttribute('role') === 'tab') \
         .map(e => e.dataset.choice)",
        quoted(&format!("{} {}", drawer(), control("section")))
    ));
    let names: Vec<&str> = tabs().iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names.len(), 8);
    assert_eq!(
        shown,
        Json::Array(names.iter().map(|n| string(n)).collect())
    );
    assert_eq!(tab_shown(&mut page), "shack", "Settings opens at shack");
    for name in &names[1..] {
        page.click(&tab(name));
        assert_eq!(tab_shown(&mut page), *name);
        assert!(page.visible(&section(name)));
        if *name == "operating" {
            assert_eq!(settings_of(&mut page, name), OPERATING_SETTINGS);
        }
    }
    let asked: Vec<String> = names.iter().map(|n| format!("settings.{n}")).collect();
    assert_eq!(page.tabs_asked(), asked);
    page.assert_no_post();
}

/// The base run: the drawer over the screen, Emergency halt still on screen; the shack's callsign
/// as the settings give it; a change gives one SaveShack of that value alone and shows once the
/// settings give it; with nothing typed and not given no question before leaving; the close control
/// closes the drawer.
// Proves: TC-039-021-P
#[test]
fn a_change_in_the_shack_section_gives_one_save_shack_of_that_value() {
    let mut page = opened("shack", shack_base());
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

/// The hint stands once in the drawer, after the callsign's field and before the next setting.
// Proves: TC-039-021-P
// Factor: section=shack
#[test]
fn at_the_callsign_a_hint_says_that_a_change_restarts_the_server() {
    let mut page = opened("shack", shack_base());
    let places = page.eval(&format!(
        "(() => {{ const hint = 'A change restarts the server'; \
         const at = __wsjtRust.all({}).filter(e => e.textContent.includes(hint) \
         && ![...e.children].some(c => c.textContent.includes(hint))); \
         const after = (a, b) => \
         Boolean(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING); \
         return at.map(e => [e.getClientRects().length > 0, \
         after(__wsjtRust.one({}), e), after(e, __wsjtRust.one({}))]); }})()",
        quoted(&format!("{} *", drawer())),
        quoted(&setting("callsign")),
        quoted(&setting("grid_locator")),
    ));
    assert_eq!(
        places.text(),
        "[[true,true,true]]",
        "one: shown, after the callsign, before the grid locator"
    );
}

/// The working frequencies the radio section shows.
pub fn working_frequencies() -> ShackValue {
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
    let mut page = opened(
        "radio",
        shack_with(vec![ShackValue::GuiClient(None), working_frequencies()]),
    );
    let text = page.shown_text(&section("radio"));
    assert!(text.contains("IC-7300"), "the radio: {text}");
    page.fill(&setting("gui_client"), "WSJTX-1");
    page.key(Key::Enter, 0);
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::GuiClient(Some("WSJTX-1".into())))
    );
}

/// The radio section holds one memory of the levels, that of the Tune levels: no control of an
/// audio drive memory; a click on it gives one SaveShack of rememberTuneLevel.
// Proves: TC-039-021-P
// Factor: section=radio
#[test]
fn the_radio_section_has_the_tune_level_memory_alone() {
    let mut page = opened(
        "radio",
        shack_with(vec![ShackValue::RememberTuneLevel(false)]),
    );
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
pub fn first_dial() -> String {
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
    let mut page = opened("radio", shack_with(vec![working_frequencies()]));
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
        let mut page = opened("radio", shack_with(vec![working_frequencies()]));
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
    let mut page = opened("radio", shack_with(vec![working_frequencies()]));
    page.fill(&first_dial(), "14.07x");
    page.key(Key::Enter, 0);
    page.assert_no_post();
    assert_eq!(
        page.shown_text(&refusal("working_frequencies[1].dial_frequency")),
        "Frequency must be a number in MHz"
    );
}

/// The label of a field, as the page shows it.
fn label_of(page: &mut Page, field: &str) -> String {
    match page.eval(&format!(
        "__wsjtRust.one({}).closest('label').innerText.trim()",
        quoted(field)
    )) {
        Json::String(label) => label,
        other => panic!("the label of {field}: {}", other.text()),
    }
}

/// The page of the radio section with a registration port and an audio drive of 20 m given, the
/// levels set by hand.
fn with_numbers() -> Page {
    opened(
        "radio",
        shack_with(vec![
            ShackValue::FlexRegisterPort(Some(4994)),
            ShackValue::LevelMode(LevelMode::Manual),
            ShackValue::AudioDrives(vec![BandLevel {
                band: "20m".into(),
                drive_db: -12,
            }]),
        ]),
    )
}

/// The registration port can be absent, the audio drive of a band cannot. The field of a drive takes
/// only the characters a number can have.
// Proves: TC-039-021-N
// Factor: section=radio, levelMode=manual, change=notANumber
#[test]
fn a_number_that_is_none_is_not_given_and_the_field_says_so_with_its_label() {
    for (path, typed, own, what) in [
        ("flex_register_port", "49x4", "4994", "a number"),
        ("audio_drives.20m", "-1e", "-12", "a whole number"),
        ("audio_drives.20m", "", "-12", "a whole number"),
    ] {
        let mut page = with_numbers();
        let field = setting(path);
        let label = label_of(&mut page, &field);
        page.fill(&field, typed);
        page.key(Key::Tab, 0);
        page.assert_no_post();
        assert_eq!(
            page.shown_text(&refusal(path)),
            format!("{label} must be {what}"),
            "{path}: {typed}"
        );
        assert_eq!(control_value(&mut page, &field).as_deref(), Some(own));
    }
}

/// F Tol cannot be absent.
// Proves: TC-039-021
#[test]
fn an_emptied_number_that_cannot_be_absent_is_not_given_and_the_field_says_so() {
    let shack = shack_with(vec![ShackValue::SuperFoxTolerance(50)]);
    let path = "super_fox_tolerance";
    for key in [Key::Enter, Key::Tab] {
        let mut page = opened("operating", shack.clone());
        let field = setting(path);
        let reason = format!("{} must be a number", label_of(&mut page, &field));
        assert_eq!(control_value(&mut page, &field).as_deref(), Some("50"));
        page.fill(&field, "");
        page.key(key, 0);
        page.assert_no_post();
        assert_eq!(page.shown_text(&refusal(path)), reason, "{key:?}");
    }
}

/// One external log, with a port and a TTL.
fn external_log() -> ShackValue {
    ShackValue::UdpTargets(vec![UDPTarget {
        address: "127.0.0.1".into(),
        port: 2237,
        enabled: true,
        messages: Vec::new(),
        multicast_ttl: 1,
        multicast_interface: None,
    }])
}

/// Every field with a check of its own but those of a drive and an output power, which show the value
/// in use at once.
// Proves: TC-039-021
#[test]
fn a_text_refused_at_enter_stays_with_its_reason_until_the_field_is_left() {
    let shack = shack_with(vec![
        ShackValue::FlexRegisterPort(Some(4994)),
        working_frequencies(),
        ShackValue::SuperFoxTolerance(50),
        external_log(),
    ]);
    for (of, path, typed, own) in [
        ("radio", "flex_register_port", "49x4", "4994"),
        (
            "radio",
            "working_frequencies[1].dial_frequency",
            "14.07x",
            "14.074000",
        ),
        ("operating", "super_fox_tolerance", "5x", "50"),
        ("files", "udp_targets[1].port", "22x", "2237"),
        ("files", "udp_targets[1].multicast_ttl", "", "1"),
    ] {
        let mut page = opened(of, shack.clone());
        let field = setting(path);
        assert_eq!(control_value(&mut page, &field).as_deref(), Some(own));
        type_in(&mut page, &field, typed);
        assert!(has_focus(&mut page, &field), "{path}: Enter leaves it not");
        assert_eq!(
            control_value(&mut page, &field).as_deref(),
            Some(typed),
            "{path}: the text typed stays"
        );
        let reason = page.shown_text(&refusal(path));
        assert!(reason.contains("must be a number"), "{path}: {reason}");
        page.key(Key::Tab, 0);
        assert!(!has_focus(&mut page, &field), "{path}: left");
        assert_eq!(
            control_value(&mut page, &field).as_deref(),
            Some(own),
            "{path}: its owner's value"
        );
        assert_eq!(page.shown_text(&refusal(path)), reason, "{path}: left");
        page.assert_no_post();
    }
}

/// An empty text where the value can be absent is the change to none.
// Proves: TC-039-021-P
// Factor: section=radio, levelMode=manual, change=notANumber
#[test]
fn an_empty_number_that_can_be_absent_gives_the_change_to_none() {
    let mut page = with_numbers();
    page.fill(&setting("flex_register_port"), "");
    page.key(Key::Enter, 0);
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::FlexRegisterPort(None))
    );
}

// Proves: TC-039-021-P
// Factor: section=radio, levelMode=manual
#[test]
fn the_level_mode_shows_as_the_transmitter_twin_gives_it() {
    let mut page = opened(
        "radio",
        shack_with(vec![ShackValue::LevelMode(LevelMode::Manual)]),
    );
    let manual = in_words(&mut page, "level_mode", "manual");
    let text = page.shown_text(&section("radio"));
    assert!(text.contains(&manual), "{manual} in {text}");
}

/// The level and the output power of 20 m in use.
const DRIVE_DB: i64 = -18;
const POWER_PCT: i64 = 50;

fn audio_drives(drive_db: i64) -> ShackValue {
    let band = "20m".into();
    ShackValue::AudioDrives(vec![BandLevel { band, drive_db }])
}

fn tx_powers(power_pct: i64) -> ShackValue {
    let band = "20m".into();
    ShackValue::TxPowers(vec![BandPower { band, power_pct }])
}

/// The tab radio with 20 m in use, in this LevelMode.
fn levels_opened(level_mode: LevelMode) -> Page {
    opened(
        "radio",
        shack_with(vec![
            ShackValue::LevelMode(level_mode),
            audio_drives(DRIVE_DB),
            tx_powers(POWER_PCT),
        ]),
    )
}

fn drive_field() -> String {
    setting("audio_drives.20m")
}

fn power_field() -> String {
    setting("tx_powers.20m")
}

/// The text the operator typed into the field and gave with Enter.
pub fn type_in(page: &mut Page, field: &str, text: &str) {
    page.fill(field, text);
    page.key(Key::Enter, 0);
}

/// Whether the field has the focus.
fn has_focus(page: &mut Page, field: &str) -> bool {
    page.eval(&format!(
        "document.activeElement === __wsjtRust.one({})",
        quoted(field)
    )) == Json::Bool(true)
}

/// The field shows nothing: it holds no value, and no text that is no number either, whose value
/// reads as empty too.
#[track_caller]
fn assert_field_empty(page: &mut Page, field: &str) {
    let is_empty = page.eval(&format!(
        "(e => e.value === '' && !e.validity.badInput)(__wsjtRust.one({}))",
        quoted(field)
    ));
    assert_eq!(is_empty, Json::Bool(true), "{field} is empty");
}

/// The field shows this number.
#[track_caller]
fn assert_field(page: &mut Page, field: &str, number: i64) {
    let shown = control_value(page, field);
    assert_eq!(shown, Some(number.to_string()), "{field}");
}

fn set_audio_drive(drive_db: i64) -> ShackAct {
    let band = "20m".into();
    ShackAct::SetAudioDrive(SetAudioDrive { band, drive_db })
}

fn set_tx_power(power_pct: i64) -> ShackAct {
    let band = "20m".into();
    ShackAct::SetTxPower(SetTxPower { band, power_pct })
}

// Proves: TC-039-021-P
// Factor: section=radio, levelMode=manual
#[test]
fn an_audio_drive_typed_is_given_and_shows_once_the_transmitter_twin_gives_it() {
    let mut page = levels_opened(LevelMode::Manual);
    assert_eq!(page.disabled(&drive_field()), Some(false));
    type_in(&mut page, &drive_field(), "-12");
    assert_eq!(page.one_post().shack_act(), set_audio_drive(-12));
    assert_field(&mut page, &drive_field(), DRIVE_DB);
    page.shack(vec![audio_drives(-12)]);
    page.settle();
    assert_field(&mut page, &drive_field(), -12);
}

/// It shows the level in use, also as that changes; the output power can be changed all the same.
// Proves: TC-039-021-P
// Factor: section=radio, levelMode=automatic
#[test]
fn while_the_levels_are_automatic_the_audio_drive_is_disabled_and_says_why() {
    let mut page = levels_opened(LevelMode::Automatic);
    assert_eq!(page.disabled(&drive_field()), Some(true));
    assert_field(&mut page, &drive_field(), DRIVE_DB);
    let why = page.help(&drive_field()).unwrap_or_default();
    assert!(why.contains("shack") && why.contains("itself"), "{why}");
    page.shack(vec![audio_drives(-20)]);
    page.settle();
    assert_field(&mut page, &drive_field(), -20);
    assert_eq!(page.disabled(&power_field()), Some(false));
    type_in(&mut page, &power_field(), "80");
    assert_eq!(page.one_post().shack_act(), set_tx_power(80));
    page.shack(vec![ShackValue::LevelMode(LevelMode::Manual)]);
    page.settle();
    assert_eq!(page.disabled(&drive_field()), Some(false), "manual again");
    assert_ne!(page.help(&drive_field()), Some(why));
}

/// The lowest the field offers is 1, and the highest 100.
// Proves: TC-039-021-N, TC-039-021-E
// Factor: section=radio, change=powerZeroTyped
#[test]
fn an_output_power_of_zero_is_given_as_typed_and_the_field_shows_the_one_in_use() {
    let mut page = levels_opened(LevelMode::Automatic);
    let of = |page: &mut Page, name| page.attr(&power_field(), name);
    assert_eq!(of(&mut page, "min").as_deref(), Some("1"));
    assert_eq!(of(&mut page, "max").as_deref(), Some("100"));
    type_in(&mut page, &power_field(), "0");
    assert_eq!(page.one_post().shack_act(), set_tx_power(0));
    assert_field(&mut page, &power_field(), POWER_PCT);
    page.advance(60_000);
    assert_field(&mut page, &power_field(), POWER_PCT);
}

/// One above the highest level and one below the lowest.
// Proves: TC-039-021-N, TC-039-021-E
// Factor: section=radio, levelMode=manual, change=driveOutOfRange
#[test]
fn an_audio_drive_out_of_range_is_given_as_typed_and_the_field_shows_the_one_in_use() {
    let bound = |name| model_integer("radiocontroller/RadioController.sysml", "AudioDrive", name);
    for typed in [bound("levelMaxDb") + 1, bound("levelMinDb") - 1] {
        let mut page = levels_opened(LevelMode::Manual);
        type_in(&mut page, &drive_field(), &typed.to_string());
        assert_eq!(page.one_post().shack_act(), set_audio_drive(typed));
        assert_field(&mut page, &drive_field(), DRIVE_DB);
    }
}

/// The fields of the drive and the output power of 20 m: the path and the value in use.
const LEVEL_FIELDS: [(&str, i64); 2] =
    [("audio_drives.20m", DRIVE_DB), ("tx_powers.20m", POWER_PCT)];

/// What such a field says of a text that is no whole number, with the label the page shows for it.
fn not_whole(page: &mut Page, field: &str) -> String {
    format!("{} must be a whole number", label_of(page, field))
}

/// The texts these fields refuse: none, a number that is not whole, and typing that is no number,
/// which a number field takes and whose value reads as empty.
const NOT_WHOLE: [&str; 4] = ["", "12.5", "-12.5", "-1e"];

/// With Enter the value in use shows while the focus is still in the field, and leaving it then gives
/// nothing either.
// Proves: TC-039-021-N
// Factor: section=radio, levelMode=manual, change=notANumber
#[test]
fn a_level_field_emptied_or_without_a_whole_number_gives_nothing() {
    for (path, in_use) in LEVEL_FIELDS {
        let field = setting(path);
        for text in NOT_WHOLE {
            for is_entered in [true, false] {
                let mut page = levels_opened(LevelMode::Manual);
                let reason = not_whole(&mut page, &field);
                page.fill(&field, text);
                if is_entered {
                    page.key(Key::Enter, 0);
                    assert!(has_focus(&mut page, &field), "Enter leaves it not");
                    page.assert_no_post();
                    assert_field(&mut page, &field, in_use);
                    let shown = page.shown_text(&refusal(path));
                    assert_eq!(shown, reason, "{path}: {text:?} with Enter");
                }
                page.key(Key::Tab, 0);
                assert!(!has_focus(&mut page, &field), "left");
                page.assert_no_post();
                assert_field(&mut page, &field, in_use);
                let shown = page.shown_text(&refusal(path));
                assert_eq!(shown, reason, "{path}: {text:?}, entered: {is_entered}");
            }
        }
    }
}

/// The page of the radio section, the levels set by hand, where the transmitter twin has given 20 m
/// no value for the field of this path, which so shows none.
fn without_level(path: &str) -> Page {
    let (levels, powers) = match path {
        "audio_drives.20m" => (ShackValue::AudioDrives(Vec::new()), tx_powers(POWER_PCT)),
        _ => (audio_drives(DRIVE_DB), ShackValue::TxPowers(Vec::new())),
    };
    let manual = ShackValue::LevelMode(LevelMode::Manual);
    let mut page = opened("radio", shack_with(vec![manual, levels, powers]));
    assert_field_empty(&mut page, &setting(path));
    page
}

/// The field shows no value again.
// Proves: TC-039-021-N
// Factor: section=radio, levelMode=manual, change=notANumber
#[test]
fn a_level_field_that_showed_no_value_refuses_a_text_that_is_no_whole_number() {
    for (path, _) in LEVEL_FIELDS {
        let field = setting(path);
        for text in ["12.5", "-1e"] {
            for is_entered in [true, false] {
                let mut page = without_level(path);
                let reason = not_whole(&mut page, &field);
                page.fill(&field, text);
                if is_entered {
                    page.key(Key::Enter, 0);
                    assert!(has_focus(&mut page, &field), "Enter leaves it not");
                    page.assert_no_post();
                    assert_field_empty(&mut page, &field);
                    let shown = page.shown_text(&refusal(path));
                    assert_eq!(shown, reason, "{path}: {text} with Enter");
                }
                page.key(Key::Tab, 0);
                page.assert_no_post();
                assert_field_empty(&mut page, &field);
                let shown = page.shown_text(&refusal(path));
                assert_eq!(shown, reason, "{path}: {text}, entered: {is_entered}");
            }
        }
    }
}

/// The click leaves the field, which refuses its text then; the next click opens the other tab. Also
/// where the field showed no value.
// Proves: TC-039-021-N
// Factor: section=radio, levelMode=manual, change=notANumber
#[test]
fn a_level_field_that_refuses_at_the_click_keeps_the_tab_until_the_next_click() {
    for (path, _) in LEVEL_FIELDS {
        for (text, has_value) in [
            ("", true),
            ("12.5", true),
            ("-1e", true),
            ("12.5", false),
            ("-1e", false),
        ] {
            let mut page = if has_value {
                levels_opened(LevelMode::Manual)
            } else {
                without_level(path)
            };
            let what = format!("{path}: {text:?}, it showed a value: {has_value}");
            let reason = not_whole(&mut page, &setting(path));
            page.fill(&setting(path), text);
            page.click(&tab("display"));
            assert_eq!(tab_shown(&mut page), "radio", "{what}");
            assert_eq!(page.shown_text(&refusal(path)), reason, "{what}");
            assert_eq!(result(&mut page), "", "{what}: at the field alone");
            page.assert_no_post();
            page.click(&tab("display"));
            assert_eq!(tab_shown(&mut page), "display", "{what}");
            page.assert_no_post();
        }
    }
}

/// The refusal came with Enter, so the first click opens the other tab.
// Proves: TC-039-021-N
// Factor: section=radio, levelMode=manual, change=notANumber
#[test]
fn a_level_field_that_refused_at_enter_holds_back_no_tab() {
    for (path, _) in LEVEL_FIELDS {
        let mut page = levels_opened(LevelMode::Manual);
        type_in(&mut page, &setting(path), "-1e");
        assert!(!page.shown_text(&refusal(path)).is_empty(), "{path}");
        page.click(&tab("display"));
        assert_eq!(tab_shown(&mut page), "display", "{path}");
        page.assert_no_post();
    }
}

// Proves: TC-039-021-N
// Factor: section=radio, levelMode=manual; it becomes automatic while he types, from the requirement
#[test]
fn a_drive_typed_when_the_levels_become_automatic_is_not_given() {
    let mut page = levels_opened(LevelMode::Manual);
    page.fill(&drive_field(), "-12");
    page.shack(vec![ShackValue::LevelMode(LevelMode::Automatic)]);
    page.settle();
    assert_eq!(page.disabled(&drive_field()), Some(true));
    assert_field(&mut page, &drive_field(), DRIVE_DB);
    page.key(Key::Enter, 0);
    page.click(&setting("gui_client"));
    page.assert_no_post();
    assert_field(&mut page, &drive_field(), DRIVE_DB);
}

// Proves: TC-039-021-N
// Factor: section=radio, change=refused; of a level and a power, from the requirement
#[test]
fn a_refused_request_for_a_level_or_a_power_shows_at_its_field() {
    for (name, act, field, in_use) in [
        ("audio_drives", "set_audio_drive", drive_field(), DRIVE_DB),
        ("tx_powers", "set_tx_power", power_field(), POWER_PCT),
    ] {
        let mut page = levels_opened(LevelMode::Manual);
        page.refuse(act, 400, "invalidRequest", "Load the page again");
        type_in(&mut page, &field, "7");
        page.one_post();
        let at_field = format!("{} [data-refusal=\"{name}.20m\"]", drawer());
        assert_eq!(page.shown_text(&at_field), "Load the page again");
        assert_field(&mut page, &field, in_use);
    }
}

// Proves: TC-039-021
#[test]
fn the_operating_section_changes_hold_tx() {
    let mut page = opened("operating", shack_with(vec![ShackValue::HoldTx(false)]));
    page.click(&setting("hold_tx"));
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::HoldTx(true))
    );
}

pub fn wanted() -> ShackValue {
    ShackValue::WantedList(vec![WantedEntry {
        pattern: "VP8*".into(),
        added_utc_ms: T0,
    }])
}

/// The box of a new entry of the wanted list, and its Add.
pub fn new_wanted() -> (String, String) {
    let of_kind = |kind: &str| {
        format!(
            "{} {kind}{}",
            section("wanted_and_contests"),
            act_choice("create_entry", "wanted_list")
        )
    };
    (of_kind("input"), of_kind("button"))
}

/// The section shows the wanted list and the name of each contest; the Add of a new entry gives
/// one CreateEntry.
// Proves: TC-039-021-P
// Factor: section=wantedAndContests, change=createMember
#[test]
fn an_entry_added_to_the_wanted_list_gives_create_entry() {
    let mut page = opened("wanted_and_contests", shack_with(vec![wanted()]));
    let text = page.shown_text(&section("wanted_and_contests"));
    assert!(text.contains("VP8*"), "{text}");
    for contest in wsjt_rust_settings::contest_table() {
        assert!(text.contains(&contest.name), "{} in {text}", contest.name);
    }
    let (field, add) = new_wanted();
    page.fill(&field, "3Y0J");
    page.click(&add);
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
    let mut page = opened("wanted_and_contests", shack_with(vec![wanted()]));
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

/// The page whose save_shack was refused with this reason, field and what runs.
fn refused(field: &str, what_runs: Option<WhatRuns>) -> (Page, SettingsRefused) {
    let mut page = opened("shack", shack_base());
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
    let (mut page, refused) = refused("callsign", None);
    let refused = AnswerItem::SettingsRefused(refused);
    assert_eq!(
        page.shown_text(&refusal("callsign")),
        refused.message().expect("its reason")
    );
    let result = shack_at(&line("result"));
    assert_eq!(page.text(&result).unwrap_or_default(), "");
}

/// The reason stands until the next request given in Settings, also one of another field.
// Proves: TC-039-021-N
// Factor: change=refused
#[test]
fn a_reason_goes_with_the_next_request_given_in_settings() {
    let (mut page, _) = refused("callsign", None);
    page.fill(&setting("grid_locator"), "JN36");
    assert!(
        !page.shown_text(&refusal("callsign")).is_empty(),
        "a text typed is no request"
    );
    page.key(Key::Enter, 0);
    page.wait(
        "__wsjtRust.records.posts.length === 2",
        "the grid locator is given",
    );
    page.settle();
    assert_eq!(page.text(&refusal("callsign")).unwrap_or_default(), "");
}

// Proves: TC-039-021-N
// Factor: change=refusedWhileUsed
#[test]
fn a_change_refused_while_its_value_is_used_says_what_runs() {
    let (mut page, _) = refused("callsign", Some(WhatRuns::Auto));
    let runs = in_words(&mut page, "what_runs", "auto");
    let text = page.shown_text(&refusal("callsign"));
    assert!(text.contains(&runs), "{runs} in {text}");
}

// Proves: TC-039-021-P
// Factor: change=typedNotGiven
#[test]
fn a_typed_change_not_given_brings_the_question_before_leaving() {
    let page = Page::open_own(Opening::new(shack_base(), station_base(A)));
    let mut page = at_tab(page, "shack");
    page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({}); e.focus(); e.value = 'HB9X'; \
         e.dispatchEvent(new Event('input', {{ bubbles: true }})); }})()",
        quoted(&setting("callsign"))
    ));
    page.settle();
    page.assert_no_post();
    assert!(asks_before_leaving(&mut page));
}

/// The shack that closes its windows is held up by no question of the browser; where it goes on
/// after all, as after a changed callsign, the page asks again.
// Proves: TC-039-021-E
// Factor: change=typedNotGiven; from the requirement: the shack closes
#[test]
fn a_typed_change_not_given_brings_no_question_while_the_shack_closes() {
    let page = Page::open_own(Opening::new(shack_base(), station_base(A)));
    let mut page = at_tab(page, "shack");
    page.click(&setting("callsign"));
    page.type_text("X");
    assert!(asks_before_leaving(&mut page), "typed and not given");
    page.shack(vec![ShackValue::ShackClosing(true)]);
    page.settle();
    assert!(!asks_before_leaving(&mut page), "it closes");
    page.shack(vec![ShackValue::ShackClosing(false)]);
    page.settle();
    assert!(asks_before_leaving(&mut page), "it goes on");
}

const RETRY: &str = "auto_keys.retry_minutes";
const CQ_CALLS: &str = "auto_keys.cq_calls";

/// In the editor of the strategies: a text typed in a field, and a change that waits for the one
/// before it; the change given is none.
// Proves: TC-039-021-P
// Factor: section=strategies, change=typedNotGiven
#[test]
fn a_change_of_the_editor_that_waits_brings_the_question_before_leaving() {
    let mut settings = editor::Settings::with_own();
    let mut page = settings.open_at_own();
    assert!(!asks_before_leaving(&mut page), "nothing changed yet");
    page.fill(&setting(RETRY), "12");
    assert!(asks_before_leaving(&mut page), "typed");
    hold_with(&mut page, "update_entry", &editor::taken());
    page.key(Key::Enter, 0);
    editor::given(&mut page, 1);
    assert!(!asks_before_leaving(&mut page), "given");

    editor::enter(&mut page, CQ_CALLS, "7");
    assert!(asks_before_leaving(&mut page), "it waits for the first");
    settings.keep(editor::given(&mut page, 1).shack_act());
    release(&mut page);
    settings.give(&mut page);
    settings.take(&mut page, 2, &editor::own(), |k| k.auto_keys.cq_calls = 7);
    assert!(!asks_before_leaving(&mut page), "both given");
}

/// The value stands at its control and counts as given; a text the field refused itself does so once
/// the field is left.
// Proves: TC-039-021-N
// Factor: section=strategies, change=typedNotGiven; a value not taken, from the requirement
#[test]
fn a_value_the_editor_keeps_after_a_refusal_brings_no_question_before_leaving() {
    for (answer, reason) in editor::not_taken(editor::refused_at("autoKeys.retryMinutes")) {
        let mut page = editor::Settings::with_own().open_at_own();
        editor::answer_so(&mut page, "update_entry", answer.as_ref());
        editor::enter(&mut page, RETRY, "0");
        editor::given(&mut page, 1);
        assert_eq!(editor::reason_at(&mut page, RETRY), reason);
        assert!(!asks_before_leaving(&mut page), "{reason}");
    }
    let mut page = editor::Settings::with_own().open_at_own();
    editor::enter(&mut page, RETRY, "1x");
    assert!(asks_before_leaving(&mut page), "still in the field");
    page.key(Key::Tab, 0);
    editor::assert_shows(&mut page, RETRY, "1x");
    assert!(!asks_before_leaving(&mut page), "left");
    page.assert_no_post();
}

/// A text the field refused itself is not given while it stands in the field.
// Proves: TC-039-021-P
// Factor: section=radio, change=typedNotGiven
#[test]
fn a_text_the_field_refused_brings_the_question_until_the_field_shows_its_value() {
    let port = ShackValue::FlexRegisterPort(Some(4994));
    let mut page = opened("radio", shack_with(vec![port]));
    page.fill(&setting("flex_register_port"), "49x4");
    page.key(Key::Enter, 0);
    page.assert_no_post();
    assert!(asks_before_leaving(&mut page));
    page.key(Key::Tab, 0);
    let shown = control_value(&mut page, &setting("flex_register_port"));
    assert_eq!(shown.as_deref(), Some("4994"));
    assert!(!asks_before_leaving(&mut page));
}

/// The text in the box for a new member is given by its Add alone.
// Proves: TC-039-021-N
// Factor: section=wantedAndContests, change=typedNotGiven
#[test]
fn a_text_for_a_new_member_brings_no_question_before_leaving() {
    let mut page = opened("wanted_and_contests", shack_with(vec![wanted()]));
    let (field, _) = new_wanted();
    page.fill(&field, "3Y0J");
    assert!(!asks_before_leaving(&mut page));
}

// Proves: TC-039-021-P
// Factor: section=files, change=settingsDirectory
#[test]
fn the_settings_directory_changed_takes_effect_at_the_next_start() {
    let mut page = opened(
        "files",
        shack_with(vec![ShackValue::SettingsDirectory(None)]),
    );
    let text = page.shown_text(&section("files"));
    assert!(
        text.contains("Takes effect at the next start of the server"),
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

pub fn location(callsign: &str, name: &str) -> LoTWStationLocation {
    LoTWStationLocation {
        callsign: callsign.into(),
        name: name.into(),
    }
}

/// The station locations of the callsign and of the same with an addition.
pub fn two_locations() -> Vec<LoTWStationLocation> {
    vec![location("HB9BLA", "Home"), location("HB9BLA/P", "Säntis")]
}

/// The field of a member of the station location at this place, counted from 1.
pub fn location_field(at: usize, member: &str) -> String {
    setting(&format!("lotw_station_locations[{at}].{member}"))
}

/// A field of the new station location, by its label.
pub fn new_location(member: &str) -> String {
    format!(
        "{} [aria-label=\"{member} of the new station location\"]",
        section("files")
    )
}

/// The control of the station locations of this kind: add, or delete, one in each row.
pub fn location_control(name: &str) -> String {
    format!(
        "{} [data-choice=\"lotw_station_locations\"]{}",
        section("files"),
        control(name)
    )
}

/// The drawer shows these station locations, each with its callsign and its name, and no other.
#[track_caller]
fn assert_locations(page: &mut Page, locations: &[LoTWStationLocation]) {
    let fields = format!(
        "{} [data-setting^=\"lotw_station_locations[\"]",
        section("files")
    );
    assert_eq!(page.count(&fields), 2 * locations.len());
    for (at, one) in locations.iter().enumerate() {
        for (member, given) in [("callsign", &one.callsign), ("name", &one.name)] {
            let shown = control_value(page, &location_field(at + 1, member));
            assert_eq!(shown.as_ref(), Some(given), "{member} of {}", at + 1);
        }
    }
}

/// The page gave its act number `nth`, one SaveShack of this whole list and nothing else; the
/// settings then give the list.
#[track_caller]
fn assert_saved_and_given(page: &mut Page, nth: usize, locations: &[LoTWStationLocation]) {
    page.wait(
        &format!("__wsjtRust.records.posts.length >= {nth}"),
        "the page gives the change",
    );
    page.settle();
    let posts = page.posts();
    assert_eq!(posts.len(), nth, "one act for each change: {posts:?}");
    assert_eq!(
        posts[nth - 1].shack_act(),
        save(SettingChange::LotwStationLocations(locations.to_vec()))
    );
    page.shack(vec![ShackValue::LotwStationLocations(locations.to_vec())]);
    page.settle();
    assert_locations(page, locations);
}

/// Clicks the delete control in the row of the station location at this place.
pub fn delete_location(page: &mut Page, at: usize) {
    let marked = page.eval(&format!(
        "(() => {{ let row = __wsjtRust.one({}); const remove = {}; \
         while (!row.querySelector(remove)) row = row.parentElement; \
         const found = row.querySelectorAll(remove); \
         found[0].setAttribute('data-test-delete', ''); return found.length; }})()",
        quoted(&location_field(at, "callsign")),
        quoted(&location_control("delete")),
    ));
    assert_eq!(marked.text(), "1", "one control in its row");
    page.click("[data-test-delete]");
}

/// A name changed, a third location added, the callsign of the first changed and the second
/// deleted: each one SaveShack of the whole list, which shows once the settings give it.
// Proves: TC-039-021-P
// Factor: section=files, change=stationLocations
#[test]
fn a_station_location_changed_added_or_deleted_gives_the_whole_list() {
    let mut locations = two_locations();
    let given = ShackValue::LotwStationLocations(locations.clone());
    let mut page = opened("files", shack_with(vec![given]));
    assert_locations(&mut page, &locations);

    page.fill(&location_field(2, "name"), "Säntis 2502 m");
    page.key(Key::Enter, 0);
    locations[1].name = "Säntis 2502 m".into();
    assert_saved_and_given(&mut page, 1, &locations);

    page.fill(&new_location("Callsign"), "DL/HB9BLA");
    page.fill(&new_location("Name"), "Black Forest");
    page.click(&location_control("add"));
    locations.push(location("DL/HB9BLA", "Black Forest"));
    assert_saved_and_given(&mut page, 2, &locations);
    for member in ["Callsign", "Name"] {
        let left = control_value(&mut page, &new_location(member));
        assert_eq!(left.as_deref(), Some(""), "{member}, ready for the next");
    }

    page.fill(&location_field(1, "callsign"), "HB9XYZ");
    page.key(Key::Enter, 0);
    locations[0].callsign = "HB9XYZ".into();
    assert_saved_and_given(&mut page, 3, &locations);

    delete_location(&mut page, 2);
    locations.remove(1);
    assert_saved_and_given(&mut page, 4, &locations);
}

/// The ends of the list: the first one added to none, and the last one deleted.
// Proves: TC-039-021-E
// Factor: section=files, change=stationLocations
#[test]
fn the_first_station_location_is_added_and_the_last_one_deleted() {
    let mut page = opened("files", shack_base());
    assert_locations(&mut page, &[]);
    page.fill(&new_location("Callsign"), "HB9BLA");
    page.fill(&new_location("Name"), "Home");
    page.click(&location_control("add"));
    assert_saved_and_given(&mut page, 1, &[location("HB9BLA", "Home")]);
    delete_location(&mut page, 1);
    assert_saved_and_given(&mut page, 2, &[]);
}

/// The next save_shack is refused at this value of the settings; gives the message.
fn refuse_location(page: &mut Page, field: &str, locations: Vec<LoTWStationLocation>) -> String {
    let refusal = AnswerItem::SettingsRefused(SettingsRefused {
        request: SettingsRequest::SaveShack(SaveShack {
            expected_revision: None,
            changes: vec![SettingChange::LotwStationLocations(locations)],
        }),
        reason: SettingsRefusal::InvalidSettings,
        field: Some(field.into()),
        what_runs: None,
    });
    answer_with(page, "save_shack", &refusal);
    refusal.message().expect("a refusal has a message").into()
}

/// The callsign of the second made that of the first: the reason shows at that field alone.
// Proves: TC-039-021-N
// Factor: section=files, change=refused
#[test]
fn a_station_location_refused_shows_the_reason_at_its_own_field() {
    let given = ShackValue::LotwStationLocations(two_locations());
    let mut page = opened("files", shack_with(vec![given]));
    let twice = vec![location("HB9BLA", "Home"), location("HB9BLA", "Säntis")];
    let message = refuse_location(&mut page, "lotwStationLocations[2].callsign", twice);
    page.fill(&location_field(2, "callsign"), "HB9BLA");
    page.key(Key::Enter, 0);
    page.one_post();
    page.settle();
    let own = refusal("lotw_station_locations[2].callsign");
    assert!(page.visible(&own), "it shows");
    let text = page.shown_text(&own);
    assert!(text.contains(&message), "{message} in {text}");
    for other in ["[1].callsign", "[1].name", "[2].name", ""] {
        let at = refusal(&format!("lotw_station_locations{other}"));
        assert_eq!(page.shown_text(&at), "", "{other}");
    }
}

/// The one refused has no row of its own: the reason shows at the list, which stays as it is, and
/// what was typed stays for a correction.
// Proves: TC-039-021-N
// Factor: section=files, change=refused
#[test]
fn a_new_station_location_refused_shows_the_reason_and_is_not_added() {
    let given = ShackValue::LotwStationLocations(two_locations());
    let mut page = opened("files", shack_with(vec![given]));
    let mut three = two_locations();
    three.push(location("HB9BLA", "Black Forest"));
    let message = refuse_location(&mut page, "lotwStationLocations[3].callsign", three);
    page.fill(&new_location("Callsign"), "HB9BLA");
    page.fill(&new_location("Name"), "Black Forest");
    page.click(&location_control("add"));
    page.one_post();
    page.settle();
    let at = refusal("lotw_station_locations");
    assert!(page.visible(&at), "it shows");
    let text = page.shown_text(&at);
    assert!(text.contains(&message), "{message} in {text}");
    assert_locations(&mut page, &two_locations());
}

/// The settings give this list, by a change made elsewhere, while a text is being typed.
fn give_while_typing(page: &mut Page, locations: &[LoTWStationLocation]) {
    page.shack(vec![ShackValue::LotwStationLocations(locations.to_vec())]);
    page.settle();
}

/// The drawer shows these locations, the text being typed among them. The page has given only the
/// `before` acts from before it was typed. Finished with Enter, it is given in this list, and the
/// question before leaving goes.
#[track_caller]
fn assert_stays_until_finished(page: &mut Page, before: usize, locations: &[LoTWStationLocation]) {
    assert_locations(page, locations);
    let posts = page.posts();
    assert_eq!(posts.len(), before, "not finished, so not given: {posts:?}");
    assert!(asks_before_leaving(page), "typed and not given");
    page.key(Key::Enter, 0);
    assert_saved_and_given(page, before + 1, locations);
    assert!(!asks_before_leaving(page), "given");
}

/// A CoderChoice of 'CL-227-01'. The settings give the callsign beside the name, changed just
/// before, while the name is being typed.
// Proves: TC-039-021-E
// Factor: section=files, change=typedNotGiven
#[test]
fn a_name_being_typed_stays_while_its_row_changes_and_is_given_once_finished() {
    let mut locations = two_locations();
    let given = ShackValue::LotwStationLocations(locations.clone());
    let mut page = opened("files", shack_with(vec![given]));
    page.fill(&location_field(1, "callsign"), "HB9XYZ");
    page.key(Key::Tab, 0);
    page.one_post();
    page.fill(&location_field(1, "name"), "Zürich");
    assert!(asks_before_leaving(&mut page), "typed and not given");

    locations[0].callsign = "HB9XYZ".into();
    give_while_typing(&mut page, &locations);
    locations[0].name = "Zürich".into();
    assert_stays_until_finished(&mut page, 1, &locations);
}

/// The same CoderChoice for the callsign: another page changes the name beside it, which the
/// finished change then holds.
// Proves: TC-039-021-E
// Factor: section=files, change=typedNotGiven
#[test]
fn a_callsign_being_typed_stays_while_its_row_changes_and_is_given_once_finished() {
    let mut locations = two_locations();
    let given = ShackValue::LotwStationLocations(locations.clone());
    let mut page = opened("files", shack_with(vec![given]));
    page.fill(&location_field(2, "callsign"), "HB9BLA/M");

    locations[1].name = "Jura".into();
    give_while_typing(&mut page, &locations);
    locations[1].callsign = "HB9BLA/M".into();
    assert_stays_until_finished(&mut page, 0, &locations);
}

/// Three station locations, so that the one in the middle has another before and after it.
fn three_locations() -> Vec<LoTWStationLocation> {
    let mut locations = two_locations();
    locations.push(location("DL/HB9BLA", "Black Forest"));
    locations
}

/// Another page deletes the location above the one whose name is being typed: another callsign
/// comes to its place, and the name still goes to the callsign it was typed for.
// Proves: TC-039-021-E
// Factor: section=files, change=typedNotGiven
#[test]
fn a_name_being_typed_goes_to_its_own_callsign_when_a_location_above_is_deleted() {
    let mut locations = three_locations();
    let given = ShackValue::LotwStationLocations(locations.clone());
    let mut page = opened("files", shack_with(vec![given]));
    page.fill(&location_field(2, "name"), "Zürich");

    locations.remove(0);
    give_while_typing(&mut page, &locations);
    locations[0].name = "Zürich".into();
    assert_stays_until_finished(&mut page, 0, &locations);
}

/// Another page deletes the very location whose name is being typed: the value to change is gone,
/// and the name goes to no other callsign, neither at the deletion nor with Enter after it.
// Proves: TC-039-021-N
// Factor: section=files, change=typedNotGiven
#[test]
fn a_name_being_typed_is_not_given_when_its_own_location_is_deleted() {
    let mut locations = three_locations();
    let given = ShackValue::LotwStationLocations(locations.clone());
    let mut page = opened("files", shack_with(vec![given]));
    page.fill(&location_field(2, "name"), "Zürich");

    locations.remove(1);
    give_while_typing(&mut page, &locations);
    page.assert_no_post();
    assert!(!asks_before_leaving(&mut page), "the typed text is gone");
    page.key(Key::Enter, 0);
    page.assert_no_post();
    assert_locations(&mut page, &locations);
}

/// It shows whether or not the settings name any station location.
// Proves: TC-039-021-P
// Factor: section=files
#[test]
fn the_files_section_shows_each_callsign_log_without_a_station_location() {
    let log = |callsign: &str, not_sent| LogWithoutStationLocation {
        callsign: callsign.into(),
        not_sent,
    };
    let logs = vec![log("HB9BLA", 1), log("HB9BLA/P", 27)];
    let given = ShackValue::LogsWithoutStationLocation(logs);
    let mut page = opened("files", shack_with(vec![given]));
    let list = format!(
        "{} {}",
        section("files"),
        value("logs_without_station_location")
    );
    for (callsign, not_sent) in [("HB9BLA", 1), ("HB9BLA/P", 27)] {
        let row = format!("{list} li[data-callsign=\"{callsign}\"]");
        let text = page.shown_text(&row);
        assert_eq!(numbers_beside(&text, callsign), [not_sent], "{text}");
    }
    assert_eq!(page.count(&format!("{list} li")), 2);
    page.shack(vec![ShackValue::LogsWithoutStationLocation(Vec::new())]);
    page.settle();
    assert_eq!(page.count(&format!("{list} li")), 0, "none any more");
}

/// The place of the QSOs TQSL cannot sign.
pub fn not_signed_place() -> String {
    format!("{} {}", section("files"), value("lotw_not_signed"))
}

/// The lines of the QSOs TQSL cannot sign of this callsign's log.
pub fn not_signed_lines(page: &mut Page, callsign: &str) -> Vec<String> {
    let place = not_signed_place();
    page.texts(&format!("{place} [data-callsign=\"{callsign}\"] li"))
}

/// What the operator can check about them.
fn not_signed_checks() -> String {
    format!(
        "{} [data-text=\"lotw_not_signed_checks\"]",
        section("files")
    )
}

/// A QSO of this callsign's log that TQSL cannot sign.
pub fn not_signed_qso(callsign: &str, call: &str, band: Option<&str>) -> LoTWNotSignedQSO {
    LoTWNotSignedQSO {
        callsign: callsign.into(),
        call: call.into(),
        qso_date: "20261214".into(),
        time_on: "120130".into(),
        band: band.map(Into::into),
        mode: "FT8".into(),
    }
}

/// How many QSOs of each callsign's log TQSL cannot sign.
pub fn not_signed_counts(counts: &[(&str, usize)]) -> ShackValue {
    let of = |&(callsign, count): &(&str, usize)| LoTWNotSigned {
        callsign: callsign.into(),
        count,
    };
    ShackValue::LotwNotSigned(counts.iter().map(of).collect())
}

/// The line has these parts in their order, each whole, whatever stands between them.
#[track_caller]
fn assert_parts_in_order(line: &str, parts: &[&str]) {
    let mut rest = line;
    for part in parts {
        let (_, after) = rest
            .split_once(part)
            .unwrap_or_else(|| panic!("{part} of {parts:?} in {line}"));
        rest = after;
    }
}

/// Each callsign log has its own lines; the date and the time stand as the shack log gives them.
// Proves: TC-039-021-P
// Factor: section=files, notSigned=some
#[test]
fn the_files_section_shows_each_qso_tqsl_cannot_sign_and_what_to_check() {
    let qsos = vec![
        not_signed_qso("HB9BLA", "K1ABC", Some("20m")),
        not_signed_qso("HB9BLA", "DL1XYZ", None),
        not_signed_qso("HB9BLA/P", "JA1AAA", Some("40m")),
    ];
    let counts = not_signed_counts(&[("HB9BLA", 2), ("HB9BLA/P", 1)]);
    let shack = shack_with(vec![counts, ShackValue::LotwNotSignedQsos(qsos)]);
    let mut page = opened("files", shack);
    let given: [(&str, &[[&str; 5]]); 2] = [
        (
            "HB9BLA",
            &[
                ["K1ABC", "20261214", "120130", "20m", "FT8"],
                ["DL1XYZ", "20261214", "120130", "no band", "FT8"],
            ],
        ),
        (
            "HB9BLA/P",
            &[["JA1AAA", "20261214", "120130", "40m", "FT8"]],
        ),
    ];
    for (callsign, expected) in given {
        let of_log = format!("{} [data-callsign=\"{callsign}\"]", not_signed_place());
        let text = page.shown_text(&of_log);
        assert!(text.starts_with(callsign), "its callsign: {text}");
        let lines = not_signed_lines(&mut page, callsign);
        assert_eq!(lines.len(), expected.len(), "{lines:?}");
        for (line, parts) in lines.iter().zip(expected) {
            assert_parts_in_order(line, parts);
        }
    }
    let checks = page.shown_text(&not_signed_checks()).to_lowercase();
    let named = [
        "certificate",
        "date",
        "band",
        "mode",
        "callsign",
        "locator",
        "station location",
    ];
    for name in named {
        assert!(checks.contains(name), "{name} in {checks}");
    }
    let open = ["not know", "cannot tell", "cannot say"];
    assert!(
        open.iter().any(|words| checks.contains(words)),
        "the reason is not known: {checks}"
    );

    page.shack(vec![
        not_signed_counts(&[]),
        ShackValue::LotwNotSignedQsos(Vec::new()),
    ]);
    page.settle();
    assert_eq!(page.count(&format!("{} li", not_signed_place())), 0);
    assert!(!page.visible(&not_signed_checks()), "nothing to check");
}

/// The number is that of its own log.
// Proves: TC-039-021-P
// Factor: section=files, notSigned=moreThanShown
#[test]
fn a_log_with_more_qsos_not_signed_than_given_says_how_many_more() {
    let qsos = vec![
        not_signed_qso("HB9BLA", "K1ABC", Some("20m")),
        not_signed_qso("HB9BLA", "DL1XYZ", Some("20m")),
        not_signed_qso("HB9BLA/P", "JA1AAA", Some("40m")),
    ];
    let counts = not_signed_counts(&[("HB9BLA", 43), ("HB9BLA/P", 1)]);
    let shack = shack_with(vec![counts, ShackValue::LotwNotSignedQsos(qsos)]);
    let mut page = opened("files", shack);
    let lines = not_signed_lines(&mut page, "HB9BLA");
    assert_eq!(lines.len(), 3, "two QSOs and the number: {lines:?}");
    assert_eq!(lines[2], "and 41 more");
    let lines = not_signed_lines(&mut page, "HB9BLA/P");
    assert_eq!(lines.len(), 1, "all its QSOs: {lines:?}");
    assert!(lines[0].contains("JA1AAA"), "{lines:?}");
}

/// As many as given, one more, and as many again.
// Proves: TC-039-021-E
// Factor: section=files, notSigned=moreThanShown
#[test]
fn the_number_of_further_qsos_not_signed_shows_from_the_first_not_given_on() {
    let qsos = vec![not_signed_qso("HB9BLA", "K1ABC", Some("20m"))];
    let shack = shack_with(vec![
        not_signed_counts(&[("HB9BLA", 1)]),
        ShackValue::LotwNotSignedQsos(qsos),
    ]);
    let mut page = opened("files", shack);
    assert_eq!(not_signed_lines(&mut page, "HB9BLA").len(), 1);
    page.shack(vec![not_signed_counts(&[("HB9BLA", 2)])]);
    page.settle();
    assert_eq!(not_signed_lines(&mut page, "HB9BLA")[1..], ["and 1 more"]);
    page.shack(vec![not_signed_counts(&[("HB9BLA", 1)])]);
    page.settle();
    assert_eq!(not_signed_lines(&mut page, "HB9BLA").len(), 1);
}

/// While TQSL signs every QSO nothing of this stands there.
// Proves: TC-039-021-N
// Factor: section=files
#[test]
fn without_a_qso_not_signed_the_files_section_names_nothing_to_check() {
    let mut page = opened("files", shack_base());
    assert!(!page.visible(&not_signed_checks()));
    assert!(!page.visible(&not_signed_place()));
}

/// A log file chosen in the import of the files section.
fn import_a_file(page: &mut Page) {
    import_file(page, "<EOH>");
}

/// The same with a file of this text.
fn import_file(page: &mut Page, text: &str) {
    page.eval(&format!(
        "(() => {{ const input = __wsjtRust.one({}); const data = new DataTransfer(); \
         data.items.add(new File([{}], 'old.adi')); input.files = data.files; \
         input.dispatchEvent(new Event('change', {{ bubbles: true }})); }})()",
        quoted(&format!(
            "{} input[type=\"file\"]{}, {} {} input[type=\"file\"]",
            section("files"),
            control("import_log"),
            section("files"),
            control("import_log")
        )),
        quoted(text)
    ));
    page.wait(
        "__wsjtRust.records.posts.some(p => p.name === 'log_import')",
        "the import is given",
    );
    page.settle();
}

/// The place of the counts of an import.
fn import_result() -> String {
    format!("{} {}", section("files"), line("import_result"))
}

/// The entries of the values an import corrected or left out.
fn import_faults() -> String {
    format!("{} {} li", section("files"), line("import_faults"))
}

/// The place of the counts of each callsign log.
fn import_logs() -> String {
    format!("{} {}", section("files"), line("import_callsign_logs"))
}

fn log_count(callsign: &str, added: usize, present: usize) -> CallsignLogCount {
    CallsignLogCount {
        callsign: callsign.into(),
        added,
        present,
    }
}

/// The counts of the callsign logs show, one entry for each in this order: its callsign, the
/// records added and those present. Without any, nothing stands there.
#[track_caller]
fn assert_log_counts(page: &mut Page, counts: &[CallsignLogCount]) {
    let entries = page.texts(&format!("{} li", import_logs()));
    assert_eq!(entries.len(), counts.len(), "{entries:?}");
    assert_eq!(page.visible(&import_logs()), !counts.is_empty());
    for (entry, count) in entries.iter().zip(counts) {
        assert_eq!(
            numbers_beside(entry, &count.callsign),
            [count.added, count.present],
            "{entry}"
        );
        let words = [entry.find("added"), entry.find("present")];
        assert!(words[0].is_some() && words[0] < words[1], "{entry}");
    }
}

/// An import taken into the log of the shack's callsign alone, with these counts of records and
/// these entries.
fn import_taken(counts: [usize; 3], faults: Vec<ADIFault>) -> AnswerItem {
    let logs = vec![log_count("HB9BLA", counts[0], counts[1])];
    import_taken_into(logs, counts[2], faults)
}

/// An import taken with these counts of each callsign log.
fn import_taken_into(
    logs: Vec<CallsignLogCount>,
    confirmed: usize,
    faults: Vec<ADIFault>,
) -> AnswerItem {
    let corrected = faults.iter().filter(|f| f.taken_value.is_some()).count();
    AnswerItem::ImportResult(ImportResult {
        log_import: LogImport { file: Vec::new() },
        added: logs.iter().map(|log| log.added).sum(),
        present: logs.iter().map(|log| log.present).sum(),
        confirmed,
        values_corrected: corrected,
        values_left_out: faults.len() - corrected,
        faults,
        callsign_log_counts: logs,
    })
}

fn import_refused(reason: ImportRefusalReason) -> AnswerItem {
    AnswerItem::ImportRefused(ImportRefused {
        log_import: LogImport { file: Vec::new() },
        reason,
        callsign_log_counts: Vec::new(),
    })
}

/// A fault of the QSO with DL7XYZ.
fn fault(code: ADIFaultKind, record_index: usize, field: &str, taken: Option<&str>) -> ADIFault {
    ADIFault {
        code,
        record_index,
        field: field.into(),
        call: Some("DL7XYZ".into()),
        qso_date: Some("20261214".into()),
        taken_value: taken.map(String::from),
    }
}

/// The numbers of a text, each whole.
fn numbers(text: &str) -> Vec<usize> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect()
}

/// The numbers of a text that names this callsign, without those of the callsign.
#[track_caller]
fn numbers_beside(text: &str, callsign: &str) -> Vec<usize> {
    let (before, after) = text
        .split_once(callsign)
        .unwrap_or_else(|| panic!("{callsign} in {text}"));
    // A longer callsign is another one.
    assert!(!after.starts_with('/'), "{callsign} in {text}");
    numbers(&format!("{before} {after}"))
}

/// The text shows the counts of `import_taken`.
#[track_caller]
fn assert_counts(text: &str, counts: &[usize]) {
    let shown = numbers(text);
    for count in counts {
        assert!(shown.contains(count), "{count} in {text}");
    }
}

/// The text names the record, the callsign, the date, however its parts are divided, the field,
/// and the fault in words.
#[track_caller]
fn assert_names_fault(page: &mut Page, text: &str, record: usize, field: &str, code: &str) {
    let words = in_words(page, "import_fault", code);
    assert!(words.contains(' ') && !words.contains(code), "{words}");
    assert!(numbers(text).contains(&record), "{record} in {text}");
    for part in ["DL7XYZ", field, &words] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert!(text.replace('-', "").contains("20261214"), "{text}");
}

// Proves: TC-039-021-P
// Factor: section=files, logFile=importTaken
#[test]
fn an_import_taken_shows_the_records_added_present_and_confirmed() {
    let mut page = opened("files", shack_base());
    let taken = import_taken([1201, 302, 53], Vec::new());
    answer_with(&mut page, "log_import", &taken);
    import_a_file(&mut page);
    assert_counts(&page.shown_text(&import_result()), &[1201, 302, 53, 0]);
    assert_eq!(page.count(&import_faults()), 0, "no entry");
}

/// The records went into two logs, into one of them only such as were present already: each shows
/// its own counts, beside those of the whole import.
// Proves: TC-039-021-P
// Factor: section=files, logFile=importIntoTwoLogs
#[test]
fn an_import_into_two_logs_shows_the_counts_of_each_callsign() {
    let mut page = opened("files", shack_base());
    assert_log_counts(&mut page, &[]);
    let logs = [log_count("HB9BLA", 1201, 302), log_count("HB9BLA/P", 0, 41)];
    let taken = import_taken_into(logs.to_vec(), 53, Vec::new());
    answer_with(&mut page, "log_import", &taken);
    import_a_file(&mut page);
    assert_counts(&page.shown_text(&import_result()), &[1201, 343, 53, 0]);
    assert_log_counts(&mut page, &logs);
}

/// The logs written before the write error keep what the import did in them, and show it below the
/// message.
// Proves: TC-039-021-N
// Factor: section=files, logFile=importRefused
#[test]
fn an_import_refused_for_a_write_error_shows_the_logs_written_before() {
    let mut page = opened("files", shack_base());
    let logs = [
        log_count("DL/HB9BLA", 17, 0),
        log_count("HB9BLA", 1201, 302),
    ];
    let refused = AnswerItem::ImportRefused(ImportRefused {
        log_import: LogImport { file: Vec::new() },
        reason: ImportRefusalReason::WriteError,
        callsign_log_counts: logs.to_vec(),
    });
    answer_with(&mut page, "log_import", &refused);
    import_a_file(&mut page);
    let message = refused.message().expect("a refusal has a message");
    assert_eq!(page.shown_text(&refusal("log_import")), message);
    assert_log_counts(&mut page, &logs);
}

// Proves: TC-039-021-P
// Factor: section=files, logFile=importWithFaults
#[test]
fn an_import_with_faults_shows_each_value_corrected_or_left_out() {
    let mut page = opened("files", shack_base());
    let faults = vec![
        fault(ADIFaultKind::InvalidValue, 17, "band", Some("20m")),
        fault(ADIFaultKind::LengthMismatch, 17, "name", Some("Jürg <b>")),
        fault(ADIFaultKind::RepeatedField, 418, "gridsquare", None),
    ];
    let taken = import_taken([1201, 302, 53], faults);
    answer_with(&mut page, "log_import", &taken);
    import_a_file(&mut page);

    assert_counts(&page.shown_text(&import_result()), &[1201, 302, 53, 2, 1]);
    assert_log_counts(&mut page, &[log_count("HB9BLA", 1201, 302)]);
    let entries = page.texts(&import_faults());
    assert_eq!(entries.len(), 3, "{entries:?}");
    let rows = [
        (17, "band", "invalid_value", "corrected to 20m"),
        (17, "name", "length_mismatch", "corrected to Jürg <b>"),
        (418, "gridsquare", "repeated_field", "left out"),
    ];
    for (entry, (record, field, code, end)) in entries.iter().zip(rows) {
        assert_names_fault(&mut page, entry, record, field, code);
        assert!(entry.contains(end), "{end} in {entry}");
        let corrected = entry.contains("corrected to");
        assert_ne!(corrected, entry.contains("left out"), "{entry}");
    }
}

/// Every kind of a fault has words of its own.
// Proves: TC-039-021-E
// Factor: section=files, logFile=importWithFaults
#[test]
fn each_kind_of_a_fault_shows_in_its_own_words() {
    let mut page = opened("files", shack_base());
    let kinds = [
        (ADIFaultKind::Malformed, "malformed"),
        (ADIFaultKind::LengthMismatch, "length_mismatch"),
        (ADIFaultKind::UnsupportedCharacter, "unsupported_character"),
        (ADIFaultKind::FieldTooLong, "field_too_long"),
        (ADIFaultKind::InvalidValue, "invalid_value"),
        (ADIFaultKind::RepeatedField, "repeated_field"),
    ];
    let faults = kinds
        .iter()
        .map(|(kind, _)| fault(*kind, 17, "comment", None))
        .collect();
    answer_with(&mut page, "log_import", &import_taken([1, 0, 0], faults));
    import_a_file(&mut page);
    let mut entries = page.texts(&import_faults());
    assert_eq!(entries.len(), kinds.len(), "{entries:?}");
    for (entry, (_, code)) in entries.iter().zip(kinds) {
        assert_names_fault(&mut page, entry, 17, "comment", code);
    }
    entries.sort();
    entries.dedup();
    assert_eq!(entries.len(), kinds.len(), "each its own: {entries:?}");
}

/// Each record has three faulty values: more entries than the browser takes as the arguments of one
/// call, which lies between 100,000 and 150,000.
// Proves: TC-039-021-E
// Factor: section=files, logFile=importWithFaults
#[test]
fn every_entry_of_a_large_import_is_shown_and_can_be_reached() {
    const FIELDS: [&str; 3] = ["band", "mode", "gridsquare"];
    const RECORDS: usize = 50_000;
    let mut page = opened("files", shack_base());
    let faults: Vec<ADIFault> = (1..=RECORDS)
        .flat_map(|n| FIELDS.map(|field| fault(ADIFaultKind::InvalidValue, n, field, None)))
        .collect();
    let count = faults.len();
    let taken = import_taken([RECORDS, 0, 0], faults);
    answer_with(&mut page, "log_import", &taken);
    import_a_file(&mut page);
    page.wait(
        &format!(
            "(__wsjtRust.text({}) || '').includes('{count}')",
            quoted(&import_result())
        ),
        "the counts of the import",
    );
    page.settle();
    assert_counts(&page.shown_text(&import_result()), &[RECORDS, count]);
    assert_eq!(page.count(&import_faults()), count, "every entry");

    // Compared in the page: the first entry that does not name its record and its field.
    let wrong = page.eval(&format!(
        "(() => {{ const fields = ['{}']; const all = __wsjtRust.all({}); \
         const at = all.findIndex((e, i) => {{ const text = e.textContent; \
         const record = String(Math.floor(i / fields.length) + 1); \
         return !text.match(/\\d+/g)?.includes(record) \
         || !text.includes(fields[i % fields.length]); }}); \
         return at < 0 ? null : `entry ${{at}}: ${{all[at].textContent}}`; }})()",
        FIELDS.join("','"),
        quoted(&import_faults())
    ));
    assert_eq!(wrong, Json::Null, "each entry names its own value");

    // Scrolled to, an entry lies on top where the operator looks at it.
    for at in [0, count / 2, count - 1] {
        let reached = page.eval(&format!(
            "(() => {{ const e = __wsjtRust.all({})[{at}]; \
             e.scrollIntoView({{ block: 'nearest' }}); const b = e.getBoundingClientRect(); \
             const top = document.elementFromPoint(b.left + 5, (b.top + b.bottom) / 2); \
             return e.contains(top); }})()",
            quoted(&import_faults())
        ));
        assert_eq!(
            reached,
            Json::Bool(true),
            "entry {at} is covered or outside the window"
        );
    }
}

// Proves: TC-039-021-N
// Factor: section=files, logFile=importRefused
#[test]
fn an_import_refused_for_a_qso_names_it_and_its_fault() {
    let mut page = opened("files", shack_base());
    let unreadable = fault(ADIFaultKind::MissingRequiredField, 418, "time_on", None);
    let refused = import_refused(ImportRefusalReason::QsoUnreadable(unreadable));
    answer_with(&mut page, "log_import", &refused);
    import_a_file(&mut page);
    let text = page.shown_text(&refusal("log_import"));
    let message = refused.message().expect("a refusal has a message");
    assert!(text.contains(message), "{message} in {text}");
    assert_names_fault(&mut page, &text, 418, "time_on", "missing_required_field");
    assert_eq!(page.count(&import_faults()), 0, "nothing was taken");
    assert_log_counts(&mut page, &[]);
}

/// The callsign and the date show where the file gives them; without them nothing stands for them.
// Proves: TC-039-021-E
// Factor: section=files, logFile=importRefused
#[test]
fn an_import_refused_for_a_qso_without_callsign_and_date_names_the_rest() {
    let mut page = opened("files", shack_base());
    let unreadable = ADIFault {
        call: None,
        qso_date: None,
        ..fault(ADIFaultKind::MissingRequiredField, 418, "call", None)
    };
    let refused = import_refused(ImportRefusalReason::QsoUnreadable(unreadable));
    answer_with(&mut page, "log_import", &refused);
    import_a_file(&mut page);
    let text = page.shown_text(&refusal("log_import"));
    let words = in_words(&mut page, "import_fault", "missing_required_field");
    assert!(numbers(&text).contains(&418), "{text}");
    assert!(text.contains("call") && text.contains(&words), "{text}");
    for nothing in ["undefined", "null", "None"] {
        assert!(!text.contains(nothing), "{text}");
    }
}

// Proves: TC-039-021-N
// Factor: section=files, logFile=importRefused
#[test]
fn an_import_refused_without_a_fault_shows_its_message_alone() {
    for reason in [
        ImportRefusalReason::ShackClosing,
        ImportRefusalReason::NotADIF,
        ImportRefusalReason::CutOff,
        ImportRefusalReason::NoCallsign,
        ImportRefusalReason::WriteError,
    ] {
        let mut page = opened("files", shack_base());
        let refused = import_refused(reason);
        answer_with(&mut page, "log_import", &refused);
        import_a_file(&mut page);
        let message = refused.message().expect("a refusal has a message");
        assert_eq!(page.shown_text(&refusal("log_import")), message);
        assert_eq!(page.count(&import_faults()), 0, "{message}");
        assert_log_counts(&mut page, &[]);
    }
}

/// It stands over a drawer closed and opened again and over a new socket, and goes with the next
/// import, at its beginning, not at its answer.
// Proves: TC-039-021-E
// Factor: section=files, logFile=importWithFaults
#[test]
fn the_result_of_an_import_stands_until_the_next_import() {
    let mut page = opened("files", shack_base());
    let faults = vec![fault(ADIFaultKind::InvalidValue, 418, "band", None)];
    answer_with(
        &mut page,
        "log_import",
        &import_taken([1201, 302, 53], faults),
    );
    import_a_file(&mut page);
    let result = page.shown_text(&import_result());
    let entries = page.texts(&import_faults());
    assert_eq!(entries.len(), 1);

    page.click(&format!("{} {}", drawer(), control("close")));
    page.settle();
    assert!(!page.visible(&drawer()));
    open_tab(&mut page, "files");
    page.settle();
    assert_eq!(page.shown_text(&import_result()), result, "opened again");
    assert_eq!(page.texts(&import_faults()), entries, "opened again");
    assert_log_counts(&mut page, &[log_count("HB9BLA", 1201, 302)]);

    page.eval("__wsjtRust.lose()");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.give_opening(&Opening::new(shack_base(), station_base(A)));
    if !page.visible(&drawer()) {
        open_tab(&mut page, "files");
        page.settle();
    }
    assert_eq!(page.shown_text(&import_result()), result, "a new socket");
    assert_eq!(page.texts(&import_faults()), entries, "a new socket");
    assert_log_counts(&mut page, &[log_count("HB9BLA", 1201, 302)]);

    let next = import_taken([77, 0, 0], Vec::new());
    hold_with(&mut page, "log_import", &next);
    import_a_file(&mut page);
    let during = page.text(&import_result()).unwrap_or_default();
    assert!(!numbers(&during).contains(&1201), "gone: {during}");
    assert_eq!(page.count(&import_faults()), 0, "gone");
    assert_log_counts(&mut page, &[]);
    release(&mut page);
    page.wait(
        &format!(
            "(__wsjtRust.text({}) || '').includes('77')",
            quoted(&import_result())
        ),
        "the next result",
    );
    assert_eq!(page.count(&import_faults()), 0);
}

/// The CoderChoice of 'CL-227-01': no second import takes the place of the first one's result.
// Proves: TC-039-021-N
// Factor: section=files, logFile=importTaken
#[test]
fn while_an_import_runs_its_control_is_disabled_and_says_why() {
    let mut page = opened("files", shack_base());
    let import = format!("{} {}", section("files"), control("import_log"));
    assert_eq!(page.disabled(&import), Some(false));
    let help = page.help(&import);
    for answer in [
        import_taken([77, 0, 0], Vec::new()),
        import_refused(ImportRefusalReason::CutOff),
    ] {
        hold_with(&mut page, "log_import", &answer);
        import_a_file(&mut page);
        assert_eq!(page.disabled(&import), Some(true), "while it runs");
        let why = page.help(&import).unwrap_or_default();
        assert!(!why.is_empty() && Some(&why) != help.as_ref(), "{why}");
        release(&mut page);
        page.wait(
            &format!("__wsjtRust.disabled({}) === false", quoted(&import)),
            "the import ended",
        );
        assert_eq!(page.help(&import), help);
    }
}

/// The control for the import of a log.
fn import_control() -> String {
    format!("{} {}", section("files"), control("import_log"))
}

fn close_settings(page: &mut Page) {
    page.click(&format!("{} {}", drawer(), control("close")));
    assert!(!page.exists(&drawer()), "closed");
}

/// An import refused as qsoUnreadable for the field time_on of record 418.
fn qso_unreadable() -> AnswerItem {
    let unreadable = fault(ADIFaultKind::MissingRequiredField, 418, "time_on", None);
    import_refused(ImportRefusalReason::QsoUnreadable(unreadable))
}

/// The page at the tab files, where an import runs that is answered with this item at `release`.
fn import_running(answer: &AnswerItem) -> Page {
    let mut page = opened("files", shack_base());
    hold_with(&mut page, "log_import", answer);
    import_a_file(&mut page);
    page
}

/// The result line shows the refusal of `qso_unreadable`, with its record and its fault.
#[track_caller]
fn assert_unreadable_in_result_line(page: &mut Page) {
    let text = result(page);
    let refused = qso_unreadable();
    let message = refused.message().expect("a refusal has a message");
    assert!(text.contains(message), "{message} in {text}");
    assert_names_fault(page, &text, 418, "time_on", "missing_required_field");
}

// Proves: TC-039-021-N
// Factor: section=files, logFile=importRefused
#[test]
fn an_import_refused_while_another_tab_is_open_shows_in_the_result_line() {
    let mut page = import_running(&qso_unreadable());
    page.click(&tab("display"));
    let before = page.shown_text(&section("display"));
    assert_eq!(result(&mut page), "", "not refused yet");
    release(&mut page);
    assert_unreadable_in_result_line(&mut page);
    assert_eq!(tab_shown(&mut page), "display");
    assert_eq!(page.shown_text(&section("display")), before, "not in it");
}

// Proves: TC-039-021-N
// Factor: section=files, logFile=importRefused, course=closed
#[test]
fn an_import_refused_after_settings_is_closed_shows_in_the_result_line() {
    let mut page = import_running(&qso_unreadable());
    close_settings(&mut page);
    assert_eq!(result(&mut page), "", "not refused yet");
    release(&mut page);
    assert_unreadable_in_result_line(&mut page);
}

/// What is open when the answer comes decides the place of the refusal.
// Proves: TC-039-021-E
// Factor: section=files, logFile=importRefused
#[test]
fn an_import_refused_once_settings_is_open_again_at_files_shows_there() {
    let mut page = import_running(&qso_unreadable());
    close_settings(&mut page);
    open_tab(&mut page, "files");
    release(&mut page);
    let text = page.shown_text(&refusal("log_import"));
    assert_names_fault(&mut page, &text, 418, "time_on", "missing_required_field");
    assert_eq!(result(&mut page), "", "in the tab alone");
}

// Proves: TC-039-021-E
// Factor: section=files, logFile=importWithFaults
#[test]
fn the_result_of_an_import_stands_after_another_tab() {
    let mut page = opened("files", shack_base());
    let faults = vec![fault(ADIFaultKind::InvalidValue, 418, "band", None)];
    let taken = import_taken([1201, 302, 53], faults);
    answer_with(&mut page, "log_import", &taken);
    import_a_file(&mut page);
    let counts = page.shown_text(&import_result());
    assert_counts(&counts, &[1201, 302, 53, 0, 1]);
    let entries = page.texts(&import_faults());
    assert_eq!(entries.len(), 1);

    page.click(&tab("display"));
    assert_eq!(tab_shown(&mut page), "display");
    page.click(&tab("files"));
    assert_eq!(page.shown_text(&import_result()), counts);
    assert_eq!(page.texts(&import_faults()), entries);
}

/// The answer comes while its place is not shown: the result line stays empty, as for each request
/// taken, and the tab files shows the result when it is opened.
// Proves: TC-039-021-E
// Factor: section=files, logFile=importWithFaults, course=closed
#[test]
fn an_import_taken_after_settings_is_closed_shows_when_files_is_opened() {
    let faults = vec![fault(ADIFaultKind::InvalidValue, 418, "band", None)];
    let mut page = import_running(&import_taken([1201, 302, 53], faults));
    close_settings(&mut page);
    release(&mut page);
    assert_eq!(result(&mut page), "", "a request taken");
    open_tab(&mut page, "files");
    assert_counts(&page.shown_text(&import_result()), &[1201, 302, 53, 0, 1]);
    assert_eq!(page.count(&import_faults()), 1);
}

/// The CoderChoice of 'CL-227-01' holds for the import, not for the tab it was begun in.
// Proves: TC-039-021-N
// Factor: section=files, logFile=importTaken, course=closed
#[test]
fn the_control_of_a_running_import_stays_disabled_when_settings_is_opened_again() {
    let import = import_control();
    let mut page = import_running(&import_taken([77, 0, 0], Vec::new()));
    let why = page.help(&import).unwrap_or_default();
    assert!(!why.is_empty(), "it says why");

    close_settings(&mut page);
    open_tab(&mut page, "files");
    assert_eq!(page.disabled(&import), Some(true), "opened again");
    assert_eq!(page.help(&import).as_deref(), Some(why.as_str()));

    release(&mut page);
    assert_eq!(page.disabled(&import), Some(false), "the import ended");
    assert_ne!(page.help(&import).as_deref(), Some(why.as_str()));
}

/// The link stays down: no POST of the import from now on has an answer. The page may reserve an
/// upload again with its id ('CL-003-13'); how often is its own choice, far below this number.
fn import_link_stays_down(page: &mut Page) {
    const POSTS: usize = 50;
    for _ in 0..POSTS {
        page.no_answer("log_import");
    }
}

/// CL-073-01: it shows where a refusal in the answer would, and the import runs no more.
// Proves: TC-039-021-N
// Factor: section=files; the answers of the upload stay lost, from the requirement
#[test]
fn an_import_without_an_answer_says_so_at_the_import() {
    let mut page = opened("files", shack_base());
    import_link_stays_down(&mut page);
    import_a_file(&mut page);
    assert_eq!(
        page.shown_text(&refusal("log_import")),
        "No answer from the server"
    );
    assert_eq!(result(&mut page), "", "at the import alone");
    assert_eq!(page.disabled(&import_control()), Some(false));
}

/// The link fails while the import waits and its tab is not open.
// Proves: TC-039-021-N
// Factor: section=files, course=closed; the answers of the upload stay lost, from the requirement
#[test]
fn an_import_without_an_answer_says_so_in_the_result_line_where_files_is_not_open() {
    let leavings: [(&str, Change); 2] = [
        ("another tab", |page| page.click(&tab("display"))),
        ("closed", close_settings),
    ];
    for (way, leave) in leavings {
        let mut page = import_running(&import_taken([77, 0, 0], Vec::new()));
        leave(&mut page);
        assert_eq!(result(&mut page), "", "{way}: the answer is open");
        import_link_stays_down(&mut page);
        page.eval("__wsjtRust.failHeld()");
        page.settle();
        assert_eq!(result(&mut page), "No answer from the server", "{way}");
    }
}

/// LinkLimits::uploadChunkBytes of the SysmlModel, the most bytes of a part.
fn upload_chunk_bytes() -> usize {
    let bytes = model_integer("shack/Shack.sysml", "LinkLimits", "uploadChunkBytes");
    usize::try_from(bytes).expect("a count of bytes")
}

/// A file of more than two whole parts, in which no two places read alike.
fn file_of_three_parts() -> String {
    let mut text: String = (0..upload_chunk_bytes())
        .map(|n| format!("{n:07}\n"))
        .collect();
    text.truncate(2 * upload_chunk_bytes() + 100);
    text
}

/// The shack answers each log_import by 'CL-003-13', from the bytes it has taken, and the last part
/// with this result, which also answers a reservation of the same upload after it. It takes the
/// request of the number `lost`, counted from 0, as every other, but its answer does not come.
fn shack_loses_one_answer(page: &mut Page, lost: usize, result: &AnswerItem) {
    const POSTS: usize = 50;
    let (_, result) = answer_body(result);
    page.eval(&format!(
        "(() => {{ const result = {}; let upload = null; \
         const refused = (code) => ({{ status: 409, body: {{ v: 1, code, message: code }} }}); \
         const taken = (status) => ({{ status, body: {{ v: 1, ...upload }} }}); \
         const ended = () => upload !== null && upload.taken === upload.total_bytes; \
         const imported = () => ({{ status: 201, body: result }}); \
         const take = ({{ id, total_bytes, start, bytes }}) => {{ \
           if (start === undefined) {{ \
             if (upload === null || (ended() && id !== upload.id)) {{ \
               upload = {{ id, total_bytes, taken: 0 }}; return taken(201); }} \
             if (id !== upload.id) return refused('busy'); \
             if (total_bytes !== upload.total_bytes) return refused('stateConflict'); \
             return ended() ? imported() : taken(200); \
           }} \
           if (upload === null || ended() || start !== upload.taken) return refused('stateConflict'); \
           upload.taken += atob(bytes).length; \
           return ended() ? imported() : taken(202); \
         }}; \
         for (let n = 0; n < {POSTS}; n += 1) {{ let answer = null; \
           __wsjtRust.answer('log_import', {{ \
             get fail() {{ answer = take(__wsjtRust.records.posts.at(-1).body); return n === {lost}; }}, \
             get status() {{ return answer.status; }}, \
             get body() {{ return answer.body; }} }}); }} }})()",
        result.text()
    ));
}

/// One log_import the page gave.
#[derive(Debug)]
struct UploadRequest {
    id: String,
    total_bytes: usize,
    /// Of a part, its start and the text of its bytes; none for a reservation.
    part: Option<(usize, String)>,
}

/// Every request the page gave, each of them a log_import.
fn upload_requests(page: &mut Page) -> Vec<UploadRequest> {
    let texts = page.eval(
        "__wsjtRust.records.posts.map(p => p.body.bytes === undefined ? null : atob(p.body.bytes))",
    );
    let Json::Array(texts) = texts else {
        panic!("the bytes of the parts: {}", texts.text());
    };
    let count = |post: &Post, name: &str| match post.get(name) {
        Some(Json::Number(n)) => n.parse::<usize>().expect("a count of bytes"),
        other => panic!("{name}: {other:?}"),
    };
    page.posts()
        .iter()
        .zip(texts)
        .map(|(post, text)| {
            assert_eq!(post.name, "log_import");
            UploadRequest {
                id: match post.get("id") {
                    Some(Json::String(id)) => id.clone(),
                    other => panic!("id: {other:?}"),
                },
                total_bytes: count(post, "total_bytes"),
                part: match text {
                    Json::String(text) => Some((count(post, "start"), text)),
                    _ => {
                        assert_eq!(post.get("start"), None, "a reservation has no start");
                        None
                    }
                },
            }
        })
        .collect()
}

/// A file is imported while the answer to the request of the number `lost` is lost: the next request
/// reserves the upload again, no other one but the first does, and every part begins at the bytes
/// taken, so that the parts together are the file. The result shows as without the loss. It returns
/// the requests given.
#[track_caller]
fn assert_import_outlives_one_lost_answer(lost: usize) -> Vec<UploadRequest> {
    let file = file_of_three_parts();
    let mut page = opened("files", shack_base());
    let taken = import_taken([1201, 302, 53], Vec::new());
    shack_loses_one_answer(&mut page, lost, &taken);
    import_file(&mut page, &file);
    page.wait(
        &format!(
            "__wsjtRust.disabled({}) === false",
            quoted(&import_control())
        ),
        "the import ended",
    );
    page.settle();

    let requests = upload_requests(&mut page);
    assert!(requests.len() > lost + 1, "no request after the loss");
    let mut bytes_taken = 0;
    for (at, request) in requests.iter().enumerate() {
        assert_eq!(request.id, requests[0].id, "the id of request {at}");
        assert_eq!(request.total_bytes, file.len(), "the size of request {at}");
        let is_reservation = at == 0 || at == lost + 1;
        assert_eq!(request.part.is_none(), is_reservation, "request {at}");
        if let Some((start, text)) = &request.part {
            assert_eq!(*start, bytes_taken, "the start of request {at}");
            assert!((1..=upload_chunk_bytes()).contains(&text.len()));
            assert!(file[*start..].starts_with(text), "the bytes of {at}");
            bytes_taken += text.len();
        }
    }
    assert_eq!(bytes_taken, file.len(), "the whole file");

    assert_counts(&page.shown_text(&import_result()), &[1201, 302, 53, 0]);
    assert_eq!(page.count(&import_faults()), 0, "no entry");
    assert_log_counts(&mut page, &[log_count("HB9BLA", 1201, 302)]);
    let at_import = page.text(&refusal("log_import")).unwrap_or_default();
    assert_eq!(at_import, "", "no refusal at the import");
    assert_eq!(result(&mut page), "", "no refusal in the result line");
    requests
}

/// CL-073-01: the first part is answered, and the second is taken but its answer lost, so the upload
/// goes on neither at byte 0 nor at the bytes the page was last told of.
// Proves: TC-039-021-P
// Factor: section=files, logFile=importAnswerLost
#[test]
fn an_import_whose_part_loses_its_answer_goes_on_at_the_bytes_taken_and_shows_its_result() {
    const SECOND_PART: usize = 2;
    assert_import_outlives_one_lost_answer(SECOND_PART);
}

/// CL-073-01 says the same of a reservation as of a part.
// Proves: TC-039-021-E
// Factor: section=files; the answer to the reservation is lost once, from the requirement
#[test]
fn an_import_whose_reservation_loses_its_answer_is_reserved_again_and_shows_its_result() {
    const RESERVATION: usize = 0;
    assert_import_outlives_one_lost_answer(RESERVATION);
}

/// 'CL-003-13': the upload has ended with its last part, so the reservation after it is answered with
/// the result of the import and not with the bytes taken, and nothing is left to give.
// Proves: TC-039-021-E
// Factor: section=files; the answer to the last part is lost once, from the requirement
#[test]
fn an_import_whose_last_part_loses_its_answer_takes_its_result_from_the_new_reservation() {
    // The reservation is request 0, and the file takes three parts of the most bytes.
    const LAST_PART: usize = 3;
    let requests = assert_import_outlives_one_lost_answer(LAST_PART);
    assert_eq!(
        requests.len(),
        LAST_PART + 2,
        "the new reservation is the last request"
    );
}

/// An import is a file chosen, which holds back no tab.
// Proves: TC-039-021-P
// Factor: section=files, logFile=importTaken, course=openedWhenAnswered
#[test]
fn a_tab_waits_for_no_import() {
    let mut page = import_running(&import_taken([77, 0, 0], Vec::new()));
    page.click(&tab("display"));
    assert_eq!(tab_shown(&mut page), "display", "the answer is open");
    assert_eq!(page.one_post().name, "log_import");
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
    let mut page = opened("files", shack_base());
    let file = AnswerItem::AdifFile(ADIFFile {
        export_log: ExportLog,
        text: "<EOH>\n".into(),
    });
    answer_with(&mut page, "export_log", &file);
    page.click(&format!("{} {}", section("files"), control("export_adif")));
    assert_eq!(page.one_post().shack_act(), ShackAct::ExportLog(ExportLog));
    page.settle();
    assert_eq!(files(&mut page), vec![quoted("wsjt-rust_log.adi")]);
}

// Proves: TC-039-021-P
// Factor: section=files, logFile=cabrilloExported
#[test]
fn export_cabrillo_of_the_contest_chosen_gives_the_file_as_a_download() {
    let contest = wsjt_rust_settings::contest_table()
        .into_iter()
        .next()
        .expect("a contest");
    let mut page = opened("files", shack_base());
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
    assert_eq!(files(&mut page), vec![quoted("wsjt-rust_cabrillo.log")]);
}

// Proves: TC-039-021-P
// Factor: section=pskReporter
#[test]
fn the_psk_reporter_section_changes_listen_to_spots() {
    let mut page = opened(
        "psk_reporter",
        shack_with(vec![ShackValue::PskSpotsRead(false)]),
    );
    page.click(&setting("psk_spots_read"));
    assert_eq!(
        page.one_post().shack_act(),
        save(SettingChange::PskSpotsRead(true))
    );
}

// Proves: TC-039-021-P
// Factor: section=strategies, change=updateMember
#[test]
fn a_strategy_changed_in_the_strategies_section_gives_one_update_entry() {
    let mut page = editor::opened();
    assert_eq!(tab_shown(&mut page), "strategies");
    editor::choose_entry(&mut page, editor::OWN);
    page.fill(&setting("name"), "My DX hunt");
    page.key(Key::Enter, 0);
    let strategy = editor::updated(page.one_post().shack_act(), editor::OWN);
    assert_eq!(strategy.name, "My DX hunt");
}

// Proves: TC-039-021-P
// Factor: section=display
#[test]
fn a_display_setting_is_named_by_its_path() {
    let mut page = opened("display", shack_base());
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
