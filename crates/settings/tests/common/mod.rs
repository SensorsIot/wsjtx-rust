//! TestFakes and fixtures of the tests of the VerificationCases of WsjtRustSettings::ShackSettings.
//!
//! Each TestFake fills one CodeSeam of the ModuleAPI and is built from the interface the
//! SysmlModel gives it: SettingsPort's answers, the attributes the shack binds, ShackTimePort,
//! PCAudioPort, MostWantedListPort, CountryFilePort, the files of the settings, the timers (the
//! TwinPart of the clock) and the PC's random source. A fake holds its state in a shared cell,
//! so that a test sets it while the settings run and reads what the settings sent.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod files;
pub mod json;

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::Duration;

use wsjt_rust_settings::*;

/// Noon UTC of T0_DATE, in ms of UTC.
pub const T0: i64 = 1_797_249_600_000;
/// The UTC date of T0, as the MostWantedList writes it.
pub const T0_DATE: &str = "2026-12-14";

// ---------------------------------------------------------------------------------------------
// The TestFakes.

/// Every answer of settingsPort, with the connection it went to, in the order sent.
#[derive(Default)]
pub struct PortLog {
    pub answers: Vec<(SettingsConnection, SettingsAnswer)>,
}

pub struct FakePort(pub Rc<RefCell<PortLog>>);

impl SettingsPortSeam for FakePort {
    fn answer(&mut self, connection: SettingsConnection, answer: SettingsAnswer) {
        self.0.borrow_mut().answers.push((connection, answer));
    }
}

/// The attributes of ShackSettings the shack binds.
#[derive(Debug, Clone)]
pub struct ShackState {
    pub auto_on_at_stations: Vec<bool>,
    pub qso_active_at_stations: Vec<bool>,
    pub slices_offered: i64,
    pub hamlib_rigs: Vec<HamlibRig>,
    pub on_air_at_stations: Vec<bool>,
    pub tune_on_at_stations: Vec<bool>,
    /// Where the radio is attached; none while it does not answer.
    pub radio_place: Option<RadioPlace>,
}

impl Default for ShackState {
    fn default() -> Self {
        ShackState {
            auto_on_at_stations: vec![false],
            qso_active_at_stations: vec![false],
            slices_offered: 1,
            hamlib_rigs: vec![rig("Icom", "IC-7300", true)],
            on_air_at_stations: vec![false],
            tune_on_at_stations: vec![false],
            radio_place: None,
        }
    }
}

pub struct FakeShack(pub Rc<RefCell<ShackState>>);

impl ShackSeam for FakeShack {
    fn auto_on_at_stations(&self) -> Vec<bool> {
        self.0.borrow().auto_on_at_stations.clone()
    }
    fn qso_active_at_stations(&self) -> Vec<bool> {
        self.0.borrow().qso_active_at_stations.clone()
    }
    fn slices_offered(&self) -> i64 {
        self.0.borrow().slices_offered
    }
    fn hamlib_rigs(&self) -> Vec<HamlibRig> {
        self.0.borrow().hamlib_rigs.clone()
    }
    fn radio_place(&self) -> Option<RadioPlace> {
        self.0.borrow().radio_place.clone()
    }
    fn on_air_at_stations(&self) -> Vec<bool> {
        self.0.borrow().on_air_at_stations.clone()
    }
    fn tune_on_at_stations(&self) -> Vec<bool> {
        self.0.borrow().tune_on_at_stations.clone()
    }
    fn selected_strategies(&self) -> Vec<OperatingStrategy> {
        Vec::new()
    }
}

/// ShackTimePort::currentTimeMs.
pub struct FakeClock(pub Rc<RefCell<i64>>);

impl ShackTimeSeam for FakeClock {
    fn current_time_ms(&self) -> i64 {
        *self.0.borrow()
    }
}

/// Every query and read the settings sent, in order.
#[derive(Default)]
pub struct Outbox {
    pub reads: Vec<ReadAudioEndpoints>,
    pub most_wanted_queries: Vec<MostWantedQuery>,
    pub country_file_queries: Vec<CountryFileQuery>,
}

pub struct FakePcAudio(pub Rc<RefCell<Outbox>>);

impl PcAudioSeam for FakePcAudio {
    fn read_audio_endpoints(&mut self, read: ReadAudioEndpoints) {
        self.0.borrow_mut().reads.push(read);
    }
}

pub struct FakeClubLog(pub Rc<RefCell<Outbox>>);

impl MostWantedListSeam for FakeClubLog {
    fn most_wanted_query(&mut self, query: MostWantedQuery) {
        self.0.borrow_mut().most_wanted_queries.push(query);
    }
}

pub struct FakeCountryFiles(pub Rc<RefCell<Outbox>>);

impl CountryFileSeam for FakeCountryFiles {
    fn country_file_query(&mut self, query: CountryFileQuery) {
        self.0.borrow_mut().country_file_queries.push(query);
    }
}

/// The files of the settings: the small file in the dataDirectory and the parts each
/// directory holds (None: the dataDirectory). A keeping is applied when it ends Kept;
/// until then a read finds the parts as they were.
#[derive(Default)]
pub struct StorageState {
    pub named_directory: Option<String>,
    pub parts: HashMap<(Option<String>, KeptPartKind), KeptRead>,
    /// The keepings begun and not yet ended.
    pub pending: Vec<(KeepingId, KeepStep)>,
    /// Every keeping begun, in order.
    pub steps: Vec<KeepStep>,
}

impl StorageState {
    /// Files whose dataDirectory holds settings, so that a start asks nothing ('CL-005-24') and
    /// its changes are kept, and whose values are those of a first start: the file of
    /// operatingStrategies alone, as a change of settingsDirectory writes it where the operator has
    /// no strategy of his own.
    pub fn with_first_values() -> Rc<RefCell<Self>> {
        let mut state = StorageState::default();
        let strategies = KeptPart::OperatingStrategies {
            strategies: Vec::new(),
            strategies_revision: ShackSettings::STRATEGIES_REVISION,
        };
        state.put(None, strategies);
        Rc::new(RefCell::new(state))
    }

