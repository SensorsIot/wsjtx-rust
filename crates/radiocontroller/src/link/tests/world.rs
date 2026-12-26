//! A radio controller between fakes: a radio through CAT or a FlexRadio with its own values,
//! AudioEndpoints that play and record by the passed time, and a log of what each neighbour got.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use wsjt_rust_receive::AudioBlock;
use wsjt_rust_settings::{
    OperatingMode, RadioChoice, RadioKind, SaveShack, SplitOperation, StationLetter,
    WorkingFrequency,
};
use wsjt_rust_shacktime::TimeOfDayMs;
use wsjt_rust_transmit::{
    AudioEnded, AudioStarted, PassedTimeMs, PassedTimeSeam, RequestTransmitter, TransmitterRefusal,
    TransmitterRefused, TransmitterUse,
};

use crate::audio::{
    AudioInputEvent, AudioInputSeam, AudioInputStream, AudioOutputSeam, AudioOutputState,
    AudioOutputStream, AudioPacket, NativeFormat, SampleEncoding,
};
use crate::flex_session::{
    FlexCommand, FlexPlace, FlexReport, FlexSessionSeam, FlexSetup, SessionEnd,
};
use crate::hamlib::{
    ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, HamlibSeam, Meter, RegisteredRig,
    RigCapabilities, RigModel,
};
use crate::part::{RadioController, RadioControllerSeams};
use crate::port::{HaltCause, HaltCauseSeen};
use crate::seams::{
    RadioLinkLine, RadioLinkLogSeam, ReceiveSeam, SettingsSeam, ShackSeam, SliceAudioValues,
    SliceTwinTimeSeam, TransmitSeam,
};
use crate::serial_ports::{PcSerialPort, SerialPortsSeam, SerialPortsUnreadable};
use crate::values::{
    FrequencyRange, RadioAbility, RadioControllerSettings, RadioMode, Sideband, StationValues,
};

pub(super) const MODEL: &str = "Maker Radio 1";

pub(super) const FORMAT: NativeFormat = NativeFormat {
    rate_hz: 48_000,
    channels: 1,
    encoding: SampleEncoding::Float32,
};

/// What a station's transmit got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Got {
    Approved(i64),
    Released,
    Refused(TransmitterRefusal),
    Started,
    Ended,
}

type Answer = Result<HamlibAnswer, ExchangeFailure>;
pub(super) type Rule = Box<dyn FnMut(&HamlibExchange) -> Option<Answer>>;

pub(super) struct World {
    pub(super) now: i64,
    // The radio.
    pub(super) port: &'static str,
    pub(super) rate: i64,
    pub(super) dial_hz: f64,
    pub(super) second_vfo_hz: f64,
    pub(super) radio_mode: RadioMode,
    pub(super) split: bool,
    pub(super) vox: bool,
    pub(super) power: f64,
    pub(super) transmitting: bool,
    pub(super) alc: f64,
    pub(super) po: f64,
    pub(super) swr: f64,
    pub(super) abilities: Vec<RadioAbility>,
    /// Goes before the radio's own answer.
    pub(super) rule: Option<Rule>,
    /// No exchange is answered, and Hamlib's call does not return.
    pub(super) hangs: bool,
    /// What the radio got, without the readings of a poll.
    pub(super) commands: Vec<HamlibExchange>,
    /// The times of the last exchange begun.
    pub(super) times: Option<ExchangeTimes>,
    pub(super) opens: Vec<(String, i64)>,
    /// Where the serial port is open now.
    open_at: Option<(String, i64)>,
    in_work: Option<(HamlibExchange, i64, i64)>,
    given: bool,
    // The FlexRadio.
    pub(super) flex_there: bool,
    pub(super) slices: Vec<(char, f64, RadioMode)>,
    pub(super) flex_next: VecDeque<char>,
    pub(super) transmitter_slice: Option<char>,
    pub(super) flex_reports: Vec<FlexReport>,
    pub(super) flex_commands: Vec<FlexCommand>,
    pub(super) flex_end: Option<SessionEnd>,
    // The AudioEndpoints.
    pub(super) input: VecDeque<AudioInputEvent>,
    pub(super) output: AudioOutputState,
    /// Each sample written to the output AudioEndpoint, with when it was written.
    pub(super) written: Vec<(i64, f32)>,
    playing_from: i64,
    // The neighbours.
    pub(super) transmit: Vec<(StationLetter, Got)>,
    pub(super) receive: Vec<SliceAudioValues>,
    pub(super) blocks: Vec<AudioBlock>,
    pub(super) causes: Vec<HaltCause>,
    pub(super) saved: Vec<SaveShack>,
    pub(super) logged: Vec<RadioLinkLine>,
}

