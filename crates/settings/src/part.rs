//! WsjtRustSettings::ShackSettings: the part, its CodeSeams filled, and the items it takes.

use std::collections::VecDeque;

use crate::audio::{
    self, AudioDirection, AudioEndpointFailure, AudioEndpointsReading, NamedAudioEndpoint,
    RadioPlace, ReadAudioEndpoint, ReadAudioEndpoints, ReadId,
};
use crate::country::{
    read_country_file, status_of, CountryFileDownload, CountryFileQuery, CountryFileQueryId,
    CountryFileSource,
};
use crate::defaults;
use crate::most_wanted::{
    download_body, read_most_wanted, utc_date, MostWantedDownload, MostWantedList, MostWantedQuery,
    MostWantedQueryId, NOT_A_LIST, NO_ANSWER,
};
use crate::neighbours::SplitOperation;
use crate::port::{
    SettingChange, SettingsAnswer, SettingsConnection, SettingsFailed, SettingsFailure,
    SettingsRefused, SettingsRequest, SettingsTaken, SettingsValues,
};
use crate::requests::{decide, Action, Context};
use crate::seams::{
    CountryFileSeam, MostWantedListSeam, PcAudioSeam, RandomSeam, SettingsPortSeam, ShackAttribute,
    ShackSeam, ShackTimeSeam, StorageSeam, TimerId, TimerSeam,
};
use crate::storage::{
    KeepOutcome, KeepStep, KeepingId, KeptPart, KeptPartKind, KeptRead, NamedDirectory,
};
use crate::store::{self, Store};
use crate::values::{AnswerCallers, DecodeDepth, RunDirectory, SavedPart, SettingsQuestion};

/// The ports, the bound attributes and the PC's means of WsjtRustSettings::ShackSettings, filled
/// by the entry point.
pub struct SettingsSeams {
    /// ShackSettings::settingsPort, its answers.
    pub settings_port: Box<dyn SettingsPortSeam>,
    /// The attributes of ShackSettings the shack binds.
    pub shack: Box<dyn ShackSeam>,
    /// ShackSettings::shackTimePort.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// ShackSettings::pcAudioPort, its read.
    pub pc_audio: Box<dyn PcAudioSeam>,
    /// ShackSettings::mostWantedListPort, its query.
    pub most_wanted_list: Box<dyn MostWantedListSeam>,
    /// ShackSettings::countryFilePort, its query.
    pub country_file: Box<dyn CountryFileSeam>,
    /// The files of the settings.
    pub storage: Box<dyn StorageSeam>,
    /// The timers of the settings.
    pub timer: Box<dyn TimerSeam>,
    /// The PC's random source.
    pub random: Box<dyn RandomSeam>,
}

/// WsjtRustSettings::ShackSettings.
///
/// Every request, reading, download, end of a keeping and elapsed timer is given to it by the
/// entry point one after the other; what it sends goes out through its CodeSeams during the
/// call. SettingsPort's values are read from `values` after each call.
pub struct ShackSettings {
    seams: SettingsSeams,
    store: Store,
    /// The directory the settings are kept in during this run; absent: the
    /// dataDirectory.
    directory: Option<String>,
    /// `directory` did not exist or could not be read at the start: nothing is kept there
    /// during this run ('CL-005-01').
    missing: bool,
    /// The parts that could not be used at the start and are not yet kept aside.
    unusable: Vec<KeptPartKind>,
    /// The requests not yet taken, in their order.
    queue: VecDeque<(SettingsConnection, SettingsRequest)>,
    /// What the settings wait for before they take the next request.
    busy: Option<Busy>,
    /// The AudioEndpoints of the last list that did not fail.
    last_reading: Option<Vec<ReadAudioEndpoint>>,
    audio_last_names: Vec<NamedAudioEndpoint>,
    /// audioLastNames as they are kept.
    kept_audio_last_names: Vec<NamedAudioEndpoint>,
    /// The open keeping of audioLastNames, with the names it keeps.
    audio_keeping: Option<(KeepingId, Vec<NamedAudioEndpoint>)>,
    /// audioLastNames were renewed while a keeping of them was open.
    audio_renewed: bool,
    /// The last reading is new: the radio's own AudioEndpoints are to be chosen from it.
    reading_is_new: bool,
    /// The AudioEndpoints are to be read for that choice.
    own_reading_due: bool,
    /// The wait to the next such reading.
    own_reading_timer: Option<TimerId>,
    /// The open keeping of the end of the contest's selection at the start ('CL-063-10').
    selection_end_keeping: Option<KeepingId>,
    next_id: u64,
}

