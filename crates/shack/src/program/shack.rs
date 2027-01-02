//! The shack's thread: the Shack, the ShackSettings and the ShackUI. It starts and ends every other
//! thread of the program.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use wsjt_rust_bandpicture::{NameResolutionSeam, PskSpotsSeam};
use wsjt_rust_qso::FoxVerificationSeam;
use wsjt_rust_radiocontroller::{HaltCause, NamedAudioEndpoints};
use wsjt_rust_receive::DecoderPaceSeam;
use wsjt_rust_settings::{
    AudioEndpointsReading, CountryFileDownload, CountryFileSeam, HamlibRig, KeepOutcome, KeepingId,
    MostWantedDownload, MostWantedListSeam, OperatingStrategy, OperatingSystemRandom, PcAudioSeam,
    RadioPlace, SettingChange, SettingsAnswer, SettingsConnection, SettingsQuestion,
    SettingsRequest, SettingsSeams, SettingsValues, ShackAttribute, ShackSettings, StationLetter,
    StorageSeam, TimerId, TimerSeam,
};
use wsjt_rust_shacklog::LogFileRead;
use wsjt_rust_ui::{
    ActAnswer, ActId, AnswerItem, MostWantedListDate, ShackAct, ShackUI, ShackUISeams,
    ShackValue as UiValue,
};

use super::log::{LogFillers, LogStart};
use super::own_station::{settings_answer_item, StationStart};
use super::radio::RadioFillers;
use super::shared::{
    sleep_without_events, take_waiting, EndsAllAtPanic, LogValues, RadioValues, Seen, Settings,
    Shared, StationPlace, Told, PAUSE, PROGRAM_VERSION,
};
use super::uis::{ShackUiEnds, UiEnds, Uis};
use super::{log, own_station, radio, AnsweringFiller, Filler};
use crate::agent_link::AgentLink;
use crate::convert::Convert;
use crate::data_directory;
use crate::journal;
use crate::log_import::LogUpload;
use crate::operator_link::{
    source_commit, Answered, AppWindowSeam, ListenRefusalCode, Listening, OperatorLink,
    OperatorLinkSeams, UisSeam,
};
use crate::own_station::{letter_name, FIRST_OFFSET_HZ};
use crate::shack::{
    OtherShackSeam, PcSeams, PcSessionSeam, Shack, ShackLife, ShackSeams, ShackValue, ShackWindows,
    StartErrorSeam,
};
use crate::threads::{LogEvent, RadioEvent, ShackEvent, ShackThread, StationEvent, TransmitValues};

/// The wait for an event while a filler of the settings may answer, which no event wakes.
const ANSWER_PAUSE: Duration = Duration::from_millis(5);

/// The ends of the queues.
pub(super) struct Queued {
    pub shack: Receiver<ShackEvent>,
    pub radio: Receiver<RadioEvent>,
    pub log: Receiver<LogEvent>,
}

/// The runs of the shack, one after the other on its thread: the first at the program's start, each
/// other after a change of the callsign ('CL-005-09').
pub(super) struct Runs {
    fillers: Fillers,
    /// The PC, for the next run; none once no run follows.
    pc: Option<PcSeams>,
    /// Whether the next run is the program's start: the first alone is.
    program_starts: bool,
    ends_with_error: bool,
}

impl Runs {
    pub fn new(fillers: Fillers, data_directory: &Path) -> Self {
        let pc = PcSeams {
            other_shack: (fillers.shack.other_shack)(),
            pc_session: (fillers.shack.pc_session)(),
            start_error: (fillers.shack.start_error)(),
            windows: ShackWindows::new((fillers.shack.app_window)(), data_directory),
        };
        Self {
            fillers,
            pc: Some(pc),
            program_starts: true,
            ends_with_error: false,
        }
    }

    /// Whether the program ends with an error, as far as the start of the last run decides it.
    pub fn ends_with_error(&self) -> bool {
        self.ends_with_error
    }

    /// One run, until the shack has ended and every other thread of the run has; gives whether
    /// another follows.
    pub fn run(&mut self, shared: Arc<Shared>, queued: Queued) -> bool {
        let Some(pc) = self.pc.take() else {
            return false;
        };
        let shack = run(&shared, queued, &mut self.fillers, pc, self.program_starts);
        self.program_starts = false;
        self.ends_with_error = shack.ends_with_error();
        if shack.starts_again() && !shared.failed() {
            self.pc = Some(shack.into_pc());
        } else {
            let ended = journal::program_ended(self.ends_with_error || shared.failed());
            shared.journal.end(shared.journal_line(None, ended));
        }
        self.pc.is_some()
    }
}