#[derive(Clone)]
struct Fake(Rc<RefCell<World>>);

impl World {
    fn own_answer(&mut self, exchange: &HamlibExchange) -> Answer {
        let done = Ok(HamlibAnswer::Done);
        match exchange {
            HamlibExchange::Open {
                serial_port,
                serial_rate,
                ..
            } => {
                self.opens.push((serial_port.clone(), *serial_rate));
                self.open_at = Some((serial_port.clone(), *serial_rate));
                if serial_port == "COM9" {
                    return Err(ExchangeFailure::PortFailed);
                }
                let range = |low_hz, high_hz| FrequencyRange { low_hz, high_hz };
                Ok(HamlibAnswer::Opened(RigCapabilities {
                    abilities: self.abilities.clone(),
                    data_mode_in_ranges: true,
                    data_mode_in_filters: true,
                    rx_range_lists: [vec![range(30_000, 60_000_000)], Vec::new()],
                    tx_range_lists: [Vec::new(), Vec::new()],
                    ptt_mic_and_data: true,
                }))
            }
            HamlibExchange::Close => {
                self.open_at = None;
                done
            }
            HamlibExchange::ReadFrequency => {
                let here = self.open_at == Some((self.port.to_owned(), self.rate));
                if here {
                    Ok(HamlibAnswer::Frequency(self.dial_hz))
                } else {
                    Err(ExchangeFailure::Timeout)
                }
            }
            HamlibExchange::SetFrequency(hz) => {
                self.dial_hz = *hz;
                done
            }
            HamlibExchange::ReadRadioMode => Ok(HamlibAnswer::RadioMode(self.radio_mode)),
            HamlibExchange::SetRadioMode { mode, .. } => {
                self.radio_mode = *mode;
                done
            }
            HamlibExchange::ReadSplit => Ok(HamlibAnswer::Switch(self.split)),
            HamlibExchange::SetSplit(on) => {
                self.split = *on;
                done
            }
            HamlibExchange::ReadSecondVfo => Ok(HamlibAnswer::Frequency(self.second_vfo_hz)),
            HamlibExchange::SetSecondVfo(hz) => {
                self.second_vfo_hz = *hz;
                done
            }
            HamlibExchange::SetSecondVfoRadioMode { .. } => done,
            HamlibExchange::ReadTransmitting => Ok(HamlibAnswer::Switch(self.transmitting)),
            HamlibExchange::Key { .. } => {
                self.transmitting = true;
                done
            }
            HamlibExchange::Release => {
                self.transmitting = false;
                done
            }
            HamlibExchange::ReadVox => Ok(HamlibAnswer::Switch(self.vox)),
            HamlibExchange::SetVox(on) => {
                self.vox = *on;
                done
            }
            HamlibExchange::ReadOutputPower => Ok(HamlibAnswer::Level(self.power)),
            HamlibExchange::SetOutputPower(level) => {
                self.power = *level;
                done
            }
            HamlibExchange::ReadMeter(meter) => Ok(HamlibAnswer::Level(match meter {
                Meter::Alc => self.alc,
                Meter::Po => self.po,
                Meter::Swr => self.swr,
            })),
        }
    }

    fn frames(&self) -> u64 {
        u64::try_from((self.now - self.playing_from) * 48).unwrap_or(0)
    }
}

impl HamlibSeam for Fake {
    fn rigs(&self) -> Vec<RegisteredRig> {
        vec![RegisteredRig {
            model: RigModel(1),
            rig: wsjt_rust_settings::HamlibRig {
                manufacturer: "Maker".to_owned(),
                model_name: "Radio 1".to_owned(),
                on_serial_port: true,
            },
            lowest_serial_rate: 4800,
            highest_serial_rate: 19_200,
            timeout_ms: 600,
        }]
    }

