use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::audio::RadioPlace;
use crate::country::AnswerBody;
use crate::neighbours::HamlibRig;
use crate::port::{
    CreateSettings, SaveShack, SelectContest, SelectionEnd, SettingChange, UpdateCountryFile,
    UpdateMostWanted,
};
use crate::strategy::OperatingStrategy;
use crate::values::{SavedPart, StationLetter};

/// What the part sent through its seams, and what the fakes give it.
#[derive(Default)]
struct World {
    answers: Vec<(SettingsConnection, SettingsAnswer)>,
    reads: Vec<ReadAudioEndpoints>,
    most_wanted: Vec<MostWantedQuery>,
    country: Vec<CountryFileQuery>,
    keeps: Vec<(KeepingId, KeepStep)>,
    timers: Vec<(TimerId, i64)>,
    kept: Vec<(KeptPartKind, KeptRead)>,
    radio_place: Option<RadioPlace>,
    /// Absent: NamedDirectory::NoneNamed.
    named: Option<NamedDirectory>,
    /// The directories that hold no settings (None: the dataDirectory); every other holds some.
    without_settings: Vec<Option<&'static str>>,
}

#[derive(Clone)]
struct Fake(Rc<RefCell<World>>);

impl SettingsPortSeam for Fake {
    fn answer(&mut self, connection: SettingsConnection, answer: SettingsAnswer) {
        self.0.borrow_mut().answers.push((connection, answer));
    }
}
impl ShackSeam for Fake {
    fn auto_on_at_stations(&self) -> Vec<bool> {
        Vec::new()
    }
    fn qso_active_at_stations(&self) -> Vec<bool> {
        Vec::new()
    }
    fn slices_offered(&self) -> i64 {
        1
    }
    fn hamlib_rigs(&self) -> Vec<HamlibRig> {
        Vec::new()
    }
    fn radio_place(&self) -> Option<RadioPlace> {
        self.0.borrow().radio_place.clone()
    }
    fn on_air_at_stations(&self) -> Vec<bool> {
        Vec::new()
    }
    fn tune_on_at_stations(&self) -> Vec<bool> {
        Vec::new()
    }
    fn selected_strategies(&self) -> Vec<OperatingStrategy> {
        Vec::new()
    }
}
impl ShackTimeSeam for Fake {
    fn current_time_ms(&self) -> i64 {
        1_798_761_600_000
    }
}
impl PcAudioSeam for Fake {
    fn read_audio_endpoints(&mut self, read: ReadAudioEndpoints) {
        self.0.borrow_mut().reads.push(read);
    }
}
impl MostWantedListSeam for Fake {
    fn most_wanted_query(&mut self, query: MostWantedQuery) {
        self.0.borrow_mut().most_wanted.push(query);
    }
}
impl CountryFileSeam for Fake {
    fn country_file_query(&mut self, query: CountryFileQuery) {
        self.0.borrow_mut().country.push(query);
    }
}
impl StorageSeam for Fake {
    fn named_directory(&self) -> NamedDirectory {
        let named = self.0.borrow().named.clone();
        named.unwrap_or(NamedDirectory::NoneNamed)
    }
    fn holds_settings(&self, directory: Option<&str>) -> bool {
        !self.0.borrow().without_settings.contains(&directory)
    }
    fn absolute_path(&self, directory: Option<&str>) -> String {
        directory.unwrap_or("D:/data").to_owned()
    }
    fn read(&self, _directory: Option<&str>, part: KeptPartKind) -> KeptRead {
        let world = self.0.borrow();
        world
            .kept
            .iter()
            .find(|(k, _)| *k == part)
            .map_or(KeptRead::Absent, |(_, r)| r.clone())
    }
    fn keep(&mut self, keeping: KeepingId, step: KeepStep) {
        self.0.borrow_mut().keeps.push((keeping, step));
    }
}
impl TimerSeam for Fake {
    fn start_timer(&mut self, timer: TimerId, after_seconds: i64) {
        self.0.borrow_mut().timers.push((timer, after_seconds));
    }
}
impl RandomSeam for Fake {
    fn random_u32(&mut self) -> u32 {
        0xFABCDEF1
    }
}