/// A run of the shack; gives the Shack as it ended.
fn run(
    shared: &Arc<Shared>,
    queued: Queued,
    fillers: &mut Fillers,
    pc: PcSeams,
    program_starts: bool,
) -> Shack {
    let _ends_all = EndsAllAtPanic(Arc::clone(shared));
    let Queued {
        shack: events,
        radio: radio_events,
        log: log_events,
    } = queued;
    let ctx = Rc::new(Context::new(
        Arc::clone(shared),
        fillers.own_station.clone(),
    ));
    let mut shack = Shack::new(ShackSeams {
        radio_controller: Ends::of(&ctx),
        own_stations: Ends::of(&ctx),
        settings: Ends::of(&ctx),
        shack_log: Ends::of(&ctx),
        pc,
        passed_time: Box::new(shared.clock.clone()),
    });
    while shack.waits_for_pc() {
        sleep_without_events(shared, ShackThread::Shack, PAUSE);
        shared.thread_pace.before_events(ShackThread::Shack);
    }
    // Nothing reads the dataDirectory before it is ready, and no other shack works on it.
    if shack.life() != ShackLife::Ended
        && data_directory::make_ready(&shared.data_directory).is_err()
    {
        shack.data_directory_not_ready(&shared.data_directory);
    }
    if shack.life() == ShackLife::Ended {
        publish_life(shared, &shack);
        shared.end();
        shared.hub.end();
        return shack;
    }
    if program_starts {
        shared.to_journal(None, journal::program_started(PROGRAM_VERSION));
    }
    let (settings, answers) = make_settings(&ctx, &fillers.settings);
    let values = settings.values();
    let log_start = LogStart {
        folder: match &values.run_directory.path {
            Some(path) => PathBuf::from(path),
            None => shared.data_directory.clone(),
        },
        callsign: values.callsign.clone(),
    };
    ctx.settings.replace(Some(settings));
    shack.settings_read();
    let mut thread = ShackThreadParts::new(Rc::clone(&ctx), shack, answers);
    thread.settings_called();
    thread.show();

    let tls = (fillers.tls_cert.clone(), fillers.tls_key.clone());
    let settings = shared.settings();
    let link = match listen(shared, &settings.values, tls) {
        Ok(link) => {
            shared.origin.publish(Some(link.origin().to_owned()));
            announce(&link, fillers.standard_output.as_mut());
            thread.shack.listens(link.origin(), program_starts);
            shared.thread_pace.starts(ShackThread::Radio);
            shared.thread_pace.starts(ShackThread::Log);
            let others = [
                spawn("radio", {
                    let shared = Arc::clone(shared);
                    let fillers = fillers.radio.clone();
                    move || radio::run(shared, &radio_events, fillers)
                }),
                spawn("log", {
                    let shared = Arc::clone(shared);
                    let fillers = fillers.log.clone();
                    move || log::run(shared, &log_events, log_start, fillers)
                }),
            ];
            ctx.threads.borrow_mut().extend(others);
            Some(link)
        }
        Err(code) => {
            let standard_error = &mut fillers.standard_error;
            // Where nobody reads it, the exit code still tells.
            let _ = writeln!(standard_error, "{}", code_name(code));
            let _ = standard_error.flush();
            thread
                .shack
                .listener_refused(code, &settings.values.web_bind);
            None
        }
    };

    while !shared.ended() && !thread.round(&events) {}

    shared.end();
    shared.hub.end();
    if let Some(link) = link {
        thread.shack.listens_no_longer();
        link.end();
        while thread.shack.closes_windows() {
            sleep_without_events(shared, ShackThread::Shack, PAUSE);
            shared.thread_pace.before_events(ShackThread::Shack);
        }
    }
    let own_stations = ctx.station_threads.take().into_iter();
    let own_stations = own_stations.map(|(_, thread)| thread);
    for thread in ctx.threads.take().into_iter().chain(own_stations) {
        // A panic of it stands in `Shared::failed`.
        let _ = thread.join();
    }
    ctx.settings.take();
    thread.shack
}

/// What the program was given but its clocks, by who takes it.
pub(super) struct Fillers {
    pub shack: ShackFillers,
    pub settings: SettingsFillers,
    pub own_station: StationFillers,
    pub radio: RadioFillers,
    pub log: LogFillers,
    pub tls_cert: Option<OsString>,
    pub tls_key: Option<OsString>,
    pub standard_output: Box<dyn Write + Send>,
    pub standard_error: Box<dyn Write + Send>,
}

pub(super) struct ShackFillers {
    pub other_shack: Filler<dyn OtherShackSeam>,
    pub pc_session: Filler<dyn PcSessionSeam>,
    pub start_error: Filler<dyn StartErrorSeam>,
    pub app_window: Filler<dyn AppWindowSeam>,
}

pub(super) struct SettingsFillers {
    pub timer: AnsweringFiller<dyn TimerSeam, TimerId>,
    pub storage: AnsweringFiller<dyn StorageSeam, (KeepingId, KeepOutcome)>,
    pub pc_audio: AnsweringFiller<dyn PcAudioSeam, AudioEndpointsReading>,
    pub most_wanted_list: AnsweringFiller<dyn MostWantedListSeam, MostWantedDownload>,
    pub country_file: AnsweringFiller<dyn CountryFileSeam, CountryFileDownload>,
}

#[derive(Clone)]
pub(super) struct StationFillers {
    pub decoder_pace: Arc<dyn DecoderPaceSeam>,
    pub psk_spots: Filler<dyn PskSpotsSeam>,
    pub name_resolution: Arc<dyn NameResolutionSeam>,
    pub fox_verification: Filler<dyn FoxVerificationSeam>,
}

pub(super) fn spawn<T: Send + 'static>(
    name: &str,
    run: impl FnOnce() -> T + Send + 'static,
) -> JoinHandle<T> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(run)
        .expect("the PC starts the threads of the program")
}

fn publish_life(shared: &Shared, shack: &Shack) {
    let life = (shack.life(), shack.start_refusal());
    if *shared.life.read() != life {
        shared.life.publish(life);
    }
}

