//! The radio thread of a shack: the RadioController with the real Transmit of each station and the
//! real ShackTime, connected as docs/sysml/shack/Shack.sysml connects them. TestFakes stand at the
//! OutsideThings (the radio, the PC's AudioEndpoints, its serial ports) and at the clocks.
//!
//! Receive, the shack and the settings are told by what crosses their seams, which `World` writes
//! down with its time. A SaveShack is taken as the settings take it: the values it names change and
//! come back with `settings_changed`; tests/real_neighbours.rs has the real settings.
//!
//! The entry point's part is done here: an item one part gives another is handed on after the call
//! that gave it, in the order given. The shack stands above, so `World` does what it does at a
//! cause of an emergency halt: each Transmit gets `transmit_allowed_changed(false)`.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod capture;
pub mod flex;
pub mod radio;
pub mod sound;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_qso::{Message, PeriodParity, TransmissionStarted};
use wsjt_rust_radiocontroller::{
    AudioBlock, BandLevel, BandPower, ChooseBand, ExchangeFailure, ExchangeTimes, FlexCommand,
    FlexPlace, FlexSetup, HaltCause, HaltCauseSeen, HaltTransmitter, HamlibAnswer, HamlibExchange,
    LevelMode, NamedAudioEndpoints, RadioController, RadioControllerSeams, RadioControllerSettings,
    RadioLinkLine, RadioLinkLogSeam, RadioNotReady, ReceiveSeam, RegisteredRig, SetAudioDrive,
    SetTxPower, SettingsSeam, ShackSeam, SliceAudioValues, SliceTwinTimeSeam, SliceTwinValues,
    SplitOperation, StationValues, TransmitSeam, TransmitterTwinValues,
};
use wsjt_rust_settings::{
    OperatingMode, RadioChoice, RadioKind, SaveShack, SettingChange, StationLetter,
    WorkingFrequency,
};
use wsjt_rust_shacktime::{PcTimeSeam, ShackTime, ShackTimeSeams, TimeOfDayMs, TxBeginValues};
use wsjt_rust_transmit::{
    AudioEnded, AudioStarted, FindLevel, HaltAudio, PassedTimeMs, PassedTimeSeam,
    ReleaseTransmitter, RequestTransmitter, SetTune, Tone, Transmit, TransmitSeams,
    TransmitterNeed, TransmitterRefusal, TransmitterRefused, TransmitterTwinSeam, TransmitterUse,
    Waveform,
};

use flex::FakeFlex;
use radio::{kind, FakeRadio, X};
use sound::{FakeInput, FakeOutput, FakePorts};

pub use wsjt_rust_settings::StationLetter::{A, B, C, D};

/// The PC's time of day at the start of each test: an even period of FT8 begins.
pub const T0: i64 = 1_800_000_000_000;
pub const DIAL_20M_FT8: f64 = 14_074_000.0;
/// The other row of FT8 on 20 m in WSJT-X's default_frequency_list (DXpedition), not marked
/// preferred.
pub const DIAL_20M_FT8_OTHER: f64 = 14_090_000.0;
pub const DIAL_20M_FT4: f64 = 14_080_000.0;
pub const DIAL_40M_FT8: f64 = 7_074_000.0;
pub const DIAL_80M_FT8: f64 = 3_573_000.0;
/// The ids of the AudioEndpoints the settings name at first.
pub const IN: &str = "{0.0.1.00000000}.{in}";
pub const OUT: &str = "{0.0.0.00000000}.{out}";
/// The length of a period of FT8 in ms.
pub const FT8_PERIOD_MS: i64 = 15_000;
/// The length of a transmission the test gives itself.
pub const TRANSMISSION_MS: i64 = 3000;
/// How far one step of the test takes the clocks.
pub const STEP_MS: i64 = RadioController::RUN_INTERVAL_MS as i64;

// ---------------------------------------------------------------------------------------------
// The clocks.

/// The passed time and the PC clock's time of day.
#[derive(Clone)]
pub struct Clock {
    passed: Rc<Cell<i64>>,
    pc: Arc<AtomicI64>,
}

impl Clock {
    pub fn new() -> Clock {
        Clock {
            passed: Rc::new(Cell::new(1_000_000)),
            pc: Arc::new(AtomicI64::new(T0)),
        }
    }

    pub fn passed_ms(&self) -> i64 {
        self.passed.get()
    }

    pub fn pc_ms(&self) -> i64 {
        self.pc.load(SeqCst)
    }

    /// Both clocks go on.
    pub fn goes_on(&self, ms: i64) {
        self.passed.set(self.passed.get() + ms);
        self.move_pc(ms);
    }

    /// The PC clock is set, and no time passes.
    pub fn move_pc(&self, ms: i64) {
        self.pc.fetch_add(ms, SeqCst);
    }
}

impl PassedTimeSeam for Clock {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.passed_ms())
    }
}

struct PcClock(Arc<AtomicI64>);

impl PcTimeSeam for PcClock {
    fn time_of_day(&self) -> TimeOfDayMs {
        TimeOfDayMs(self.0.load(SeqCst))
    }
}

#[derive(Clone)]
struct SharedShackTime(Rc<ShackTime>);

impl SliceTwinTimeSeam for SharedShackTime {
    fn time_of_day(&self) -> TimeOfDayMs {
        self.0.read_slice_twin_time().time_of_day
    }
}

impl wsjt_rust_transmit::ShackTimeSeam for SharedShackTime {
    fn read(&self) -> TxBeginValues {
        self.0.read_tx_begin()
    }
}

