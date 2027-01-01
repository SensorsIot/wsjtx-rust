//! TC-073-004 'Changes made quickly one after the other given in order' (CL-073-01), on the page.
//! Why: the settings refuse a request with an old revision. Two changes given at once carry the same
//! one, so the second would be lost although the operator entered it.

use crate::prelude::*;
use wsjt_rust_settings::{
    DeleteEntry, DisplaySettingChange, ListAudioEndpoints, OperatingMode, SaveShack, SettingChange,
    SettingsCollection, SettingsRefusal, SettingsRefused, SettingsRequest, SettingsTaken,
    SplitOperation, UDPMessage, UDPTarget, WorkingFrequency,
};
use wsjt_rust_ui::{AnswerItem, ShackAct, StationAct};

/// The revision of the settings at the opening of the page.
const REVISION: i64 = 7;

/// What the operator would lose, for a failure.
const ORDER: &str = "a change goes out only once the one before it has its answer or its link has \
     failed, else the settings refuse it and the operator must enter it again";

/// The page with the base shack and these values.
fn open_with(values: Vec<ShackValue>) -> Page {
    let mut shack = shack_base();
    shack.push(ShackValue::Revision(REVISION));
    shack.extend(values);
    Page::open(Opening::new(shack, station_base(A)))
}

/// The page with the tab radio of Settings open, on two settings and one working frequency.
fn open_radio_tab() -> Page {
    let mut page = open_with(vec![
        ShackValue::Split(SplitOperation::NoSplit),
        ShackValue::RememberTuneLevel(false),
        ShackValue::WorkingFrequencies(vec![WorkingFrequency {
            operating_mode: OperatingMode::Ft8,
            band: "40m".into(),
            dial_frequency_hz: 7_074_000,
        }]),
    ]);
    open_tab(&mut page, "radio");
    page
}

/// The operator opens Settings at this tab.
fn open_tab(page: &mut Page, section: &str) {
    page.click(&shack_at(&control("settings")));
    page.click(&in_settings(&format!(
        "{}[data-choice=\"{section}\"]",
        control("section")
    )));
    page.wait(
        &format!(
            "__wsjtRust.shown({})",
            quoted(&in_settings(&format!("[data-section=\"{section}\"]")))
        ),
        "the tab of Settings shows",
    );
    page.settle();
}

fn in_settings(inside: &str) -> String {
    shack_at(&format!("{} {inside}", overlay("settings")))
}

fn setting(path: &str) -> String {
    in_settings(&format!("[data-setting=\"{path}\"]"))
}

fn close_settings(page: &mut Page) {
    page.click(&in_settings(&control("close")));
    assert!(!page.exists(&overlay("settings")), "Settings is closed");
}

/// The settings have taken the request; the link says nothing of which.
fn taken() -> AnswerItem {
    AnswerItem::SettingsTaken(SettingsTaken {
        request: SettingsRequest::ListAudioEndpoints(ListAudioEndpoints),
    })
}

fn refused(reason: SettingsRefusal) -> AnswerItem {
    AnswerItem::SettingsRefused(SettingsRefused {
        request: SettingsRequest::ListAudioEndpoints(ListAudioEndpoints),
        reason,
        field: None,
        what_runs: None,
    })
}

/// The page has given this many requests so far and no more; the last of them.
#[track_caller]
fn last_of(page: &mut Page, count: usize, why: &str) -> Post {
    page.wait(
        &format!("__wsjtRust.records.posts.length >= {count}"),
        &format!("request {count} goes out: {why}"),
    );
    page.settle();
    let mut posts = page.posts();
    assert_eq!(posts.len(), count, "{why}: {posts:?}");
    posts.pop().expect("a request")
}

fn save(expected_revision: i64, change: SettingChange) -> ShackAct {
    ShackAct::SaveShack(SaveShack {
        expected_revision: Some(expected_revision),
        changes: vec![change],
    })
}

// Quick changes must reach settings in order so an earlier save cannot invalidate the next one.
// Proves: TC-073-004
#[test]
fn settings_changed_quickly_go_out_one_by_one_each_with_the_revision_the_one_before_led_to() {
    let mut page = open_radio_tab();
    for name in ["save_shack", "save_shack", "delete_entry"] {
        hold_with(&mut page, name, &taken());
    }
    page.choose(&setting("split"), "rig");
    page.click(&setting("remember_tune_level"));
    page.click(&in_settings(&format!(
        "{}[data-choice=\"working_frequencies\"]",
        act("delete_entry")
    )));
    assert_eq!(
        last_of(&mut page, 1, ORDER).shack_act(),
        save(REVISION, SettingChange::Split(SplitOperation::Rig))
    );
    release_oldest(&mut page);
    assert_eq!(
        last_of(&mut page, 2, ORDER).shack_act(),
        save(REVISION + 1, SettingChange::RememberTuneLevel(true))
    );
    release_oldest(&mut page);
    assert_eq!(
        last_of(&mut page, 3, ORDER).shack_act(),
        ShackAct::DeleteEntry(DeleteEntry {
            collection: SettingsCollection::WorkingFrequencies,
            expected_revision: Some(REVISION + 2),
            key: "FT8 40m 7074000".into(),
        })
    );
    release_oldest(&mut page);
    last_of(&mut page, 3, "each change is given once");
}