    pub fn put(&mut self, directory: Option<&str>, part: KeptPart) {
        let kind = kind_of(&part);
        self.parts
            .insert((directory.map(String::from), kind), KeptRead::Read(part));
    }

    pub fn put_read(&mut self, directory: Option<&str>, kind: KeptPartKind, read: KeptRead) {
        self.parts.insert((directory.map(String::from), kind), read);
    }

    pub fn get(&self, directory: Option<&str>, kind: KeptPartKind) -> KeptRead {
        self.parts
            .get(&(directory.map(String::from), kind))
            .cloned()
            .unwrap_or(KeptRead::Absent)
    }

    /// Applies a keeping that ended Kept. A part kept aside under another name is absent under its
    /// own.
    pub fn apply(&mut self, step: &KeepStep) {
        match step {
            KeepStep::Parts {
                directory,
                set_aside,
                removed,
                parts,
            } => {
                for kind in set_aside.iter().chain(removed) {
                    self.parts.remove(&(directory.clone(), *kind));
                }
                for part in parts {
                    self.put(directory.as_deref(), part.clone());
                }
            }
            KeepStep::SettingsDirectory {
                directory,
                parts,
                current_directory,
                set_aside,
                current_parts,
            } => {
                for kind in set_aside {
                    self.parts.remove(&(current_directory.clone(), *kind));
                }
                for part in current_parts {
                    self.put(current_directory.as_deref(), part.clone());
                }
                self.named_directory = directory.clone();
                for part in parts {
                    self.put(directory.as_deref(), part.clone());
                }
            }
            KeepStep::NewSettings {
                directory,
                shack_settings,
            } => {
                let part = KeptPart::ShackSettings(shack_settings.clone());
                self.put(directory.as_deref(), part);
            }
            KeepStep::DirectoryName { directory } => self.named_directory = directory.clone(),
        }
    }
}

pub fn kind_of(part: &KeptPart) -> KeptPartKind {
    match part {
        KeptPart::ShackSettings(_) => KeptPartKind::ShackSettings,
        KeptPart::OperatingStrategies { .. } => KeptPartKind::OperatingStrategies,
        KeptPart::WantedList { .. } => KeptPartKind::WantedList,
        KeptPart::MostWantedList(_) => KeptPartKind::MostWantedList,
        KeptPart::ContestFile(_) => KeptPartKind::ContestFile,
        KeptPart::CountryFile(_) => KeptPartKind::CountryFile,
        KeptPart::AudioLastNames(_) => KeptPartKind::AudioLastNames,
    }
}

pub struct FakeStorage(pub Rc<RefCell<StorageState>>);

/// The path of the dataDirectory of a FakeStorage.
pub const FAKE_DATA_DIRECTORY: &str = "C:\\test\\wsjt-rust";

impl StorageSeam for FakeStorage {
    /// A small file that can be used, or none, and a directory that is there: the tests over
    /// real files show the others.
    fn named_directory(&self) -> NamedDirectory {
        match self.0.borrow().named_directory.clone() {
            None => NamedDirectory::NoneNamed,
            Some(directory) => NamedDirectory::Named {
                directory,
                readable: true,
            },
        }
    }
    /// AudioLastNames are no settings (SettingsFiles).
    fn holds_settings(&self, directory: Option<&str>) -> bool {
        let state = self.0.borrow();
        let dir = directory.map(String::from);
        state.parts.iter().any(|((d, kind), read)| {
            *d == dir && *kind != KeptPartKind::AudioLastNames && *read != KeptRead::Absent
        })
    }
    fn absolute_path(&self, directory: Option<&str>) -> String {
        directory.unwrap_or(FAKE_DATA_DIRECTORY).to_string()
    }
    fn read(&self, directory: Option<&str>, part: KeptPartKind) -> KeptRead {
        self.0.borrow().get(directory, part)
    }
    fn keep(&mut self, keeping: KeepingId, step: KeepStep) {
        let mut state = self.0.borrow_mut();
        state.steps.push(step.clone());
        state.pending.push((keeping, step));
    }
}

/// The TwinPart of the clock for the settings' timers: every timer started, with its seconds, in
/// order. None elapses but by the test ('Bench::reads_again').
pub struct FakeTimer(pub Rc<RefCell<Vec<(TimerId, i64)>>>);

impl TimerSeam for FakeTimer {
    fn start_timer(&mut self, timer: TimerId, after_seconds: i64) {
        self.0.borrow_mut().push((timer, after_seconds));
    }
}

/// The PC's random source: the numbers scripted, then 0.
pub struct FakeRandom(pub Rc<RefCell<Vec<u32>>>);

impl RandomSeam for FakeRandom {
    fn random_u32(&mut self) -> u32 {
        let mut v = self.0.borrow_mut();
        if v.is_empty() {
            0
        } else {
            v.remove(0)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The bench: the settings with their TestFakes.

/// The set-up of one start of the shack.
pub struct Setup {
    pub shack: ShackState,
    pub time_ms: i64,
    pub random: Vec<u32>,
    /// The AudioEndpoints the reading of the list at the shack's start gives; None leaves the
    /// read open.
    pub start_endpoints: Option<Vec<ReadAudioEndpoint>>,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            shack: ShackState::default(),
            time_ms: T0,
            random: vec![0x0123_4567],
            start_endpoints: Some(Vec::new()),
        }
    }
}

pub struct Bench {
    pub settings: ShackSettings,
    pub port: Rc<RefCell<PortLog>>,
    pub shack: Rc<RefCell<ShackState>>,
    pub clock: Rc<RefCell<i64>>,
    pub out: Rc<RefCell<Outbox>>,
    pub storage: Rc<RefCell<StorageState>>,
    pub timers: Rc<RefCell<Vec<(TimerId, i64)>>>,
    /// Over real files: the dataDirectory and the ends of the product's own keepings.
    files: Option<(PathBuf, Receiver<(KeepingId, KeepOutcome)>)>,
}

/// The longest a keeping in real files may take: a protection against hanging.
const KEEPING_HANGS: Duration = Duration::from_secs(60);

impl Bench {
    /// A start of the shack with the values of a first start, whose changes are kept
    /// ('StorageState::with_first_values').
    pub fn new() -> Self {
        Self::with(Setup::default())
    }