/// A request with the connection it came over.
type Origin = (SettingsConnection, SettingsRequest);

/// What the settings wait for.
enum Busy {
    /// A read of the AudioEndpoints: the settings' own, without an origin, or a
    /// ListAudioEndpoints.
    Listing {
        origin: Option<Origin>,
        read: ReadId,
        timer: TimerId,
    },
    MostWanted {
        origin: Origin,
        query: MostWantedQueryId,
        timer: TimerId,
    },
    CountryFile {
        origin: Origin,
        query: CountryFileQueryId,
        timer: TimerId,
    },
    /// The keeping of a change, in one step, and the settings it leaves. Without an origin it is the
    /// settings' own choice of an AudioEndpoint. Requests wait for that one too: beside it, one of
    /// the two would be written over the other.
    Keeping {
        origin: Option<Origin>,
        keeping: KeepingId,
        after: Box<Store>,
        set_aside: Vec<KeptPartKind>,
    },
}

/// The values of ShackSettings at the first start, and its fixed values.
impl ShackSettings {
    pub const CALLSIGN: &str = "";
    pub const GRID_LOCATOR: &str = "";
    pub const RETAIN_QSO_COMMENT: bool = false;
    pub const RETAIN_TX_POWER: bool = false;
    pub const RETAIN_PROPAGATION_MODE: bool = false;
    pub const SLICE_COUNT: i64 = 1;
    pub const PSK_SPOTS_READ: bool = true;
    pub const RECEPTION_REPORTS_SENT: bool = false;
    pub const REVISION: i64 = 0;
    pub const STRATEGIES_REVISION: i64 = 0;
    pub const WANTED_LIST_REVISION: i64 = 0;
    pub const MOST_WANTED_ATTRIBUTION: &str =
        "Club Log Most Wanted list, Club Log (c) Michael Wells G7VJR, clublog.org";
<<<<<<< HEAD
=======
    pub const HOLD_TX: bool = false;
    pub const ANSWER_CALLERS: AnswerCallers = AnswerCallers::AfterCq;
>>>>>>> 054f4c937df71ec89a59fee492a90585ea5e50ad
    pub const FOX_VERIFICATION_URL: &str = "https://www.9dx.cc";
    pub const ENABLE_AP: bool = false;
    pub const DECODE_DEPTH: DecodeDepth = DecodeDepth::Deep;
    pub const SUPER_FOX_TOLERANCE: i64 = 50;
    pub const SPLIT: SplitOperation = SplitOperation::NoSplit;
    pub const REMEMBER_TUNE_LEVEL: bool = false;
    pub const KEPT_COMMON_AUDIO_DRIVE: i64 = 0;
    pub const WEB_BIND: &str = "127.0.0.1:8080";
}