fn start(world: World) -> (ShackSettings, Rc<RefCell<World>>) {
    let world = Rc::new(RefCell::new(world));
    let fake = Fake(world.clone());
    let seams = SettingsSeams {
        settings_port: Box::new(fake.clone()),
        shack: Box::new(fake.clone()),
        shack_time: Box::new(fake.clone()),
        pc_audio: Box::new(fake.clone()),
        most_wanted_list: Box::new(fake.clone()),
        country_file: Box::new(fake.clone()),
        storage: Box::new(fake.clone()),
        timer: Box::new(fake.clone()),
        random: Box::new(fake),
    };
    (ShackSettings::new(seams), world)
}

fn read_endpoints(
    settings: &mut ShackSettings,
    world: &Rc<RefCell<World>>,
    endpoints: Vec<ReadAudioEndpoint>,
) {
    let read = world.borrow().reads.last().unwrap().read;
    settings.audio_endpoints_reading(AudioEndpointsReading {
        read,
        endpoints,
        failed: false,
    });
}

fn save(changes: Vec<SettingChange>) -> SettingsRequest {
    SettingsRequest::SaveShack(SaveShack {
        expected_revision: Some(0),
        changes,
    })
}

const UI: SettingsConnection = SettingsConnection::ShackSettingsUI;

fn last_keeping(world: &Rc<RefCell<World>>) -> KeepingId {
    world.borrow().keeps.last().unwrap().0
}

#[test]
fn the_first_start_draws_a_shack_id_and_reads_the_audio_endpoints_first() {
    let (mut settings, world) = start(World::default());
    assert_eq!(settings.values().shack_id, "abcdef1");
    assert_eq!(world.borrow().reads.len(), 1);
    assert_eq!(world.borrow().timers, [(TimerId(2), 5)]);
    settings.request(UI, save(vec![SettingChange::HoldTx(true)]));
    assert!(world.borrow().keeps.is_empty());
    assert!(settings.saving());
    read_endpoints(&mut settings, &world, Vec::new());
    assert_eq!(world.borrow().keeps.len(), 1);
}

#[test]
fn a_change_is_answered_once_it_is_kept_and_fails_when_it_cannot_be() {
    let (mut settings, world) = start(World::default());
    read_endpoints(&mut settings, &world, Vec::new());
    settings.request(UI, save(vec![SettingChange::HoldTx(true)]));
    settings.request(UI, save(vec![SettingChange::CallFirst(false)]));
    assert!(!settings.values().hold_tx);
    assert!(settings.saving());
    assert_eq!(world.borrow().keeps.len(), 1);
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    assert!(settings.values().hold_tx);
    assert_eq!(settings.values().revision, 1);
    assert!(matches!(
        world.borrow().answers[0].1,
        SettingsAnswer::Taken(_)
    ));
    assert!(matches!(
        world.borrow().answers[1].1,
        SettingsAnswer::Refused(_)
    ));
    settings.request(
        UI,
        SettingsRequest::SaveShack(SaveShack {
            expected_revision: Some(1),
            changes: vec![SettingChange::CallFirst(false)],
        }),
    );
    settings.kept(last_keeping(&world), KeepOutcome::Failed);
    assert!(settings.values().call_first);
    assert_eq!(settings.values().revision, 1);
    let answers = &world.borrow().answers;
    assert!(
        matches!(&answers[2].1, SettingsAnswer::Failed(f) if f.reason == SettingsFailure::StorageUnavailable && f.detail.is_none())
    );
    assert!(!settings.saving());
}