fn listen(
    shared: &Arc<Shared>,
    settings: &SettingsValues,
    (tls_cert, tls_key): (Option<OsString>, Option<OsString>),
) -> Result<OperatorLink, ListenRefusalCode> {
    let uis: Arc<dyn UisSeam> = Arc::new(Uis(Arc::clone(shared)));
    let log_upload = Arc::new(LogUpload::new(Arc::clone(&uis), shared.clock.passed_time()));
    OperatorLink::listen(
        Listening {
            web_bind: settings.web_bind.clone(),
            web_origin: settings.web_origin.clone(),
            tls_cert,
            tls_key,
            data_directory: shared.data_directory.clone(),
        },
        OperatorLinkSeams {
            agent_link: AgentLink::new(Arc::clone(&uis), Arc::clone(&log_upload)),
            uis,
            log_upload,
            shack_time: Box::new(shared.clock.clone()),
            passed_time: shared.clock.passed_time(),
            source_commit: source_commit(option_env!("WSJT_RUST_SOURCE_COMMIT")),
        },
    )
    .map_err(|refusal| refusal.code)
}

/// The bound address and the origin can differ when the operator names a web origin.
fn announce(link: &OperatorLink, standard_output: &mut dyn Write) {
    // Without a reader they are lost ('CL-005-23').
    let _ = writeln!(standard_output, "wsjt-rust address {}", link.address());
    let _ = writeln!(standard_output, "wsjt-rust listening {}", link.origin());
    let _ = standard_output.flush();
}

/// The listener refusal code for callers reading standard error.
fn code_name(code: ListenRefusalCode) -> &'static str {
    match code {
        ListenRefusalCode::InvalidRuntimeConfiguration => "invalidRuntimeConfiguration",
        ListenRefusalCode::ResourceUnavailable => "resourceUnavailable",
        ListenRefusalCode::EndpointInUse => "endpointInUse",
    }
}

/// The answers of the settings' fillers.
struct Answers {
    timer: Receiver<TimerId>,
    kept: Receiver<(KeepingId, KeepOutcome)>,
    pc_audio: Receiver<AudioEndpointsReading>,
    most_wanted_list: Receiver<MostWantedDownload>,
    country_file: Receiver<CountryFileDownload>,
}

impl Answers {
    /// An answer comes before the timer that would give it up.
    fn take(&self) -> Vec<ShackEvent> {
        let kept = self.kept.try_iter();
        kept.map(|(keeping, outcome)| ShackEvent::Kept(keeping, outcome))
            .chain(
                self.pc_audio
                    .try_iter()
                    .map(ShackEvent::AudioEndpointsReading),
            )
            .chain(
                self.most_wanted_list
                    .try_iter()
                    .map(ShackEvent::MostWantedDownload),
            )
            .chain(
                self.country_file
                    .try_iter()
                    .map(ShackEvent::CountryFileDownload),
            )
            .chain(self.timer.try_iter().map(ShackEvent::TimerElapsed))
            .collect()
    }
}

fn make_settings(ctx: &Rc<Context>, fillers: &SettingsFillers) -> (ShackSettings, Answers) {
    let (to_timer, timer) = channel();
    let (to_kept, kept) = channel();
    let (to_pc_audio, pc_audio) = channel();
    let (to_most_wanted_list, most_wanted_list) = channel();
    let (to_country_file, country_file) = channel();
    let settings = ShackSettings::new(SettingsSeams {
        settings_port: Ends::of(ctx),
        shack: Ends::of(ctx),
        shack_time: Box::new(ctx.shared.clock.clone()),
        pc_audio: (fillers.pc_audio)(to_pc_audio),
        most_wanted_list: (fillers.most_wanted_list)(to_most_wanted_list),
        country_file: (fillers.country_file)(to_country_file),
        storage: (fillers.storage)(to_kept),
        timer: (fillers.timer)(to_timer),
        random: Box::new(OperatingSystemRandom),
    });
    let answers = Answers {
        timer,
        kept,
        pc_audio,
        most_wanted_list,
        country_file,
    };
    (settings, answers)
}

/// What the ends of the shack and of the settings reach.
struct Context {
    shared: Arc<Shared>,
    station_fillers: StationFillers,
    settings: RefCell<Option<ShackSettings>>,
    settings_answers: RefCell<Vec<(SettingsConnection, SettingsAnswer)>>,
    /// The emergency halts of the radio thread that the shack has followed: the HaltTransmitters
    /// given and the HaltCauseSeen taken.
    halts_followed: Cell<u64>,
    /// Whether every OwnStation was in shutdown before this round took its events, which then hold
    /// all the OwnStations handed over.
    all_in_shutdown: Cell<bool>,
    /// The radio thread and the log thread.
    threads: RefCell<Vec<JoinHandle<()>>>,
    /// The last thread of each letter, which waits for the one before it.
    station_threads: RefCell<Vec<(StationLetter, JoinHandle<()>)>>,
}

impl Context {
    fn new(shared: Arc<Shared>, station_fillers: StationFillers) -> Self {
        Self {
            shared,
            station_fillers,
            settings: RefCell::default(),
            settings_answers: RefCell::default(),
            halts_followed: Cell::new(0),
            all_in_shutdown: Cell::new(false),
            threads: RefCell::default(),
            station_threads: RefCell::default(),
        }
    }

    fn radio<V>(&self, read: impl FnOnce(&RadioValues) -> V) -> Option<V> {
        self.shared.radio.read().as_ref().as_ref().map(read)
    }

    fn follow_halt(&self) {
        self.halts_followed.set(self.halts_followed.get() + 1);
    }

    fn to_stations(&self, event: impl Fn() -> StationEvent) {
        for place in self.shared.own_stations.all() {
            let _ = place.events.send(event());
        }
    }

