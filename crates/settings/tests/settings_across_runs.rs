//! Settings across runs, using the product's file storage and local answers at the ports.

mod common;

use std::fs;

use common::files::*;
use common::json::Json;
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
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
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
    assert_eq!(own_names(&saved), ["Mine"]);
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
    assert_not_kept(&bench.create_strategy(own_strategy("Mine")));
    assert_eq!(settings_files(&drive), files);
    let next = bench.next_start().values();
    assert!(!next.run_directory.missing);
    assert_eq!(next.callsign, "K1ABC");
}

// The operator must recover custom keys when a contest returns and be able to reset them in place. An
// order he chose, be it of every criterion, must be there after a restart, or Auto calls by another.
// Proves: TC-022-017
#[test]
fn a_contest_recovers_its_keys_and_reset_preserves_the_selection() {
    let folder = TestFolder::new();
    let mut bench = start_new(folder.path());
    let every_criterion = CRITERIA.map(|(_, criterion)| criterion).to_vec();
    let original = bench.values().operating_strategies[0].clone();
    let mut strategy = original.clone();
    strategy.operator_alert_sound = Some(OperatorAlertSound::Bell);
    strategy.ranking_keys.order = every_criterion.clone();
    assert_ne!(strategy, original);
    assert_taken(&bench.update_strategy(&original.name, strategy.clone()));

    let contest = bench.values().contests[0].clone();
    let id = &contest.id;
    let mut edited = contest.clone();
    edited.operator_alert_sound = Some(OperatorAlertSound::Chime);
    edited.ranking_keys.order = every_criterion;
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

// An update can leave the operator with more strategies of his own than can be added, and with his own
// one under a delivered name. All must live through restarts and changes; only one more is refused,
// and the delivered one comes back when he resets it.
// Proves: TC-022-017
#[test]
fn more_own_strategies_than_can_be_added_live_on_and_a_delivered_one_comes_back_by_a_reset() {
    const MAX: usize = strategy_limits::OPERATING_STRATEGIES_MAX;
    let folder = TestFolder::new();
    let mut bench = start_new(folder.path());
    for n in 1..=MAX {
        assert_taken(&bench.create_strategy(own_strategy(&format!("Mine {n}"))));
    }
    // As an earlier version left them: two more, and one that bears the name of a delivered one.
    let file = folder.join(OPERATING_STRATEGIES);
    let mut json = read_json(&file);
    let Json::Array(kept) = json.at(&["operating_strategies"]) else {
        panic!("an array")
    };
    assert_eq!(kept.len(), MAX, "inconclusive: a delivered one among them");
    let delivered = builtin_operating_strategies()[1].clone();
    for name in ["DXCC all", "Casual", &delivered.name.to_ascii_uppercase()] {
        let mut more = kept[0].clone();
        *more.at(&["name"]) = Json::text(name);
        kept.push(more);
    }
    fs::write(&file, json.write()).unwrap();

    let mut bench = bench.next_start();
    let v = bench.values();
    assert_eq!(v.unusable_saved, []);
    let mut own: Vec<String> = (1..=MAX).map(|n| format!("Mine {n}")).collect();
    own.extend(["DXCC all", "Casual"].map(String::from));
    assert_eq!(own_names(&v), own);
    assert_eq!(v.operating_strategies[1], own_strategy(&delivered.name));

    let full = refused(&bench.create_strategy(own_strategy("One more")));
    assert_eq!(full.reason, SettingsRefusal::CollectionFull);
    let mut louder = own_strategy("Casual");
    louder.operator_alert_sound = Some(OperatorAlertSound::Bell);
    assert_taken(&bench.update_strategy("Casual", louder.clone()));
    let revision = bench.values().strategies_revision;
    let reset = SettingsRequest::DeleteEntry(DeleteEntry {
        collection: SettingsCollection::OperatingStrategies,
        expected_revision: Some(revision),
        key: delivered.name.clone(),
    });
    assert_taken(&bench.ask(op(), reset));

    let next = bench.next_start().values();
    assert_eq!(next.unusable_saved, []);
    assert_eq!(own_names(&next), own);
    assert_eq!(next.operating_strategies.last(), Some(&louder));
    assert_eq!(next.operating_strategies[1], delivered);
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

/// Where the radio of these tests is attached.
fn place_of_the_radio() -> RadioPlace {
    RadioPlace {
        container: Some("{container of the radio}".into()),
        usb_parent: Some("USB\\VID_08BB&PID_2901\\radio".into()),
        model: Some("Icom IC-7300".into()),
    }
}

/// The same sound device as one of the radio's own.
fn of_the_radio(endpoint: ReadAudioEndpoint) -> ReadAudioEndpoint {
    let place = place_of_the_radio();
    ReadAudioEndpoint {
        container_id: place.container,
        usb_parent: place.usb_parent,
        ..endpoint
    }
}

/// The radio answers, and the settings read the sound devices; the read, still open.
#[track_caller]
fn radio_answers(bench: &mut Bench) -> ReadId {
    let before = bench.read_count();
    bench.radio_at(Some(place_of_the_radio()));
    assert_eq!(
        bench.read_count(),
        before + 1,
        "read when the radio answers"
    );
    bench.last_read()
}

fn names(input: &str, output: &str) -> Vec<SettingChange> {
    vec![
        SettingChange::InputAudioEndpoint(Some(input.into())),
        SettingChange::OutputAudioEndpoint(Some(output.into())),
    ]
}

#[track_caller]
fn assert_chosen(bench: &Bench, input: Option<&str>, output: Option<&str>, why: &str) {
    let v = bench.values();
    let chosen = (
        v.input_audio_endpoint.as_deref(),
        v.output_audio_endpoint.as_deref(),
    );
    assert_eq!(chosen, (input, output), "{why}");
}

// The program must not take away a sound device the operator uses, nor guess between two: he would
// hear or transmit on another one than he chose.
// Proves: TC-022-024
#[test]
fn a_present_choice_stays_and_one_that_is_gone_is_replaced_only_by_the_radios_single_device() {
    let folder = TestFolder::new();
    let mut bench = start_new(folder.path());
    assert_taken(&bench.save(names("other-in", "gone-out")));
    let revision = bench.values().revision;
    let inputs = || {
        vec![
            input("other-in", "Another receiver"),
            of_the_radio(input("radio-in", "USB Audio CODEC")),
        ]
    };
    let with_outputs = |outputs: Vec<ReadAudioEndpoint>| [inputs(), outputs].concat();

    let read = radio_answers(&mut bench);
    let two = vec![
        of_the_radio(output("radio-out-1", "USB Audio CODEC")),
        of_the_radio(output("radio-out-2", "USB Audio CODEC")),
    ];
    bench.reading(read, with_outputs(two), false);
    let left = "two of the radio: the operator chooses";
    assert_chosen(&bench, Some("other-in"), Some("gone-out"), left);

    let read = bench.reads_again();
    let none = vec![output("speaker", "Speaker")];
    bench.reading(read, with_outputs(none), false);
    let left = "none of the radio: the operator chooses";
    assert_chosen(&bench, Some("other-in"), Some("gone-out"), left);
    let listed = bench.values().audio_endpoints;
    let gone = listed.iter().find(|e| e.id == "gone-out");
    assert!(
        gone.is_some_and(|e| !e.present),
        "the page says that the chosen output is not there: {listed:?}"
    );

    let read = bench.reads_again();
    let one = vec![of_the_radio(output("radio-out-1", "USB Audio CODEC"))];
    bench.reading(read, with_outputs(one), false);
    let taken = "the output is the radio's one, and the operator's present input stays";
    assert_chosen(&bench, Some("other-in"), Some("radio-out-1"), taken);
    assert_eq!(bench.values().revision, revision);
    assert_chosen(
        &bench.next_start(),
        Some("other-in"),
        Some("radio-out-1"),
        "the same after a restart",
    );
}

// Another sound device in the middle of a transmission would send the rest of it elsewhere, with the
// radio keyed.
// Proves: TC-022-024
#[test]
fn no_sound_device_changes_on_the_air_or_in_a_tune_and_it_does_afterwards() {
    type Sets = fn(&mut ShackState, bool);
    let on_air: Sets = |s, on| s.on_air_at_stations = vec![on];
    let tune: Sets = |s, on| s.tune_on_at_stations = vec![on];
    for (what, attribute, sets) in [
        ("on the air", ShackAttribute::OnAirAtStations, on_air),
        ("in a Tune", ShackAttribute::TuneOnAtStations, tune),
    ] {
        let folder = TestFolder::new();
        let mut bench = start_new(folder.path());
        assert_taken(&bench.save(names("old-in", "old-out")));
        let there = || {
            vec![
                of_the_radio(input("radio-in", "USB Audio CODEC")),
                of_the_radio(output("radio-out", "USB Audio CODEC")),
            ]
        };
        let looks_again = |bench: &mut Bench| {
            let before = bench.read_count();
            bench.wait_elapses();
            if bench.read_count() > before {
                bench.reading(bench.last_read(), there(), false);
            }
        };

        let read = radio_answers(&mut bench);
        bench.shack(attribute, |s| sets(s, true));
        bench.reading(read, there(), false);
        assert_chosen(&bench, Some("old-in"), Some("old-out"), what);
        looks_again(&mut bench);
        assert_chosen(&bench, Some("old-in"), Some("old-out"), what);

        bench.shack(attribute, |s| sets(s, false));
        looks_again(&mut bench);
        let after = format!("taken once the OwnStation is no longer {what}");
        assert_chosen(&bench, Some("radio-in"), Some("radio-out"), &after);
    }
}

// Windows can bring the sound of a radio seconds after its serial port, and the operator may be saving
// a setting just then: the OwnStation must hear by itself, and his edit must not be refused or
// lost.
// Proves: TC-022-024
#[test]
fn devices_that_come_late_are_taken_and_edits_made_at_the_same_moment_are_kept() {
    let folder = TestFolder::new();
    let mut bench = start_new(folder.path());
    let revision = bench.values().revision;
    let read = radio_answers(&mut bench);
    bench.reading(read, vec![], false);
    assert_chosen(&bench, None, None, "no sound device is there yet");

    // The edit comes while the program's own choice is being kept.
    let read = bench.reads_again();
    let radio_in = of_the_radio(input("radio-in", "USB Audio CODEC"));
    bench
        .settings
        .audio_endpoints_reading(AudioEndpointsReading {
            read,
            endpoints: vec![radio_in.clone()],
            failed: false,
        });
    assert!(bench.settings.saving(), "the choice is being kept");
    let edit = save(Some(revision), vec![callsign("K1ABC")]);
    let before = bench.answer_count();
    bench.send(op(), edit.clone());
    bench.finish_keepings();
    assert_taken(&bench.answer_since(before, op(), &edit));
    assert_chosen(&bench, Some("radio-in"), None, "the input has come");
    assert_eq!(bench.values().callsign, "K1ABC");
    assert_eq!(bench.values().revision, revision + 1, "the edit alone");

    // The edit comes just before the reading from which the program chooses.
    let read = bench.reads_again();
    let edit = save(Some(revision + 1), vec![callsign("K2ABC")]);
    let before = bench.answer_count();
    bench.send(op(), edit.clone());
    let radio_out = of_the_radio(output("radio-out", "USB Audio CODEC"));
    bench.reading(read, vec![radio_in, radio_out], false);
    assert_taken(&bench.answer_since(before, op(), &edit));

    let restarted = bench.next_start();
    assert_chosen(
        &restarted,
        Some("radio-in"),
        Some("radio-out"),
        "both devices, also after a restart",
    );
    assert_eq!(restarted.values().callsign, "K2ABC");
    assert_eq!(restarted.values().revision, revision + 2, "the edits alone");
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