#[test]
fn while_the_settings_ask_the_requests_that_wait_are_taken_by_what_the_first_became() {
    let create = || SettingsRequest::CreateSettings(CreateSettings);
    let other = || {
        let directory = Some("D:/other".to_owned());
        save(vec![SettingChange::SettingsDirectory(directory)])
    };
    let failed = |answer: &SettingsAnswer, reason| matches!(answer, SettingsAnswer::Failed(f) if f.reason == reason);
    let asking = || {
        let (mut settings, world) = start(World {
            without_settings: vec![None],
            ..World::default()
        });
        read_endpoints(&mut settings, &world, Vec::new());
        let values = settings.values();
        assert_eq!(values.settings_question, SettingsQuestion::Open);
        assert_eq!(values.question_directory.as_deref(), Some("D:/data"));
        (settings, world)
    };

    // The creation fails, so the next one tries again; the third finds the settings there.
    let (mut settings, world) = asking();
    for _ in 0..3 {
        settings.request(UI, create());
    }
    settings.kept(last_keeping(&world), KeepOutcome::Failed);
    assert_eq!(settings.values().settings_question, SettingsQuestion::Open);
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    assert_eq!(settings.values().question_directory, None);
    assert_eq!(settings.values().revision, 1);
    assert_eq!(world.borrow().keeps.len(), 2);
    let answers = world.borrow().answers.clone();
    assert!(failed(&answers[0].1, SettingsFailure::StorageUnavailable));
    let taken = |(_, answer): &(_, SettingsAnswer)| matches!(answer, SettingsAnswer::Taken(_));
    assert!(answers[1..].iter().all(taken) && answers.len() == 3);

    // Another directory is named first, so the creation that waited writes nothing.
    let (mut settings, world) = asking();
    settings.request(UI, other());
    settings.request(UI, create());
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    let values = settings.values();
    assert_eq!(
        values.settings_question,
        SettingsQuestion::OtherDirectoryNamed
    );
    assert_eq!(values.question_directory.as_deref(), Some("D:/other"));
    assert!(matches!(
        &world.borrow().keeps[..],
        [(_, KeepStep::DirectoryName { .. })]
    ));
    let last = world.borrow().answers.last().unwrap().1.clone();
    assert!(failed(&last, SettingsFailure::SettingsNotCreated));
    assert!(!settings.saving());
}

#[test]
fn an_unusable_part_is_kept_aside_once_at_its_next_change() {
    let world = World {
        kept: vec![(KeptPartKind::ShackSettings, KeptRead::Unreadable)],
        ..World::default()
    };
    let (mut settings, world) = start(world);
    read_endpoints(&mut settings, &world, Vec::new());
    assert_eq!(settings.values().unusable_saved, [SavedPart::ShackSettings]);
    settings.request(UI, save(vec![SettingChange::HoldTx(true)]));
    let step = world.borrow().keeps.last().unwrap().1.clone();
    assert!(
        matches!(&step, KeepStep::Parts { set_aside, .. } if set_aside == &[KeptPartKind::ShackSettings])
    );
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    settings.request(
        UI,
        SettingsRequest::SaveShack(SaveShack {
            expected_revision: Some(1),
            changes: vec![SettingChange::HoldTx(false)],
        }),
    );
    let step = world.borrow().keeps.last().unwrap().1.clone();
    assert!(matches!(&step, KeepStep::Parts { set_aside, .. } if set_aside.is_empty()));
    assert_eq!(settings.values().unusable_saved, [SavedPart::ShackSettings]);
}

#[test]
fn a_directory_that_cannot_be_used_is_named_and_only_one_not_readable_holds_nothing() {
    let named = |readable| NamedDirectory::Named {
        directory: "D:/shack".into(),
        readable,
    };
    for (names, directory, unusable, taken) in [
        (NamedDirectory::NoneNamed, None, false, true),
        (NamedDirectory::Unusable, None, true, true),
        (named(true), Some("D:/shack"), false, true),
        (named(false), Some("D:/shack"), true, false),
    ] {
        let list = KeptPart::WantedList {
            wanted_list: Vec::new(),
            wanted_list_revision: 3,
        };
        let (settings, _) = start(World {
            named: Some(names.clone()),
            kept: vec![(KeptPartKind::WantedList, KeptRead::Read(list))],
            ..World::default()
        });
        let values = settings.values();
        assert_eq!(values.settings_directory.as_deref(), directory, "{names:?}");
        let expected: &[SavedPart] = if unusable {
            &[SavedPart::SettingsDirectory]
        } else {
            &[]
        };
        assert_eq!(values.unusable_saved, expected, "{names:?}");
        assert_eq!(values.wanted_list_revision == 3, taken, "{names:?}");
    }
}