    fn begin(&mut self, exchange: HamlibExchange, times: ExchangeTimes) {
        assert!(self.ready(), "{exchange:?} while a call runs");
        assert!(times.answer_max_ms <= times.exchange_max_ms);
        let mut world = self.0.borrow_mut();
        let reads = matches!(
            exchange,
            HamlibExchange::ReadFrequency
                | HamlibExchange::ReadRadioMode
                | HamlibExchange::ReadSplit
                | HamlibExchange::ReadSecondVfo
                | HamlibExchange::ReadTransmitting
                | HamlibExchange::ReadVox
                | HamlibExchange::ReadOutputPower
        );
        if !reads {
            world.commands.push(exchange.clone());
        }
        let now = world.now;
        world.times = Some(times);
        world.in_work = Some((exchange, now, times.answer_max_ms));
        world.given = false;
    }

    fn ended(&mut self) -> Option<Answer> {
        let mut world = self.0.borrow_mut();
        let (exchange, since, answer_max_ms) = world.in_work.clone()?;
        if world.given {
            return None;
        }
        let late = world.now - since >= answer_max_ms;
        if world.hangs {
            world.given = late;
            return late.then_some(Err(ExchangeFailure::Timeout));
        }
        let rule = world.rule.as_mut().and_then(|rule| rule(&exchange));
        let answer = rule.unwrap_or_else(|| world.own_answer(&exchange));
        if answer == Err(ExchangeFailure::Timeout) && !late {
            return None;
        }
        world.in_work = None;
        Some(answer)
    }

    fn ready(&self) -> bool {
        let mut world = self.0.borrow_mut();
        if world.given && !world.hangs {
            world.in_work = None;
        }
        world.in_work.is_none()
    }
}

impl SerialPortsSeam for Fake {
    fn begin_reading(&mut self) {}

    fn reading(&mut self) -> Option<Result<Vec<PcSerialPort>, SerialPortsUnreadable>> {
        let port = |name: &str| PcSerialPort {
            name: name.to_owned(),
            friendly_name: None,
            usb_vendor: None,
            usb_product: None,
            container: Some(format!("container of {name}")),
            usb_parent: None,
        };
        Some(Ok(["COM12", "COM9", "COM11"].map(port).to_vec()))
    }
}

impl FlexSessionSeam for Fake {
    fn begin_search(&mut self, _place: FlexPlace) {
        let mut world = self.0.borrow_mut();
        let report = if world.flex_there {
            FlexReport::RadioFound(flex_radio())
        } else {
            FlexReport::Ended(SessionEnd::RadioNotFound)
        };
        world.flex_reports.push(report);
    }

    fn begin_attempt(&mut self, _setup: FlexSetup) {
        let mut world = self.0.borrow_mut();
        if let Some(end) = world.flex_end.filter(|_| world.flex_there) {
            return world.flex_reports.push(FlexReport::Ended(end));
        }
        if !world.flex_there {
            let end = SessionEnd::RadioNotFound;
            return world.flex_reports.push(FlexReport::Ended(end));
        }
        let there: Vec<char> = world.slices.iter().map(|s| s.0).collect();
        for letter in there {
            world.flex_reports.push(FlexReport::SliceThere(letter));
        }
        let abilities = world.abilities.clone();
        world.flex_reports.push(FlexReport::SessionOpened {
            abilities,
            dial_range: None,
            tx_ranges: Vec::new(),
        });
    }