// ---------------------------------------------------------------------------------------------
// What happens, with its time.

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Exchange(HamlibExchange, ExchangeTimes),
    ExchangeEnd(HamlibExchange, Result<HamlibAnswer, ExchangeFailure>),
    PortsRead,
    FlexSearch(FlexPlace),
    FlexAttempt(FlexSetup),
    Flex(FlexCommand),
    FlexClose,
    InputOpens(String),
    OutputOpens(String),
    /// What the radio controller gives a station's transmit.
    Approval(StationLetter, bool, i64),
    Refused(StationLetter, TransmitterRefusal),
    AudioStarted(StationLetter),
    AudioEnded(StationLetter),
    /// What a station's transmit gives the radio controller.
    Need(StationLetter, Option<TransmitterNeed>),
    Request(StationLetter, RequestTransmitter),
    Release(StationLetter, bool),
    Waveform(StationLetter, usize),
    Tone(StationLetter, f64),
    HaltAudio(StationLetter),
    /// What transmit gives its station's QSO at AudioStarted.
    TransmissionStarted(StationLetter),
    SliceAudio(StationLetter, SliceAudioValues),
    Block(StationLetter, AudioBlock),
    Halt(HaltCause),
    Save(SaveShack),
    /// A line given to the radio link log.
    Logged(RadioLinkLine),
}

#[derive(Clone)]
pub struct Events {
    all: Rc<RefCell<Vec<(i64, Event)>>>,
    clock: Clock,
}

impl Events {
    pub fn new(clock: Clock) -> Events {
        Events {
            all: Rc::default(),
            clock,
        }
    }

    pub fn push(&self, event: Event) {
        let now = self.clock.passed_ms();
        self.all.borrow_mut().push((now, event));
    }
}

// ---------------------------------------------------------------------------------------------
// The connections.

type Queue<T> = Rc<RefCell<VecDeque<T>>>;

enum FromTwin {
    Approval(bool, i64),
    Refused(TransmitterRefused),
    Started(AudioStarted),
    Ended(AudioEnded),
    SliceLive(bool),
}

enum FromTransmit {
    Need(Option<TransmitterNeed>),
    Request(RequestTransmitter),
    Release(ReleaseTransmitter),
    Waveform(Waveform),
    Tone(Tone),
    HaltAudio(HaltAudio),
}

/// The out items of the radio controller.
#[derive(Clone)]
struct TwinEnd {
    events: Events,
    to_transmit: Queue<(StationLetter, FromTwin)>,
    halts: Rc<Cell<usize>>,
    saves: Queue<SaveShack>,
}

impl TwinEnd {
    fn give(&self, letter: StationLetter, event: Event, item: FromTwin) {
        self.events.push(event);
        self.to_transmit.borrow_mut().push_back((letter, item));
    }
}

impl TransmitSeam for TwinEnd {
    fn approval_changed(&mut self, letter: StationLetter, approved: bool, shift_hz: i64) {
        let event = Event::Approval(letter, approved, shift_hz);
        self.give(letter, event, FromTwin::Approval(approved, shift_hz));
    }
    fn transmitter_refused(&mut self, letter: StationLetter, refused: TransmitterRefused) {
        let event = Event::Refused(letter, refused.reason);
        self.give(letter, event, FromTwin::Refused(refused));
    }
    fn audio_started(&mut self, letter: StationLetter, started: AudioStarted) {
        self.give(
            letter,
            Event::AudioStarted(letter),
            FromTwin::Started(started),
        );
    }
    fn audio_ended(&mut self, letter: StationLetter, ended: AudioEnded) {
        self.give(letter, Event::AudioEnded(letter), FromTwin::Ended(ended));
    }
}

impl ReceiveSeam for TwinEnd {
    fn slice_audio_changed(&mut self, letter: StationLetter, values: SliceAudioValues) {
        let event = Event::SliceAudio(letter, values);
        self.give(letter, event, FromTwin::SliceLive(values.slice_live));
    }
    fn audio_block(&mut self, letter: StationLetter, audio_block: AudioBlock) {
        self.events.push(Event::Block(letter, audio_block));
    }
}

impl ShackSeam for TwinEnd {
    fn halt_cause_seen(&mut self, seen: HaltCauseSeen) {
        self.events.push(Event::Halt(seen.halt_cause));
        self.halts.set(self.halts.get() + 1);
    }
}

impl SettingsSeam for TwinEnd {
    fn save_shack(&mut self, save_shack: SaveShack) {
        self.events.push(Event::Save(save_shack.clone()));
        self.saves.borrow_mut().push_back(save_shack);
    }
}

impl RadioLinkLogSeam for TwinEnd {
    fn line(&mut self, line: RadioLinkLine) {
        self.events.push(Event::Logged(line));
    }
}

/// The out items of a station's transmit.
#[derive(Clone)]
struct TransmitEnd {
    letter: StationLetter,
    events: Events,
    to_twin: Queue<(StationLetter, FromTransmit)>,
}

impl TransmitEnd {
    fn give(&self, event: Event, item: FromTransmit) {
        self.events.push(event);
        self.to_twin.borrow_mut().push_back((self.letter, item));
    }
}

impl TransmitterTwinSeam for TransmitEnd {
    fn transmitter_need_changed(&mut self, need: Option<TransmitterNeed>) {
        self.give(Event::Need(self.letter, need), FromTransmit::Need(need));
    }
    fn request_transmitter(&mut self, request: RequestTransmitter) {
        let event = Event::Request(self.letter, request);
        self.give(event, FromTransmit::Request(request));
    }
    fn release_transmitter(&mut self, release: ReleaseTransmitter) {
        let event = Event::Release(self.letter, release.at_halt);
        self.give(event, FromTransmit::Release(release));
    }
    fn waveform(&mut self, waveform: Waveform) {
        let event = Event::Waveform(self.letter, waveform.skip_samples);
        self.give(event, FromTransmit::Waveform(waveform));
    }
    fn tone(&mut self, tone: Tone) {
        let event = Event::Tone(self.letter, tone.played_frequency_hz);
        self.give(event, FromTransmit::Tone(tone));
    }
    fn halt_audio(&mut self, halt_audio: HaltAudio) {
        let event = Event::HaltAudio(self.letter);
        self.give(event, FromTransmit::HaltAudio(halt_audio));
    }
}