    pub fn with(setup: Setup) -> Self {
        Self::start(setup, StorageState::with_first_values())
    }

    /// A start of the shack over these files.
    pub fn start(setup: Setup, storage: Rc<RefCell<StorageState>>) -> Self {
        Self::start_filled(setup, storage, |_| ())
    }

    /// A start of the shack over these files, with the CodeSeams `fill` fills otherwise, such
    /// as with the product's own filler.
    pub fn start_filled(
        setup: Setup,
        storage: Rc<RefCell<StorageState>>,
        fill: impl FnOnce(&mut SettingsSeams),
    ) -> Self {
        Self::start_seams(setup, storage, fill, None)
    }

    /// A start of the shack over the real files of this dataDirectory, kept by the
    /// product's own FileStorage, with the PC's random source.
    pub fn start_on_files(setup: Setup, data_directory: &Path) -> Self {
        let (ends, ended) = channel();
        let directory = data_directory.to_path_buf();
        let storage = FileStorage::new(directory.clone(), ends);
        Self::start_seams(
            setup,
            Rc::default(),
            |seams| {
                seams.storage = Box::new(storage);
                seams.random = Box::new(OperatingSystemRandom);
            },
            Some((directory, ended)),
        )
    }

    /// The next start of the shack over the same real files, after the end of this run.
    pub fn next_start(self) -> Bench {
        let (directory, _) = self.files.as_ref().expect("a run over real files");
        let directory = directory.clone();
        let setup = Setup {
            shack: self.shack.borrow().clone(),
            time_ms: *self.clock.borrow(),
            ..Setup::default()
        };
        assert!(!self.settings.saving(), "every begun keeping has ended");
        drop(self);
        Self::start_on_files(setup, &directory)
    }

    fn start_seams(
        setup: Setup,
        storage: Rc<RefCell<StorageState>>,
        fill: impl FnOnce(&mut SettingsSeams),
        files: Option<(PathBuf, Receiver<(KeepingId, KeepOutcome)>)>,
    ) -> Self {
        let port = Rc::new(RefCell::new(PortLog::default()));
        let shack = Rc::new(RefCell::new(setup.shack));
        let clock = Rc::new(RefCell::new(setup.time_ms));
        let out = Rc::new(RefCell::new(Outbox::default()));
        let random = Rc::new(RefCell::new(setup.random));
        let timers = Rc::new(RefCell::new(Vec::new()));
        let mut seams = SettingsSeams {
            settings_port: Box::new(FakePort(port.clone())),
            shack: Box::new(FakeShack(shack.clone())),
            shack_time: Box::new(FakeClock(clock.clone())),
            pc_audio: Box::new(FakePcAudio(out.clone())),
            most_wanted_list: Box::new(FakeClubLog(out.clone())),
            country_file: Box::new(FakeCountryFiles(out.clone())),
            storage: Box::new(FakeStorage(storage.clone())),
            timer: Box::new(FakeTimer(timers.clone())),
            random: Box::new(FakeRandom(random)),
        };
        fill(&mut seams);
        let settings = ShackSettings::new(seams);
        let mut bench = Bench {
            settings,
            port,
            shack,
            clock,
            out,
            storage,
            timers,
            files,
        };
        if let Some(endpoints) = setup.start_endpoints {
            let read = bench.last_read();
            bench.reading(read, endpoints, false);
        }
        bench.finish_keepings();
        bench
    }

    /// The next start of the shack over the same files, with the same shack.
    pub fn restart(&self) -> Bench {
        self.restart_with(Some(Vec::new()))
    }

    pub fn restart_with(&self, start_endpoints: Option<Vec<ReadAudioEndpoint>>) -> Bench {
        let setup = Setup {
            shack: self.shack.borrow().clone(),
            time_ms: *self.clock.borrow(),
            random: vec![0x0765_4321],
            start_endpoints,
        };
        Bench::start(setup, self.storage.clone())
    }

    pub fn values(&self) -> SettingsValues {
        self.settings.values().clone()
    }

    /// Gives a request and ends every keeping it begins; nothing more.
    pub fn send(&mut self, connection: SettingsConnection, request: SettingsRequest) {
        self.settings.request(connection, request);
    }

    /// Gives a request, ends every keeping Kept and returns its one answer.
    pub fn ask(
        &mut self,
        connection: SettingsConnection,
        request: SettingsRequest,
    ) -> SettingsAnswer {
        let before = self.port.borrow().answers.len();
        self.settings.request(connection, request.clone());
        self.finish_keepings();
        self.answer_since(before, connection, &request)
    }

    /// The one answer naming the request, sent over its connection since `before`.
    pub fn answer_since(
        &self,
        before: usize,
        connection: SettingsConnection,
        request: &SettingsRequest,
    ) -> SettingsAnswer {
        let log = self.port.borrow();
        let mine: Vec<&(SettingsConnection, SettingsAnswer)> = log.answers[before..]
            .iter()
            .filter(|(_, a)| request_of(a) == request)
            .collect();
        assert_eq!(mine.len(), 1, "one answer of {request:?}: {mine:#?}");
        assert_eq!(mine[0].0, connection, "the answer goes over its connection");
        mine[0].1.clone()
    }