#[test]
fn with_the_directory_missing_only_a_change_of_the_directory_alone_is_kept() {
    let (mut settings, world) = start(World {
        named: Some(NamedDirectory::Named {
            directory: "D:/shack".into(),
            readable: false,
        }),
        without_settings: vec![Some("D:/other")],
        ..World::default()
    });
    let mic = ReadAudioEndpoint {
        id: "mic".into(),
        friendly_name: "Mic".into(),
        direction: AudioDirection::Input,
        container_id: None,
        usb_parent: None,
    };
    read_endpoints(&mut settings, &world, vec![mic]);
    let to_other = || SettingChange::SettingsDirectory(Some("D:/other".into()));
    for request in [
        save(vec![SettingChange::HoldTx(false)]),
        save(vec![to_other(), SettingChange::HoldTx(true)]),
        SettingsRequest::UseShippedContests(crate::port::UseShippedContests),
    ] {
        settings.request(UI, request);
        assert!(matches!(&world.borrow().answers.last().unwrap().1,
            SettingsAnswer::Failed(f) if f.reason == SettingsFailure::StorageUnavailable));
    }
    for contest_id in [None, Some("ww_digi".into())] {
        settings.request(STATION_UI, select(contest_id));
        assert!(matches!(&world.borrow().answers.last().unwrap().1,
            SettingsAnswer::Failed(f) if f.reason == SettingsFailure::StorageUnavailable));
    }
    assert!(world.borrow().keeps.is_empty());
    assert!(!settings.saving());
    settings.request(UI, save(vec![to_other()]));
    let step = world.borrow().keeps[0].1.clone();
    assert!(
        matches!(&step, KeepStep::SettingsDirectory { current_directory, parts, set_aside, current_parts, .. }
        if current_directory.as_deref() == Some("D:/shack")
            && !parts.is_empty()
            && set_aside.is_empty()
            && current_parts.is_empty())
    );
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    assert_eq!(settings.values().revision, 1);
}

#[test]
fn a_directory_change_with_another_value_is_kept_whole_in_one_step_or_not_at_all() {
    let (mut settings, world) = start(World {
        without_settings: vec![Some("D:/shack")],
        ..World::default()
    });
    read_endpoints(&mut settings, &world, Vec::new());
    let changes = vec![
        SettingChange::Callsign("HB9BLA".into()),
        SettingChange::SettingsDirectory(Some("D:/shack".into())),
    ];
    settings.request(UI, save(changes.clone()));
    assert_eq!(world.borrow().keeps.len(), 1);
    let step = world.borrow().keeps[0].1.clone();
    let KeepStep::SettingsDirectory {
        directory,
        parts,
        current_directory,
        set_aside,
        current_parts,
    } = step
    else {
        panic!("one step over both places: {step:?}");
    };
    assert_eq!(directory.as_deref(), Some("D:/shack"));
    assert_eq!(current_directory, None);
    assert!(set_aside.is_empty());
    let callsign_of = |part: &KeptPart| match part {
        KeptPart::ShackSettings(k) => Some(k.callsign.clone()),
        _ => None,
    };
    let current: Vec<_> = current_parts.iter().filter_map(callsign_of).collect();
    assert_eq!(current, ["HB9BLA"]);
    let written: Vec<_> = parts.iter().filter_map(callsign_of).collect();
    assert_eq!(written, ["HB9BLA"]);
    assert!(!parts.iter().any(|p| matches!(p, KeptPart::ContestFile(_))));

    settings.kept(last_keeping(&world), KeepOutcome::Failed);
    assert_eq!(settings.values().callsign, "");
    assert_eq!(settings.values().settings_directory, None);
    assert_eq!(settings.values().revision, 0);
    assert!(matches!(&world.borrow().answers[0].1,
        SettingsAnswer::Failed(f) if f.reason == SettingsFailure::StorageUnavailable));

    settings.request(UI, save(changes));
    assert_eq!(world.borrow().keeps.len(), 2);
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    assert_eq!(settings.values().callsign, "HB9BLA");
    assert_eq!(
        settings.values().settings_directory.as_deref(),
        Some("D:/shack")
    );
    assert!(matches!(
        &world.borrow().answers[1].1,
        SettingsAnswer::Taken(_)
    ));
}

#[test]
fn a_directory_step_sets_unusable_parts_aside_and_writes_nothing_where_settings_stand() {
    let world = World {
        kept: vec![(KeptPartKind::ShackSettings, KeptRead::Unreadable)],
        ..World::default()
    };
    let (mut settings, world) = start(world);
    read_endpoints(&mut settings, &world, Vec::new());
    settings.request(
        UI,
        save(vec![
            SettingChange::HoldTx(true),
            SettingChange::SettingsDirectory(Some("D:/theirs".into())),
        ]),
    );
    let step = world.borrow().keeps.last().unwrap().1.clone();
    assert!(
        matches!(&step, KeepStep::SettingsDirectory { parts, set_aside, current_parts, .. }
        if parts.is_empty()
            && set_aside == &[KeptPartKind::ShackSettings]
            && matches!(current_parts.as_slice(), [KeptPart::ShackSettings(k)] if k.hold_tx))
    );
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    assert!(settings.values().hold_tx);
}