    /// The thread that had the letter, for the next one.
    fn take_station_thread(&self, letter: StationLetter) -> Option<JoinHandle<()>> {
        let mut threads = self.station_threads.borrow_mut();
        let place = threads.iter().position(|(of, _)| *of == letter)?;
        Some(threads.swap_remove(place).1)
    }
}

/// The CodeSeams of the Shack and of the ShackSettings.
struct Ends(Rc<Context>);

impl Ends {
    fn of(ctx: &Rc<Context>) -> Box<Self> {
        Box::new(Self(Rc::clone(ctx)))
    }
}

impl crate::shack::RadioControllerSeam for Ends {
    fn halt_transmitter(&mut self) {
        let _ = self.0.shared.to_radio.send(RadioEvent::HaltTransmitter);
        self.0.follow_halt();
    }

    fn shack_ends(&mut self) {
        let _ = self.0.shared.to_radio.send(RadioEvent::ShackEnds);
    }

    fn slices_offered(&self) -> i64 {
        self.0.radio(|radio| radio.slices_offered).unwrap_or(0)
    }

    /// Only a link closed for the shack's end counts, not one closed before the radio thread had
    /// the order.
    fn link_closed(&self) -> bool {
        self.0
            .radio(|radio| radio.shack_ends_taken && radio.link_closed)
            .unwrap_or(false)
    }
}

impl crate::shack::StationsSeam for Ends {
    fn add_station(&mut self, letter: StationLetter) {
        let ctx = &self.0;
        let shared = &ctx.shared;
        let (to_station, events) = channel();
        let halts = ctx.halts_followed.get();
        let tx_offset_hz = shared
            .settings()
            .record(letter)
            .and_then(|record| record.tx_offset_hz)
            .unwrap_or(FIRST_OFFSET_HZ);
        let place = Arc::new(StationPlace::new(
            to_station,
            TransmitValues {
                halts,
                tx_offset_hz: tx_offset_hz as f64,
                on_air: false,
                refusal: None,
                transmitter_refusal: None,
                tune_on: false,
                tune_remaining_seconds: 0,
                period_gone_pct: 0,
            },
        ));
        let start = StationStart {
            letter,
            place: Arc::clone(&place),
            halts,
            before: ctx.take_station_thread(letter),
            decoder_pace: Arc::clone(&ctx.station_fillers.decoder_pace),
            psk_spots: Arc::clone(&ctx.station_fillers.psk_spots),
            name_resolution: Arc::clone(&ctx.station_fillers.name_resolution),
            fox_verification: Arc::clone(&ctx.station_fillers.fox_verification),
        };
        shared.own_stations.set(letter, Some(place));
        shared.hub.own_station(letter, true);
        shared.thread_pace.starts(ShackThread::OwnStation(letter));
        let thread = spawn(&format!("station {}", letter_name(letter)), {
            let shared = Arc::clone(shared);
            move || own_station::run(shared, &events, start)
        });
        ctx.station_threads.borrow_mut().push((letter, thread));
    }

    fn end_station(&mut self, letter: StationLetter) {
        let shared = &self.0.shared;
        if let Some(place) = shared.own_stations.set(letter, None) {
            place.end();
        }
        shared.hub.own_station(letter, false);
    }

    fn emergency_halt(&mut self, halt_cause: HaltCause) {
        self.0
            .to_stations(|| StationEvent::EmergencyHalt(halt_cause));
    }

    fn shut_down_station(&mut self) {
        self.0.to_stations(|| StationEvent::ShutDownStation);
    }

    fn all_in_shutdown(&self) -> bool {
        self.0.all_in_shutdown.get()
    }
}

impl crate::shack::SettingsSeam for Ends {
    fn saving(&self) -> bool {
        self.0
            .settings
            .borrow()
            .as_ref()
            .is_some_and(ShackSettings::saving)
    }

    fn callsign(&self) -> String {
        let settings = self.0.settings.borrow();
        let values = settings.as_ref().expect(SETTINGS_THERE).values();
        values.callsign.clone()
    }

    fn settings_question(&self) -> SettingsQuestion {
        let settings = self.0.settings.borrow();
        let settings = settings.as_ref().expect(SETTINGS_THERE);
        settings.values().settings_question
    }
}

impl crate::shack::ShackLogSeam for Ends {
    fn log_file_read(&self) -> Option<LogFileRead> {
        self.0.shared.log.read().log_file_read
    }

    fn unusable_log_file(&self) -> Option<PathBuf> {
        self.0.shared.log.read().unusable_log_file.clone()
    }

    fn lotw_upload_done(&self) -> bool {
        self.0.shared.log.read().lotw_upload_done
    }

    fn shack_ends(&mut self) {
        let _ = self.0.shared.to_log.send(LogEvent::ShackEnds);
    }
}

impl wsjt_rust_settings::SettingsPortSeam for Ends {
    fn answer(&mut self, connection: SettingsConnection, answer: SettingsAnswer) {
        self.0
            .settings_answers
            .borrow_mut()
            .push((connection, answer));
    }
}

// WSJT-X nominalFrequencyChangeAllowed guards a transmission or Tune, and a rig edit
// can reopen the rig. Reopening here takes every slice away. Settings needs the activity
// of every OwnStation to refuse an unsafe change, even one requested from an idle OwnStation.
impl wsjt_rust_settings::ShackSeam for Ends {
    fn auto_on_at_stations(&self) -> Vec<bool> {
        self.0
            .shared
            .own_stations
            .read(|own_station| own_station.auto_on)
    }