    fn begin_command(&mut self, command: FlexCommand) {
        let mut world = self.0.borrow_mut();
        if !matches!(
            command,
            FlexCommand::ReadSlice(_) | FlexCommand::ReadTransmitting
        ) {
            world.flex_commands.push(command);
        }
        let mut end = Ok(());
        match command {
            FlexCommand::OpenSlice => match world.flex_next.pop_front() {
                Some(letter) => {
                    let mode = RadioMode {
                        sideband: Some(Sideband::Lsb),
                        data: false,
                    };
                    world.slices.push((letter, 1_000_000.0, mode));
                    world.flex_reports.push(FlexReport::SliceOpened(letter));
                }
                None => end = Err(crate::flex_session::FlexCommandFailure::Rejected),
            },
            FlexCommand::CloseSlice(letter) => {
                world.slices.retain(|s| s.0 != letter);
                world.flex_reports.push(FlexReport::SliceGone(letter));
            }
            FlexCommand::OpenAudioStreams => {
                let there: Vec<char> = world.slices.iter().map(|s| s.0).collect();
                for letter in there {
                    let there = true;
                    world
                        .flex_reports
                        .push(FlexReport::AudioStream { letter, there });
                }
            }
            FlexCommand::ReadSlice(letter) => {
                let slice = world.slices.iter().copied().find(|s| s.0 == letter);
                if let Some((letter, dial_frequency_hz, radio_mode)) = slice {
                    world.flex_reports.push(FlexReport::DialFrequency {
                        letter,
                        dial_frequency_hz,
                    });
                    world
                        .flex_reports
                        .push(FlexReport::RadioMode { letter, radio_mode });
                }
            }
            FlexCommand::TuneSlice {
                letter,
                dial_frequency_hz,
                radio_mode,
            } => {
                if let Some(slice) = world.slices.iter_mut().find(|s| s.0 == letter) {
                    slice.1 = dial_frequency_hz.unwrap_or(slice.1);
                    slice.2 = radio_mode;
                    let dial_frequency_hz = slice.1;
                    world.flex_reports.push(FlexReport::DialFrequency {
                        letter,
                        dial_frequency_hz,
                    });
                    world
                        .flex_reports
                        .push(FlexReport::RadioMode { letter, radio_mode });
                }
            }
            FlexCommand::MoveTransmitter(letter) => {
                world.transmitter_slice = Some(letter);
                world
                    .flex_reports
                    .push(FlexReport::TransmitterSlice(Some(letter)));
            }
            FlexCommand::Key => world.transmitting = true,
            FlexCommand::Release => world.transmitting = false,
            FlexCommand::ReadTransmitting => {
                let transmitting = world.transmitting;
                world
                    .flex_reports
                    .push(FlexReport::Transmitting(transmitting));
            }
        }
        world.flex_reports.push(FlexReport::CommandEnded(end));
    }

    fn close(&mut self) {
        self.0.borrow_mut().flex_reports = vec![FlexReport::Closed];
    }

    fn reports(&mut self) -> Vec<FlexReport> {
        std::mem::take(&mut self.0.borrow_mut().flex_reports)
    }

    fn audio_packets(&mut self, _letter: char, _now: TimeOfDayMs) -> Vec<AudioPacket> {
        Vec::new()
    }
}

impl AudioInputSeam for Fake {
    fn open(&mut self, _audio_endpoint: &str) -> Box<dyn AudioInputStream> {
        Box::new(self.clone())
    }
}

impl AudioInputStream for Fake {
    fn events(&mut self) -> Vec<AudioInputEvent> {
        self.0.borrow_mut().input.drain(..).collect()
    }
}

impl AudioOutputSeam for Fake {
    fn open(&mut self, _audio_endpoint: &str, rate_hz: u32) -> Box<dyn AudioOutputStream> {
        assert_eq!(rate_hz, 48_000);
        let mut world = self.0.borrow_mut();
        world.written.clear();
        world.playing_from = world.now;
        drop(world);
        Box::new(self.clone())
    }
}

impl AudioOutputStream for Fake {
    fn state(&mut self) -> AudioOutputState {
        self.0.borrow().output
    }

    fn write(&mut self, data: &[u8]) {
        let mut world = self.0.borrow_mut();
        let now = world.now;
        for b in data.as_chunks::<4>().0 {
            let sample = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            world.written.push((now, sample));
        }
    }

    fn frames_played(&mut self) -> u64 {
        // It plays what it has and waits for nothing: the frames come in time here.
        let world = self.0.borrow();
        world.frames().min(world.written.len() as u64)
    }

    fn drop_unplayed(&mut self) {
        let played = usize::try_from(self.frames_played()).unwrap_or(0);
        self.0.borrow_mut().written.truncate(played);
    }
}

impl TransmitSeam for Fake {
    fn approval_changed(&mut self, letter: StationLetter, approved: bool, shift_hz: i64) {
        let got = if approved {
            Got::Approved(shift_hz)
        } else {
            Got::Released
        };
        self.0.borrow_mut().transmit.push((letter, got));
    }