#[test]
fn the_shipped_contests_take_the_operators_file_away_or_aside() {
    use crate::contest::contest_table;
    use crate::port::UseShippedContests;
    let use_shipped = SettingsRequest::UseShippedContests(UseShippedContests);
    let his = vec![contest_table().remove(1)];
    for (read, aside, away) in [
        (
            KeptRead::Unreadable,
            vec![KeptPartKind::ContestFile],
            vec![],
        ),
        (
            KeptRead::Read(KeptPart::ContestFile(his)),
            vec![],
            vec![KeptPartKind::ContestFile],
        ),
    ] {
        let (mut settings, world) = start(World {
            kept: vec![(KeptPartKind::ContestFile, read)],
            ..World::default()
        });
        read_endpoints(&mut settings, &world, Vec::new());
        let before = settings.values().contests.clone();
        settings.request(UI, use_shipped.clone());
        let step = KeepStep::Parts {
            directory: None,
            set_aside: aside,
            removed: away,
            parts: Vec::new(),
        };
        assert_eq!(world.borrow().keeps.last().unwrap().1, step);
        settings.kept(last_keeping(&world), KeepOutcome::Failed);
        assert_eq!(settings.values().contests, before);
        settings.request(UI, use_shipped.clone());
        assert_eq!(world.borrow().keeps.last().unwrap().1, step);
        settings.kept(last_keeping(&world), KeepOutcome::Kept);
        assert_eq!(settings.values().contests, contest_table());
        settings.request(UI, use_shipped.clone());
        assert_eq!(
            world.borrow().keeps.len(),
            2,
            "nothing is left to take away"
        );
        let answers = &world.borrow().answers;
        assert!(matches!(answers[0].1, SettingsAnswer::Failed(_)));
        assert!(matches!(answers[1].1, SettingsAnswer::Taken(_)));
        assert!(matches!(answers[2].1, SettingsAnswer::Taken(_)));
    }
}

const STATION_UI: SettingsConnection = SettingsConnection::SettingsUI(StationLetter::A);

fn select(contest_id: Option<String>) -> SettingsRequest {
    SettingsRequest::SelectContest(SelectContest { contest_id })
}

/// shackSettings as a run left them that had selected this contest.
fn with_selected(id: &str) -> (KeptPartKind, KeptRead) {
    let mut kept = Store::first_shack_settings();
    kept.shack_id = "0abcdef".into();
    kept.selected_contest = Some(id.into());
    kept.contest_selected_at = Some("2026-12-15T00:00:00Z".into());
    let kept = KeptPart::ShackSettings(Box::new(kept));
    (KeptPartKind::ShackSettings, KeptRead::Read(kept))
}

fn kept_selection(step: &KeepStep) -> Vec<Option<String>> {
    let KeepStep::Parts { parts, .. } = step else {
        panic!("{step:?}");
    };
    let selection = |part: &KeptPart| match part {
        KeptPart::ShackSettings(k) => Some(k.selected_contest.clone()),
        _ => None,
    };
    parts.iter().filter_map(selection).collect()
}

#[test]
fn a_selected_contest_is_there_again_after_a_start() {
    let (settings, world) = start(World {
        kept: vec![with_selected("ww_digi")],
        ..World::default()
    });
    let values = settings.values();
    assert_eq!(values.selected_contest.as_ref().unwrap().id, "ww_digi");
    assert_eq!(
        values.contest_selected_at.as_deref(),
        Some("2026-12-15T00:00:00Z")
    );
    assert_eq!(values.selection_end, None);
    assert!(world.borrow().keeps.is_empty());
}

#[test]
fn a_contest_left_out_at_the_start_ends_the_selection_and_the_end_is_kept() {
    for outcome in [KeepOutcome::Kept, KeepOutcome::Failed] {
        let (mut settings, world) = start(World {
            kept: vec![with_selected("gone")],
            ..World::default()
        });
        assert_eq!(settings.values().selected_contest, None);
        assert_eq!(settings.values().contest_selected_at, None);
        let left_out = Some(SelectionEnd::ContestLeftOut);
        assert_eq!(settings.values().selection_end, left_out);
        assert_eq!(world.borrow().keeps.len(), 1);
        assert_eq!(kept_selection(&world.borrow().keeps[0].1), [None]);
        read_endpoints(&mut settings, &world, Vec::new());
        assert!(settings.saving());
        settings.kept(last_keeping(&world), outcome);
        assert!(!settings.saving());
        assert_eq!(settings.values().selection_end, left_out);
        assert!(world.borrow().answers.is_empty());
    }
}