impl ShackSettings {
    /// WsjtRustSettings::ShackSettings at the shack's start: takes what it kept at the end of the
    /// last run, and sends the read of the AudioEndpoints of the list at the shack's start.
    pub fn new(mut seams: SettingsSeams) -> Self {
        let (directory, missing, unusable) = match seams.storage.named_directory() {
            NamedDirectory::NoneNamed => (None, false, false),
            NamedDirectory::Unusable => (None, false, true),
            NamedDirectory::Named {
                directory,
                readable,
            } => (Some(directory), !readable, !readable),
        };
        let rigs = seams.shack.hamlib_rigs();
        let started = {
            let storage = &seams.storage;
            let random = &mut seams.random;
            let dir = directory.as_deref();
            store::start(
                |kind| {
                    if missing {
                        KeptRead::Absent
                    } else {
                        storage.read(dir, kind)
                    }
                },
                || format!("{:07x}", random.random_u32() & 0x0FFF_FFFF),
                &rigs,
            )
        };
        let mut store = started.store;
        store.values.settings_directory = directory.clone();
        store.values.run_directory = run_directory(directory.as_deref(), missing);
        if unusable {
            let unusable = &mut store.values.unusable_saved;
            unusable.push(SavedPart::SettingsDirectory);
        }
        // WSJT-X starts with Default when MultiSettings.cpp finds no configuration.
        // Ask first so a missing set of files is visible before the operator transmits
        // with initial values or saves them over the settings being sought.
        if !missing && !seams.storage.holds_settings(directory.as_deref()) {
            let path = seams.storage.absolute_path(directory.as_deref());
            store.values.settings_question = SettingsQuestion::Open;
            store.values.question_directory = Some(path);
        }
        let mut settings = ShackSettings {
            seams,
            store,
            directory,
            missing,
            unusable: started.unusable,
            queue: VecDeque::new(),
            busy: None,
            last_reading: None,
            kept_audio_last_names: started.audio_last_names.clone(),
            audio_last_names: started.audio_last_names,
            audio_keeping: None,
            audio_renewed: false,
            reading_is_new: false,
            own_reading_due: false,
            own_reading_timer: None,
            selection_end_keeping: None,
            next_id: 0,
        };
        settings.start_listing(None);
        settings.keep_selection_end();
        settings
    }

    /// The out attributes of ShackSettings::settingsPort.
    pub fn values(&self) -> &SettingsValues {
        &self.store.values
    }

    pub fn saving(&self) -> bool {
        let request_open = match &self.busy {
            Some(Busy::Listing { origin, .. }) => origin.is_some(),
            Some(_) => true,
            None => false,
        };
        request_open
            || !self.queue.is_empty()
            || self.audio_keeping.is_some()
            || self.selection_end_keeping.is_some()
    }

    /// An in item of ShackSettings::settingsPort, over the connection it came over; its answer
    /// goes to SettingsPortSeam::answer, in this call or a later one.
    pub fn request(&mut self, connection: SettingsConnection, request: SettingsRequest) {
        self.queue.push_back((connection, request));
        self.pump();
    }

    pub fn audio_endpoints_reading(&mut self, reading: AudioEndpointsReading) {
        let open = matches!(&self.busy, Some(Busy::Listing { read, .. }) if *read == reading.read);
        if !open {
            return;
        }
        let Some(Busy::Listing { origin, .. }) = self.busy.take() else {
            return;
        };
        if reading.failed {
            self.list_failed(AudioEndpointFailure::AudioUnavailable);
        } else {
            self.take_reading(reading.endpoints);
        }
        self.listed(origin);
    }

    pub fn most_wanted_download(&mut self, download: MostWantedDownload) {
        let open =
            matches!(&self.busy, Some(Busy::MostWanted { query, .. }) if *query == download.query);
        if !open {
            return;
        }
        let Some(Busy::MostWanted { origin, .. }) = self.busy.take() else {
            return;
        };
        let rows = download_body(download.status, download.body.as_ref())
            .and_then(|body| read_most_wanted(body).ok_or_else(|| NOT_A_LIST.to_owned()));
        match rows {
            Err(detail) => self.fail(origin, SettingsFailure::DownloadFailed, Some(detail)),
            Ok(rows) => {
                let date = utc_date(self.seams.shack_time.current_time_ms());
                let list = MostWantedList { date, rows };
                let mut after = self.store.clone();
                after.values.most_wanted_list_in_use = Some(list);
                self.begin_keeping(origin, after, &[KeptPartKind::MostWantedList], None);
            }
        }
        self.pump();
    }

