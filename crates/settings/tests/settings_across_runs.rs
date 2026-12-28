//! Settings across runs, using the product's file storage and local answers at the ports.

mod common;

use std::fs;

use common::files::*;
use common::*;
use wsjt_rust_settings::*;

// A file that appears while the operator decides must survive both creation and later repair.
// Proves: TC-022-023
#[test]
fn a_file_found_after_the_question_survives_repair() {
    let folder = TestFolder::new();
    let data = folder.path();
    let mut bench = start(data);
    assert_eq!(bench.values().settings_question, SettingsQuestion::Open);
    let edit = bench.save(vec![callsign("K1ABC")]);
    assert_eq!(failed(&edit).reason, SettingsFailure::SettingsNotCreated);
    assert!(settings_files(data).is_empty());

    let original = br#"{"form_number":6,"callsign":"K1ABC","revision":1}"#;
    let file = data.join(SHACK_SETTINGS);
    fs::write(&file, original).unwrap();
    let create = create_settings(&mut bench);
    assert_eq!(failed(&create).reason, SettingsFailure::SettingsFound);
    assert_eq!(bench.values().settings_question, SettingsQuestion::Open);
    assert_eq!(fs::read(&file).unwrap(), original);

    let mut bench = bench.next_start();
    assert_eq!(bench.values().unusable_saved, [SavedPart::ShackSettings]);
    assert!(bench.values().callsign.is_empty());
    assert_eq!(bench.values().settings_question, SettingsQuestion::None);
    assert_taken(&bench.create_wanted("W1AW"));
    assert_eq!(fs::read(&file).unwrap(), original);

    let held = hold_against_renaming(&file);
    assert_not_kept(&bench.save(vec![callsign("K2ABC")]));
    assert_eq!(fs::read(&file).unwrap(), original);
    drop(held);
    assert_taken(&bench.save(vec![callsign("K2ABC")]));
    assert_eq!(
        fs::read(data.join("shack_settings.aside-1.json")).unwrap(),
        original
    );
    let saved = bench.next_start().values();
    assert!(saved.unusable_saved.is_empty());
    assert_eq!(saved.callsign, "K2ABC");
    assert_eq!(saved.wanted_list[0].pattern, "W1AW");
}

// A returning drive must keep its settings until the next start can read them.
// Proves: TC-022-016
#[test]
fn a_returning_directory_is_left_alone_until_restart() {
    let folder = TestFolder::new();
    let data = folder.join("data");
    let drive = folder.join("drive");
    fs::create_dir(&data).unwrap();
    fs::write(data.join(SMALL_FILE), small_file_text(&drive)).unwrap();
    let mut bench = start(&data);
    assert!(bench.values().run_directory.missing);
    assert_eq!(
        bench.values().unusable_saved,
        [SavedPart::SettingsDirectory]
    );
    assert_not_kept(&create_settings(&mut bench));

    let mut returning = start_new(&drive);
    assert_taken(&returning.save(vec![callsign("K1ABC")]));
    drop(returning);
    let files = settings_files(&drive);
    assert_not_kept(&bench.save(vec![callsign("K2ABC")]));
    assert_taken(&bench.save(vec![to_directory(&drive)]));
    assert!(bench.values().run_directory.missing);
    assert_not_kept(&bench.create_wanted("W1AW"));
    assert_eq!(settings_files(&drive), files);
    let next = bench.next_start().values();
    assert!(!next.run_directory.missing);
    assert_eq!(next.callsign, "K1ABC");
}