    fn qso_active_at_stations(&self) -> Vec<bool> {
        self.0
            .shared
            .own_stations
            .read(|own_station| own_station.qso_active)
    }

    fn on_air_at_stations(&self) -> Vec<bool> {
        let own_stations = &self.0.shared.own_stations;
        own_stations.read_transmit(|transmit| transmit.on_air)
    }

    fn tune_on_at_stations(&self) -> Vec<bool> {
        let own_stations = &self.0.shared.own_stations;
        own_stations.read_transmit(|transmit| transmit.tune_on)
    }

    fn slices_offered(&self) -> i64 {
        self.0.radio(|radio| radio.slices_offered).unwrap_or(0)
    }

    fn hamlib_rigs(&self) -> Vec<HamlibRig> {
        self.0
            .radio(|radio| radio.hamlib_rigs.to_vec())
            .unwrap_or_default()
    }

    fn radio_place(&self) -> Option<RadioPlace> {
        self.0.radio(|radio| radio.radio_place.clone()).flatten()
    }

    fn selected_strategies(&self) -> Vec<OperatingStrategy> {
        self.0
            .shared
            .own_stations
            .read(|own_station| own_station.selected_strategy.clone())
    }
}

struct ShackThreadParts {
    ctx: Rc<Context>,
    shack: Shack,
    ui: ShackUI,
    ui_ends: Rc<UiEnds<ShackAct, UiValue>>,
    answers: Answers,
    /// The requests at shackSettingsUI, answered in their order.
    settings_acts: VecDeque<ActId>,
    shack_closing: bool,
    /// What the settings were last told of the radio controller.
    hamlib_rigs_told: Option<Arc<Vec<HamlibRig>>>,
    radio_place_told: Option<RadioPlace>,
    shack_values_told: Told<UiValue>,
    settings_values_told: Told<UiValue>,
    radio_values_told: Told<UiValue>,
    log_values_told: Told<UiValue>,
    /// What was last published of the settings, the radio controller and the shack log, as shown.
    settings_seen: Seen<Settings>,
    radio_seen: Seen<Option<RadioValues>>,
    log_seen: Seen<LogValues>,
}

impl ShackThreadParts {
    fn new(ctx: Rc<Context>, shack: Shack, answers: Answers) -> Self {
        let ui_ends = Rc::new(UiEnds::default());
        Self {
            ctx,
            shack,
            ui: ShackUI::new(ShackUISeams {
                owners: Box::new(ShackUiEnds(Rc::clone(&ui_ends))),
                links: Box::new(ShackUiEnds(Rc::clone(&ui_ends))),
            }),
            ui_ends,
            answers,
            settings_acts: VecDeque::new(),
            shack_closing: false,
            hamlib_rigs_told: None,
            radio_place_told: None,
            shack_values_told: Told::default(),
            settings_values_told: Told::default(),
            radio_values_told: Told::default(),
            log_values_told: Told::default(),
            settings_seen: Seen::default(),
            radio_seen: Seen::default(),
            log_seen: Seen::default(),
        }
    }

    /// Takes what waits and runs the shack; gives whether it has ended.
    fn round(&mut self, events: &Receiver<ShackEvent>) -> bool {
        let shared = Arc::clone(&self.ctx.shared);
        shared.thread_pace.before_events(ShackThread::Shack);
        let own_stations = &shared.own_stations;
        self.ctx.all_in_shutdown.set(
            own_stations
                .read(|own_station| own_station.in_shutdown)
                .len()
                == own_stations.all().len()
                && own_stations
                    .read(|own_station| own_station.in_shutdown)
                    .into_iter()
                    .all(|in_shutdown| in_shutdown),
        );
        let pause = if self.settings(ShackSettings::saving) {
            ANSWER_PAUSE
        } else {
            PAUSE
        };
        let mut waiting = take_waiting(&shared, ShackThread::Shack, events, pause);
        waiting.extend(self.answers.take());
        for event in halts_first(waiting) {
            self.take(event);
        }
        for value in self.shack.run() {
            match value {
                ShackValue::ShackClosing(shack_closing) => self.shack_closing = shack_closing,
                ShackValue::ShackInService(in_service) => {
                    let _ = shared.to_radio.send(RadioEvent::ShackInService(in_service));
                    let _ = shared.to_log.send(LogEvent::ShackInService(in_service));
                }
            }
        }
        publish_life(&shared, &self.shack);
        self.show();
        self.shack.life() == ShackLife::Ended
    }

    fn settings<V>(&self, read: impl FnOnce(&ShackSettings) -> V) -> V {
        read(self.ctx.settings.borrow().as_ref().expect(SETTINGS_THERE))
    }

    fn at_settings(&mut self, call: impl FnOnce(&mut ShackSettings)) {
        call(
            self.ctx
                .settings
                .borrow_mut()
                .as_mut()
                .expect(SETTINGS_THERE),
        );
        self.settings_called();
    }

