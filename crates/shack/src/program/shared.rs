//! What the threads of the program share: the queues of their events, the values each has published
//! and the clocks.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::Duration;

use wsjt_rust_bandpicture::StationStatus;
use wsjt_rust_radiocontroller::{
    RadioAbility, RadioControllerSettings, SliceTwinValues, TransmitterTwinValues,
};
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::{
    HamlibRig, OperatingStrategy, RadioChoice, RadioPlace, SettingsValues, StationLetter,
    StationRecord,
};
use wsjt_rust_shacklog::{
    LoTWNotSigned, LoTWNotSignedQSO, LoTWUploadFailure, LogFileRead, LogQSO,
    LogWithoutStationLocation, StationLoggedLast, UDPTargetCondition,
};
use wsjt_rust_shacktime::{
    CurrentTimeMs, ShackTime, TimeConditionValues, TimeOfDayMs, TxBeginValues,
};
use wsjt_rust_ui::ActId;

use super::uis::Hub;
use crate::journal::{Journal, JournalLine};
use crate::own_station::letter_name;
use crate::shack::{PassedTimeMs, PassedTimeSeam, ShackLife, ShackStartRefusal, STATION_LETTERS};
use crate::threads::{
    LogEvent, Published, RadioEvent, Rest, ShackEvent, ShackThread, StationEvent, ThreadPaceSeam,
    TransmitValues,
};

/// The program's version, as it names itself to others.
pub(super) const PROGRAM_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The longest a thread waits for an event before it runs its parts again; half of the 100 ms the
/// parts allow, since the PC may wake it late.
pub(super) const PAUSE: Duration = Duration::from_millis(50);

/// What every thread of the program reaches.
pub(super) struct Shared {
    pub data_directory: PathBuf,
    pub clock: Clock,
    pub thread_pace: Arc<dyn ThreadPaceSeam>,
    pub to_shack: Sender<ShackEvent>,
    pub to_radio: Sender<RadioEvent>,
    pub to_log: Sender<LogEvent>,
    /// The same in every run.
    pub journal: Journal,
    pub own_stations: OwnStations,
    pub hub: Hub,
    /// None until the shack's thread has made the settings, before it starts any other thread.
    pub settings: Published<Option<Arc<Settings>>>,
    /// None until the radio thread has made the radio controller.
    pub radio: Published<Option<RadioValues>>,
    pub log: Published<LogValues>,
    pub life: Published<(ShackLife, Option<ShackStartRefusal>)>,
    pub origin: Published<Option<String>>,
    next_act: AtomicU64,
    ended: AtomicBool,
    failed: AtomicBool,
}

/// The ends of the queues that every thread may send to.
pub(super) struct Queues {
    pub to_shack: Sender<ShackEvent>,
    pub to_radio: Sender<RadioEvent>,
    pub to_log: Sender<LogEvent>,
}

impl Shared {
    pub fn new(
        data_directory: PathBuf,
        clock: Clock,
        thread_pace: Arc<dyn ThreadPaceSeam>,
        queues: Queues,
        journal: Journal,
    ) -> Self {
        Self {
            data_directory,
            clock,
            thread_pace,
            to_shack: queues.to_shack,
            to_radio: queues.to_radio,
            to_log: queues.to_log,
            journal,
            own_stations: OwnStations::default(),
            hub: Hub::default(),
            settings: Published::new(None),
            radio: Published::new(None),
            log: Published::new(LogValues::default()),
            life: Published::new((ShackLife::Startup, None)),
            origin: Published::new(None),
            next_act: AtomicU64::new(0),
            ended: AtomicBool::new(false),
            failed: AtomicBool::new(false),
        }
    }

    /// The settings as last published.
    pub fn settings(&self) -> Arc<Settings> {
        let published = self.settings.read();
        Arc::clone(
            published
                .as_ref()
                .as_ref()
                .expect("the settings are published before a thread that reads them starts"),
        )
    }

    /// The line of an event of now.
    pub fn journal_line(&self, own_station: Option<StationLetter>, text: String) -> JournalLine {
        JournalLine {
            at: self.clock.current_time(),
            own_station,
            text,
        }
    }

    /// An event of now goes into the journal.
    pub fn to_journal(&self, own_station: Option<StationLetter>, text: String) {
        self.journal.write(self.journal_line(own_station, text));
    }

    /// An identity no other act of this run has.
    pub fn draw_act(&self) -> ActId {
        ActId(self.next_act.fetch_add(1, Ordering::Relaxed))
    }

    /// Whether every thread ends now.
    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }

    pub fn end(&self) {
        self.ended.store(true, Ordering::Release);
    }

    /// Whether a thread has ended by a fault of its own.
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
}