// The operator must recover custom keys when a contest returns and be able to reset them in place.
// Proves: TC-022-017
#[test]
fn a_contest_recovers_its_keys_and_reset_preserves_the_selection() {
    let folder = TestFolder::new();
    let mut bench = start_new(folder.path());
    let original = bench.values().operating_strategies[0].clone();
    let mut strategy = original.clone();
    strategy.operator_alert_sound = Some(OperatorAlertSound::Bell);
    assert_ne!(strategy, original);
    assert_taken(&bench.update_strategy(&original.name, strategy.clone()));

    let contest = bench.values().contests[0].clone();
    let id = &contest.id;
    let mut edited = contest.clone();
    edited.operator_alert_sound = Some(OperatorAlertSound::Chime);
    assert_ne!(edited, contest);
    let mut change = update(
        SettingsCollection::ContestKeys,
        Some(bench.values().revision),
        id,
    );
    change.contest_keys = Some(ContestKeys {
        ranking_keys: edited.ranking_keys.clone(),
        auto_keys: edited.auto_keys,
        operator_alert_sound: edited.operator_alert_sound,
        highlights: edited.highlights.clone(),
    });
    assert_taken(&bench.ask(op(), SettingsRequest::UpdateEntry(Box::new(change))));
    assert_eq!(bench.values().contests[0], edited);
    let other = own_contest("club", "Club");
    assert_taken(&bench.replace_contests(vec![other.clone()]));
    let mut bench = bench.next_start();
    assert_eq!(bench.values().contests, [other]);
    assert_eq!(bench.values().operating_strategies[0], strategy);
    assert_taken(&bench.use_shipped());
    assert_eq!(bench.values().contests[0], edited);
    assert_taken(&bench.select_contest(Some(id)));
    let at = bench.values().contest_selected_at.unwrap();
    let mut bench = bench.next_start();
    assert_eq!(bench.values().selected_contest, Some(edited));
    *bench.clock.borrow_mut() += 60_000;
    assert_taken(&bench.select_contest(Some(id)));
    assert_eq!(bench.values().contest_selected_at.as_ref(), Some(&at));
    assert_eq!(
        refused(&bench.use_shipped()).reason,
        SettingsRefusal::ContestInForce
    );

    let reset = |collection, revision, key: &str| {
        SettingsRequest::DeleteEntry(DeleteEntry {
            collection,
            expected_revision: Some(revision),
            key: key.into(),
        })
    };
    let v = bench.values();
    assert_taken(&bench.ask(op(), reset(SettingsCollection::ContestKeys, v.revision, id)));
    assert_eq!(bench.values().selected_contest.as_ref(), Some(&contest));
    assert_taken(&bench.ask(
        op(),
        reset(
            SettingsCollection::OperatingStrategies,
            v.strategies_revision,
            &original.name,
        ),
    ));
    let next = bench.next_start().values();
    assert_eq!(next.operating_strategies[0], original);
    assert_eq!(next.selected_contest, Some(contest));
    assert_eq!(next.contest_selected_at, Some(at));
}

// A bad update must leave ranking with the last usable countries and ranks after a restart.
// Proves: TC-022-018
#[test]
fn invalid_updates_preserve_both_lists() {
    let folder = TestFolder::new();
    let mut bench = start_new(folder.path());
    assert_taken(&bench.fetch_country_file(Some(200), Some(CTY_TEXT.as_bytes())));
    let ranks = br#"{"2":"518","1":246}"#;
    assert_taken(&bench.fetch_most_wanted(Some(200), Some(ranks)));
    let before = bench.values();
    assert_eq!(
        before.country_file_status.version.as_deref(),
        Some(CTY_VERSION)
    );
    assert_eq!(
        before.most_wanted_list_in_use.as_ref().unwrap().rows[0].adif_number,
        246
    );
    let files = settings_files(folder.path());

    let bad = bench.fetch_country_file(Some(200), Some(b"incomplete"));
    assert_eq!(failed(&bad).reason, SettingsFailure::InvalidCountryFile);
    let duplicate = br#"{"1":246,"2":"246"}"#;
    let bad = bench.fetch_most_wanted(Some(200), Some(duplicate));
    assert_eq!(failed(&bad).reason, SettingsFailure::DownloadFailed);
    assert_eq!(failed(&bad).detail.as_deref(), Some(NOT_A_LIST));
    assert_eq!(bench.values(), before);
    assert_eq!(settings_files(folder.path()), files);
    assert_eq!(bench.next_start().values(), before);
}

// A failed scan must not let another microphone with the same name take the saved input's place.
// Proves: TC-022-019
#[test]
fn an_absent_input_keeps_its_own_name_after_a_failed_read() {
    let folder = TestFolder::new();
    let mut bench = start_new(folder.path());
    name_input_seen_as(&mut bench, "Radio");
    let revision = bench.values().revision;
    let request = SettingsRequest::ListAudioEndpoints(ListAudioEndpoints);
    let before = bench.answer_count();
    bench.send(op(), request.clone());
    let read = bench.last_read();
    bench.reading(read, vec![], true);
    assert_taken(&bench.answer_since(before, op(), &request));
    assert_eq!(
        bench.values().audio_endpoint_failure,
        Some(AudioEndpointFailure::AudioUnavailable)
    );
    assert!(bench.values().audio_endpoints.is_empty());
    bench.reading(read, vec![input("in-1", "Wrong")], false);
    assert!(bench.values().audio_endpoints.is_empty());

    let mut bench = bench.next_start();
    assert_taken(&bench.list(vec![input("in-2", "Radio")]));
    let v = bench.values();
    assert_eq!(v.revision, revision);
    assert_eq!(v.input_audio_endpoint.as_deref(), Some("in-1"));
    assert_eq!(v.audio_endpoints.len(), 2);
    let absent = v.audio_endpoints.iter().find(|e| !e.present).unwrap();
    assert_eq!(absent.id, "in-1");
    assert_eq!(absent.name.as_deref(), Some("Radio"));
    assert_taken(&bench.list(vec![input("in-1", "New name")]));
    let next = bench.next_start().values();
    assert_eq!(next.audio_endpoints[0].name.as_deref(), Some("New name"));
}