    fn take(&mut self, event: ShackEvent) {
        match event {
            ShackEvent::EmergencyHaltRequest => self.shack.emergency_halt_request(),
            ShackEvent::HaltCauseSeen(halt_cause) => {
                self.ctx.follow_halt();
                self.shack.halt_cause_seen(halt_cause);
            }
            ShackEvent::Act(act, answered) => self.take_act(act, answered),
            ShackEvent::SettingsRequest(connection, request) => {
                self.at_settings(|settings| settings.request(connection, request));
            }
            ShackEvent::LogAnswer(id, item) => self.answer(id, item),
            ShackEvent::RadioChanged => self.radio_changed(),
            // The round after the events reads them.
            ShackEvent::LogChanged(_)
            | ShackEvent::StationChanged(_)
            | ShackEvent::PcSessionEnds => {}
            ShackEvent::AudioEndpointsReading(reading) => {
                self.at_settings(|settings| settings.audio_endpoints_reading(reading));
            }
            ShackEvent::MostWantedDownload(download) => {
                self.at_settings(|settings| settings.most_wanted_download(download));
            }
            ShackEvent::CountryFileDownload(download) => {
                self.at_settings(|settings| settings.country_file_download(download));
            }
            ShackEvent::Kept(keeping, outcome) => {
                self.at_settings(|settings| settings.kept(keeping, outcome));
            }
            ShackEvent::TimerElapsed(timer) => {
                self.at_settings(|settings| settings.timer_elapsed(timer));
            }
        }
    }

    fn radio_changed(&mut self) {
        let Some((rigs, place)) = self
            .ctx
            .radio(|radio| (Arc::clone(&radio.hamlib_rigs), radio.radio_place.clone()))
        else {
            return;
        };
        let same_rigs = matches!(&self.hamlib_rigs_told, Some(told) if Arc::ptr_eq(told, &rigs));
        if !same_rigs {
            self.hamlib_rigs_told = Some(rigs);
            self.at_settings(|settings| settings.shack_changed(ShackAttribute::HamlibRigs));
        }
        if self.radio_place_told != place {
            self.radio_place_told = place;
            self.at_settings(|settings| settings.shack_changed(ShackAttribute::RadioPlace));
        }
    }

    /// Publishes the settings a call changed, tells whoever reads them, and then gives the answers
    /// of the call.
    fn settings_called(&mut self) {
        let answers = self.ctx.settings_answers.take();
        let shared = Arc::clone(&self.ctx.shared);
        let named = named_audio_endpoints(&answers);
        let before = shared.settings.read();
        let before = before.as_ref().as_ref();
        let now = self.settings(|settings| {
            let values = settings.values();
            match before {
                Some(before) if before.values == *values => None,
                _ => Some(Arc::new(Settings {
                    country_file: match before {
                        Some(before)
                            if before.values.country_file_in_use == values.country_file_in_use =>
                        {
                            Arc::clone(&before.country_file)
                        }
                        _ => Arc::new(values.country_file_in_use.clone().convert()),
                    },
                    values: values.clone(),
                })),
            }
        });
        if let Some(now) = &now {
            shared.settings.publish(Some(Arc::clone(now)));
        }
        // Before the first publishing no other thread is there.
        if let Some(before) = before {
            let now = now.as_ref().unwrap_or(before);
            let of_radio_controller = now.of_radio_controller();
            if of_radio_controller != before.of_radio_controller()
                || named != NamedAudioEndpoints::default()
            {
                let _ = shared.to_radio.send(RadioEvent::SettingsChanged {
                    settings: Box::new(of_radio_controller),
                    named,
                });
            }
            self.tell_settings(&before.values, &now.values, !Arc::ptr_eq(before, now));
        }
        for (connection, answer) in answers {
            self.settings_answer(connection, answer);
        }
    }

    fn tell_settings(&self, before: &SettingsValues, now: &SettingsValues, changed: bool) {
        if !changed {
            return;
        }
        let shared = &self.ctx.shared;
        if now.udp_targets != before.udp_targets {
            let _ = shared.to_log.send(LogEvent::UdpTargetsChanged);
        }
        if now.selected_contest != before.selected_contest
            || now.contest_selected_at != before.contest_selected_at
        {
            let _ = shared.to_log.send(LogEvent::ContestSelectionChanged {
                selected_contest: now.selected_contest.clone().map(Box::new),
                contest_selected_at: now.contest_selected_at.clone(),
            });
        }
        self.ctx.to_stations(|| StationEvent::SettingsChanged);
    }

    fn settings_answer(&mut self, connection: SettingsConnection, answer: SettingsAnswer) {
        match connection {
            SettingsConnection::ShackSettingsUI => {
                if let Some(id) = self.settings_acts.pop_front() {
                    self.answer(id, settings_answer_item(answer));
                }
            }
            SettingsConnection::SettingsUI(letter)
            | SettingsConnection::StationSettings(letter)
            | SettingsConnection::RankingSettings(letter)
            | SettingsConnection::QsoSettings(letter)
            | SettingsConnection::AutoSettings(letter)
            | SettingsConnection::ReceiveSettings(letter)
            | SettingsConnection::BandPictureSettings(letter) => {
                let own_stations = &self.ctx.shared.own_stations;
                own_stations.send(letter, StationEvent::SettingsAnswer(connection, answer));
            }
            // Neither takes an answer.
            SettingsConnection::RadioControllerSettings | SettingsConnection::ShackLogSettings => {}
        }
    }

    fn answer(&mut self, id: ActId, item: AnswerItem) {
        self.ui.act_answered(id, ActAnswer::Item(Box::new(item)));
    }

    fn take_act(&mut self, act: ShackAct, answered: Answered) {
        let id = self.ctx.shared.draw_act();
        self.ui_ends.begun(id, answered);
        self.ui.act(id, act);
        loop {
            let asked = self.ui_ends.asked.borrow_mut().pop_front();
            let Some((id, act)) = asked else {
                break;
            };
            if self.carry_out(id, act) {
                self.ui.act_answered(id, ActAnswer::Given);
            }
        }
    }