#[test]
fn a_selection_is_kept_before_it_stands_and_the_same_again_keeps_nothing() {
    let (mut settings, world) = start(World::default());
    read_endpoints(&mut settings, &world, Vec::new());
    settings.request(STATION_UI, select(Some("ww_digi".into())));
    assert_eq!(settings.values().selected_contest, None);
    assert_eq!(
        kept_selection(&world.borrow().keeps[0].1),
        [Some("ww_digi".into())]
    );
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    assert!(settings.values().selected_contest.is_some());
    settings.request(STATION_UI, select(Some("ww_digi".into())));
    assert_eq!(world.borrow().keeps.len(), 1);
    let world = world.borrow();
    assert_eq!(world.answers.len(), 2);
    let taken =
        |(_, a): &(SettingsConnection, SettingsAnswer)| matches!(a, SettingsAnswer::Taken(_));
    assert!(world.answers.iter().all(taken));
}

#[test]
fn shipped_contests_without_the_selected_one_end_its_selection_in_one_step() {
    use crate::port::UseShippedContests;
    let mut his = crate::contest::contest_table().remove(0);
    his.id = "his_own".into();
    his.name = "His own".into();
    let file = KeptRead::Read(KeptPart::ContestFile(vec![his]));
    let (mut settings, world) = start(World {
        kept: vec![(KeptPartKind::ContestFile, file), with_selected("his_own")],
        ..World::default()
    });
    read_endpoints(&mut settings, &world, Vec::new());
    assert!(settings.values().selected_contest.is_some());
    settings.request(UI, SettingsRequest::UseShippedContests(UseShippedContests));
    assert_eq!(world.borrow().keeps.len(), 1);
    let step = world.borrow().keeps[0].1.clone();
    assert!(matches!(&step, KeepStep::Parts { removed, .. }
        if removed == &[KeptPartKind::ContestFile]));
    assert_eq!(kept_selection(&step), [None]);
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    assert_eq!(settings.values().selected_contest, None);
    assert_eq!(
        settings.values().selection_end,
        Some(SelectionEnd::ContestLeftOut)
    );
}

#[test]
fn a_names_keeping_and_a_requests_keeping_are_open_together() {
    let (mut settings, world) = start(World::default());
    read_endpoints(&mut settings, &world, Vec::new());
    let input = vec![SettingChange::InputAudioEndpoint(Some("mic".into()))];
    settings.request(UI, save(input));
    let request_keeping = last_keeping(&world);
    let list = SettingsRequest::ListAudioEndpoints(crate::port::ListAudioEndpoints);
    settings.request(UI, list);
    settings.kept(request_keeping, KeepOutcome::Kept);
    let mic = ReadAudioEndpoint {
        id: "mic".into(),
        friendly_name: "Mic".into(),
        direction: AudioDirection::Input,
        container_id: None,
        usb_parent: None,
    };
    read_endpoints(&mut settings, &world, vec![mic]);
    let names_keeping = last_keeping(&world);
    settings.request(
        UI,
        SettingsRequest::SaveShack(SaveShack {
            expected_revision: Some(1),
            changes: vec![SettingChange::HoldTx(true)],
        }),
    );
    let hold_keeping = last_keeping(&world);
    assert_ne!(
        hold_keeping, names_keeping,
        "the request waits for no names"
    );
    settings.kept(hold_keeping, KeepOutcome::Kept);
    assert!(settings.values().hold_tx);
    assert!(settings.saving(), "the names' keeping is still open");
    settings.kept(names_keeping, KeepOutcome::Kept);
    assert!(!settings.saving());
}