/// Ends the whole program where its thread ends by a panic: a shack of which a part is gone does not
/// run on.
pub(super) struct EndsAllAtPanic(pub Arc<Shared>);

impl Drop for EndsAllAtPanic {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.failed.store(true, Ordering::Release);
            self.0.end();
        }
    }
}

/// Every event that waits, or the first that comes within the pause with those behind it: the
/// thread's rest, over the ThreadPaceSeam.
pub(super) fn take_waiting<E>(
    shared: &Shared,
    thread: ShackThread,
    events: &Receiver<E>,
    pause: Duration,
) -> Vec<E> {
    let first = rest(shared, thread, events, pause, true);
    first.into_iter().chain(events.try_iter()).collect()
}

/// The thread sleeps for the pause, over the ThreadPaceSeam; the event that came meanwhile, where
/// the seam looked for one.
pub(super) fn sleep<E>(
    shared: &Shared,
    thread: ShackThread,
    events: &Receiver<E>,
    pause: Duration,
) -> Option<E> {
    rest(shared, thread, events, pause, false)
}

/// The thread rests, with no event that could end it.
pub(super) fn sleep_without_events(shared: &Shared, thread: ShackThread, pause: Duration) {
    let rest = Rest {
        length: pause,
        ends_at_event: false,
        event_comes: &mut |_| false,
    };
    shared.thread_pace.rest(thread, rest);
}

fn rest<E>(
    shared: &Shared,
    thread: ShackThread,
    events: &Receiver<E>,
    length: Duration,
    ends_at_event: bool,
) -> Option<E> {
    let mut first = None;
    let rest = Rest {
        length,
        ends_at_event,
        event_comes: &mut |longest| {
            // One that has come is not lost to a second look.
            if first.is_none() {
                first = events.recv_timeout(longest).ok();
            }
            first.is_some()
        },
    };
    shared.thread_pace.rest(thread, rest);
    first
}

/// The OwnStations of the shack, as every thread finds them.
#[derive(Default)]
pub(super) struct OwnStations {
    places: RwLock<[Option<Arc<StationPlace>>; STATION_LETTERS.len()]>,
}

/// One OwnStation of the shack, from its start to its end.
pub(super) struct StationPlace {
    pub events: Sender<StationEvent>,
    /// The values of its Transmit, which the radio thread publishes.
    pub transmit: Published<TransmitValues>,
    /// None until its thread has made its parts.
    pub own_station: Published<Option<StationValues>>,
    ends: AtomicBool,
}

/// What an OwnStation's thread publishes.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct StationValues {
    pub in_shutdown: bool,
    pub auto_on: bool,
    pub qso_active: bool,
    pub selected_strategy: OperatingStrategy,
    pub status: StationStatus,
}

impl StationPlace {
    pub fn new(events: Sender<StationEvent>, transmit: TransmitValues) -> Self {
        Self {
            events,
            transmit: Published::new(transmit),
            own_station: Published::new(None),
            ends: AtomicBool::new(false),
        }
    }

    /// The OwnStation leaves the shack; its thread ends.
    pub fn end(&self) {
        self.ends.store(true, Ordering::Release);
    }

    pub fn ends(&self) -> bool {
        self.ends.load(Ordering::Acquire)
    }
}

impl OwnStations {
    pub fn get(&self, letter: StationLetter) -> Option<Arc<StationPlace>> {
        self.places.read().unwrap_or_else(PoisonError::into_inner)[index_of(letter)].clone()
    }

    /// Every OwnStation, in the order of the letters.
    pub fn all(&self) -> Vec<Arc<StationPlace>> {
        let places = self.places.read().unwrap_or_else(PoisonError::into_inner);
        places.iter().flatten().cloned().collect()
    }

    /// The OwnStation of the letter from now on; gives the one that was there.
    pub fn set(
        &self,
        letter: StationLetter,
        place: Option<Arc<StationPlace>>,
    ) -> Option<Arc<StationPlace>> {
        let mut places = self.places.write().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut places[index_of(letter)], place)
    }

    /// Sends the event to the OwnStation, where the shack has it.
    pub fn send(&self, letter: StationLetter, event: StationEvent) {
        if let Some(place) = self.get(letter) {
            let _ = place.events.send(event);
        }
    }

    /// What each OwnStation has published, in the order of the letters.
    pub fn read<V>(&self, value: impl Fn(&StationValues) -> V) -> Vec<V> {
        self.all()
            .iter()
            .filter_map(|place| place.own_station.read().as_ref().as_ref().map(&value))
            .collect()
    }

    /// What the Transmit of each OwnStation has published, in the order of the letters.
    pub fn read_transmit<V>(&self, value: impl Fn(&TransmitValues) -> V) -> Vec<V> {
        self.all()
            .iter()
            .map(|place| value(&place.transmit.read()))
            .collect()
    }
}