    /// Gives the act to its owner; gives whether the owner answers it with no item of its own.
    fn carry_out(&mut self, id: ActId, act: ShackAct) -> bool {
        let to_radio = |event| {
            let _ = self.ctx.shared.to_radio.send(event);
            true
        };
        let to_log = |event| {
            let _ = self.ctx.shared.to_log.send(event);
            false
        };
        let request = match act {
            ShackAct::EmergencyHaltRequest(_) => {
                self.shack.emergency_halt_request();
                return true;
            }
            ShackAct::ShackCloseAnswer(shack_close_answer) => {
                self.shack.shack_close_answer(shack_close_answer);
                return true;
            }
            ShackAct::SetAudioDrive(set) => return to_radio(RadioEvent::SetAudioDrive(set)),
            ShackAct::SetTxPower(set) => return to_radio(RadioEvent::SetTxPower(set)),
            ShackAct::SliceLostAnswer(answer) => {
                return to_radio(RadioEvent::SliceLostAnswer(answer));
            }
            ShackAct::ExportCabrillo(export) => {
                return to_log(LogEvent::ExportCabrillo(id, export));
            }
            ShackAct::ExportLog(export) => return to_log(LogEvent::ExportLog(id, export)),
            ShackAct::LogImport(import) => return to_log(LogEvent::LogImport(id, import)),
            ShackAct::ListAudioEndpoints(list) => SettingsRequest::ListAudioEndpoints(list),
            ShackAct::CreateSettings(create) => SettingsRequest::CreateSettings(create),
            ShackAct::SaveShack(save) => SettingsRequest::SaveShack(save),
            ShackAct::CreateEntry(create) => SettingsRequest::CreateEntry(create),
            ShackAct::UpdateEntry(update) => SettingsRequest::UpdateEntry(update),
            ShackAct::DeleteEntry(delete) => SettingsRequest::DeleteEntry(delete),
            ShackAct::ResetFrequencies(reset) => SettingsRequest::ResetFrequencies(reset),
            ShackAct::ReplaceContestFile(replace) => SettingsRequest::ReplaceContestFile(replace),
            ShackAct::UseShippedContests(shipped) => SettingsRequest::UseShippedContests(shipped),
            ShackAct::UpdateMostWanted(update) => SettingsRequest::UpdateMostWanted(update),
            ShackAct::UpdateCountryFile(update) => SettingsRequest::UpdateCountryFile(update),
        };
        self.settings_acts.push_back(id);
        self.at_settings(|settings| {
            settings.request(SettingsConnection::ShackSettingsUI, request);
        });
        false
    }

    /// Gives the ShackUI what changed, the links what it shows, and then each act its answer.
    fn show(&mut self) {
        let shared = Arc::clone(&self.ctx.shared);
        let mut changes = self.shack_values_told.changes(self.shack_values());
        // What was published once is made into the values of the ShackUI once.
        let settings = shared.settings();
        if self.settings_seen.is_new(&settings) {
            changes.extend(
                self.settings_values_told
                    .changes(settings_values(&settings.values)),
            );
        }
        let radio = shared.radio.read();
        if self.radio_seen.is_new(&radio) {
            if let Some(radio) = radio.as_ref() {
                changes.extend(self.radio_values_told.changes(radio_values(radio)));
            }
        }
        let log = shared.log.read();
        if self.log_seen.is_new(&log) {
            changes.extend(self.log_values_told.changes(log_values(&log)));
        }
        for value in changes {
            self.ui.value(value);
        }
        shared.hub.shack_changed(self.ui_ends.shown.take());
        self.ui_ends.give_answers();
    }

    /// The shack time is given once a second, at the first look at which its second is another.
    fn shack_values(&self) -> Vec<UiValue> {
        let clock = &self.ctx.shared.clock;
        let now = clock.current_time();
        let same_second = self.shack_values_told.find(|value| match value {
            UiValue::CurrentTimeMs(told) if told.0.div_euclid(1000) == now.0.div_euclid(1000) => {
                Some(*told)
            }
            _ => None,
        });
        vec![
            UiValue::ShackClosing(self.shack_closing),
            UiValue::CurrentTimeMs(same_second.unwrap_or(now)),
            UiValue::TimeCondition(clock.time_condition().time_condition),
        ]
    }
}

const SETTINGS_THERE: &str = "the settings are there from before the first round to the last";

/// The events in their order, but every emergency halt before all others.
fn halts_first(mut events: Vec<ShackEvent>) -> Vec<ShackEvent> {
    events.sort_by_key(|event| {
        !matches!(
            event,
            ShackEvent::EmergencyHaltRequest
                | ShackEvent::HaltCauseSeen(_)
                | ShackEvent::Act(ShackAct::EmergencyHaltRequest(_), _)
        )
    });
    events
}

/// The AudioEndpoints that the SaveShacks taken name.
fn named_audio_endpoints(answers: &[(SettingsConnection, SettingsAnswer)]) -> NamedAudioEndpoints {
    let mut named = NamedAudioEndpoints::default();
    for (_, answer) in answers {
        let SettingsAnswer::Taken(taken) = answer else {
            continue;
        };
        if let SettingsRequest::SaveShack(save_shack) = &taken.request {
            for change in &save_shack.changes {
                named.input |= matches!(change, SettingChange::InputAudioEndpoint(_));
                named.output |= matches!(change, SettingChange::OutputAudioEndpoint(_));
            }
        }
    }
    named
}