impl wsjt_rust_transmit::QsoSeam for TransmitEnd {
    fn transmission_started(&mut self, _: TransmissionStarted) {
        self.events.push(Event::TransmissionStarted(self.letter));
    }
}

impl wsjt_rust_transmit::ReceiveSeam for TransmitEnd {
    fn packed_text(&mut self, _: wsjt_rust_receive::PackedText) {}
}

impl wsjt_rust_transmit::RxFrequencySeam for TransmitEnd {
    fn sent_message(&mut self, _: Message) {}
}

struct Station {
    letter: StationLetter,
    /// None: the test gives the items of the station's transmit itself.
    transmit: Option<Transmit>,
    values: StationValues,
    slice_live: bool,
}

// ---------------------------------------------------------------------------------------------
// The settings a test starts from.

pub fn cat_choice(model_name: &str) -> RadioChoice {
    RadioChoice {
        model: format!("Icom {model_name}"),
        kind: RadioKind::Cat,
        slices_offered: 1,
    }
}

pub fn working_frequency(mode: OperatingMode, band: &str, dial_hz: f64) -> WorkingFrequency {
    WorkingFrequency {
        operating_mode: mode,
        band: band.into(),
        dial_frequency_hz: dial_hz as i64,
    }
}

/// 20 m, 40 m, 80 m and 2 m in FT8, and 20 m in FT4. The IC-7300 of common::radio has no 2 m.
pub fn working_frequencies() -> Vec<WorkingFrequency> {
    use OperatingMode::{Ft4, Ft8};
    vec![
        working_frequency(Ft8, "20m", DIAL_20M_FT8),
        working_frequency(Ft4, "20m", DIAL_20M_FT4),
        working_frequency(Ft8, "40m", DIAL_40M_FT8),
        working_frequency(Ft8, "80m", DIAL_80M_FT8),
        working_frequency(Ft8, "2m", 144_174_000.0),
    ]
}

/// The settings of an IC-7300 with both AudioEndpoints named.
pub fn cat_settings() -> RadioControllerSettings {
    RadioControllerSettings {
        radio: Some(cat_choice("IC-7300")),
        cat_place: None,
        slice_count: 1,
        split: SplitOperation::NoSplit,
        working_frequencies: working_frequencies(),
        station_records: Vec::new(),
        input_audio_endpoint: Some(IN.into()),
        output_audio_endpoint: Some(OUT.into()),
        remember_tune_level: false,
        kept_audio_drives: Vec::new(),
        kept_tune_levels: Vec::new(),
        kept_tx_powers: Vec::new(),
        kept_common_audio_drive: -10,
        gui_client: None,
        flex_radio_address: None,
        flex_discovery_address: None,
        flex_register_port: None,
    }
}

/// The settings of a radio with several slices, of which the shack has `slice_count`.
pub fn flex_settings(slice_count: i64) -> RadioControllerSettings {
    RadioControllerSettings {
        radio: Some(flex::flex_choice()),
        slice_count,
        ..cat_settings()
    }
}

pub fn level(band: &str, drive_db: i64) -> BandLevel {
    let band = band.into();
    BandLevel { band, drive_db }
}

pub fn power(band: &str, power_pct: i64) -> BandPower {
    let band = band.into();
    BandPower { band, power_pct }
}

/// What a World is made of.
pub struct Setup {
    pub settings: RadioControllerSettings,
    pub stations: Vec<StationLetter>,
    pub operating_mode: OperatingMode,
    /// False: no station has a Transmit, and the test gives its items itself.
    pub real_transmit: bool,
    pub rigs: Vec<RegisteredRig>,
    pub serial_ports: Vec<&'static str>,
    /// The clocks are the PC's own, and a step takes its time.
    pub real_time: bool,
}

impl Setup {
    pub fn cat() -> Setup {
        Setup {
            settings: cat_settings(),
            stations: vec![A],
            operating_mode: OperatingMode::Ft8,
            real_transmit: true,
            rigs: vec![
                radio::rig(3073, "IC-7300", 1000),
                radio::rig(3085, "IC-705", 1000),
            ],
            serial_ports: vec![radio::COM4],
            real_time: false,
        }
    }

    pub fn flex(slice_count: i64) -> Setup {
        Setup {
            settings: flex_settings(slice_count),
            stations: vec![A, B, C, D],
            ..Setup::cat()
        }
    }

    pub fn with(mut self, change: impl FnOnce(&mut RadioControllerSettings)) -> Setup {
        change(&mut self.settings);
        self
    }

    /// The time Hamlib gives the IC-7300 for one answer.
    pub fn model_time(mut self, timeout_ms: i64) -> Setup {
        self.rigs[0].timeout_ms = timeout_ms;
        self
    }

    /// The test gives the items of every station's transmit itself.
    pub fn direct(mut self) -> Setup {
        self.real_transmit = false;
        self
    }
}

// ---------------------------------------------------------------------------------------------
// The radio thread.

pub struct World {
    pub rc: RadioController,
    stations: Vec<Station>,
    pub clock: Clock,
    pub events: Events,
    pub radio: FakeRadio,
    pub flex: FakeFlex,
    pub input: FakeInput,
    pub output: FakeOutput,
    pub ports: FakePorts,
    pub settings: RadioControllerSettings,
    /// The settings take each SaveShack; false: it is only written down.
    pub settings_take: bool,
    /// The shack gives every Transmit its halt at a cause of an emergency halt.
    pub shack_halts: bool,
    to_transmit: Queue<(StationLetter, FromTwin)>,
    to_twin: Queue<(StationLetter, FromTransmit)>,
    halts: Rc<Cell<usize>>,
    halts_taken: usize,
    saves: Queue<SaveShack>,
    /// The PC's own time at the start, and the passed time then.
    real_time: Option<(Instant, i64)>,
}