    pub fn answer_count(&self) -> usize {
        self.port.borrow().answers.len()
    }

    /// Ends every keeping, also those begun by the end of another.
    pub fn finish_keepings(&mut self) {
        if let Some((_, ended)) = &self.files {
            while self.settings.saving() {
                let (keeping, outcome) = ended
                    .recv_timeout(KEEPING_HANGS)
                    .expect("a begun keeping ends");
                self.settings.kept(keeping, outcome);
            }
            return;
        }
        loop {
            let next = {
                let mut s = self.storage.borrow_mut();
                if s.pending.is_empty() {
                    None
                } else {
                    Some(s.pending.remove(0))
                }
            };
            let Some((id, step)) = next else { break };
            self.end_keeping(id, &step);
        }
    }

    fn end_keeping(&mut self, id: KeepingId, step: &KeepStep) {
        self.storage.borrow_mut().apply(step);
        self.settings.kept(id, KeepOutcome::Kept);
    }

    pub fn pending_keepings(&self) -> usize {
        self.storage.borrow().pending.len()
    }

    pub fn steps(&self) -> Vec<KeepStep> {
        self.storage.borrow().steps.clone()
    }

    pub fn shack(&mut self, changed: ShackAttribute, f: impl FnOnce(&mut ShackState)) {
        f(&mut self.shack.borrow_mut());
        self.settings.shack_changed(changed);
    }

    // --- pcAudioPort

    pub fn last_read(&self) -> ReadId {
        self.out
            .borrow()
            .reads
            .last()
            .expect("a ReadAudioEndpoints was sent")
            .read
    }

    pub fn reading(&mut self, read: ReadId, endpoints: Vec<ReadAudioEndpoint>, failed: bool) {
        self.settings
            .audio_endpoints_reading(AudioEndpointsReading {
                read,
                endpoints,
                failed,
            });
        self.finish_keepings();
    }

    /// How many reads of the AudioEndpoints the settings have sent.
    pub fn read_count(&self) -> usize {
        self.out.borrow().reads.len()
    }

    /// The radio answers at this place, or is gone.
    pub fn radio_at(&mut self, place: Option<RadioPlace>) {
        self.shack(ShackAttribute::RadioPlace, |s| s.radio_place = place);
    }

    /// The wait of ReadAudioEndpoints::AGAIN_SECONDS the settings have begun elapses.
    #[track_caller]
    pub fn wait_elapses(&mut self) {
        let is_wait = |t: &(TimerId, i64)| t.1 == ReadAudioEndpoints::AGAIN_SECONDS;
        let at = self.timers.borrow().iter().rposition(is_wait);
        let at = at.expect("the settings wait to look again for the radio's sound device");
        let (timer, _) = self.timers.borrow_mut().remove(at);
        self.settings.timer_elapsed(timer);
    }

    /// The wait elapses, and the settings send a read by themselves; its identity.
    #[track_caller]
    pub fn reads_again(&mut self) -> ReadId {
        let before = self.read_count();
        self.wait_elapses();
        assert_eq!(
            self.read_count(),
            before + 1,
            "the settings look again for the radio's sound device by themselves"
        );
        self.last_read()
    }

    /// ListAudioEndpoints of the operator, answered by this reading; its answer.
    pub fn list(&mut self, endpoints: Vec<ReadAudioEndpoint>) -> SettingsAnswer {
        let before = self.answer_count();
        let request = SettingsRequest::ListAudioEndpoints(ListAudioEndpoints);
        self.send(SettingsConnection::ShackSettingsUI, request.clone());
        let read = self.last_read();
        self.reading(read, endpoints, false);
        self.answer_since(before, SettingsConnection::ShackSettingsUI, &request)
    }

    // --- mostWantedListPort and countryFilePort

    pub fn most_wanted_queries(&self) -> Vec<MostWantedQuery> {
        self.out.borrow().most_wanted_queries.clone()
    }

    pub fn country_file_queries(&self) -> Vec<CountryFileQuery> {
        self.out.borrow().country_file_queries.clone()
    }

    pub fn most_wanted_download(
        &mut self,
        query: MostWantedQueryId,
        status: Option<i64>,
        body: Option<&[u8]>,
    ) {
        self.settings.most_wanted_download(MostWantedDownload {
            query,
            status,
            body: body.map(|b| AnswerBody { bytes: b.to_vec() }),
        });
        self.finish_keepings();
    }

    pub fn country_file_download(
        &mut self,
        query: CountryFileQueryId,
        status: Option<i64>,
        body: Option<&[u8]>,
    ) {
        self.settings.country_file_download(CountryFileDownload {
            query,
            status,
            body: body.map(|b| AnswerBody { bytes: b.to_vec() }),
        });
        self.finish_keepings();
    }

    /// UpdateMostWanted of the operator answered by this download; its answer.
    pub fn fetch_most_wanted(
        &mut self,
        status: Option<i64>,
        body: Option<&[u8]>,
    ) -> SettingsAnswer {
        let before = self.answer_count();
        let request = SettingsRequest::UpdateMostWanted(UpdateMostWanted);
        self.send(SettingsConnection::ShackSettingsUI, request.clone());
        let query = self.most_wanted_queries().last().expect("a query").query;
        self.most_wanted_download(query, status, body);
        self.answer_since(before, SettingsConnection::ShackSettingsUI, &request)
    }

    /// UpdateCountryFile of the operator answered by this download; its answer.
    pub fn fetch_country_file(
        &mut self,
        status: Option<i64>,
        body: Option<&[u8]>,
    ) -> SettingsAnswer {
        let before = self.answer_count();
        let request = SettingsRequest::UpdateCountryFile(UpdateCountryFile);
        self.send(SettingsConnection::ShackSettingsUI, request.clone());
        let query = self.country_file_queries().last().expect("a query").query;
        self.country_file_download(query, status, body);
        self.answer_since(before, SettingsConnection::ShackSettingsUI, &request)
    }