// A refusal or lost answer must not strand a later edit.
// Proves: TC-073-004
#[test]
fn a_change_goes_out_after_an_earlier_one_was_refused_or_got_no_answer() {
    let mut page = open_radio_tab();
    let refusal = refused(SettingsRefusal::InvalidSettings);
    hold_with(&mut page, "save_shack", &refusal);
    hold_with(&mut page, "save_shack", &taken());
    page.choose(&setting("split"), "rig");
    page.click(&setting("remember_tune_level"));
    page.click(&in_settings(&format!(
        "{}[data-choice=\"working_frequencies\"]",
        act("delete_entry")
    )));
    last_of(&mut page, 1, ORDER);
    release_oldest(&mut page);
    assert_eq!(
        last_of(&mut page, 2, "a refused change holds back none after it").shack_act(),
        save(REVISION, SettingChange::RememberTuneLevel(true))
    );
    fail_oldest(&mut page);
    let last = last_of(
        &mut page,
        3,
        "a change without an answer holds back none after it",
    );
    assert_eq!(
        last.shack_act(),
        ShackAct::DeleteEntry(DeleteEntry {
            collection: SettingsCollection::WorkingFrequencies,
            expected_revision: Some(REVISION),
            key: "FT8 40m 7074000".into(),
        })
    );
}

// A slow settings request must not delay Emergency halt or an independent gain change.
// Proves: TC-073-004
#[test]
fn an_emergency_halt_and_the_gain_go_out_at_once_while_a_change_of_a_setting_waits() {
    let mut page = open_radio_tab();
    hold_with(&mut page, "save_shack", &taken());
    page.choose(&setting("split"), "rig");
    page.click(&setting("remember_tune_level"));
    close_settings(&mut page);
    last_of(&mut page, 1, ORDER);
    page.click(&shack_at(&act("emergency_halt_request")));
    let halt = last_of(&mut page, 2, "an Emergency halt waits for no setting");
    assert_eq!(halt.name, "emergency_halt_request");
    page.choose(&a(&control("gain")), "40");
    assert_eq!(
        last_of(&mut page, 3, "the waterfall's Gain waits for no setting").station_act(),
        StationAct::SaveShack(SaveShack {
            expected_revision: None,
            changes: vec![SettingChange::DisplaySetting(DisplaySettingChange::GainDb(
                40
            ))],
        })
    );
    release_oldest(&mut page);
    assert_eq!(
        last_of(&mut page, 4, "the change that waited goes out").shack_act(),
        save(REVISION + 1, SettingChange::RememberTuneLevel(true))
    );
}

// A waiting edit must not overwrite an external log list changed elsewhere.
// Proves: TC-073-004
#[test]
fn a_waiting_list_of_external_logs_keeps_its_revision_when_it_was_changed_elsewhere() {
    let target = |port, enabled| UDPTarget {
        address: "127.0.0.1".into(),
        port,
        enabled,
        messages: vec![UDPMessage::QsoLogged],
        multicast_ttl: 1,
        multicast_interface: None,
    };
    let mut page = open_with(vec![
        ShackValue::TqslPath(None),
        ShackValue::UdpTargets(vec![target(2237, true)]),
    ]);
    open_tab(&mut page, "files");
    hold_with(&mut page, "save_shack", &taken());
    let conflict = refused(SettingsRefusal::RevisionConflict);
    hold_with(&mut page, "save_shack", &conflict);
    page.choose(&setting("tqsl_path"), "C:/TQSL/tqsl.exe");
    page.click(&setting("udp_targets[1].enabled"));
    close_settings(&mut page);
    let first = last_of(&mut page, 1, ORDER).shack_act();
    let path = SettingChange::TqslPath(Some("C:/TQSL/tqsl.exe".into()));
    assert_eq!(first, save(REVISION, path));
    page.shack(vec![
        ShackValue::UdpTargets(vec![target(2237, true), target(2333, true)]),
        ShackValue::Revision(REVISION + 5),
    ]);
    page.settle();
    last_of(&mut page, 1, ORDER);
    release_oldest(&mut page);
    assert_eq!(
        last_of(&mut page, 2, "the change of the list goes out").shack_act(),
        save(
            REVISION + 1,
            SettingChange::UdpTargets(vec![target(2237, false)])
        ),
        "the list carries the revision it was made from, raised by the page's own change alone, else \
         an external log added elsewhere is overwritten unseen"
    );
    release_oldest(&mut page);
    last_of(&mut page, 2, "the refused list is not given again");
}