    pub fn country_file_download(&mut self, download: CountryFileDownload) {
        let open =
            matches!(&self.busy, Some(Busy::CountryFile { query, .. }) if *query == download.query);
        if !open {
            return;
        }
        let Some(Busy::CountryFile { origin, .. }) = self.busy.take() else {
            return;
        };
        let text = download_body(download.status, download.body.as_ref())
            .and_then(|body| String::from_utf8(body.to_vec()).map_err(|_| NO_ANSWER.to_owned()));
        match text {
            Err(detail) => self.fail(origin, SettingsFailure::DownloadFailed, Some(detail)),
            Ok(text) => match read_country_file(&text) {
                Err(line) => self.fail(
                    origin,
                    SettingsFailure::InvalidCountryFile,
                    Some(format!("line {line}")),
                ),
                Ok(file) => {
                    let mut after = self.store.clone();
                    after.values.country_file_status = status_of(&file, CountryFileSource::Fetched);
                    after.values.country_file_in_use = file;
                    after.country_text = Some(text);
                    self.begin_keeping(origin, after, &[KeptPartKind::CountryFile], None);
                }
            },
        }
        self.pump();
    }

    /// The end of a keeping StorageSeam::keep began.
    pub fn kept(&mut self, keeping: KeepingId, outcome: KeepOutcome) {
        if self
            .audio_keeping
            .as_ref()
            .is_some_and(|(id, _)| *id == keeping)
        {
            self.audio_kept(outcome);
            return;
        }
        if self.selection_end_keeping == Some(keeping) {
            // Not kept, the end holds for the run all the same.
            self.selection_end_keeping = None;
            return;
        }
        let open = matches!(&self.busy, Some(Busy::Keeping { keeping: k, .. }) if *k == keeping);
        if !open {
            return;
        }
        let Some(Busy::Keeping {
            origin,
            after,
            set_aside,
            ..
        }) = self.busy.take()
        else {
            return;
        };
        let failure = match outcome {
            KeepOutcome::Failed => Some(SettingsFailure::StorageUnavailable),
            KeepOutcome::SettingsFound => Some(SettingsFailure::SettingsFound),
            KeepOutcome::DirectoryNotFound => Some(SettingsFailure::DirectoryNotFound),
            KeepOutcome::Kept => None,
        };
        match (failure, origin) {
            (Some(reason), Some(origin)) => self.fail(origin, reason, None),
            // The settings choose again after the next reading.
            (Some(_), None) => {}
            (None, origin) => {
                let mut after = *after;
                let live = &self.store.values;
                after.values.radio_list = live.radio_list.clone();
                after.values.audio_endpoints = live.audio_endpoints.clone();
                after.values.audio_endpoint_failure = live.audio_endpoint_failure;
                self.store = after;
                self.unusable.retain(|kind| !set_aside.contains(kind));
                match origin {
                    Some((connection, request)) => {
                        self.answer(connection, SettingsAnswer::Taken(SettingsTaken { request }));
                    }
                    None => self.renew_list(),
                }
            }
        }
        self.pump();
    }

    /// A timer TimerSeam::start_timer started has elapsed.
    pub fn timer_elapsed(&mut self, timer: TimerId) {
        if self.own_reading_timer == Some(timer) {
            self.own_reading_timer = None;
            self.own_reading_due |= self.lacks_audio_endpoint();
            self.pump();
            return;
        }
        match &self.busy {
            Some(Busy::Listing { timer: t, .. }) if *t == timer => {
                let Some(Busy::Listing { origin, .. }) = self.busy.take() else {
                    return;
                };
                self.list_failed(AudioEndpointFailure::AudioUnavailable);
                self.listed(origin);
            }
            Some(Busy::MostWanted { timer: t, .. }) | Some(Busy::CountryFile { timer: t, .. })
                if *t == timer =>
            {
                let origin = match self.busy.take() {
                    Some(Busy::MostWanted { origin, .. } | Busy::CountryFile { origin, .. }) => {
                        origin
                    }
                    _ => return,
                };
                self.fail(
                    origin,
                    SettingsFailure::DownloadFailed,
                    Some(NO_ANSWER.to_owned()),
                );
                self.pump();
            }
            _ => {}
        }
    }

    /// A change of an attribute of ShackSettings the shack binds.
    pub fn shack_changed(&mut self, changed: ShackAttribute) {
        match changed {
            ShackAttribute::HamlibRigs => {
                self.store.values.radio_list =
                    defaults::radio_list(&self.seams.shack.hamlib_rigs());
            }
            ShackAttribute::RadioPlace => {
                self.mark_list();
                self.own_reading_due = self.seams.shack.radio_place().is_some();
                self.pump();
            }
            _ => {}
        }
    }