    // --- requests of the operator, made from the revisions as they stand

    /// The operator's SaveShack over shackSettingsUI from the revision as it stands.
    pub fn save(&mut self, changes: Vec<SettingChange>) -> SettingsAnswer {
        let rev = self.values().revision;
        self.ask(op(), save(Some(rev), changes))
    }

    /// The operator's view change over shackSettingsUI: no revision.
    pub fn save_view(&mut self, changes: Vec<SettingChange>) -> SettingsAnswer {
        self.ask(op(), save(None, changes))
    }

    pub fn create_strategy(&mut self, s: OperatingStrategy) -> SettingsAnswer {
        let rev = self.values().strategies_revision;
        self.ask(op(), create_strategy(Some(rev), s))
    }

    pub fn update_strategy(&mut self, key: &str, s: OperatingStrategy) -> SettingsAnswer {
        let rev = self.values().strategies_revision;
        self.ask(op(), update_strategy(Some(rev), key, s))
    }

    pub fn create_wanted(&mut self, pattern: &str) -> SettingsAnswer {
        let rev = self.values().wanted_list_revision;
        self.ask(op(), create_wanted(Some(rev), pattern))
    }

    pub fn replace_contests(&mut self, contests: Vec<Contest>) -> SettingsAnswer {
        self.ask(
            op(),
            SettingsRequest::ReplaceContestFile(ReplaceContestFile { contests }),
        )
    }

    pub fn use_shipped(&mut self) -> SettingsAnswer {
        self.ask(
            op(),
            SettingsRequest::UseShippedContests(UseShippedContests),
        )
    }