/// The place of the letter among the six.
pub(super) fn index_of(letter: StationLetter) -> usize {
    letter as usize
}

/// The letter of this name.
pub(super) fn letter_named(name: &str) -> Option<StationLetter> {
    STATION_LETTERS
        .into_iter()
        .find(|letter| letter_name(*letter) == name)
}

/// What the shack's thread publishes of the settings, all of one moment.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Settings {
    pub values: SettingsValues,
    /// countryFileInUse as ranking reads it: the same `Arc` while the file is.
    pub country_file: Arc<wsjt_rust_ranking::settings::CountryFile>,
}

impl Settings {
    pub fn record(&self, letter: StationLetter) -> Option<&StationRecord> {
        self.values
            .station_records
            .iter()
            .find(|record| record.station_letter == letter_name(letter))
    }

    /// What the radio controller reads of them.
    pub fn of_radio_controller(&self) -> RadioControllerSettings {
        let values = &self.values;
        RadioControllerSettings {
            radio: values.radio.clone(),
            cat_place: values.cat_place.clone(),
            slice_count: values.slice_count,
            split: values.split,
            working_frequencies: values.working_frequencies.clone(),
            station_records: values.station_records.clone(),
            input_audio_endpoint: values.input_audio_endpoint.clone(),
            output_audio_endpoint: values.output_audio_endpoint.clone(),
            remember_tune_level: values.remember_tune_level,
            kept_audio_drives: values.kept_audio_drives.clone(),
            kept_tune_levels: values.kept_tune_levels.clone(),
            kept_tx_powers: values.kept_tx_powers.clone(),
            kept_common_audio_drive: values.kept_common_audio_drive,
            gui_client: values.gui_client.clone(),
            flex_radio_address: values.flex_radio_address.clone(),
            flex_discovery_address: values.flex_discovery_address.clone(),
            flex_register_port: values.flex_register_port,
        }
    }
}

/// What the radio thread publishes of the radio controller, all of one moment.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RadioValues {
    pub radio_found: Option<RadioChoice>,
    pub radio_differs: bool,
    pub no_radio: bool,
    pub slices_lost: Vec<StationLetter>,
    pub slices_offered: i64,
    pub hamlib_rigs: Arc<Vec<HamlibRig>>,
    pub radio_place: Option<RadioPlace>,
    pub attached_letters: Vec<StationLetter>,
    pub retry_after_ms: Option<i64>,
    pub link_closed: bool,
    /// Whether the radio controller had its ShackEnds then.
    pub shack_ends_taken: bool,
    pub abilities: Vec<RadioAbility>,
    pub transmitter_twin: TransmitterTwinValues,
    pub slice_twins: [Option<SliceTwinValues>; STATION_LETTERS.len()],
}

/// What the log thread publishes of the shack log, all of one moment.
#[derive(Debug, Clone)]
pub(super) struct LogValues {
    pub log_file_read: Option<LogFileRead>,
    /// Another `Arc` after each change of the records.
    pub records: Arc<Vec<ShackLogRecord>>,
    pub not_logged_qsos: Vec<LogQSO>,
    pub next_contest_serial: i64,
    pub station_logged_last: Option<StationLoggedLast>,
    pub udp_conditions: Vec<UDPTargetCondition>,
    pub lotw_upload_done: bool,
    pub lotw_upload_failures: Vec<LoTWUploadFailure>,
    pub logs_without_station_location: Vec<LogWithoutStationLocation>,
    pub lotw_not_signed: Vec<LoTWNotSigned>,
    pub lotw_not_signed_qsos: Vec<LoTWNotSignedQSO>,
    pub unusable_log_file: Option<PathBuf>,
    /// The paths as text, as the ShackUI shows them.
    pub unreadable_callsign_logs: Vec<String>,
}

impl Default for LogValues {
    fn default() -> Self {
        Self {
            log_file_read: None,
            records: Arc::default(),
            not_logged_qsos: Vec::new(),
            next_contest_serial: 1,
            station_logged_last: None,
            udp_conditions: Vec::new(),
            lotw_upload_done: false,
            lotw_upload_failures: Vec::new(),
            logs_without_station_location: Vec::new(),
            lotw_not_signed: Vec::new(),
            lotw_not_signed_qsos: Vec::new(),
            unusable_log_file: None,
            unreadable_callsign_logs: Vec::new(),
        }
    }
}