impl World {
    /// The shack's start, before the shack is in service.
    pub fn new(setup: Setup) -> World {
        World::filled(setup, |_| ())
    }

    /// As `new`, with CodeSeams of the test's own.
    pub fn filled(setup: Setup, fill: impl FnOnce(&mut RadioControllerSeams)) -> World {
        let clock = Clock::new();
        let events = Events::new(clock.clone());
        let pc_time = Box::new(PcClock(clock.pc.clone()));
        let shack_time = SharedShackTime(Rc::new(ShackTime::new(ShackTimeSeams { pc_time })));
        let end = TwinEnd {
            events: events.clone(),
            to_transmit: Queue::default(),
            halts: Rc::default(),
            saves: Queue::default(),
        };
        let radio = FakeRadio::new(clock.clone(), events.clone(), setup.rigs);
        let flex = FakeFlex::new(clock.clone(), events.clone());
        let input = FakeInput::new(events.clone());
        let output = FakeOutput::new(events.clone());
        let ports = FakePorts::new(events.clone(), &setup.serial_ports);
        let mut seams = RadioControllerSeams {
            transmit: Box::new(end.clone()),
            receive: Box::new(end.clone()),
            shack: Box::new(end.clone()),
            settings: Box::new(end.clone()),
            slice_twin_time: Box::new(shack_time.clone()),
            passed_time: Box::new(clock.clone()),
            hamlib: Box::new(radio.clone()),
            serial_ports: Box::new(ports.clone()),
            audio_input: Box::new(input.clone()),
            audio_output: Box::new(output.clone()),
            flex_session: Box::new(flex.clone()),
            radio_link_log: Box::new(end.clone()),
        };
        fill(&mut seams);
        let to_twin = Queue::default();
        let mut stations = Vec::new();
        for letter in setup.stations {
            let end = TransmitEnd {
                letter,
                events: events.clone(),
                to_twin: Rc::clone(&to_twin),
            };
            let seams = || TransmitSeams {
                shack_time: Box::new(shack_time.clone()),
                passed_time: Box::new(clock.clone()),
                qso: Box::new(end.clone()),
                receive: Box::new(end.clone()),
                transmitter_twin: Box::new(end.clone()),
                rx_frequency: Box::new(end.clone()),
            };
            let transmit = setup
                .real_transmit
                .then(|| Transmit::new(seams(), setup.operating_mode, Some(1500)));
            let values = StationValues {
                operating_mode: setup.operating_mode,
                auto_on: false,
                qso_active: false,
            };
            stations.push(Station {
                letter,
                transmit,
                values,
                slice_live: false,
            });
        }
        let mut rc = RadioController::new(seams, setup.settings.clone());
        for station in &stations {
            rc.station_changed(station.letter, station.values);
        }
        let real_time = setup.real_time.then(|| (Instant::now(), clock.passed_ms()));
        let mut world = World {
            rc,
            stations,
            clock,
            events,
            radio,
            flex,
            input,
            output,
            ports,
            settings: setup.settings,
            settings_take: true,
            shack_halts: true,
            to_transmit: end.to_transmit,
            to_twin,
            halts: end.halts,
            halts_taken: 0,
            saves: end.saves,
            real_time,
        };
        world.pump();
        world
    }

    /// The shack in service with its radio link there, the radio released and every value read.
    #[track_caller]
    pub fn linked(setup: Setup) -> World {
        let mut world = World::new(setup);
        world.link();
        world
    }

    /// The shack comes into service, and its radio link is there and at rest.
    #[track_caller]
    pub fn link(&mut self) {
        self.in_service();
        self.until_ready();
        self.run_ms(600);
    }

    pub fn in_service(&mut self) {
        self.rc.shack_in_service_changed(true);
        self.pump();
    }

    /// Until the radio is ready to transmit.
    #[track_caller]
    pub fn until_ready(&mut self) -> i64 {
        self.until("a radio ready to transmit", 30_000, |w| {
            w.not_ready().is_empty()
        })
    }

    /// One step of the clocks, with everything the radio thread then does.
    pub fn step(&mut self) {
        let mut gone = STEP_MS;
        if let Some((start, passed)) = self.real_time {
            thread::sleep(Duration::from_millis(RadioController::RUN_INTERVAL_MS / 2));
            let now = passed + start.elapsed().as_millis() as i64;
            gone = now - self.clock.passed_ms();
        }
        self.clock.goes_on(gone);
        self.output.plays(gone);
        self.rc.run();
        self.pump();
        for station in &mut self.stations {
            if let Some(transmit) = &mut station.transmit {
                transmit.run();
            }
        }
        self.pump();
    }

    pub fn run_ms(&mut self, ms: i64) {
        let end = self.clock.passed_ms() + ms;
        while self.clock.passed_ms() < end {
            self.step();
        }
    }

    /// The radio thread is held up: time passes, and nothing is run.
    pub fn held_up_ms(&mut self, ms: i64) {
        self.clock.goes_on(ms);
        self.output.plays(ms);
    }

    /// Runs until it is so, and gives how long that took.
    #[track_caller]
    pub fn until(&mut self, what: &str, max_ms: i64, so: impl Fn(&World) -> bool) -> i64 {
        let from = self.clock.passed_ms();
        while !so(self) {
            let gone = self.clock.passed_ms() - from;
            assert!(gone < max_ms, "{what} within {max_ms} ms:\n{}", self.tail());
            self.step();
        }
        self.clock.passed_ms() - from
    }