    fn next_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn answer(&mut self, connection: SettingsConnection, answer: SettingsAnswer) {
        self.seams.settings_port.answer(connection, answer);
    }

    fn fail(&mut self, origin: Origin, reason: SettingsFailure, detail: Option<String>) {
        let (connection, request) = origin;
        self.answer(
            connection,
            SettingsAnswer::Failed(SettingsFailed {
                request,
                reason,
                detail,
            }),
        );
    }

    /// Takes the requests that wait, one after the other, until one is open. With none left the
    /// settings see to the radio's own AudioEndpoints.
    fn pump(&mut self) {
        while self.busy.is_none() {
            let Some((connection, request)) = self.queue.pop_front() else {
                self.follow_own_choice();
                break;
            };
            self.take(connection, request);
        }
    }

    /// Chooses the radio's own AudioEndpoints from a new reading, or sees to the next reading for
    /// that choice ('CL-044-25').
    fn follow_own_choice(&mut self) {
        let is_new = std::mem::take(&mut self.reading_is_new);
        let Some(place) = self.seams.shack.radio_place() else {
            return;
        };
        if self.missing || self.asks() {
            return;
        }
        // Nobody tells the settings when a transmission or a Tune ends, so they look again later.
        let shack = &self.seams.shack;
        let on_air = shack.on_air_at_stations().contains(&true)
            || shack.tune_on_at_stations().contains(&true);
        // A reading begun before the radio answered may lack what came with it.
        if is_new && !self.own_reading_due && !on_air {
            if let Some(after) = self.with_radios_own(&place) {
                self.keep_own_choice(after);
                return;
            }
        }
        if self.own_reading_due && !on_air {
            self.own_reading_due = false;
            self.start_listing(None);
        } else if self.own_reading_timer.is_none()
            && (self.own_reading_due || self.lacks_audio_endpoint())
        {
            let timer = TimerId(self.next_id());
            self.seams
                .timer
                .start_timer(timer, ReadAudioEndpoints::AGAIN_SECONDS);
            self.own_reading_timer = Some(timer);
        }
    }