    /// The operator's SelectContest at station A; None ends the selection.
    pub fn select_contest(&mut self, id: Option<&str>) -> SettingsAnswer {
        self.ask(
            SettingsConnection::SettingsUI(StationLetter::A),
            select_contest(id),
        )
    }
}

impl Default for Bench {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------------------------
// Requests and answers.

pub fn op() -> SettingsConnection {
    SettingsConnection::ShackSettingsUI
}

pub fn request_of(answer: &SettingsAnswer) -> &SettingsRequest {
    match answer {
        SettingsAnswer::Taken(t) => &t.request,
        SettingsAnswer::Refused(r) => &r.request,
        SettingsAnswer::Failed(f) => &f.request,
    }
}

#[track_caller]
pub fn assert_taken(answer: &SettingsAnswer) {
    assert!(
        matches!(answer, SettingsAnswer::Taken(_)),
        "taken: {answer:#?}"
    );
}

#[track_caller]
pub fn refused(answer: &SettingsAnswer) -> SettingsRefused {
    match answer {
        SettingsAnswer::Refused(r) => r.clone(),
        other => panic!("refused: {other:#?}"),
    }
}

#[track_caller]
pub fn failed(answer: &SettingsAnswer) -> SettingsFailed {
    match answer {
        SettingsAnswer::Failed(f) => f.clone(),
        other => panic!("failed: {other:#?}"),
    }
}

/// The refusal's reason and field.
#[track_caller]
pub fn refusal(answer: &SettingsAnswer) -> (SettingsRefusal, Option<String>) {
    let r = refused(answer);
    (r.reason, r.field)
}

/// A row of data got its answer: without a field SettingsTaken, else SettingsRefused with
/// invalidSettings and that field. A failure names the row.
#[track_caller]
pub fn assert_row(answer: &SettingsAnswer, field: Option<&str>, row: &str) {
    let got = match answer {
        SettingsAnswer::Taken(_) => "taken".to_string(),
        SettingsAnswer::Refused(r) => format!("refused {:?} {:?}", r.reason, r.field),
        SettingsAnswer::Failed(f) => format!("failed {:?} {:?}", f.reason, f.detail),
    };
    let expected = match field {
        None => "taken".to_string(),
        Some(_) => format!(
            "refused {:?} {:?}",
            SettingsRefusal::InvalidSettings,
            field.map(String::from)
        ),
    };
    assert_eq!(got, expected, "row: {row}");
}

#[track_caller]
pub fn invalid(field: &str) -> (SettingsRefusal, Option<String>) {
    (SettingsRefusal::InvalidSettings, Some(field.to_string()))
}

pub fn save(expected_revision: Option<i64>, changes: Vec<SettingChange>) -> SettingsRequest {
    SettingsRequest::SaveShack(SaveShack {
        expected_revision,
        changes,
    })
}

pub fn create_strategy(rev: Option<i64>, s: OperatingStrategy) -> SettingsRequest {
    SettingsRequest::CreateEntry(Box::new(CreateEntry {
        collection: SettingsCollection::OperatingStrategies,
        expected_revision: rev,
        operating_strategy: Some(s),
        wanted: None,
        frequency: None,
    }))
}

pub fn create_wanted(rev: Option<i64>, pattern: &str) -> SettingsRequest {
    SettingsRequest::CreateEntry(Box::new(CreateEntry {
        collection: SettingsCollection::WantedList,
        expected_revision: rev,
        operating_strategy: None,
        wanted: Some(WantedEntry {
            pattern: pattern.into(),
            added_utc_ms: 0,
        }),
        frequency: None,
    }))
}

pub fn update(collection: SettingsCollection, rev: Option<i64>, key: &str) -> UpdateEntry {
    UpdateEntry {
        collection,
        expected_revision: rev,
        key: key.into(),
        operating_strategy: None,
        frequency: None,
        station_record: None,
        contest_keys: None,
    }
}

pub fn update_strategy(rev: Option<i64>, key: &str, s: OperatingStrategy) -> SettingsRequest {
    let mut u = update(SettingsCollection::OperatingStrategies, rev, key);
    u.operating_strategy = Some(s);
    SettingsRequest::UpdateEntry(Box::new(u))
}

pub fn select_contest(id: Option<&str>) -> SettingsRequest {
    SettingsRequest::SelectContest(SelectContest {
        contest_id: id.map(String::from),
    })
}

// ---------------------------------------------------------------------------------------------
// Members of the collections.

/// An operating strategy of the operator's own: Default's shipped values under another name.
pub fn own_strategy(name: &str) -> OperatingStrategy {
    let mut s = builtin_operating_strategies()[0].clone();
    s.name = name.into();
    s
}

/// The name of the built-in at this place of BuiltinOperatingStrategies.
pub fn builtin_name(i: usize) -> String {
    builtin_operating_strategies()[i].name.clone()
}

/// A contest of the operator's file: the first shipped contest under another id and name.
pub fn own_contest(id: &str, name: &str) -> Contest {
    let mut c = contest_table()[0].clone();
    c.id = id.into();
    c.name = name.into();
    c
}

/// n words of CQDirectiveList's form, each another.
pub fn cq_words(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("W{i}")).collect()
}

pub fn frequency(mode: OperatingMode, band: &str, hz: i64) -> WorkingFrequency {
    WorkingFrequency {
        operating_mode: mode,
        band: band.into(),
        dial_frequency_hz: hz,
    }
}

pub fn place(letter: &str) -> StationUIPlace {
    StationUIPlace {
        station_letter: letter.into(),
        detached: false,
        window_place: None,
    }
}

pub fn rig(manufacturer: &str, model: &str, on_serial_port: bool) -> HamlibRig {
    HamlibRig {
        manufacturer: manufacturer.into(),
        model_name: model.into(),
        on_serial_port,
    }
}

pub fn cat(model: &str) -> RadioChoice {
    RadioChoice {
        model: model.into(),
        kind: RadioKind::Cat,
        slices_offered: 1,
    }
}

/// A CatPlace on this port at this rate, with a container and a USB parent of its own.
pub fn cat_place(serial_port: &str, serial_rate: i64) -> CatPlace {
    CatPlace {
        container: Some(format!("{{container of {serial_port}}}")),
        usb_parent: Some(format!("USB\\VID_10C4&PID_EA60\\{serial_port}")),
        serial_port: serial_port.into(),
        serial_rate,
    }
}

pub fn udp(address: &str, port: i64) -> UDPTarget {
    UDPTarget {
        address: address.into(),
        port,
        enabled: true,
        messages: vec![UDPMessage::Heartbeat],
        multicast_ttl: 1,
        multicast_interface: None,
    }
}

// ---------------------------------------------------------------------------------------------
// The AudioEndpoints of the PC.

pub fn endpoint(id: &str, name: &str, direction: AudioDirection) -> ReadAudioEndpoint {
    ReadAudioEndpoint {
        id: id.into(),
        friendly_name: name.into(),
        direction,
        container_id: Some(format!("container-{id}")),
        usb_parent: Some(format!("USB\\VID_{id}")),
    }
}

pub fn input(id: &str, name: &str) -> ReadAudioEndpoint {
    endpoint(id, name, AudioDirection::Input)
}

pub fn output(id: &str, name: &str) -> ReadAudioEndpoint {
    endpoint(id, name, AudioDirection::Output)
}

// ---------------------------------------------------------------------------------------------
// The SysmlModel's data the tests read: ShackSettings::radioList's FlexRadio models
// (Settings.sysml) and the ADIF numbers (dxcc-entity-numbers.json).

pub fn model_file(name: &str) -> String {
    let path = format!(
        "{}/../../docs/sysml/settings/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Every criterion of an order, as a file writes it and the operator types it.
pub const CRITERIA: [(&str, QSOValueCriterion); 26] = {
    use QSOValueCriterion::*;
    [
        ("most_wanted", MostWanted),
        ("not_worked_before_dxcc_entity", NotWorkedBeforeDXCCEntity),
        (
            "not_worked_before_dxcc_entity_band",
            NotWorkedBeforeDXCCEntityBand,
        ),
        ("not_worked_before_callsign", NotWorkedBeforeCallsign),
        (
            "not_worked_before_callsign_band",
            NotWorkedBeforeCallsignBand,
        ),
        ("not_worked_before_grid", NotWorkedBeforeGrid),
        ("not_worked_before_grid_band", NotWorkedBeforeGridBand),
        ("not_worked_before_grid_field", NotWorkedBeforeGridField),
        (
            "not_worked_before_grid_field_band",
            NotWorkedBeforeGridFieldBand,
        ),
        ("not_worked_before_cq_zone", NotWorkedBeforeCQZone),
        ("not_worked_before_cq_zone_band", NotWorkedBeforeCQZoneBand),
        ("not_worked_before_itu_zone", NotWorkedBeforeItuZone),
        (
            "not_worked_before_itu_zone_band",
            NotWorkedBeforeItuZoneBand,
        ),
        ("not_worked_before_continent", NotWorkedBeforeContinent),
        (
            "not_worked_before_continent_band",
            NotWorkedBeforeContinentBand,
        ),
        ("not_worked_before_prefix", NotWorkedBeforePrefix),
        ("not_worked_before_prefix_band", NotWorkedBeforePrefixBand),
        ("not_worked_before_us_state", NotWorkedBeforeUSState),
        (
            "not_worked_before_us_state_band",
            NotWorkedBeforeUSStateBand,
        ),
        ("snr_bucket", SnrBucket),
        ("snr", Snr),
        ("distance", Distance),
        ("distance_steps3000_km", DistanceSteps3000Km),
        ("distance_steps500_km", DistanceSteps500Km),
        ("hears_us", HearsUs),
        ("cq", Cq),
    ]
};

/// The base strategy that supplies the shipped highlights.
pub const BUILTIN_BASE: &str = "attribute base : OperatingStrategy";

/// A HighlightClass by the name Settings.sysml gives it.
pub fn highlight_class_named(name: &str) -> HighlightClass {
    use HighlightClass as H;
    let all = [
        ("toOwnCallsign", H::ToOwnCallsign),
        ("namesOwnCallsign", H::NamesOwnCallsign),
        ("notWorkedBeforeContinent", H::NotWorkedBeforeContinent),
        (
            "notWorkedBeforeContinentBand",
            H::NotWorkedBeforeContinentBand,
        ),
        ("notWorkedBeforeCQZone", H::NotWorkedBeforeCQZone),
        ("notWorkedBeforeCQZoneBand", H::NotWorkedBeforeCQZoneBand),
        ("notWorkedBeforeItuZone", H::NotWorkedBeforeItuZone),
        ("notWorkedBeforeItuZoneBand", H::NotWorkedBeforeItuZoneBand),
        ("notWorkedBeforeDXCCEntity", H::NotWorkedBeforeDXCCEntity),
        (
            "notWorkedBeforeDXCCEntityBand",
            H::NotWorkedBeforeDXCCEntityBand,
        ),
        ("notWorkedBeforeGrid", H::NotWorkedBeforeGrid),
        ("notWorkedBeforeGridBand", H::NotWorkedBeforeGridBand),
        ("notWorkedBeforeCallsign", H::NotWorkedBeforeCallsign),
        (
            "notWorkedBeforeCallsignBand",
            H::NotWorkedBeforeCallsignBand,
        ),
        ("cq", H::Cq),
        ("newMultiplier", H::NewMultiplier),
    ];
    all.into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, c)| c)
        .unwrap_or_else(|| panic!("no HighlightClass {name}"))
}

/// The highlights Settings.sysml ships in BuiltinOperatingStrategies::base.
pub fn shipped_strategy_highlights() -> Vec<HighlightEntry> {
    let highlights = model_highlights(BUILTIN_BASE, ":>> highlights = (");
    assert_eq!(highlights.len(), 15, "one for each class of a strategy");
    highlights
}

/// ContestTable::contestHighlights of Settings.sysml.
pub fn shipped_contest_highlights() -> Vec<HighlightEntry> {
    let highlights = model_highlights("attribute contestHighlights : HighlightEntry", "= (");
    assert_eq!(highlights.len(), 16, "one for each class of a contest");
    highlights
}

/// The HighlightEntries of the first list that begins with `list` after `owner`.
fn model_highlights(owner: &str, list: &str) -> Vec<HighlightEntry> {
    let text = model_file("Settings.sysml");
    let (_, rest) = text.split_once(owner).expect(owner);
    let (_, rest) = rest.split_once(list).expect(list);
    let (entries, _) = rest.split_once(';').expect("the end of the list");
    let entries = entries.split("new HighlightEntry(").skip(1);
    entries
        .map(|entry| {
            let value = |name: &str| {
                let (_, value) = entry.split_once(name).expect(name);
                value.split([',', ')']).next().expect(name).trim()
            };
            HighlightEntry {
                highlight_class: highlight_class_named(value("highlightClass = HighlightClass::")),
                on: value("on = ").parse().expect("true or false"),
                background: value("background = ").trim_matches('"').into(),
            }
        })
        .collect()
}

/// The FlexRadio models of ShackSettings::radioList with the slices each offers, in the order
/// the SysmlModel lists them.
pub fn flex_models() -> Vec<(String, i64)> {
    let text = model_file("Settings.sysml");
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let start = flat
        .find("its independent receivers: ")
        .expect("the FlexRadio models in Settings.sysml")
        + "its independent receivers: ".len();
    let end = start + flat[start..].find(';').expect("the end of the list");
    let models: Vec<(String, i64)> = flat[start..end]
        .split(", ")
        .map(|item| {
            let (name, n) = item.rsplit_once(' ').expect("a model and its slices");
            (name.to_string(), n.parse().expect("its slices"))
        })
        .collect();
    assert!(!models.is_empty());
    models
}

/// Each shipped entity name with its ADIF number.
pub fn dxcc_numbers() -> Vec<(String, i64)> {
    let text = model_file("dxcc-entity-numbers.json");
    let mut pairs = Vec::new();
    for line in text.lines() {
        let Some(at) = line.find("\"name\": \"") else {
            continue;
        };
        let rest = &line[at + "\"name\": \"".len()..];
        let end = rest.find("\", \"dxccNumber\": ").expect("name then number");
        let name = rest[..end].replace("\\\"", "\"");
        let num = rest[end + "\", \"dxccNumber\": ".len()..]
            .trim_end_matches(|c: char| !c.is_ascii_digit());
        pairs.push((name, num.parse().expect("a number")));
    }
    assert!(!pairs.is_empty(), "ADIF number table read");
    pairs
}

pub fn dxcc_number(name: &str) -> Option<i64> {
    dxcc_numbers()
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v)
}