    fn transmitter_refused(&mut self, letter: StationLetter, refused: TransmitterRefused) {
        let got = Got::Refused(refused.reason);
        self.0.borrow_mut().transmit.push((letter, got));
    }

    fn audio_started(&mut self, letter: StationLetter, _: AudioStarted) {
        self.0.borrow_mut().transmit.push((letter, Got::Started));
    }

    fn audio_ended(&mut self, letter: StationLetter, _: AudioEnded) {
        self.0.borrow_mut().transmit.push((letter, Got::Ended));
    }
}

impl ReceiveSeam for Fake {
    fn slice_audio_changed(&mut self, _letter: StationLetter, values: SliceAudioValues) {
        self.0.borrow_mut().receive.push(values);
    }

    fn audio_block(&mut self, _letter: StationLetter, audio_block: AudioBlock) {
        self.0.borrow_mut().blocks.push(audio_block);
    }
}

impl ShackSeam for Fake {
    fn halt_cause_seen(&mut self, seen: HaltCauseSeen) {
        self.0.borrow_mut().causes.push(seen.halt_cause);
    }
}

impl SettingsSeam for Fake {
    fn save_shack(&mut self, save_shack: SaveShack) {
        self.0.borrow_mut().saved.push(save_shack);
    }
}

impl RadioLinkLogSeam for Fake {
    fn line(&mut self, line: RadioLinkLine) {
        self.0.borrow_mut().logged.push(line);
    }
}

impl SliceTwinTimeSeam for Fake {
    fn time_of_day(&self) -> TimeOfDayMs {
        TimeOfDayMs(1_700_000_000_000 + self.0.borrow().now)
    }
}

impl PassedTimeSeam for Fake {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.borrow().now)
    }
}

pub(super) fn flex_radio() -> RadioChoice {
    RadioChoice {
        model: "FLEX-6400".to_owned(),
        kind: RadioKind::FlexRadio,
        slices_offered: 2,
    }
}

pub(super) fn cat_radio() -> RadioChoice {
    RadioChoice {
        model: MODEL.to_owned(),
        kind: RadioKind::Cat,
        slices_offered: 1,
    }
}

pub(super) struct Shack {
    pub(super) world: Rc<RefCell<World>>,
    pub(super) part: RadioController,
    pub(super) settings: RadioControllerSettings,
}

pub(super) const STATION: StationValues = StationValues {
    operating_mode: OperatingMode::Ft8,
    auto_on: false,
    qso_active: false,
};

impl Shack {
    /// The shack with the radio named, before it is in service.
    pub(super) fn new(radio: Option<RadioChoice>, change: impl FnOnce(&mut World)) -> Self {
        Self::with_settings(radio, change, |_| ())
    }