    fn named_audio_endpoints(&self) -> audio::NamedIds<'_> {
        let values = &self.store.values;
        [
            (
                AudioDirection::Input,
                values.input_audio_endpoint.as_deref(),
            ),
            (
                AudioDirection::Output,
                values.output_audio_endpoint.as_deref(),
            ),
        ]
    }

    /// A direction has no AudioEndpoint named, or the last reading lacks the one named.
    fn lacks_audio_endpoint(&self) -> bool {
        let endpoints = self.last_reading.as_deref().unwrap_or_default();
        self.named_audio_endpoints().iter().any(|(direction, id)| {
            !id.is_some_and(|id| audio::is_present(endpoints, *direction, id))
        })
    }

    /// The settings with the radio's own AudioEndpoint named for each direction that lacks one;
    /// none where that changes nothing.
    fn with_radios_own(&self, place: &RadioPlace) -> Option<Store> {
        let endpoints = self.last_reading.as_deref()?;
        let mut after = None;
        for (direction, id) in self.named_audio_endpoints() {
            if id.is_some_and(|id| audio::is_present(endpoints, direction, id)) {
                continue;
            }
            let Some(own) = audio::radios_own(endpoints, direction, place) else {
                continue;
            };
            let values = &mut after.get_or_insert_with(|| self.store.clone()).values;
            let named = match direction {
                AudioDirection::Input => &mut values.input_audio_endpoint,
                AudioDirection::Output => &mut values.output_audio_endpoint,
            };
            *named = Some(own.id.clone());
        }
        after
    }

    /// Keeps the settings' own choice of an AudioEndpoint, which advances no revision ('CL-005-07').
    fn keep_own_choice(&mut self, after: Store) {
        let kind = KeptPartKind::ShackSettings;
        let mut set_aside = self.unusable.clone();
        set_aside.retain(|unusable| *unusable == kind);
        let step = KeepStep::Parts {
            directory: self.directory.clone(),
            set_aside: set_aside.clone(),
            removed: Vec::new(),
            parts: after.part(kind, &[]).into_iter().collect(),
        };
        self.begin_step(None, step, after, set_aside);
    }

    fn take(&mut self, connection: SettingsConnection, request: SettingsRequest) {
        let ctx = Context {
            store: &self.store,
            shack: &*self.seams.shack,
            now_ms: self.seams.shack_time.current_time_ms(),
        };
        match decide(&ctx, connection, &request) {
            Err(refusal) => {
                let refused = SettingsRefused {
                    request,
                    reason: refusal.reason,
                    field: refusal.field,
                    what_runs: refusal.what_runs,
                };
                self.answer(connection, SettingsAnswer::Refused(refused));
            }
            Ok(Action::List) => self.start_listing(Some((connection, request))),
            Ok(Action::Create) => self.create_settings((connection, request)),
            Ok(Action::FetchMostWanted) => {
                let query = MostWantedQueryId(self.next_id());
                let timer = TimerId(self.next_id());
                self.seams
                    .most_wanted_list
                    .most_wanted_query(MostWantedQuery {
                        query,
                        source_url: MostWantedQuery::SOURCE_URL.to_owned(),
                        answer_max_seconds: MostWantedQuery::ANSWER_MAX_SECONDS,
                    });
                self.seams
                    .timer
                    .start_timer(timer, MostWantedQuery::ANSWER_MAX_SECONDS);
                self.busy = Some(Busy::MostWanted {
                    origin: (connection, request),
                    query,
                    timer,
                });
            }
            Ok(Action::FetchCountryFile) => {
                let query = CountryFileQueryId(self.next_id());
                let timer = TimerId(self.next_id());
                self.seams
                    .country_file
                    .country_file_query(CountryFileQuery {
                        query,
                        source_url: CountryFileQuery::SOURCE_URL.to_owned(),
                        answer_max_seconds: CountryFileQuery::ANSWER_MAX_SECONDS,
                    });
                self.seams
                    .timer
                    .start_timer(timer, CountryFileQuery::ANSWER_MAX_SECONDS);
                self.busy = Some(Busy::CountryFile {
                    origin: (connection, request),
                    query,
                    timer,
                });
            }
            Ok(Action::Keep {
                after,
                parts,
                directory,
            }) => {
                self.begin_keeping((connection, request), *after, &parts, directory);
            }
        }
    }

    /// Writes new settings, where the question for them is open ('CL-005-24').
    fn create_settings(&mut self, origin: Origin) {
        match self.store.values.settings_question {
            SettingsQuestion::None if self.missing => {
                self.fail(origin, SettingsFailure::StorageUnavailable, None);
            }
            SettingsQuestion::None => {
                let (connection, request) = origin;
                self.answer(connection, SettingsAnswer::Taken(SettingsTaken { request }));
            }
            SettingsQuestion::OtherDirectoryNamed => {
                self.fail(origin, SettingsFailure::SettingsNotCreated, None);
            }
            SettingsQuestion::Open => {
                let mut after = self.store.clone();
                after.values.settings_question = SettingsQuestion::None;
                after.values.question_directory = None;
                after.values.revision += 1;
                let step = KeepStep::NewSettings {
                    directory: self.directory.clone(),
                    shack_settings: Box::new(after.kept_shack_settings()),
                };
                self.begin_step(Some(origin), step, after, Vec::new());
            }
        }
    }

    /// Why a request that nothing refuses is not kept in this run: its directory is missing
    /// ('CL-005-01') or has no settings yet ('CL-005-24'). Excepted is a change of
    /// settingsDirectory alone.
    fn keeps_nothing(&self, request: &SettingsRequest) -> Option<SettingsFailure> {
        if names_directory_alone(request) {
            None
        } else if self.missing {
            Some(SettingsFailure::StorageUnavailable)
        } else if self.asks() {
            Some(SettingsFailure::SettingsNotCreated)
        } else {
            None
        }
    }

    fn asks(&self) -> bool {
        self.store.values.settings_question != SettingsQuestion::None
    }

    /// Keeps the parts of a change in one step, the parts that could not be used kept aside
    /// first, a part the change leaves without content taken away, and with `directory` the
    /// small file naming it and the settings written there where it holds none ('CL-005-02');
    /// the change is answered once all is kept, at once where there is nothing to do. With the
    /// directory missing every change fails but one of settingsDirectory alone, which keeps
    /// nothing in the missing directory; while the settings ask, that one keeps the small file
    /// alone.
    fn begin_keeping(
        &mut self,
        origin: Origin,
        mut after: Store,
        parts: &[KeptPartKind],
        directory: Option<Option<String>>,
    ) {
        if let Some(reason) = self.keeps_nothing(&origin.1) {
            self.fail(origin, reason, None);
            return;
        }
        if let (true, Some(directory)) = (self.asks(), &directory) {
            let path = self.seams.storage.absolute_path(directory.as_deref());
            after.values.settings_question = SettingsQuestion::OtherDirectoryNamed;
            after.values.question_directory = Some(path);
            let directory = directory.clone();
            let step = KeepStep::DirectoryName { directory };
            self.begin_step(Some(origin), step, after, Vec::new());
            return;
        }
        let parts = if self.missing { &[] } else { parts };
        let set_aside: Vec<KeptPartKind> = parts
            .iter()
            .copied()
            .filter(|kind| self.unusable.contains(kind))
            .collect();
        let current_parts: Vec<KeptPart> = parts
            .iter()
            .filter_map(|&kind| after.part(kind, &self.audio_last_names))
            .collect();
        let removed: Vec<KeptPartKind> = parts
            .iter()
            .copied()
            .filter(|&kind| {
                !set_aside.contains(&kind)
                    && after.part(kind, &self.audio_last_names).is_none()
                    && self.store.part(kind, &self.audio_last_names).is_some()
            })
            .collect();
        if directory.is_none()
            && set_aside.is_empty()
            && removed.is_empty()
            && current_parts.is_empty()
        {
            let (connection, request) = origin;
            self.answer(connection, SettingsAnswer::Taken(SettingsTaken { request }));
            return;
        }
        let step = match directory {
            None => KeepStep::Parts {
                directory: self.directory.clone(),
                set_aside: set_aside.clone(),
                removed,
                parts: current_parts,
            },
            Some(directory) => {
                let parts = if self.seams.storage.holds_settings(directory.as_deref()) {
                    Vec::new()
                } else {
                    after.all_parts(&self.audio_last_names)
                };
                KeepStep::SettingsDirectory {
                    directory,
                    parts,
                    current_directory: self.directory.clone(),
                    set_aside: set_aside.clone(),
                    current_parts,
                }
            }
        };
        self.begin_step(Some(origin), step, after, set_aside);
    }

    fn begin_step(
        &mut self,
        origin: Option<Origin>,
        step: KeepStep,
        after: Store,
        set_aside: Vec<KeptPartKind>,
    ) {
        // WSJT-X saves dialog edits on acceptance (Configuration.cpp) and main window
        // settings on close (MainWindow::closeEvent). Keep each change before answering
        // so an abrupt exit cannot lose a change the operator saw succeed.
        let keeping = self.keep(step);
        self.busy = Some(Busy::Keeping {
            origin,
            keeping,
            after: Box::new(after),
            set_aside,
        });
    }

    fn keep(&mut self, step: KeepStep) -> KeepingId {
        let keeping = KeepingId(self.next_id());
        self.seams.storage.keep(keeping, step);
        keeping
    }

    /// Keeps the end of the contest's selection, where the ContestFile in use at the start lacks
    /// the contest kept.
    fn keep_selection_end(&mut self) {
        if self.store.values.selection_end.is_none() {
            return;
        }
        let part = self.store.part(KeptPartKind::ShackSettings, &[]);
        let keeping = self.keep(KeepStep::Parts {
            directory: self.directory.clone(),
            set_aside: Vec::new(),
            removed: Vec::new(),
            parts: part.into_iter().collect(),
        });
        self.selection_end_keeping = Some(keeping);
    }

    /// Sends a read of the AudioEndpoints; the settings take no request until its list stands.
    fn start_listing(&mut self, origin: Option<Origin>) {
        let read = ReadId(self.next_id());
        let timer = TimerId(self.next_id());
        self.seams
            .pc_audio
            .read_audio_endpoints(ReadAudioEndpoints { read });
        self.seams
            .timer
            .start_timer(timer, ReadAudioEndpoints::ANSWER_MAX_SECONDS);
        self.busy = Some(Busy::Listing {
            origin,
            read,
            timer,
        });
    }

    /// The list stands: a ListAudioEndpoints is answered, and the next request taken.
    fn listed(&mut self, origin: Option<Origin>) {
        if let Some((connection, request)) = origin {
            self.answer(connection, SettingsAnswer::Taken(SettingsTaken { request }));
        }
        self.pump();
    }

    fn list_failed(&mut self, failure: AudioEndpointFailure) {
        self.last_reading = None;
        self.store.values.audio_endpoints = Vec::new();
        self.store.values.audio_endpoint_failure = Some(failure);
    }

    fn take_reading(&mut self, endpoints: Vec<ReadAudioEndpoint>) {
        if let Err(failure) = audio::list_of(&endpoints) {
            self.list_failed(failure);
            return;
        }
        self.last_reading = Some(endpoints);
        self.reading_is_new = true;
        self.renew_list();
    }

    /// The last known names and audioEndpoints, made anew from the last reading.
    fn renew_list(&mut self) {
        let Some(endpoints) = &self.last_reading else {
            return;
        };
        self.audio_last_names = audio::renewed_names(
            endpoints,
            &self.named_audio_endpoints(),
            &self.audio_last_names,
        );
        self.mark_list();
        self.keep_audio_last_names();
    }

    /// audioEndpoints made from the last list that did not fail, marked by radioPlace as it
    /// stands.
    fn mark_list(&mut self) {
        let Some(endpoints) = &self.last_reading else {
            return;
        };
        let place = self.seams.shack.radio_place();
        let named = self.named_audio_endpoints();
        let entries = audio::entries(endpoints, &named, &self.audio_last_names, place.as_ref());
        self.store.values.audio_endpoints = entries;
        self.store.values.audio_endpoint_failure = None;
    }

    /// Keeps audioLastNames where they differ from the kept ones, once no keeping of them is
    /// open; never in a missing directory, nor while the settings ask.
    fn keep_audio_last_names(&mut self) {
        if self.audio_keeping.is_some() {
            // Which names are the kept ones is known only once that keeping has ended.
            self.audio_renewed = true;
            return;
        }
        if self.missing || self.asks() || self.audio_last_names == self.kept_audio_last_names {
            return;
        }
        let names = self.audio_last_names.clone();
        let keeping = self.keep(KeepStep::Parts {
            directory: self.directory.clone(),
            set_aside: Vec::new(),
            removed: Vec::new(),
            parts: vec![KeptPart::AudioLastNames(names.clone())],
        });
        self.audio_keeping = Some((keeping, names));
    }

    fn audio_kept(&mut self, outcome: KeepOutcome) {
        let Some((_, names)) = self.audio_keeping.take() else {
            return;
        };
        if outcome == KeepOutcome::Kept {
            self.kept_audio_last_names = names;
        }
        if std::mem::take(&mut self.audio_renewed) {
            self.keep_audio_last_names();
        }
    }
}

/// The runDirectory of a run that took `directory`, `missing` where it could not be read
/// ('CL-005-01').
fn run_directory(directory: Option<&str>, missing: bool) -> RunDirectory {
    RunDirectory {
        path: directory.map(str::to_owned),
        missing,
    }
}

/// A SaveShack that names settingsDirectory and no other value.
fn names_directory_alone(request: &SettingsRequest) -> bool {
    matches!(request, SettingsRequest::SaveShack(save)
        if matches!(save.changes.as_slice(), [SettingChange::SettingsDirectory(_)]))
}