    /// The last events, for a test that fails.
    fn tail(&self) -> String {
        let all = self.events.all.borrow();
        let kept = all
            .iter()
            .filter(|(_, e)| !matches!(e, Event::Block(..) | Event::ExchangeEnd(..)));
        let lines: Vec<String> = kept.map(|(at, e)| format!("{at} {e:?}")).collect();
        lines[lines.len().saturating_sub(40)..].join("\n")
    }

    /// Hands on what waits, until nothing does.
    pub fn pump(&mut self) {
        loop {
            if self.halts_taken < self.halts.get() {
                self.halts_taken += 1;
                if self.shack_halts {
                    self.halt_every_transmit();
                }
                continue;
            }
            let item = self.to_transmit.borrow_mut().pop_front();
            if let Some((letter, item)) = item {
                self.give_transmit(letter, item);
                continue;
            }
            let item = self.to_twin.borrow_mut().pop_front();
            if let Some((letter, item)) = item {
                self.give_twin(letter, item);
                continue;
            }
            let save = self.saves.borrow_mut().pop_front();
            let Some(save) = save else { break };
            if self.settings_take {
                self.take(save);
            }
        }
    }

    fn give_transmit(&mut self, letter: StationLetter, item: FromTwin) {
        let station = self.station(letter);
        let was_live = station.slice_live;
        if let FromTwin::SliceLive(live) = item {
            station.slice_live = live;
        }
        let Some(transmit) = &mut station.transmit else {
            return;
        };
        match item {
            FromTwin::Approval(approved, shift_hz) => transmit.approval_changed(approved, shift_hz),
            FromTwin::Refused(refused) => transmit.transmitter_refused(refused),
            FromTwin::Started(started) => transmit.audio_started(started),
            FromTwin::Ended(ended) => transmit.audio_ended(ended),
            FromTwin::SliceLive(live) if live != was_live => {
                transmit.slice_live_changed(live);
                if !live {
                    transmit.transmit_allowed_changed(false);
                }
            }
            FromTwin::SliceLive(_) => {}
        }
    }

    fn give_twin(&mut self, letter: StationLetter, item: FromTransmit) {
        match item {
            FromTransmit::Need(need) => self.rc.transmitter_need_changed(letter, need),
            FromTransmit::Request(request) => self.rc.request_transmitter(letter, request),
            FromTransmit::Release(release) => self.rc.release_transmitter(letter, release),
            FromTransmit::Waveform(waveform) => self.rc.waveform(letter, waveform),
            FromTransmit::Tone(tone) => self.rc.tone(letter, tone),
            FromTransmit::HaltAudio(halt_audio) => self.rc.halt_audio(letter, halt_audio),
        }
    }

    /// The settings take a SaveShack of the radio controller.
    fn take(&mut self, save: SaveShack) {
        for change in save.changes {
            let s = &mut self.settings;
            match change {
                SettingChange::Radio(radio) => name_in(s, radio),
                SettingChange::CatPlace(place) => s.cat_place = place,
                SettingChange::SliceCount(count) => s.slice_count = count,
                SettingChange::KeptAudioDrives(levels) => s.kept_audio_drives = levels,
                SettingChange::KeptTuneLevels(levels) => s.kept_tune_levels = levels,
                SettingChange::KeptTxPowers(powers) => s.kept_tx_powers = powers,
                SettingChange::KeptCommonAudioDrive(level) => s.kept_common_audio_drive = level,
                other => panic!("no own request of the radio controller: {other:?}"),
            }
        }
        let named = NamedAudioEndpoints::default();
        self.rc.settings_changed(self.settings.clone(), named);
    }

    // -----------------------------------------------------------------------------------------
    // The operator, the shack and the stations.

    /// A change of the settings that names no AudioEndpoint.
    pub fn change(&mut self, change: impl FnOnce(&mut RadioControllerSettings)) {
        self.change_naming(NamedAudioEndpoints::default(), change);
    }

    pub fn change_naming(
        &mut self,
        named: NamedAudioEndpoints,
        change: impl FnOnce(&mut RadioControllerSettings),
    ) {
        change(&mut self.settings);
        self.rc.settings_changed(self.settings.clone(), named);
        self.pump();
    }

    pub fn name_input(&mut self, id: Option<&str>) {
        let input = true;
        let named = NamedAudioEndpoints {
            input,
            output: false,
        };
        self.change_naming(named, |s| s.input_audio_endpoint = id.map(str::to_owned));
    }

    pub fn name_output(&mut self, id: Option<&str>) {
        let output = true;
        let named = NamedAudioEndpoints {
            input: false,
            output,
        };
        self.change_naming(named, |s| s.output_audio_endpoint = id.map(str::to_owned));
    }

    /// The operator names a radio.
    pub fn name_radio(&mut self, radio: Option<RadioChoice>) {
        self.change(|s| name_in(s, radio));
    }

    /// The operator changes a radio setting, and the radio stays the same.
    pub fn change_radio_settings(&mut self) {
        self.change(|s| s.gui_client = Some("another".into()));
    }

    /// The operator chooses a band alone.
    pub fn choose_band(&mut self, letter: StationLetter, band: &str) {
        self.choose(letter, band, None);
    }

    /// The operator chooses one working frequency of a band.
    pub fn choose_frequency(&mut self, letter: StationLetter, band: &str, dial_hz: f64) {
        self.choose(letter, band, Some(dial_hz));
    }

    pub fn choose(&mut self, letter: StationLetter, band: &str, dial_hz: Option<f64>) {
        let choose_band = ChooseBand {
            band: band.into(),
            dial_frequency_hz: dial_hz.map(|hz| hz as i64),
        };
        self.rc.choose_band(letter, choose_band);
        self.pump();
    }