    pub(super) fn with_settings(
        radio: Option<RadioChoice>,
        change: impl FnOnce(&mut World),
        set: impl FnOnce(&mut RadioControllerSettings),
    ) -> Self {
        let mut world = World {
            now: 1_000_000,
            port: "COM12",
            rate: 9600,
            dial_hz: 7_000_000.0,
            second_vfo_hz: 7_000_000.0,
            radio_mode: RadioMode {
                sideband: Some(Sideband::Lsb),
                data: false,
            },
            split: true,
            vox: true,
            power: 1.0,
            transmitting: false,
            alc: 0.0,
            po: 0.0,
            swr: 1.0,
            abilities: vec![
                RadioAbility::KeyOverLink,
                RadioAbility::SetPower,
                RadioAbility::Split,
            ],
            rule: None,
            hangs: false,
            commands: Vec::new(),
            times: None,
            opens: Vec::new(),
            open_at: None,
            in_work: None,
            given: false,
            flex_there: false,
            slices: Vec::new(),
            flex_next: VecDeque::new(),
            transmitter_slice: None,
            flex_reports: Vec::new(),
            flex_commands: Vec::new(),
            flex_end: None,
            input: VecDeque::from([AudioInputEvent::Opened(FORMAT)]),
            output: AudioOutputState::Open(FORMAT),
            written: Vec::new(),
            playing_from: 0,
            transmit: Vec::new(),
            receive: Vec::new(),
            blocks: Vec::new(),
            causes: Vec::new(),
            saved: Vec::new(),
            logged: Vec::new(),
        };
        change(&mut world);
        let world = Rc::new(RefCell::new(world));
        let fake = || Box::new(Fake(Rc::clone(&world)));
        let seams = RadioControllerSeams {
            transmit: fake(),
            receive: fake(),
            shack: fake(),
            settings: fake(),
            slice_twin_time: fake(),
            passed_time: fake(),
            hamlib: fake(),
            radio_link_log: fake(),
            serial_ports: fake(),
            audio_input: fake(),
            audio_output: fake(),
            flex_session: fake(),
        };
        let frequency = |band: &str, dial_frequency_hz| WorkingFrequency {
            operating_mode: OperatingMode::Ft8,
            band: band.to_owned(),
            dial_frequency_hz,
        };
        let mut settings = RadioControllerSettings {
            radio,
            cat_place: None,
            slice_count: 1,
            split: SplitOperation::NoSplit,
            working_frequencies: vec![
                frequency("20m", 14_074_000),
                frequency("40m", 7_074_000),
                frequency("2m", 144_174_000),
            ],
            station_records: Vec::new(),
            input_audio_endpoint: Some("in".to_owned()),
            output_audio_endpoint: Some("out".to_owned()),
            remember_tune_level: false,
            kept_audio_drives: Vec::new(),
            kept_tune_levels: Vec::new(),
            kept_tx_powers: Vec::new(),
            kept_common_audio_drive: -10,
            gui_client: None,
            flex_radio_address: None,
            flex_discovery_address: None,
            flex_register_port: None,
        };
        set(&mut settings);
        let mut part = RadioController::new(seams, settings.clone());
        for letter in [StationLetter::A, StationLetter::B] {
            part.station_changed(letter, STATION);
        }
        Shack {
            world,
            part,
            settings,
        }
    }

    /// The shack in service with the radio linked and ready to transmit.
    pub(super) fn linked(radio: RadioChoice, change: impl FnOnce(&mut World)) -> Self {
        Self::linked_with(radio, change, |_| ())
    }

    pub(super) fn linked_with(
        radio: RadioChoice,
        change: impl FnOnce(&mut World),
        set: impl FnOnce(&mut RadioControllerSettings),
    ) -> Self {
        let mut shack = Self::with_settings(Some(radio), change, set);
        shack.part.shack_in_service_changed(true);
        shack.run_until("the radio linked", |s| {
            !s.part.attached_letters().is_empty()
        });
        shack.run_ms(600);
        shack.forget();
        shack
    }

    pub(super) fn forget(&mut self) {
        let mut world = self.world.borrow_mut();
        world.commands.clear();
        world.opens.clear();
        world.flex_commands.clear();
        world.transmit.clear();
        world.causes.clear();
        world.saved.clear();
        world.logged.clear();
        world.receive.clear();
    }

    pub(super) fn run_ms(&mut self, ms: i64) {
        for _ in 0..ms / 10 {
            self.world.borrow_mut().now += 10;
            self.part.run();
        }
    }

    /// Runs until it is so, and gives how long that took.
    pub(super) fn run_until(&mut self, what: &str, so: impl Fn(&Self) -> bool) -> i64 {
        let begun = self.world.borrow().now;
        while !so(self) {
            let passed = self.world.borrow().now - begun;
            assert!(passed < 120_000, "{what} does not come");
            self.run_ms(10);
        }
        let now = self.world.borrow().now;
        now - begun
    }

    pub(super) fn request(&mut self, letter: StationLetter, transmitter_use: TransmitterUse) {
        let request = RequestTransmitter {
            tx_offset_hz: 2100.0,
            transmitter_use,
        };
        self.part.request_transmitter(letter, request);
    }

    /// A has the transmitter for a message and the radio is keyed.
    pub(super) fn key(&mut self) {
        self.request(StationLetter::A, TransmitterUse::ForMessage);
        self.run_ms(300);
        assert!(self.world.borrow().transmitting);
    }

    pub(super) fn got(&self) -> Vec<Got> {
        self.world.borrow().transmit.iter().map(|g| g.1).collect()
    }

    pub(super) fn commands(&self) -> Vec<HamlibExchange> {
        self.world.borrow().commands.clone()
    }
}