#[test]
fn a_most_wanted_fetch_takes_only_the_open_querys_download() {
    let (mut settings, world) = start(World::default());
    read_endpoints(&mut settings, &world, Vec::new());
    settings.request(UI, SettingsRequest::UpdateMostWanted(UpdateMostWanted));
    let query = world.borrow().most_wanted[0].clone();
    assert_eq!(query.source_url, MostWantedQuery::SOURCE_URL);
    let body = Some(AnswerBody {
        bytes: br#"{"1": "246"}"#.to_vec(),
    });
    settings.most_wanted_download(MostWantedDownload {
        query: MostWantedQueryId(999),
        status: Some(200),
        body: body.clone(),
    });
    assert!(world.borrow().keeps.is_empty());
    settings.most_wanted_download(MostWantedDownload {
        query: query.query,
        status: Some(200),
        body,
    });
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    let list = settings.values().most_wanted_list_in_use.clone().unwrap();
    assert_eq!((list.date.as_str(), list.rows.len()), ("2027-01-01", 1));
    settings.request(UI, SettingsRequest::UpdateMostWanted(UpdateMostWanted));
    let timer = world.borrow().timers.last().unwrap().0;
    settings.timer_elapsed(timer);
    let answers = &world.borrow().answers;
    assert!(
        matches!(&answers[1].1, SettingsAnswer::Failed(f) if f.detail.as_deref() == Some("no answer"))
    );
    assert!(settings.values().most_wanted_list_in_use.is_some());
}

#[test]
fn a_fetched_country_file_that_does_not_read_names_its_line() {
    let (mut settings, world) = start(World::default());
    read_endpoints(&mut settings, &world, Vec::new());
    settings.request(UI, SettingsRequest::UpdateCountryFile(UpdateCountryFile));
    let query = world.borrow().country[0].query;
    let body = Some(AnswerBody {
        bytes: b"x\nA:99:1:EU:1:1:0:A:\nA;\n".to_vec(),
    });
    settings.country_file_download(CountryFileDownload {
        query,
        status: Some(200),
        body,
    });
    let answers = &world.borrow().answers;
    assert!(matches!(&answers[0].1, SettingsAnswer::Failed(f)
        if f.reason == SettingsFailure::InvalidCountryFile && f.detail.as_deref() == Some("line 2")));
}

/// Numbers that look drawn at random and are the same in every run (xorshift64).
struct Draw(u64);

impl Draw {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end as u64) as usize
    }
}

/// `whole` with one to four damages: a byte of it written at another place, some bytes taken out
/// or doubled, any byte put in, or its end cut off.
fn damaged(whole: &[u8], draw: &mut Draw) -> Vec<u8> {
    let mut bytes = whole.to_vec();
    for _ in 0..=draw.below(4) {
        if bytes.is_empty() {
            break;
        }
        let at = draw.below(bytes.len());
        let end = (at + 1 + draw.below(12)).min(bytes.len());
        match draw.below(9) {
            0..=2 => bytes[at] = whole[draw.below(whole.len())],
            3 | 4 => drop(bytes.drain(at..end)),
            5 | 6 => bytes.extend_from_within(at..end),
            7 => bytes.insert(at, draw.below(256) as u8),
            _ => bytes.truncate(at),
        }
    }
    bytes
}

const DAMAGES: usize = 5000;

#[test]
fn a_damaged_country_file_reads_within_its_form_or_names_a_line_of_it() {
    const WHOLE: &str =
        "Switzerland:              14:  28:  EU:   46.87:    -8.12:    -1.0:  HB:\r\n    \
        HB,HE,=HB9XYZ/LH(15)[29],HB0<47.1/-9.5>{AS}~1.0~;\r\n\
        Sicily:                   15:  28:  EU:   37.50:   -14.00:    -1.0:  *IT9:\n    \
        IT9,\n    =VER20250115;\n";
    let mut draw = Draw(0x424);
    let (mut read, mut refused) = (0, 0);
    for _ in 0..DAMAGES {
        let bytes = damaged(WHOLE.as_bytes(), &mut draw);
        let text = String::from_utf8_lossy(&bytes);
        match read_country_file(&text) {
            Err(line) => {
                refused += 1;
                assert!((1..=text.split('\n').count()).contains(&line), "{text:?}");
            }
            Ok(file) => {
                read += 1;
                assert!(!file.dxcc_entities.is_empty(), "{text:?}");
                for entity in &file.dxcc_entities {
                    assert!((0..=40).contains(&entity.cq_zone), "{text:?}");
                    assert!((0..=90).contains(&entity.itu_zone), "{text:?}");
                    assert!(entity.latitude_deg.is_finite(), "{text:?}");
                    assert!(entity.longitude_deg.is_finite(), "{text:?}");
                    assert!((1..=40).contains(&entity.shown_name.len()), "{text:?}");
                }
                for (at, entry) in file.entries.iter().enumerate() {
                    let before = &file.entries[..at];
                    assert!(before.iter().all(|e| e.key != entry.key), "{text:?}");
                }
                crate::country::dxcc_entity_of("HB9XYZ/LH", &file);
                crate::country::nearest_dxcc_entity(47.0, 8.0, &file);
            }
        }
    }
    assert!(read > 0 && refused > 0, "{read} read, {refused} refused");
}