// Working one call must leave the operator waiting for other calls that match the pattern.
// Proves: TC-022-020
#[test]
fn working_a_call_keeps_the_wildcard_and_rejects_a_stale_edit() {
    let folder = TestFolder::new();
    let mut bench = start_new(folder.path());
    assert_taken(&bench.create_wanted("K1*"));
    assert_taken(&bench.create_wanted("K1ABC"));
    let v = bench.values();
    let ranking = SettingsConnection::RankingSettings(StationLetter::A);
    let worked = |pattern: &str| {
        SettingsRequest::WantedWorked(WantedWorked {
            pattern: pattern.into(),
        })
    };
    assert_eq!(
        refusal(&bench.ask(ranking, worked("K1*"))),
        invalid("pattern")
    );
    assert_eq!(bench.values(), v);
    assert_taken(&bench.ask(ranking, worked("K1ABC")));
    let stale = create_wanted(Some(v.wanted_list_revision), "W1AW");
    assert_eq!(
        refused(&bench.ask(op(), stale)).reason,
        SettingsRefusal::RevisionConflict
    );
    let next = bench.next_start().values();
    assert_eq!(next.revision, v.revision);
    assert_eq!(next.wanted_list_revision, v.wanted_list_revision + 1);
    assert_eq!(next.wanted_list, v.wanted_list[..1]);
}

// A note for one contact must not follow the operator into another run after Retain is cleared.
// Proves: TC-022-021
#[test]
fn clearing_retain_drops_the_comment_only_at_restart() {
    let folder = TestFolder::new();
    let mut bench = start_new(folder.path());
    let note = Some("Club portable".to_owned());
    assert_taken(&bench.save(vec![
        callsign("K1ABC"),
        SettingChange::QsoComment(note.clone()),
        SettingChange::RetainQsoComment(true),
    ]));
    let mut bench = bench.next_start();
    assert_eq!(bench.values().qso_comment, note);
    assert_taken(&bench.save(vec![SettingChange::RetainQsoComment(false)]));
    assert_eq!(bench.values().qso_comment, note);
    let next = bench.next_start().values();
    assert_eq!(next.callsign, "K1ABC");
    assert_eq!(next.qso_comment, None);
    assert!(!next.retain_qso_comment);
}

// A damaged contest file must not leave the shack working a missing contest or erase its rules.
// Proves: TC-022-022
#[test]
fn a_damaged_contest_file_ends_the_selection_even_if_the_end_cannot_be_saved() {
    let folder = TestFolder::new();
    let data = folder.path();
    let mut bench = start_new(data);
    assert_taken(&bench.replace_contests(vec![own_contest("club", "Club")]));
    assert_taken(&bench.select_contest(Some("club")));
    assert!(bench.values().contest_selected_at.is_some());
    let broken = br#"{"form_number":6,"contests":["#;
    fs::write(data.join(CONTEST_FILE), broken).unwrap();
    let original = fs::read(data.join(SHACK_SETTINGS)).unwrap();
    let held = hold_against_renaming(&data.join(SHACK_SETTINGS));
    let bench = bench.next_start();
    let v = bench.values();
    assert_eq!(v.unusable_saved, [SavedPart::ContestFile]);
    assert_eq!(v.contests, contest_table());
    assert_eq!(v.selected_contest, None);
    assert_eq!(v.contest_selected_at, None);
    assert_eq!(v.selection_end, Some(SelectionEnd::ContestLeftOut));
    assert_eq!(fs::read(data.join(SHACK_SETTINGS)).unwrap(), original);
    drop(held);

    let mut bench = bench.next_start();
    assert_eq!(
        bench.values().selection_end,
        Some(SelectionEnd::ContestLeftOut)
    );
    assert_eq!(fs::read(data.join(CONTEST_FILE)).unwrap(), broken);
    assert_taken(&bench.use_shipped());
    assert_eq!(
        fs::read(data.join("contest_file.aside-1.json")).unwrap(),
        broken
    );
    let next = bench.next_start().values();
    assert_eq!(next.selection_end, None);
    assert_eq!(next.selected_contest, None);
    assert!(next.unusable_saved.is_empty());
}