// ---------------------------------------------------------------------------------------------
// A CountryFile text in AD1C's form, for the kept and the fetched file.

/// A small CountryFile: Switzerland with an entry of its own values and an exact entry, a WAE
/// entity, two entities whose primary prefix is K, and the version entry.
pub const CTY_TEXT: &str = "\
Switzerland:              14:  28:  EU:   46.87:    -8.12:    -1.0:  HB:\r
    HB,HB0(15)[29]<47.10/-9.50>{AF},=HB9BLA/P{AS},\r
    =VER20261201;\r
Sicily:                   15:  28:  EU:   37.50:   -14.00:    -1.0:  *IT9:\r
    IT9;\r
United States:            05:  08:  NA:   37.60:    91.87:     5.0:  K:\r
    K,W,N;\r
Guantanamo Bay:           08:  11:  NA:   20.00:    75.00:     5.0:  KG4:\r
    KG4;\r
";

/// The version entry of CTY_TEXT.
pub const CTY_VERSION: &str = "VER20261201";

// ---------------------------------------------------------------------------------------------
// Kept parts.

/// The part shackSettings as these values give it, with no kept contest keys.
pub fn kept_from(v: &SettingsValues) -> KeptShackSettings {
    KeptShackSettings {
        callsign: v.callsign.clone(),
        grid_locator: v.grid_locator.clone(),
        operator_callsign: v.operator_callsign.clone(),
        qso_comment: v.qso_comment.clone(),
        retain_qso_comment: v.retain_qso_comment,
        retain_tx_power: v.retain_tx_power,
        retain_propagation_mode: v.retain_propagation_mode,
        station_records: v.station_records.clone(),
        display_settings: v.display_settings,
        radio: v.radio.clone(),
        slice_count: v.slice_count,
        gui_client: v.gui_client.clone(),
        station_ui_places: v.station_ui_places.clone(),
        station_ui_shown: v.station_ui_shown.clone(),
        selected_contest: v.selected_contest.as_ref().map(|c| c.id.clone()),
        contest_selected_at: v.contest_selected_at.clone(),
        shack_id: v.shack_id.clone(),
        psk_spots_read: v.psk_spots_read,
        psk_spots_broker: v.psk_spots_broker.clone(),
        reception_reports_sent: v.reception_reports_sent,
        revision: v.revision,
        contest_keys: Vec::new(),
        shack_continent: v.shack_continent,
        cq_words: v.cq_words.clone(),
        cabrillo_header: v.cabrillo_header.clone(),
        working_frequencies: v.working_frequencies.clone(),
        hold_tx: v.hold_tx,
        answer_callers: v.answer_callers,
        fox_verification_url: v.fox_verification_url.clone(),
        enable_ap: v.enable_ap,
        decode_depth: v.decode_depth,
        super_fox_tolerance: v.super_fox_tolerance,
        split: v.split,
        remember_tune_level: v.remember_tune_level,
        kept_audio_drives: v.kept_audio_drives.clone(),
        kept_tune_levels: v.kept_tune_levels.clone(),
        kept_tx_powers: v.kept_tx_powers.clone(),
        kept_common_audio_drive: v.kept_common_audio_drive,
        input_audio_endpoint: v.input_audio_endpoint.clone(),
        output_audio_endpoint: v.output_audio_endpoint.clone(),
        cat_place: v.cat_place.clone(),
        flex_radio_address: v.flex_radio_address.clone(),
        flex_discovery_address: v.flex_discovery_address.clone(),
        flex_register_port: v.flex_register_port,
        udp_targets: v.udp_targets.clone(),
        tqsl_path: v.tqsl_path.clone(),
        lotw_station_locations: v.lotw_station_locations.clone(),
        web_bind: v.web_bind.clone(),
        web_origin: v.web_origin.clone(),
    }
}