#[test]
fn a_damaged_most_wanted_list_reads_within_its_form_or_not_at_all() {
    const WHOLE: &[u8] = br#"{"1":"344", "2": 246, "3":"10", "4":"9999", "5":{"a":[null,-1.5e3]}}"#;
    let list = String::from_utf8_lossy(WHOLE).replace(r#"{"a":[null,-1.5e3]}"#, "7");
    assert_eq!(read_most_wanted(list.as_bytes()).map(|r| r.len()), Some(5));
    let mut draw = Draw(0x424);
    let (mut read, mut refused) = (0, 0);
    for whole in [WHOLE, list.as_bytes()] {
        for _ in 0..DAMAGES {
            let bytes = damaged(whole, &mut draw);
            let text = String::from_utf8_lossy(&bytes);
            let Some(rows) = read_most_wanted(&bytes) else {
                refused += 1;
                continue;
            };
            read += 1;
            assert!(!rows.is_empty(), "{text:?}");
            for (at, row) in rows.iter().enumerate() {
                assert!(row.most_wanted_rank >= 1, "{text:?}");
                assert!((1..=9999).contains(&row.adif_number), "{text:?}");
                for before in &rows[..at] {
                    assert!(before.most_wanted_rank < row.most_wanted_rank, "{text:?}");
                    assert_ne!(before.adif_number, row.adif_number, "{text:?}");
                }
            }
        }
    }
    assert!(read > 0 && refused > 0, "{read} read, {refused} refused");
}

#[test]
fn audio_last_names_are_kept_once_and_again_after_a_renewal_while_open() {
    let (mut settings, world) = start(World::default());
    read_endpoints(&mut settings, &world, Vec::new());
    let input = vec![SettingChange::InputAudioEndpoint(Some("mic".into()))];
    settings.request(UI, save(input));
    settings.kept(last_keeping(&world), KeepOutcome::Kept);
    let endpoint = |name: &str| ReadAudioEndpoint {
        id: "mic".into(),
        friendly_name: name.into(),
        direction: AudioDirection::Input,
        container_id: None,
        usb_parent: None,
    };
    let list = SettingsRequest::ListAudioEndpoints(crate::port::ListAudioEndpoints);
    settings.request(UI, list.clone());
    read_endpoints(&mut settings, &world, vec![endpoint("Mic")]);
    let open = last_keeping(&world);
    assert!(settings.saving());
    settings.request(UI, list.clone());
    read_endpoints(&mut settings, &world, vec![endpoint("Mic 2")]);
    assert_eq!(last_keeping(&world), open);
    settings.kept(open, KeepOutcome::Kept);
    let again = world.borrow().keeps.last().unwrap().clone();
    assert_ne!(again.0, open);
    assert!(matches!(&again.1, KeepStep::Parts { parts, .. }
        if parts == &[KeptPart::AudioLastNames(vec![NamedAudioEndpoint { direction: AudioDirection::Input, id: "mic".into(), name: "Mic 2".into() }])]));
    settings.kept(again.0, KeepOutcome::Kept);
    assert!(!settings.saving());
    assert_eq!(settings.values().revision, 1);
}

#[test]
fn a_changed_radio_place_marks_the_last_list_without_a_read() {
    let (mut settings, world) = start(World::default());
    let codec = ReadAudioEndpoint {
        id: "1".into(),
        friendly_name: "CODEC".into(),
        direction: AudioDirection::Output,
        container_id: Some("C".into()),
        usb_parent: None,
    };
    read_endpoints(&mut settings, &world, vec![codec]);
    assert_eq!(settings.values().audio_endpoints[0].radio_model, None);
    world.borrow_mut().radio_place = Some(RadioPlace {
        container: Some("C".into()),
        usb_parent: None,
        model: Some("IC-7300".into()),
    });
    settings.shack_changed(ShackAttribute::RadioPlace);
    assert_eq!(
        settings.values().audio_endpoints[0].radio_model.as_deref(),
        Some("IC-7300")
    );
    assert_eq!(world.borrow().reads.len(), 1);
}