    pub fn station_changes(&mut self, letter: StationLetter, change: fn(&mut StationValues)) {
        let station = self.station(letter);
        change(&mut station.values);
        let values = station.values;
        if let Some(transmit) = &mut station.transmit {
            transmit.operating_mode_changed(values.operating_mode);
            transmit.auto_on_changed(values.auto_on);
            transmit.qso_active_changed(values.qso_active);
        }
        self.rc.station_changed(letter, values);
        self.pump();
    }

    fn station(&mut self, letter: StationLetter) -> &mut Station {
        let station = self.stations.iter_mut().find(|s| s.letter == letter);
        station.expect("a station of the shack")
    }

    fn transmit(&mut self, letter: StationLetter, call: impl FnOnce(&mut Transmit)) {
        call(
            self.station(letter)
                .transmit
                .as_mut()
                .expect("a real Transmit"),
        );
        self.pump();
    }

    /// The station has a message of its QSO to send, from the next period on.
    pub fn send(&mut self, letter: StationLetter) {
        self.message(letter, "K1ABC HB9BLA -07", Some("K1ABC"));
    }

    /// The station calls CQ from the next period on.
    pub fn call_cq(&mut self, letter: StationLetter) {
        self.message(letter, "CQ HB9BLA JN37", None);
    }

    /// The station has this message to send in the next period and each second one after it.
    pub fn message(&mut self, letter: StationLetter, text: &str, other: Option<&str>) {
        let next = self.clock.pc_ms().div_euclid(FT8_PERIOD_MS) + 1;
        self.message_in(letter, text, other, next);
    }

    /// The station has this message to send at once, in the period that runs.
    pub fn send_now(&mut self, letter: StationLetter) {
        let period = self.clock.pc_ms().div_euclid(FT8_PERIOD_MS);
        self.message_in(letter, "K1ABC HB9BLA -07", Some("K1ABC"), period);
    }

    fn message_in(&mut self, letter: StationLetter, text: &str, other: Option<&str>, period: i64) {
        let parity = if period % 2 == 0 {
            PeriodParity::Even
        } else {
            PeriodParity::Odd
        };
        let (text, other) = (text.to_owned(), other.map(str::to_owned));
        self.transmit(letter, |t| {
            t.own_parity_changed(parity);
            t.transmit_allowed_changed(true);
            t.message_to_send_changed(Some(text), other);
        });
    }

    /// The message changes, and nothing else does.
    pub fn message_changes(&mut self, letter: StationLetter, text: &str, other: Option<&str>) {
        let (text, other) = (text.to_owned(), other.map(str::to_owned));
        self.transmit(letter, |t| t.message_to_send_changed(Some(text), other));
    }

    /// The station has nothing to send.
    pub fn nothing_to_send(&mut self, letter: StationLetter) {
        self.transmit(letter, |t| t.message_to_send_changed(None, None));
    }

    /// The operator switches the Tune tone of the station on or off.
    pub fn tune(&mut self, letter: StationLetter, enabled: bool) {
        self.tune_at(letter, enabled, None);
    }

    pub fn tune_at(&mut self, letter: StationLetter, enabled: bool, tx_offset_hz: Option<f64>) {
        self.transmit(letter, |t| {
            t.set_tune(SetTune {
                enabled,
                tx_offset_hz,
            });
            if enabled {
                t.transmit_allowed_changed(true);
            }
        });
    }

    /// The operator asks for a level finding at the station.
    pub fn find_level(&mut self, letter: StationLetter) {
        self.transmit(letter, |t| {
            t.find_level(FindLevel);
            t.transmit_allowed_changed(true);
        });
    }

    /// The station's own halt.
    pub fn station_halts(&mut self, letter: StationLetter) {
        self.transmit(letter, |t| t.transmit_allowed_changed(false));
    }

    /// The order of the shack alone, which the radio thread takes before everything else.
    pub fn halt_transmitter(&mut self) {
        self.rc.halt_transmitter(HaltTransmitter);
        self.pump();
    }

    /// The operator's emergency halt: the shack's order and each station's halt.
    pub fn emergency_halt(&mut self) {
        self.rc.halt_transmitter(HaltTransmitter);
        self.halt_every_transmit();
        self.pump();
    }

    fn halt_every_transmit(&mut self) {
        for station in &mut self.stations {
            if let Some(transmit) = &mut station.transmit {
                transmit.transmit_allowed_changed(false);
            }
        }
    }

    pub fn shack_ends(&mut self) {
        self.rc.shack_ends();
        self.pump();
    }

    // Items of transmit the test gives itself.

    pub fn need(&mut self, letter: StationLetter, need: Option<TransmitterNeed>) {
        self.rc.transmitter_need_changed(letter, need);
        self.pump();
    }

    pub fn request(&mut self, letter: StationLetter, transmitter_use: TransmitterUse) {
        self.request_at(letter, transmitter_use, 1500.0);
    }

    pub fn request_at(&mut self, letter: StationLetter, transmitter_use: TransmitterUse, hz: f64) {
        let request = RequestTransmitter {
            tx_offset_hz: hz,
            transmitter_use,
        };
        self.rc.request_transmitter(letter, request);
        self.pump();
    }

    pub fn release(&mut self, letter: StationLetter, at_halt: bool) {
        self.rc
            .release_transmitter(letter, ReleaseTransmitter { at_halt });
        self.pump();
    }

    /// A waveform of `ms` whose every sample names its place.
    pub fn waveform(&mut self, letter: StationLetter, ms: i64, skip_samples: usize) -> Vec<f32> {
        let samples = waveform_of(ms);
        let waveform = Waveform {
            samples: samples.clone(),
            skip_samples,
        };
        self.rc.waveform(letter, waveform);
        self.pump();
        samples
    }