/// The published value a reader last looked at. Each publishing makes a new one, so the same one
/// holds the same values and the reader need not make them again.
pub(super) struct Seen<T>(Option<Arc<T>>);

impl<T> Default for Seen<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> Seen<T> {
    /// Whether `now` is another than the one looked at before, at first true; it is kept as the one
    /// looked at.
    pub fn is_new(&mut self, now: &Arc<T>) -> bool {
        let new = !matches!(&self.0, Some(before) if Arc::ptr_eq(before, now));
        if new {
            self.0 = Some(Arc::clone(now));
        }
        new
    }
}

/// The values a reader was last told, in an order of their own that never changes.
pub(super) struct Told<V>(Vec<V>);

impl<V> Default for Told<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<V: Clone + PartialEq> Told<V> {
    /// Takes the values as they are now and gives those that changed, at first all of them.
    pub fn changes(&mut self, now: Vec<V>) -> Vec<V> {
        let changed = now
            .iter()
            .enumerate()
            .filter(|(place, value)| self.0.get(*place) != Some(value))
            .map(|(_, value)| value.clone())
            .collect();
        self.0 = now;
        changed
    }

    /// The first of the values told of which `find` gives something.
    pub fn find<F>(&self, find: impl FnMut(&V) -> Option<F>) -> Option<F> {
        self.0.iter().find_map(find)
    }
}

/// The shack time and the passed time, read from any thread.
#[derive(Clone)]
pub(super) struct Clock {
    shack_time: Arc<Mutex<ShackTime>>,
    passed_time: Arc<dyn PassedTimeSeam>,
}

impl Clock {
    pub fn new(shack_time: ShackTime, passed_time: Arc<dyn PassedTimeSeam>) -> Self {
        Self {
            shack_time: Arc::new(Mutex::new(shack_time)),
            passed_time,
        }
    }

    /// The ShackTime, for one call.
    pub fn shack_time(&self) -> MutexGuard<'_, ShackTime> {
        self.shack_time
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn current_time(&self) -> CurrentTimeMs {
        self.shack_time().read_shack_time()
    }

    pub fn time_condition(&self) -> TimeConditionValues {
        self.shack_time().read_time_condition()
    }

    pub fn passed_time(&self) -> Arc<dyn PassedTimeSeam> {
        Arc::clone(&self.passed_time)
    }
}

impl PassedTimeSeam for Clock {
    fn read(&self) -> PassedTimeMs {
        self.passed_time.read()
    }
}

impl wsjt_rust_receive::PassedTimeSeam for Clock {
    fn read(&self) -> wsjt_rust_receive::PassedTimeMs {
        wsjt_rust_receive::PassedTimeMs(self.passed_time.read().0)
    }
}

impl wsjt_rust_transmit::PassedTimeSeam for Clock {
    fn read(&self) -> wsjt_rust_receive::PassedTimeMs {
        wsjt_rust_receive::PassedTimeMs(self.passed_time.read().0)
    }
}

impl wsjt_rust_shacklog::PassedTimeSeam for Clock {
    fn read(&self) -> wsjt_rust_shacklog::PassedTimeMs {
        wsjt_rust_shacklog::PassedTimeMs(self.passed_time.read().0)
    }
}

impl wsjt_rust_transmit::ShackTimeSeam for Clock {
    fn read(&self) -> TxBeginValues {
        self.shack_time().read_tx_begin()
    }
}

impl wsjt_rust_radiocontroller::SliceTwinTimeSeam for Clock {
    fn time_of_day(&self) -> TimeOfDayMs {
        self.shack_time().read_slice_twin_time().time_of_day
    }
}

impl wsjt_rust_settings::ShackTimeSeam for Clock {
    fn current_time_ms(&self) -> i64 {
        self.current_time().0
    }
}

impl wsjt_rust_shacklog::ShackTimeSeam for Clock {
    fn current_time(&self) -> CurrentTimeMs {
        self.current_time()
    }
}

impl wsjt_rust_qso::ShackTimeSeam for Clock {
    fn current_time(&self) -> CurrentTimeMs {
        self.current_time()
    }
}

impl crate::operator_link::ShackTimeSeam for Clock {
    fn current_time(&self) -> CurrentTimeMs {
        self.current_time()
    }
}

impl wsjt_rust_bandpicture::ShackTimeSeam for Clock {
    fn read(&self) -> wsjt_rust_bandpicture::ShackTimeReading {
        wsjt_rust_bandpicture::ShackTimeReading {
            current_time: wsjt_rust_bandpicture::CurrentTimeMs(self.current_time().0),
            monotonic: wsjt_rust_bandpicture::MonotonicMs(self.passed_time.read().0),
        }
    }
}