/// Files holding a usable part shackSettings with these changes of the first-start values,
/// and nothing else.
pub fn storage_with_shack(f: impl FnOnce(&mut KeptShackSettings)) -> Rc<RefCell<StorageState>> {
    let fresh = Bench::new().values();
    let mut kept = kept_from(&fresh);
    kept.shack_id = "abcdef1".into();
    kept.revision = 3;
    f(&mut kept);
    let storage = Rc::new(RefCell::new(StorageState::default()));
    storage
        .borrow_mut()
        .put(None, KeptPart::ShackSettings(Box::new(kept)));
    storage
}

/// A Most Wanted reply of Club Log: rank to ADIF number, each as text.
pub fn most_wanted_json(rows: &[(i64, i64)]) -> String {
    let members: Vec<String> = rows
        .iter()
        .map(|(rank, adif)| format!("\"{rank}\":\"{adif}\""))
        .collect();
    format!("{{{}}}", members.join(","))
}

// ---------------------------------------------------------------------------------------------
// Real files.

/// A folder of one test's own below the system's temporary directory, removed with all it holds
/// when the test ends, also when it fails.
pub struct TestFolder(PathBuf);

impl TestFolder {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("wsjt-rust-settings-test-{}-{n}", std::process::id());
            let path = std::env::temp_dir().join(name);
            match fs::create_dir(&path) {
                Ok(()) => return TestFolder(path),
                // Left by a run that was stopped: another test's, so another name.
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => panic!("{}: {e}", path.display()),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// A path in the folder; nothing stands there yet.
    pub fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Default for TestFolder {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let removed = fs::remove_dir_all(&self.0);
        if !thread::panicking() {
            removed.expect("the test's folder is removed");
        }
    }
}

/// Files by name with their bytes.
pub type Files = Vec<(String, Vec<u8>)>;

/// The settings' files a directory holds, by name with their bytes: those SettingsFiles names,
/// the parts kept aside and the copies of files of an earlier form; another file there is none of
/// them. Empty without the directory.
pub fn settings_files(directory: &Path) -> Files {
    let stems = [
        "shack_settings",
        "operating_strategies",
        "wanted_list",
        "most_wanted_list",
        "contest_file",
        "country_file",
        "audio_last_names",
        "settings_directory",
    ];
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut files: Vec<(String, Vec<u8>)> = entries
        .map(|entry| entry.expect("an entry of the directory"))
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let (stem, rest) = name.split_once('.')?;
            let ending = if stem == "country_file" {
                "txt"
            } else {
                "json"
            };
            let aside_or_copy = ["aside-", "form-"]
                .iter()
                .any(|word| rest.starts_with(word) && rest.ends_with(ending));
            let ours = stems.contains(&stem) && (rest == ending || aside_or_copy);
            ours.then(|| (name.clone(), fs::read(entry.path()).expect("its bytes")))
        })
        .collect();
    files.sort();
    files
}