    pub fn tone(&mut self, letter: StationLetter, played_frequency_hz: f64) {
        self.rc.tone(
            letter,
            Tone {
                played_frequency_hz,
            },
        );
        self.pump();
    }

    pub fn halt_audio(&mut self, letter: StationLetter) {
        self.rc.halt_audio(letter, HaltAudio);
        self.pump();
    }

    // -----------------------------------------------------------------------------------------
    // What the radio controller shows.

    #[track_caller]
    pub fn slice(&self, letter: StationLetter) -> SliceTwinValues {
        self.rc.slice_twin(letter).expect("a slice twin")
    }

    pub fn twin(&self) -> TransmitterTwinValues {
        self.rc.transmitter_twin()
    }

    pub fn not_ready(&self) -> Vec<RadioNotReady> {
        self.twin().radio_not_ready
    }

    /// The SliceAudioValues last given to the station's receive; none before the first.
    pub fn slice_audio(&self, letter: StationLetter) -> Option<SliceAudioValues> {
        let all = self.events.all.borrow();
        all.iter().rev().find_map(|(_, e)| match e {
            Event::SliceAudio(l, values) if *l == letter => Some(*values),
            _ => None,
        })
    }

    pub fn audio_ready(&self, letter: StationLetter) -> bool {
        self.slice_audio(letter).is_some_and(|v| v.audio_ready)
    }

    /// Whether the transmitter's approval holds for the station, by what it was given.
    pub fn approved(&self, letter: StationLetter) -> bool {
        let all = self.events.all.borrow();
        let last = all.iter().rev().find_map(|(_, e)| match e {
            Event::Approval(l, approved, _) if *l == letter => Some(*approved),
            Event::Refused(l, _) | Event::Release(l, _) if *l == letter => Some(false),
            _ => None,
        });
        last == Some(true)
    }

    // -----------------------------------------------------------------------------------------
    // What happened since a moment.

    /// The present moment, for the questions below.
    pub fn mark(&self) -> usize {
        self.events.all.borrow().len()
    }

    /// Every event since then that `of` takes.
    pub fn since<T>(&self, mark: usize, of: impl Fn(i64, &Event) -> Option<T>) -> Vec<T> {
        let all = self.events.all.borrow();
        all[mark..]
            .iter()
            .filter_map(|(at, e)| of(*at, e))
            .collect()
    }

    /// The exchanges begun.
    pub fn exchanges(&self, mark: usize) -> Vec<HamlibExchange> {
        self.since(mark, |_, e| match e {
            Event::Exchange(exchange, _) => Some(exchange.clone()),
            _ => None,
        })
    }

    pub fn kinds(&self, mark: usize) -> Vec<X> {
        self.exchanges(mark).iter().map(kind).collect()
    }

    /// The exchanges begun of these kinds, in their order.
    pub fn kinds_of(&self, mark: usize, of: &[X]) -> Vec<X> {
        let mut kinds = self.kinds(mark);
        kinds.retain(|x| of.contains(x));
        kinds
    }

    /// When each exchange of the kind was begun.
    pub fn times_of(&self, mark: usize, of: X) -> Vec<i64> {
        self.since(mark, |at, e| match e {
            Event::Exchange(exchange, _) if kind(exchange) == of => Some(at),
            _ => None,
        })
    }

    /// The bounds of each exchange begun of the kind.
    pub fn bounds_of(&self, mark: usize, of: X) -> Vec<ExchangeTimes> {
        self.since(mark, |_, e| match e {
            Event::Exchange(exchange, times) if kind(exchange) == of => Some(*times),
            _ => None,
        })
    }

    pub fn count(&self, mark: usize, of: X) -> usize {
        self.times_of(mark, of).len()
    }

    /// The end of each exchange of the kind since then, with its time.
    pub fn ends_of(&self, mark: usize, of: X) -> Vec<(i64, Result<HamlibAnswer, ExchangeFailure>)> {
        self.since(mark, |at, e| match e {
            Event::ExchangeEnd(exchange, end) if kind(exchange) == of => Some((at, end.clone())),
            _ => None,
        })
    }

    /// The lines given to the radio link log.
    pub fn logged(&self, mark: usize) -> Vec<RadioLinkLine> {
        self.since(mark, |_, e| match e {
            Event::Logged(line) => Some(line.clone()),
            _ => None,
        })
    }

    /// The link over CAT is missing.
    pub fn link_missing(&self) -> bool {
        self.not_ready().contains(&RadioNotReady::LinkMissing)
    }

    /// The link over CAT goes missing by a serial port that fails under a reading of a poll, for a
    /// test that needs a missing link, whatever its cause.
    #[track_caller]
    pub fn port_fails(&mut self) {
        let failure = ExchangeFailure::PortFailed;
        self.radio
            .once(X::ReadFrequency, radio::Does::Fails(failure));
        self.until("the link missing", 10_000, World::link_missing);
    }

    pub fn halt_causes(&self, mark: usize) -> Vec<HaltCause> {
        self.since(mark, |_, e| match e {
            Event::Halt(cause) => Some(*cause),
            _ => None,
        })
    }

    pub fn refusals(&self, mark: usize, letter: StationLetter) -> Vec<TransmitterRefusal> {
        self.since(mark, |_, e| match e {
            Event::Refused(l, reason) if *l == letter => Some(*reason),
            _ => None,
        })
    }

    /// The shift of each approval.
    pub fn approvals(&self, mark: usize, letter: StationLetter) -> Vec<i64> {
        self.since(mark, |_, e| match e {
            Event::Approval(l, true, shift_hz) if *l == letter => Some(*shift_hz),
            _ => None,
        })
    }