/// The settings the ShackUI shows ('CL-003-08').
fn settings_values(values: &SettingsValues) -> Vec<UiValue> {
    let values = values.clone();
    vec![
        UiValue::Callsign(values.callsign),
        UiValue::GridLocator(values.grid_locator),
        UiValue::OperatingStrategies(values.operating_strategies),
        UiValue::Contests(values.contests),
        UiValue::SelectedContest(Box::new(values.selected_contest)),
        UiValue::ContestSelectedAt(values.contest_selected_at),
        UiValue::SelectionEnd(values.selection_end),
        UiValue::WorkingFrequencies(values.working_frequencies),
        UiValue::AnswerCallers(values.answer_callers),
        UiValue::FoxVerificationUrl(values.fox_verification_url),
        UiValue::EnableAp(values.enable_ap),
        UiValue::DecodeDepth(values.decode_depth),
        UiValue::SuperFoxTolerance(values.super_fox_tolerance),
        UiValue::Split(values.split),
        UiValue::RememberTuneLevel(values.remember_tune_level),
        UiValue::MostWantedListInUse(
            values
                .most_wanted_list_in_use
                .map(|list| MostWantedListDate { date: list.date }),
        ),
        UiValue::ShackContinent(values.shack_continent),
        UiValue::CqWords(values.cq_words),
        UiValue::CabrilloHeader(Box::new(values.cabrillo_header)),
        UiValue::OperatorCallsign(values.operator_callsign),
        UiValue::QsoComment(values.qso_comment),
        UiValue::RetainQsoComment(values.retain_qso_comment),
        UiValue::RetainTxPower(values.retain_tx_power),
        UiValue::RetainPropagationMode(values.retain_propagation_mode),
        UiValue::Radio(values.radio),
        UiValue::SliceCount(values.slice_count),
        UiValue::GuiClient(values.gui_client),
        UiValue::StationUIPlaces(values.station_ui_places),
        UiValue::StationUIShown(values.station_ui_shown),
        UiValue::SettingsDirectory(values.settings_directory),
        UiValue::RunDirectory(values.run_directory),
        UiValue::SettingsQuestion(values.settings_question),
        UiValue::QuestionDirectory(values.question_directory),
        UiValue::DisplaySettings(values.display_settings),
        UiValue::PskSpotsRead(values.psk_spots_read),
        UiValue::PskSpotsBroker(values.psk_spots_broker),
        UiValue::ReceptionReportsSent(values.reception_reports_sent),
        UiValue::Revision(values.revision),
        UiValue::StrategiesRevision(values.strategies_revision),
        UiValue::UnusableSaved(values.unusable_saved),
        UiValue::MostWantedAttribution(values.most_wanted_attribution),
        UiValue::CountryFileStatus(values.country_file_status),
        UiValue::InputAudioEndpoint(values.input_audio_endpoint),
        UiValue::OutputAudioEndpoint(values.output_audio_endpoint),
        UiValue::AudioEndpoints(values.audio_endpoints),
        UiValue::AudioEndpointFailure(values.audio_endpoint_failure),
        UiValue::FlexRadioAddress(values.flex_radio_address),
        UiValue::FlexDiscoveryAddress(values.flex_discovery_address),
        UiValue::FlexRegisterPort(values.flex_register_port),
        UiValue::UdpTargets(values.udp_targets),
        UiValue::TqslPath(values.tqsl_path),
        UiValue::LotwStationLocations(values.lotw_station_locations),
        UiValue::WebBind(values.web_bind),
        UiValue::WebOrigin(values.web_origin),
    ]
}

/// What the ShackUI shows of the radio controller and of the transmitter twin.
fn radio_values(radio: &RadioValues) -> Vec<UiValue> {
    let transmitter = radio.transmitter_twin.clone();
    vec![
        UiValue::AudioDrives(transmitter.audio_drives),
        UiValue::ToneLevel(transmitter.tone_level),
        UiValue::TuneLevels(transmitter.tune_levels),
        UiValue::TxPowers(transmitter.tx_powers),
        UiValue::LevelMode(transmitter.level_mode),
        UiValue::Finding(transmitter.finding),
        UiValue::Result(transmitter.result),
        UiValue::Meters(transmitter.meters),
        UiValue::Warnings(transmitter.warnings),
        UiValue::RadioNotReady(transmitter.radio_not_ready),
        UiValue::RetryAfterMs(radio.retry_after_ms),
        UiValue::RadioFound(radio.radio_found.clone()),
        UiValue::RadioDiffers(radio.radio_differs),
        UiValue::NoRadio(radio.no_radio),
        UiValue::SlicesOffered(radio.slices_offered),
        UiValue::AttachedLetters(radio.attached_letters.clone().convert()),
        UiValue::SlicesLost(radio.slices_lost.clone()),
    ]
}

/// What the ShackUI shows of the shack log.
fn log_values(log: &LogValues) -> Vec<UiValue> {
    vec![
        UiValue::LotwUploadFailures(log.lotw_upload_failures.clone()),
        UiValue::LogsWithoutStationLocation(log.logs_without_station_location.clone()),
        UiValue::LotwNotSigned(log.lotw_not_signed.clone()),
        UiValue::LotwNotSignedQsos(log.lotw_not_signed_qsos.clone()),
        UiValue::LogFileRead(log.log_file_read),
        UiValue::UnreadableCallsignLogs(log.unreadable_callsign_logs.clone()),
        UiValue::NotLoggedQsos(log.not_logged_qsos.clone()),
    ]
}