    /// The change of each SaveShack. Each is a part's own request: it names one value and carries
    /// no revision.
    #[track_caller]
    pub fn saved(&self, mark: usize) -> Vec<SettingChange> {
        let saves = self.since(mark, |_, e| match e {
            Event::Save(save) => Some(save.clone()),
            _ => None,
        });
        assert!(saves.iter().all(|s| s.expected_revision.is_none()));
        saves.into_iter().flat_map(|s| s.changes).collect()
    }

    pub fn flex_commands(&self, mark: usize) -> Vec<FlexCommand> {
        self.since(mark, |_, e| match e {
            Event::Flex(command) => Some(*command),
            _ => None,
        })
    }

    pub fn flex_count(&self, mark: usize, of: fn(&FlexCommand) -> bool) -> usize {
        self.flex_commands(mark).iter().filter(|c| of(c)).count()
    }

    pub fn blocks(&self, mark: usize, letter: StationLetter) -> Vec<AudioBlock> {
        self.since(mark, |_, e| match e {
            Event::Block(l, block) if *l == letter => Some(block.clone()),
            _ => None,
        })
    }

    /// How often the event happened.
    pub fn happened(&self, mark: usize, event: &Event) -> usize {
        self.since(mark, |_, e| (e == event).then_some(())).len()
    }

    /// When the event happened.
    pub fn when(&self, mark: usize, event: &Event) -> Vec<i64> {
        self.since(mark, |at, e| (e == event).then_some(at))
    }

    // -----------------------------------------------------------------------------------------
    // Courses many tests take.

    /// The radio is keyed and its key confirmed.
    #[track_caller]
    pub fn until_keyed(&mut self) {
        self.until("the radio confirmed keyed", 32_000, |w| {
            w.twin().transmitting == Some(true)
        });
    }

    /// A message of the station is on the air with its audio.
    #[track_caller]
    pub fn on_the_air(&mut self, letter: StationLetter) {
        let mark = self.mark();
        self.send(letter);
        self.until("the audio of a message", 32_000, |w| {
            w.happened(mark, &Event::AudioStarted(letter)) == 1
        });
    }

    /// A Tune tone of the station plays.
    #[track_caller]
    pub fn tone_plays(&mut self, letter: StationLetter) {
        let mark = self.mark();
        self.tune(letter, true);
        self.until("the tone", 10_000, |w| {
            w.happened(mark, &Event::AudioStarted(letter)) == 1
        });
    }

    /// In a direct World: the station is approved and the radio keyed for it.
    #[track_caller]
    pub fn keyed_for(&mut self, letter: StationLetter, transmitter_use: TransmitterUse) {
        let mark = self.mark();
        self.request(letter, transmitter_use);
        self.until("the approval", 10_000, |w| {
            assert_eq!(w.refusals(mark, letter), []);
            !w.approvals(mark, letter).is_empty()
        });
        self.until_keyed();
    }

    /// In a direct World: a transmission of TRANSMISSION_MS with its one reading of the meters,
    /// from its request to its confirmed release.
    #[track_caller]
    pub fn transmission(&mut self, letter: StationLetter) {
        self.keyed_for(letter, TransmitterUse::ForMessage);
        let mark = self.mark();
        self.waveform(letter, TRANSMISSION_MS, 0);
        self.until("the end of the audio", 2 * TRANSMISSION_MS, |w| {
            w.happened(mark, &Event::AudioEnded(letter)) == 1
        });
        self.release(letter, false);
        self.until_released();
    }

    /// In a direct World: a tone of 1500 Hz plays for the station.
    #[track_caller]
    pub fn tone_for(&mut self, letter: StationLetter, transmitter_use: TransmitterUse) {
        self.keyed_for(letter, transmitter_use);
        let mark = self.mark();
        self.tone(letter, 1500.0);
        self.until("the tone", 1000, |w| {
            w.happened(mark, &Event::AudioStarted(letter)) == 1
        });
    }

    /// In a direct World: the tone of the station ends, and the radio is released.
    #[track_caller]
    pub fn tone_off(&mut self, letter: StationLetter) {
        self.halt_audio(letter);
        self.release(letter, false);
        self.until_released();
    }

    /// In a direct World: a tune has shown that the radio does not give its ALC, so that the
    /// level is the operator's.
    #[track_caller]
    pub fn becomes_manual(&mut self) {
        self.radio.set(|r| r.alc = None);
        self.tone_for(A, TransmitterUse::ForTune);
        self.until("the level in manual", 2000, |w| {
            w.twin().level_mode == LevelMode::Manual
        });
        self.tone_off(A);
    }

    pub fn set_level(&mut self, band: &str, drive_db: i64) {
        let band = band.into();
        self.rc.set_audio_drive(SetAudioDrive { band, drive_db });
        self.pump();
    }

    pub fn set_power(&mut self, band: &str, power_pct: i64) {
        let band = band.into();
        self.rc.set_tx_power(SetTxPower { band, power_pct });
        self.pump();
    }

    /// The radio is confirmed released after what ran.
    #[track_caller]
    pub fn until_released(&mut self) {
        self.until("the radio confirmed released", 32_000, |w| {
            w.twin().transmitting == Some(false)
        });
    }
}

/// radio named as the settings take it: another value than before makes catPlace absent
/// ('CL-005-02').
pub fn name_in(settings: &mut RadioControllerSettings, radio: Option<RadioChoice>) {
    if settings.radio != radio {
        settings.cat_place = None;
    }
    settings.radio = radio;
}

/// A waveform of `ms` at 48 kHz. Its sample n is ((n mod 4000) + 1) / 8000, so that two samples
/// within 83 ms differ.
pub fn waveform_of(ms: i64) -> Vec<f32> {
    (0..ms * 48)
        .map(|n| (n % 4000 + 1) as f32 / 8000.0)
        .collect()
}
