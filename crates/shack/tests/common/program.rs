//! The assembled program for a test: ShackProgram::start with every part of the product, and
//! TestFakes only at the OutsideThings and at the clock.
//!
//! - The radio over CAT answers at Hamlib on COM4 alone, and the list of serial ports holds COM4
//!   alone, an invented port, unless the test moves the radio ('TestUsb'). On the simulators (`on_the_pc`) and in the LiveTest on the real
//!   IC-7300 (`on_the_pc_at`) the test names the port, again as the one port of the list. Where it
//!   names an address in its place, the list holds MADE_UP_PORT alone, and Hamlib gets the address.
//! - The FlexRadio is the stand-in at FlexSessionSeam ('flex-waits'): as many slices as the test
//!   gives it, and no keyOverLink, as the model's link reports while CL-013-09 is NotStated, so
//!   nothing transmits on it. It proves the stations, not the FlexRadio's link. A tuning its slice
//!   does not take ends with readbackMismatch ('CL-013-07').
//! - The settings are the product's files in the test's dataDirectory. Only the listener's
//!   port is the test's: a stand-in in front of the files gives a free one at each read.
//! - The dataDirectory is a folder of the test: no test reaches the user's own.
//! - Nothing reaches the network: names do not resolve, but for that of PSK Reporter's collector to
//!   a socket of the test (`Start::collector`); a UDP link ends at the test ('TestUdp'),
//!   the Fox verifier never answers, and a download has no connection.
//! - One TestClock gives the PC's time of day and the passed time; the test steps it, and each
//!   step waits for the shack's threads to follow it and for the DecoderRuns at work to end. It
//!   stands while the settings' files are being written, which takes the PC's own time.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::ffi::OsString;
use std::io::{self, Write};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use socket2::{Domain, Socket, Type};
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, SendMessageW, WM_CLOSE, WM_ENDSESSION,
    WM_QUERYENDSESSION,
};
use wsjt_rust_bandpicture::reception_report_link::{COLLECTOR_HOST, COLLECTOR_PORT};
use wsjt_rust_bandpicture::{BuiltInRoots, NameResolutionSeam, PSKSpotLink, PskSpotsSeam};
use wsjt_rust_qso::{
    FoxVerificationAnswer, FoxVerificationQuery, FoxVerificationSeam, HaltQSO, Message, StartCQ,
};
use wsjt_rust_radiocontroller::ChooseBand;
use wsjt_rust_radiocontroller::{
    AudioInputEvent, AudioInputSeam, AudioInputStream, AudioOutputSeam, AudioOutputState,
    AudioOutputStream, AudioPacket, ExchangeFailure, ExchangeTimes, FlexCommand, FlexPlace,
    FlexReport, FlexSessionSeam, FlexSetup, FrequencyRange, HaltCause, HamlibAnswer,
    HamlibExchange, HamlibRig, HamlibSeam, LevelResult, LevelWarning, Meter, NativeBuffer,
    NativeFormat, PcSerialPort, RadioAbility, RadioLinkLine, RadioMode, RadioNotReady,
    RegisteredRig, RigCapabilities, RigModel, SampleEncoding, SerialPortsSeam,
    SerialPortsUnreadable, SetAttenuator, Sideband,
};
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::RankedMessage;
use wsjt_rust_receive::{DecoderPaceSeam, DecoderPoint, DecoderStep, OperatingSystemDecoderPace};
use wsjt_rust_settings::{
    Activity, AudioDirection, AudioEndpointsReading, BandLevel, CabrilloHeader,
    CountryFileDownload, CountryFileQuery, CountryFileSeam, DisplaySettings, FileStorage,
    KeepOutcome, KeepStep, KeepingId, KeptPart, KeptPartKind, KeptRead, KeptShackSettings,
    LoTWStationLocation, MostWantedDownload, MostWantedListSeam, MostWantedQuery, NamedDirectory,
    OperatingMode, OperatingSystemTimer, PcAudioSeam, RadioChoice, RadioKind, ReadAudioEndpoint,
    ReadAudioEndpoints, SaveShack, SettingChange, ShackSettings, StationLetter, StationRecord,
    StorageSeam, WorkingFrequency,
};
use wsjt_rust_settings::{
    Contest, CreateEntry, CreateSettings, OperatingStrategy, ReplaceContestFile, SelectContest,
    SettingsCollection, SettingsQuestion, SettingsRefusal, SettingsRefused, UpdateEntry,
    WantedEntry,
};
use wsjt_rust_shack::{
    socket_protocol, AppWindowId, AppWindowSeam, AppWindowsThere, MainWindow,
    OperatingSystemOtherShack, OperatingSystemPcSession, OperatingSystemThreadPace, OtherShackSeam,
    PageOpening, PcSessionSeam, ProgramSeams, Rest, ShackLife, ShackProgram, ShackStartRefusal,
    ShackThread, StartErrorSeam, ThreadPaceSeam, UiAct, UiChange, UisSeam, WindowPlace,
};
use wsjt_rust_shacklog::{
    DXCallGiven, LinkOpening, LogFolder, ShackLogFile, StoreSeam, TqslCommand, TqslProcess,
    TqslSeam, UdpLink, UdpOpening, UdpSeam,
};
use wsjt_rust_shacktime::TimeOfDayMs;
use wsjt_rust_transmit::{SetTune, SetTxOffset};
use wsjt_rust_ui::{
    ActAnswer, EmergencyHaltRequest, RankedMessageRef, SetAuto, SetOperatingMode,
    SetOperatingStrategy, SetSpecialActivity, ShackAct, ShackCloseAnswer, ShackValue,
    ShackValueName, StationAct, StationChosen, StationItem, StationValue, StationValueName,
};

use super::band_sound::BandSound;
use super::json::Json;
use super::signal::{self, Signal, RATE};
use super::{receive, wait_for, wait_until, web, HangGuard, TestClock, TestFolder, HANGS, T0};

pub const CALLSIGN: &str = "K1ABC";
pub const GRID: &str = "FN42";
/// The callsign the operator gives the shack in place of CALLSIGN.
pub const NEW_CALLSIGN: &str = "K2DEF";
/// The station that answers on the band.
pub const OTHER: &str = "W9XYZ";
pub const OTHER_GRID: &str = "EN37";
pub const COM4: &str = "COM4";
pub const INPUT: &str = "{test-input}";
pub const OUTPUT: &str = "{test-output}";
pub const DIAL_20M_FT8: f64 = 14_074_000.0;
pub const DIAL_20M_FT4: f64 = 14_080_000.0;
pub const DIAL_40M_FT8: f64 = 7_074_000.0;
/// The period of FT8.
pub const PERIOD_MS: i64 = OperatingMode::Ft8.properties().period_ms;
/// How far the clock goes in one step of `TestProgram::run`.
pub const STEP_MS: i64 = 100;
/// The model under which the stand-in FlexRadio is found.
pub const FLEX_6600: &str = "FLEX-6600";

pub const USB_DATA: RadioMode = RadioMode {
    sideband: Some(Sideband::Usb),
    data: true,
};
pub const FLOAT_STEREO: NativeFormat = NativeFormat {
    rate_hz: 48_000,
    channels: 2,
    encoding: SampleEncoding::Float32,
};

pub const LETTERS: [StationLetter; 6] = [
    StationLetter::A,
    StationLetter::B,
    StationLetter::C,
    StationLetter::D,
    StationLetter::E,
    StationLetter::F,
];

/// The period of the OperatingMode.
pub fn period_ms(mode: OperatingMode) -> i64 {
    mode.properties().period_ms
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

// ---------------------------------------------------------------------------------------------
// What happened at the OutsideThings, in one order.

#[derive(Debug, Clone, PartialEq)]
pub enum Happened {
    PortsRead,
    Exchange(HamlibExchange),
    Flex(FlexCommand),
    FlexSearch,
    FlexAttempt,
    FlexClose,
    InputOpened(String),
    InputClosed(String),
    OutputOpened(String),
    OutputClosed(String),
    PcReleased,
    /// A text the operator is shown on the PC ('StartErrorSeam').
    Told(String),
    /// A MainWindow of this origin was opened on a TestDesktop, with what else was asked of the
    /// windows there.
    AppWindow(String),
    WindowToFront(AppWindowId),
    WindowToClose(AppWindowId),
    WindowPlaced(AppWindowId, WindowPlace),
    TqslStarted,
    TqslEnded,
}

#[derive(Clone, Default)]
pub struct Record(Arc<Mutex<Vec<Happened>>>);

impl Record {
    pub fn push(&self, happened: Happened) {
        lock(&self.0).push(happened);
    }

    pub fn all(&self) -> Vec<Happened> {
        lock(&self.0).clone()
    }

    pub fn len(&self) -> usize {
        lock(&self.0).len()
    }

    /// The place of the first that matches, from `from` on.
    pub fn first_from(&self, from: usize, matches: impl Fn(&Happened) -> bool) -> Option<usize> {
        let all = lock(&self.0);
        (from..all.len()).find(|&at| matches(&all[at]))
    }

    pub fn first(&self, matches: impl Fn(&Happened) -> bool) -> Option<usize> {
        self.first_from(0, matches)
    }

    pub fn count(&self, matches: impl Fn(&Happened) -> bool) -> usize {
        lock(&self.0).iter().filter(|h| matches(h)).count()
    }
}

pub fn is_key(h: &Happened) -> bool {
    matches!(
        h,
        Happened::Exchange(HamlibExchange::Key { .. }) | Happened::Flex(FlexCommand::Key)
    )
}

pub fn is_release(h: &Happened) -> bool {
    matches!(
        h,
        Happened::Exchange(HamlibExchange::Release) | Happened::Flex(FlexCommand::Release)
    )
}

pub fn is_link_close(h: &Happened) -> bool {
    matches!(
        h,
        Happened::Exchange(HamlibExchange::Close) | Happened::FlexClose
    )
}

// ---------------------------------------------------------------------------------------------
// The USB of the PC.

/// The radio in one socket: what Windows gives it there.
#[derive(Debug, Clone, PartialEq)]
pub struct RadioInSocket {
    pub port: String,
    pub input: String,
    pub output: String,
    pub container: String,
    pub usb_parent: String,
}

impl RadioInSocket {
    /// Where the radio of every test is at first, on this port.
    fn first(port: &str) -> Self {
        RadioInSocket {
            port: port.into(),
            input: INPUT.into(),
            output: OUTPUT.into(),
            container: "{test-container}".into(),
            usb_parent: "{test-parent}".into(),
        }
    }
}

struct Usb {
    /// The serial ports of other devices, which open and give no answer. They stand first in the
    /// list.
    other_ports: Vec<String>,
    radio: Option<RadioInSocket>,
}

/// What is plugged into the PC: the serial ports and the AudioEndpoints the PC lists. At first it is
/// the radio alone, on COM4 with INPUT and OUTPUT.
#[derive(Clone)]
pub struct TestUsb(Arc<Mutex<Usb>>);

impl Default for TestUsb {
    fn default() -> Self {
        Self::with_radio_on(COM4)
    }
}

impl TestUsb {
    pub fn with_radio_on(port: &str) -> Self {
        TestUsb(Arc::new(Mutex::new(Usb {
            other_ports: Vec::new(),
            radio: Some(RadioInSocket::first(port)),
        })))
    }

    /// Another device brings a serial port.
    pub fn other_port_comes(&self, port: &str) {
        lock(&self.0).other_ports.push(port.into());
    }

    /// The radio is unplugged: its serial port and its AudioEndpoints are gone.
    pub fn radio_goes(&self) {
        lock(&self.0).radio = None;
    }

    pub fn radio_comes(&self, socket: RadioInSocket) {
        lock(&self.0).radio = Some(socket);
    }

    fn radio(&self) -> Option<RadioInSocket> {
        lock(&self.0).radio.clone()
    }

    fn is_other_port(&self, port: &str) -> bool {
        lock(&self.0).other_ports.iter().any(|p| p == port)
    }

    fn has_input(&self, id: &str) -> bool {
        self.radio().is_some_and(|r| r.input == id)
    }

    fn has_output(&self, id: &str) -> bool {
        self.radio().is_some_and(|r| r.output == id)
    }

    fn serial_ports(&self) -> Vec<PcSerialPort> {
        let port = |name: &str, container: String, usb_parent: String| PcSerialPort {
            name: name.into(),
            friendly_name: Some(format!("Silicon Labs CP210x USB to UART Bridge ({name})")),
            usb_vendor: Some("10C4".into()),
            usb_product: Some("EA60".into()),
            container: Some(container),
            usb_parent: Some(usb_parent),
        };
        let usb = lock(&self.0);
        let others = usb.other_ports.iter().map(|name| {
            let (container, parent) = (
                format!("{{container {name}}}"),
                format!("{{parent {name}}}"),
            );
            port(name, container, parent)
        });
        let radio = usb.radio.iter();
        let radio = radio.map(|r| port(&r.port, r.container.clone(), r.usb_parent.clone()));
        others.chain(radio).collect()
    }

    fn audio_endpoints(&self) -> Vec<ReadAudioEndpoint> {
        let Some(radio) = self.radio() else {
            return Vec::new();
        };
        let endpoint = |id: &str, name: &str, direction| ReadAudioEndpoint {
            id: id.into(),
            friendly_name: name.into(),
            direction,
            container_id: Some(radio.container.clone()),
            usb_parent: Some(radio.usb_parent.clone()),
        };
        vec![
            endpoint(
                &radio.input,
                "USB Audio CODEC (input)",
                AudioDirection::Input,
            ),
            endpoint(
                &radio.output,
                "USB Audio CODEC (output)",
                AudioDirection::Output,
            ),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// The radio over CAT.

pub type ExchangeMatch = fn(&HamlibExchange) -> bool;

pub struct Cat {
    pub dial_hz: f64,
    pub radio_mode: RadioMode,
    pub split: bool,
    pub vox: bool,
    pub output_power: f64,
    pub transmitting: bool,
    pub swr: f64,
    /// The meter of the ALC, and that of the output power on Hamlib's scale.
    pub alc: Alc,
    pub po: f64,
    /// The attenuator in dB and the number of the preamp the radio has; 0 is off.
    pub attenuator_db: i64,
    pub preamp: i64,
    /// It answers no exchange after the opening: the link is missing.
    pub silent: bool,
    /// Its serial port is gone from the PC, as with the cable pulled: every exchange fails at once.
    pub port_gone: bool,
    /// The exchanges it takes without any effect: a difference that cannot be set back.
    pub takes_only: Vec<ExchangeMatch>,
    /// The exchanges it refuses.
    pub refuses: Vec<ExchangeMatch>,
    /// Hamlib's call of the close does not return until `call_returns`.
    pub close_hangs: bool,
    pub open: bool,
    /// What is open is the port of another device, not the radio's.
    at_other_port: bool,
    in_work: Option<CatWork>,
    call_held: bool,
}

/// What the meter of the ALC shows, on Hamlib's scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Alc {
    /// This, whatever plays.
    Shows(f64),
    /// What `alc_of` gives for the sound that plays: it rises to it at once and falls to it by
    /// ALC_FALLS_PER_S at the most.
    FollowsTheSound,
}

/// How far the ALC falls in a second, however low the new AudioDrive is. Measured on the IC-7300:
/// from 0.84 to 0 in 2.3 s after a change from 0 to -25 dB.
const ALC_FALLS_PER_S: f64 = 0.36;

/// The ALC of an IC-7300 for a sound of this peak, in dB relative to full scale, as measured on the
/// radio: 0.78 from -5 dB up, 0.05 at -16 dB and 0 from -17 dB down.
fn alc_of(peak_db: i64) -> f64 {
    const FULL: (i64, f64) = (-5, 0.78);
    const LEAST: (i64, f64) = (-16, 0.05);
    let per_db = (FULL.1 - LEAST.1) / (FULL.0 - LEAST.0) as f64;
    match peak_db {
        db if db >= FULL.0 => FULL.1,
        db if db >= LEAST.0 => LEAST.1 + (db - LEAST.0) as f64 * per_db,
        _ => 0.0,
    }
}

struct CatWork {
    exchange: HamlibExchange,
    began_ms: i64,
    times: ExchangeTimes,
}

/// One time the radio transmitted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Keying {
    pub from_ms: i64,
    /// None while it transmits.
    pub to_ms: Option<i64>,
    /// Its dial when it began.
    pub dial_hz: f64,
}

#[derive(Clone)]
pub struct CatRadio {
    state: Arc<Mutex<Cat>>,
    keyings: Arc<Mutex<Vec<Keying>>>,
    failures: Arc<Mutex<Vec<RadioLinkLine>>>,
    clock: TestClock,
    record: Record,
    /// What the program plays to it.
    audio: TestAudio,
}

pub fn ic_7300() -> RegisteredRig {
    RegisteredRig {
        model: RigModel(3073),
        rig: HamlibRig {
            manufacturer: "Icom".into(),
            model_name: "IC-7300".into(),
            on_serial_port: true,
        },
        lowest_serial_rate: 4800,
        highest_serial_rate: 115_200,
        timeout_ms: 1000,
    }
}

fn range(low_hz: i64, high_hz: i64) -> FrequencyRange {
    FrequencyRange { low_hz, high_hz }
}

pub fn capabilities() -> RigCapabilities {
    let rx = vec![range(30_000, 74_800_000)];
    let tx = vec![
        range(3_500_000, 4_000_000),
        range(7_000_000, 7_300_000),
        range(14_000_000, 14_350_000),
    ];
    RigCapabilities {
        abilities: vec![
            RadioAbility::KeyOverLink,
            RadioAbility::SetPower,
            RadioAbility::Split,
            RadioAbility::ReadAlc,
        ],
        data_mode_in_ranges: true,
        data_mode_in_filters: true,
        rx_range_lists: [rx, Vec::new()],
        tx_range_lists: [tx, Vec::new()],
        ptt_mic_and_data: true,
        smallest_attenuator_db: Some(20),
    }
}

impl CatRadio {
    /// Its meters move no AudioDrive: the ALC is within its limit, and the output power is at the
    /// PowerTarget of a band at 100 percent.
    pub fn new(clock: TestClock, record: Record, audio: TestAudio) -> Self {
        let cat = Cat {
            dial_hz: DIAL_20M_FT8,
            radio_mode: USB_DATA,
            split: false,
            vox: false,
            output_power: 1.0,
            transmitting: false,
            swr: 1.1,
            alc: Alc::Shows(0.01),
            po: 0.9,
            attenuator_db: 0,
            preamp: 0,
            silent: false,
            port_gone: false,
            takes_only: Vec::new(),
            refuses: Vec::new(),
            close_hangs: false,
            open: false,
            at_other_port: false,
            in_work: None,
            call_held: false,
        };
        CatRadio {
            state: Arc::new(Mutex::new(cat)),
            keyings: Arc::default(),
            failures: Arc::default(),
            clock,
            record,
            audio,
        }
    }

    /// Every exchange that has failed, in order, each at the clock's time of its end.
    pub fn failures(&self) -> Vec<RadioLinkLine> {
        lock(&self.failures).clone()
    }

    pub fn set(&self, change: impl FnOnce(&mut Cat)) {
        let mut cat = lock(&self.state);
        change(&mut cat);
        self.note_keying(&cat);
    }

    /// Every time the radio has transmitted, in order, whoever keyed it.
    pub fn keyings(&self) -> Vec<Keying> {
        lock(&self.keyings).clone()
    }

    fn note_keying(&self, cat: &Cat) {
        let mut keyings = lock(&self.keyings);
        let now = self.clock.now();
        match keyings.last_mut().filter(|k| k.to_ms.is_none()) {
            Some(open) if !cat.transmitting => open.to_ms = Some(now),
            None if cat.transmitting => keyings.push(Keying {
                from_ms: now,
                to_ms: None,
                dial_hz: cat.dial_hz,
            }),
            _ => {}
        }
    }

    pub fn get<T>(&self, read: impl FnOnce(&Cat) -> T) -> T {
        read(&lock(&self.state))
    }

    pub fn transmitting(&self) -> bool {
        self.get(|c| c.transmitting)
    }

    pub fn open(&self) -> bool {
        self.get(|c| c.open)
    }

    /// The same radio at a new HamlibSeam, as a new start of the shack makes one: no exchange of
    /// the one before it runs there.
    fn linked_anew(&self) -> CatRadio {
        self.set(|c| c.in_work = None);
        self.clone()
    }

    /// The call of the close that hangs returns.
    pub fn call_returns(&self) {
        self.set(|c| c.call_held = false);
    }

    fn effect(cat: &mut Cat, exchange: &HamlibExchange) {
        match exchange {
            HamlibExchange::SetFrequency(hz) => cat.dial_hz = *hz,
            HamlibExchange::SetRadioMode { mode, .. } => cat.radio_mode = *mode,
            HamlibExchange::SetSplit(split) => cat.split = *split,
            HamlibExchange::Key { .. } => cat.transmitting = true,
            HamlibExchange::Release => cat.transmitting = false,
            HamlibExchange::SetVox(vox) => cat.vox = *vox,
            HamlibExchange::SetOutputPower(power) => cat.output_power = *power,
            HamlibExchange::SetAttenuator(db) => cat.attenuator_db = *db,
            HamlibExchange::Close => cat.open = false,
            _ => {}
        }
    }

    fn alc_now(&self, cat: &Cat) -> f64 {
        match cat.alc {
            Alc::Shows(level) => level,
            Alc::FollowsTheSound => self.audio.alc(),
        }
    }

    /// What the meter of the ALC shows at the moment, on Hamlib's scale, whether or not the program
    /// reads it.
    pub fn alc_shown(&self) -> f64 {
        self.get(|c| self.alc_now(c))
    }

    fn answer(&self, cat: &Cat, exchange: &HamlibExchange) -> HamlibAnswer {
        match exchange {
            HamlibExchange::Open { .. } => HamlibAnswer::Opened(capabilities()),
            HamlibExchange::ReadFrequency => HamlibAnswer::Frequency(cat.dial_hz),
            HamlibExchange::ReadSecondVfo => HamlibAnswer::Frequency(cat.dial_hz),
            HamlibExchange::ReadRadioMode => HamlibAnswer::RadioMode(cat.radio_mode),
            HamlibExchange::ReadSplit => HamlibAnswer::Switch(cat.split),
            HamlibExchange::ReadTransmitting => HamlibAnswer::Switch(cat.transmitting),
            HamlibExchange::ReadVox => HamlibAnswer::Switch(cat.vox),
            HamlibExchange::ReadOutputPower => HamlibAnswer::Level(cat.output_power),
            HamlibExchange::ReadMeter(Meter::Swr) => HamlibAnswer::Level(cat.swr),
            HamlibExchange::ReadMeter(Meter::Alc) => HamlibAnswer::Level(self.alc_now(cat)),
            HamlibExchange::ReadMeter(Meter::Po) => HamlibAnswer::Level(cat.po),
            HamlibExchange::ReadAttenuator => HamlibAnswer::Number(cat.attenuator_db),
            HamlibExchange::ReadPreamp => HamlibAnswer::Number(cat.preamp),
            _ => HamlibAnswer::Done,
        }
    }
}

impl HamlibSeam for CatRadio {
    fn rigs(&self) -> Vec<RegisteredRig> {
        vec![ic_7300()]
    }

    fn begin(&mut self, exchange: HamlibExchange, times: ExchangeTimes) {
        assert!(self.ready(), "{exchange:?} begun while not ready");
        self.record.push(Happened::Exchange(exchange.clone()));
        let began_ms = self.clock.now();
        self.set(|c| {
            c.in_work = Some(CatWork {
                exchange,
                began_ms,
                times,
            })
        });
    }

    fn ended(&mut self) -> Option<Result<HamlibAnswer, ExchangeFailure>> {
        let now = self.clock.now();
        let radio = self.audio.usb.radio();
        let radio_is_there = radio.is_some();
        let mut cat = lock(&self.state);
        let work = cat.in_work.take()?;
        let waited = now - work.began_ms;
        let asked = work.exchange.clone();
        let exchange = &work.exchange;
        let end = match exchange {
            HamlibExchange::Open { serial_port, .. } => {
                let at_radio = radio.is_some_and(|r| r.port == *serial_port) && !cat.port_gone;
                let at_other_port = self.audio.usb.is_other_port(serial_port);
                if at_radio || at_other_port {
                    cat.open = true;
                    cat.at_other_port = at_other_port;
                    Ok(self.answer(&cat, exchange))
                } else {
                    Err(ExchangeFailure::PortFailed)
                }
            }
            HamlibExchange::Close if cat.close_hangs => {
                if waited < work.times.exchange_max_ms {
                    cat.in_work = Some(work);
                    return None;
                }
                cat.call_held = true;
                cat.open = false;
                Err(ExchangeFailure::Timeout)
            }
            HamlibExchange::Close => {
                Self::effect(&mut cat, exchange);
                Ok(HamlibAnswer::Done)
            }
            _ if !cat.at_other_port && (cat.port_gone || !radio_is_there) => {
                Err(ExchangeFailure::PortFailed)
            }
            _ if cat.silent || cat.at_other_port => {
                if waited < work.times.answer_max_ms.min(work.times.exchange_max_ms) {
                    cat.in_work = Some(work);
                    return None;
                }
                Err(ExchangeFailure::Timeout)
            }
            _ if cat.refuses.iter().any(|m| m(exchange)) => Err(ExchangeFailure::Rejected),
            _ if cat.takes_only.iter().any(|m| m(exchange)) => Ok(HamlibAnswer::Done),
            _ => {
                Self::effect(&mut cat, exchange);
                Ok(self.answer(&cat, exchange))
            }
        };
        self.note_keying(&cat);
        if let Err(ended) = end {
            lock(&self.failures).push(RadioLinkLine {
                at: TimeOfDayMs(now),
                asked,
                ended,
            });
        }
        Some(end)
    }

    fn ready(&self) -> bool {
        let cat = lock(&self.state);
        cat.in_work.is_none() && !cat.call_held
    }
}

/// The serial ports of the PC as its TestUsb has them.
struct PcPorts {
    usb: TestUsb,
    reading: bool,
    record: Record,
}

impl PcPorts {
    fn new(usb: TestUsb, record: Record) -> Self {
        PcPorts {
            usb,
            reading: false,
            record,
        }
    }
}

impl SerialPortsSeam for PcPorts {
    fn begin_reading(&mut self) {
        self.reading = true;
        self.record.push(Happened::PortsRead);
    }

    fn reading(&mut self) -> Option<Result<Vec<PcSerialPort>, SerialPortsUnreadable>> {
        if !std::mem::take(&mut self.reading) {
            return None;
        }
        Some(Ok(self.usb.serial_ports()))
    }
}

// ---------------------------------------------------------------------------------------------
// The band: the audio the radio hears, by period.

/// What each period brings on the band, at the 12000 Hz of the signals, by its start; a period of
/// either OperatingMode without audio is still. The stations' audio is made from it at the rate of
/// the AudioEndpoint.
#[derive(Clone, Default)]
pub struct Band {
    periods: Arc<Mutex<BTreeMap<i64, Arc<PeriodAudio>>>>,
    /// How far the time of day of the other stations is ahead of the PC clock, in ms.
    ahead_ms: Arc<AtomicI64>,
}

/// The audio of one period, from its start on.
pub struct PeriodAudio {
    samples: Vec<f32>,
    /// The same as a stream of FLOAT_STEREO gives it, made at the first use.
    stream: OnceLock<Vec<u8>>,
}

/// The bytes of a frame of FLOAT_STEREO.
const FRAME_BYTES: usize = 8;

impl PeriodAudio {
    /// The sample that a stream of 48000 Hz gives in its frame of this number.
    fn place(frame: usize) -> usize {
        frame * 1_000_000 / 48_000 * RATE / 1_000_000
    }

    fn stream(&self) -> &[u8] {
        self.stream.get_or_init(|| {
            let mut bytes = Vec::new();
            let mut frame = 0;
            while let Some(sample) = self.samples.get(Self::place(frame)) {
                let sample = sample.to_le_bytes();
                bytes.extend_from_slice(&sample);
                bytes.extend_from_slice(&sample);
                frame += 1;
            }
            bytes
        })
    }
}

impl Band {
    /// The other stations' time of day is this far ahead of the PC clock from now on.
    pub fn is_ahead(&self, ms: i64) {
        self.ahead_ms.store(ms, Ordering::SeqCst);
    }

    /// Every station stops at once, also one in the middle of its message.
    pub fn falls_quiet(&self) {
        lock(&self.periods).clear();
    }

    /// The period is still again.
    fn take_off(&self, period_start_ms: i64) {
        lock(&self.periods).remove(&period_start_ms);
    }

    /// The signals in the period that begins at this time of day.
    pub fn put(&self, period_start_ms: i64, mode: OperatingMode, signals: &[Signal]) {
        let audio = Self::audio(mode, signals, period_start_ms as u64);
        self.put_audio(period_start_ms, mode, Arc::new(audio));
    }

    /// The audio of a period with these signals, for `put_audio`.
    pub fn audio(mode: OperatingMode, signals: &[Signal], seed: u64) -> PeriodAudio {
        PeriodAudio {
            samples: signal::period(mode, signals, seed),
            stream: OnceLock::new(),
        }
    }

    /// The same as `put`, with audio made before: a test that plays a message often makes it once.
    pub fn put_audio(&self, period_start_ms: i64, mode: OperatingMode, audio: Arc<PeriodAudio>) {
        assert_eq!(period_start_ms % period_ms(mode), 0, "a period's start");
        lock(&self.periods).insert(period_start_ms, audio);
    }

    /// `frames` frames of FLOAT_STEREO from the frame `first` of a stream opened at `opened_ms`.
    fn stream(&self, opened_ms: i64, first: u64, frames: usize) -> Vec<u8> {
        let mut bytes = vec![0; frames * FRAME_BYTES];
        let opened_ms = opened_ms + self.ahead_ms.load(Ordering::SeqCst);
        // The frame of the stream in which a time of the band comes.
        let frame_of = |ms: i64| (ms - opened_ms) * 48;
        let (first, end) = (first as i64, first as i64 + frames as i64);
        let band = lock(&self.periods);
        // Each period sounds until the next one begins, or until its audio is over.
        let begins_ms = opened_ms + first.div_euclid(48);
        let before = band.range(..=begins_ms).next_back();
        let after = band.range(begins_ms + 1..=opened_ms + end.div_euclid(48));
        let mut sounding = before.into_iter().chain(after).peekable();
        while let Some((start, audio)) = sounding.next() {
            let audio = audio.stream();
            let start = frame_of(*start);
            let next = sounding.peek().map_or(end, |(next, _)| frame_of(**next));
            let to = end
                .min(next)
                .min(start + (audio.len() / FRAME_BYTES) as i64);
            let from = first.max(start);
            if from < to {
                let place = |frame: i64| frame as usize * FRAME_BYTES;
                let sounds = &audio[place(from - start)..place(to - start)];
                bytes[place(from - first)..place(to - first)].copy_from_slice(sounds);
            }
        }
        bytes
    }

    /// The samples of `stream`, of both channels.
    fn frames(&self, opened_ms: i64, first: u64, frames: usize) -> Vec<f32> {
        let bytes = self.stream(opened_ms, first, frames);
        let samples = bytes.as_chunks::<4>().0.iter();
        samples.map(|sample| f32::from_le_bytes(*sample)).collect()
    }
}

/// Another station's calls, as on the air: the same signals again in every second period, which
/// keeps their parity, until it is answered. A call the decoder has lost, as where the DecoderRuns
/// of its period are cut short or not made ('CL-007-05'), so ends no test.
pub struct Calls<'a> {
    band: &'a Band,
    mode: OperatingMode,
    signals: &'a [Signal],
    periods: Vec<i64>,
}

impl<'a> Calls<'a> {
    /// How long after the end of its period a call is taken as not heard: late enough that a call
    /// whose DecoderRuns keep up with the clock is never repeated, and before the next period of
    /// its parity.
    fn unheard_after_ms(&self) -> i64 {
        period_ms(self.mode) * 2 / 3
    }

    /// The first call, in the period that begins then.
    pub fn begin(
        band: &'a Band,
        period_start_ms: i64,
        mode: OperatingMode,
        signals: &'a [Signal],
    ) -> Self {
        band.put(period_start_ms, mode, signals);
        Calls {
            band,
            mode,
            signals,
            periods: vec![period_start_ms],
        }
    }

    /// The starts of the periods called in so far, in order.
    pub fn periods(&self) -> &[i64] {
        &self.periods
    }

    fn last(&self) -> i64 {
        *self.periods.last().expect("the first call")
    }

    /// Not answered yet at this time of day: calls again, once the last call is not heard.
    pub fn unanswered(&mut self, now_ms: i64) {
        let period = period_ms(self.mode);
        if now_ms >= self.last() + period + self.unheard_after_ms() {
            let again = self.last() + 2 * period;
            self.band.put(again, self.mode, self.signals);
            self.periods.push(again);
        }
    }

    /// Answered at this time of day: a repetition that has not begun is not made.
    pub fn answered(self, now_ms: i64) {
        if self.periods.len() > 1 && now_ms < self.last() {
            self.band.take_off(self.last());
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The AudioEndpoints of a radio over CAT.

#[derive(Clone)]
pub struct TestAudio {
    clock: TestClock,
    band: Band,
    record: Record,
    usb: TestUsb,
    tones: Arc<Mutex<Vec<Tone>>>,
    peaks: Arc<Mutex<Vec<Peak>>>,
    input_gone: Arc<AtomicBool>,
    output_gone: Arc<AtomicBool>,
    /// The breaks of the output so far, and the mark that the next buffer of the input carries.
    output_breaks: Arc<AtomicU64>,
    input_break: Arc<Mutex<Option<InputBreak>>>,
}

/// Why Windows marks a break before a buffer of the input.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputBreak {
    /// The sound broke on its way from the radio to Windows.
    OnTheWay,
    /// The program read the input too late.
    ReadLate,
}

/// The highest sample the output has played in one block of BLOCK_MS that was not silent.
#[derive(Debug, Clone, Copy)]
struct Peak {
    from_ms: i64,
    peak: f32,
}

impl Peak {
    /// Long enough for ten periods of a sound of 1000 Hz.
    const BLOCK_MS: i64 = 10;

    /// In whole dB relative to full scale.
    fn db(&self) -> i64 {
        (20.0 * f64::from(self.peak).log10()).round() as i64
    }
}

/// One sound the output has played, with silence before it and after it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    pub from_ms: f64,
    pub to_ms: f64,
    /// How often its samples changed their sign.
    turns: u32,
    positive: bool,
}

impl Tone {
    /// Silence shorter than this is a sample at zero, no gap.
    const GAP_MS: f64 = 2.0;

    /// Its mean frequency.
    pub fn hz(&self) -> f64 {
        f64::from(self.turns) / 2.0 / ((self.to_ms - self.from_ms) / 1000.0)
    }
}

impl TestAudio {
    pub fn new(clock: TestClock, band: Band, record: Record, usb: TestUsb) -> Self {
        TestAudio {
            clock,
            band,
            record,
            usb,
            tones: Arc::default(),
            peaks: Arc::default(),
            input_gone: Arc::default(),
            output_gone: Arc::default(),
            output_breaks: Arc::default(),
            input_break: Arc::default(),
        }
    }

    /// The output has run dry while samples waited for it, and tells it from now on. What it plays
    /// has no gap from it.
    pub fn output_breaks(&self) {
        self.output_breaks.fetch_add(1, Ordering::SeqCst);
    }

    /// Windows marks a break before the next buffer of the input. Its sound has no gap from it.
    pub fn input_breaks(&self, input_break: InputBreak) {
        *lock(&self.input_break) = Some(input_break);
    }

    /// Whether the PC has the input AudioEndpoint: a stream of it ends when it goes, and it opens
    /// again once it is back.
    pub fn input_there(&self, there: bool) {
        self.input_gone.store(!there, Ordering::SeqCst);
    }

    /// The same for the output AudioEndpoint: a stream of it plays nothing more once it is gone.
    pub fn output_there(&self, there: bool) {
        self.output_gone.store(!there, Ordering::SeqCst);
    }

    /// Every sound the output has played, in order. What was written and dropped before it played
    /// is not among them.
    pub fn tones(&self) -> Vec<Tone> {
        lock(&self.tones).clone()
    }

    /// The start of the block that plays at the moment; none in silence. The output plays in steps of
    /// the clock, so the last block can be a step old.
    fn playing_ms(&self, peaks: &[Peak]) -> Option<i64> {
        let last_ms = peaks.last()?.from_ms;
        (self.clock.now() - last_ms <= STEP_MS + Peak::BLOCK_MS).then_some(last_ms)
    }

    /// Whether a sound plays at the moment.
    pub fn plays(&self) -> bool {
        self.playing_ms(&lock(&self.peaks)).is_some()
    }

    /// The ALC of the radio that plays this ('Alc::FollowsTheSound'): the highest of what each block
    /// so far has left of its own.
    fn alc(&self) -> f64 {
        let peaks = lock(&self.peaks);
        let at_ms = self.playing_ms(&peaks).unwrap_or(self.clock.now());
        let fallen = |p: &Peak| ALC_FALLS_PER_S * (at_ms - p.from_ms) as f64 / 1000.0;
        let last = peaks.iter().rev().take_while(|p| fallen(p) < alc_of(0));
        last.map(|p| alc_of(p.db()) - fallen(p)).fold(0.0, f64::max)
    }

    /// The peaks in dB the sound had, each once where it stays, in order. Its first and its last
    /// 100 ms are left out: there a message rises from silence and falls back to it.
    pub fn peaks_db(&self, tone: &Tone) -> Vec<i64> {
        const RAMP_MS: f64 = 100.0;
        let inside = |p: &&Peak| {
            let from_ms = p.from_ms as f64;
            tone.from_ms + RAMP_MS <= from_ms && from_ms <= tone.to_ms - RAMP_MS
        };
        let peaks = lock(&self.peaks);
        let mut db: Vec<i64> = peaks.iter().filter(inside).map(Peak::db).collect();
        db.dedup();
        db
    }

    /// These samples have played, the first at this time and the others after it at 48000 Hz.
    fn played(&self, began_ms: f64, samples: &[f32]) {
        let mut peaks = lock(&self.peaks);
        let mut tones = lock(&self.tones);
        for (at, &sample) in samples.iter().enumerate() {
            if sample == 0.0 {
                continue;
            }
            let at_ms = began_ms + at as f64 / 48.0;
            let from_ms = (at_ms / Peak::BLOCK_MS as f64).floor() as i64 * Peak::BLOCK_MS;
            match peaks.last_mut().filter(|p| p.from_ms == from_ms) {
                Some(block) => block.peak = block.peak.max(sample.abs()),
                None => peaks.push(Peak {
                    from_ms,
                    peak: sample.abs(),
                }),
            }
            let positive = sample > 0.0;
            match tones.last_mut() {
                Some(tone) if at_ms - tone.to_ms < Tone::GAP_MS => {
                    tone.to_ms = at_ms;
                    tone.turns += u32::from(tone.positive != positive);
                    tone.positive = positive;
                }
                _ => tones.push(Tone {
                    from_ms: at_ms,
                    to_ms: at_ms,
                    turns: 0,
                    positive,
                }),
            }
        }
    }
}

struct InputHandle {
    audio: TestAudio,
    id: String,
    opened_ms: i64,
    given: u64,
    told_open: bool,
    told_missing: bool,
}

impl AudioInputSeam for TestAudio {
    fn open(&mut self, audio_endpoint: &str) -> Box<dyn AudioInputStream> {
        self.record
            .push(Happened::InputOpened(audio_endpoint.into()));
        Box::new(InputHandle {
            audio: self.clone(),
            id: audio_endpoint.into(),
            opened_ms: self.clock.now(),
            given: 0,
            told_open: false,
            told_missing: false,
        })
    }
}

impl AudioInputStream for InputHandle {
    fn events(&mut self) -> Vec<AudioInputEvent> {
        if self.told_missing {
            return Vec::new();
        }
        let gone = self.audio.input_gone.load(Ordering::SeqCst);
        if gone || !self.audio.usb.has_input(&self.id) {
            self.told_missing = true;
            return vec![AudioInputEvent::Missing];
        }
        let mut events = Vec::new();
        if !self.told_open {
            self.told_open = true;
            events.push(AudioInputEvent::Opened(FLOAT_STEREO));
        }
        let now = self.audio.clock.now();
        let due = ((now - self.opened_ms).max(0) * 48) as u64;
        if due > self.given {
            let frames = (due - self.given) as usize;
            let data = self.audio.band.stream(self.opened_ms, self.given, frames);
            let marked = lock(&self.audio.input_break).take();
            events.push(AudioInputEvent::Buffer(NativeBuffer {
                data,
                frames,
                first_frame: self.given,
                age_ms: Some(frames as f64 / 48.0),
                silent: false,
                // Windows marks the first buffer of every opening.
                discontinuity: marked.is_some() || self.given == 0,
                read_late: marked == Some(InputBreak::ReadLate),
            }));
            self.given = due;
        }
        events
    }
}

impl Drop for InputHandle {
    fn drop(&mut self) {
        self.audio
            .record
            .push(Happened::InputClosed(self.id.clone()));
    }
}

enum Written {
    /// So many samples at zero.
    Silence(usize),
    /// The samples, and how many of them have played.
    Sound(Vec<f32>, usize),
}

impl Written {
    fn left(&self) -> usize {
        match self {
            Written::Silence(left) => *left,
            Written::Sound(samples, played) => samples.len() - played,
        }
    }
}

struct OutputHandle {
    audio: TestAudio,
    id: String,
    state: AudioOutputState,
    /// What its first channel is still to play, as it was written.
    unplayed: VecDeque<Written>,
    played: u64,
    tick_ms: i64,
}

impl AudioOutputSeam for TestAudio {
    fn open(&mut self, audio_endpoint: &str, _rate_hz: u32) -> Box<dyn AudioOutputStream> {
        self.record
            .push(Happened::OutputOpened(audio_endpoint.into()));
        let gone = self.output_gone.load(Ordering::SeqCst);
        let state = if gone || !self.usb.has_output(audio_endpoint) {
            AudioOutputState::Missing
        } else {
            AudioOutputState::Open(FLOAT_STEREO)
        };
        Box::new(OutputHandle {
            audio: self.clone(),
            id: audio_endpoint.into(),
            state,
            unplayed: VecDeque::new(),
            played: 0,
            tick_ms: self.clock.now(),
        })
    }
}

impl OutputHandle {
    fn play(&mut self) {
        let gone = self.audio.output_gone.load(Ordering::SeqCst);
        if gone || !self.audio.usb.has_output(&self.id) {
            self.state = AudioOutputState::Missing;
        }
        if self.state == AudioOutputState::Missing {
            self.unplayed.clear();
        }
        let now = self.audio.clock.now();
        let mut due = ((now - self.tick_ms).max(0) * 48) as usize;
        let mut at_ms = self.tick_ms as f64;
        self.tick_ms = now;
        while due > 0 {
            let Some(written) = self.unplayed.front_mut() else {
                return;
            };
            let frames = due.min(written.left());
            match written {
                Written::Silence(left) => *left -= frames,
                Written::Sound(samples, played) => {
                    self.audio
                        .played(at_ms, &samples[*played..*played + frames]);
                    *played += frames;
                }
            }
            if written.left() == 0 {
                self.unplayed.pop_front();
            }
            due -= frames;
            at_ms += frames as f64 / 48.0;
            self.played += frames as u64;
        }
    }
}

impl AudioOutputStream for OutputHandle {
    fn state(&mut self) -> AudioOutputState {
        self.play();
        self.state
    }

    fn write(&mut self, data: &[u8]) {
        // Where nothing waits after it, what is written plays from now on.
        self.play();
        let (frames, _) = data.as_chunks::<FRAME_BYTES>();
        if frames.is_empty() {
            return;
        }
        const ZEROS: [u8; 4096] = [0; 4096];
        let mut parts = data.chunks(ZEROS.len());
        let written = if parts.all(|part| part == &ZEROS[..part.len()]) {
            Written::Silence(frames.len())
        } else {
            let first = |f: &[u8; FRAME_BYTES]| f32::from_le_bytes([f[0], f[1], f[2], f[3]]);
            Written::Sound(frames.iter().map(first).collect(), 0)
        };
        self.unplayed.push_back(written);
    }

    fn frames_played(&mut self) -> u64 {
        self.play();
        self.played
    }

    fn drop_unplayed(&mut self) {
        self.play();
        self.unplayed.clear();
    }

    fn breaks(&mut self) -> u64 {
        self.audio.output_breaks.load(Ordering::SeqCst)
    }
}

impl Drop for OutputHandle {
    fn drop(&mut self) {
        self.play();
        self.audio
            .record
            .push(Happened::OutputClosed(self.id.clone()));
    }
}

// ---------------------------------------------------------------------------------------------
// The stand-in FlexRadio at FlexSessionSeam.

pub struct Flex {
    /// There is a FlexRadio on the network; else a search and an attempt find none.
    pub present: bool,
    /// The model it is found as, and the slices it offers.
    pub model: String,
    pub slices_offered: i64,
    /// The slices it has, with their dial and RadioMode.
    pub slices: BTreeMap<char, (f64, RadioMode)>,
    pub transmitting: bool,
    /// The dial a slice keeps whatever the shack tunes it to.
    pub dial_kept: BTreeMap<char, f64>,
    /// How long a search takes on the clock before it answers; 0 answers at once.
    pub search_takes_ms: i64,
    /// The letters of the slices that are the shack's.
    ours: BTreeSet<char>,
    streams: BTreeMap<char, (i64, u64)>,
    /// When the search under way answers.
    search_answers_at: Option<i64>,
    reports: Vec<FlexReport>,
}

impl Flex {
    /// The answer of a search: the radio found, or none on the network.
    fn search_answer(&self) -> FlexReport {
        if !self.present {
            return not_found();
        }
        FlexReport::RadioFound(RadioChoice {
            model: self.model.clone(),
            kind: RadioKind::FlexRadio,
            slices_offered: self.slices_offered,
        })
    }
}

#[derive(Clone)]
pub struct FlexStandIn {
    state: Arc<Mutex<Flex>>,
    clock: TestClock,
    band: Band,
    record: Record,
}

impl FlexStandIn {
    /// The FlexRadio model of `flex_model(slices)`; with no slices there is none.
    pub fn new(slices: i64, clock: TestClock, band: Band, record: Record) -> Self {
        let (model, slices_offered) = flex_model(slices);
        let flex = Flex {
            present: slices > 0,
            model: model.into(),
            slices_offered,
            slices: BTreeMap::new(),
            transmitting: false,
            dial_kept: BTreeMap::new(),
            search_takes_ms: 0,
            ours: BTreeSet::new(),
            streams: BTreeMap::new(),
            search_answers_at: None,
            reports: Vec::new(),
        };
        FlexStandIn {
            state: Arc::new(Mutex::new(flex)),
            clock,
            band,
            record,
        }
    }

    pub fn set(&self, change: impl FnOnce(&mut Flex)) {
        change(&mut lock(&self.state));
    }

    /// The same radio at a new FlexSessionSeam, as a new start of the shack makes one: it has its
    /// slices, and no session, search or report of the one before it.
    fn linked_anew(&self) -> FlexStandIn {
        self.set(|f| {
            f.search_answers_at = None;
            f.reports.clear();
            f.streams.clear();
        });
        self.clone()
    }

    pub fn transmitting(&self) -> bool {
        lock(&self.state).transmitting
    }

    /// The slice is closed at the radio, from outside the shack.
    pub fn slice_goes(&self, letter: char) {
        self.set(|f| {
            f.slices.remove(&letter);
            f.ours.remove(&letter);
            f.streams.remove(&letter);
            f.reports.push(FlexReport::SliceGone(letter));
        });
    }

    /// The FlexRadio on the network is now the model of `flex_model(slices)`.
    pub fn becomes(&self, slices: i64) {
        let (model, offered) = flex_model(slices);
        self.set(|f| {
            f.present = true;
            f.model = model.into();
            f.slices_offered = offered;
        });
    }
}

fn not_found() -> FlexReport {
    FlexReport::Ended(wsjt_rust_radiocontroller::SessionEnd::RadioNotFound)
}

impl FlexSessionSeam for FlexStandIn {
    fn begin_search(&mut self, _place: FlexPlace) {
        self.record.push(Happened::FlexSearch);
        let now = self.clock.now();
        self.set(|f| {
            if f.search_takes_ms > 0 {
                f.search_answers_at = Some(now + f.search_takes_ms);
                return;
            }
            let answer = f.search_answer();
            f.reports.push(answer);
        });
    }

    fn begin_attempt(&mut self, setup: FlexSetup) {
        self.record.push(Happened::FlexAttempt);
        self.set(|f| {
            if !f.present {
                f.reports.push(not_found());
                return;
            }
            f.ours = setup.slices_before.iter().copied().collect();
            let slices: Vec<char> = f.slices.keys().copied().collect();
            f.ours.retain(|l| slices.contains(l));
            for letter in slices {
                f.reports.push(FlexReport::SliceThere(letter));
            }
            // No keyOverLink while CL-013-09 is NotStated: the model's link keys no FlexRadio.
            f.reports.push(FlexReport::SessionOpened {
                abilities: vec![RadioAbility::DataRadioMode],
                dial_range: Some(range(30_000, 54_000_000)),
                tx_ranges: vec![range(14_000_000, 14_350_000), range(7_000_000, 7_300_000)],
            });
        });
    }

    fn begin_command(&mut self, command: FlexCommand) {
        self.record.push(Happened::Flex(command));
        let now = self.clock.now();
        self.set(|f| {
            let mut end = Ok(());
            match command {
                FlexCommand::OpenSlice => {
                    let free = ('A'..='H').find(|l| !f.slices.contains_key(l));
                    match free {
                        Some(letter) if (f.slices.len() as i64) < f.slices_offered => {
                            f.slices.insert(letter, (3_600_000.0, USB_DATA));
                            f.ours.insert(letter);
                            f.reports.push(FlexReport::SliceOpened(letter));
                        }
                        _ => end = Err(wsjt_rust_radiocontroller::FlexCommandFailure::Rejected),
                    }
                }
                FlexCommand::CloseSlice(letter) => {
                    f.slices.remove(&letter);
                    f.ours.remove(&letter);
                    f.streams.remove(&letter);
                    f.reports.push(FlexReport::SliceGone(letter));
                }
                FlexCommand::OpenAudioStreams => {
                    let ours: Vec<char> = f.ours.iter().copied().collect();
                    for letter in ours {
                        if let std::collections::btree_map::Entry::Vacant(stream) =
                            f.streams.entry(letter)
                        {
                            stream.insert((now, 0));
                            let there = true;
                            f.reports.push(FlexReport::AudioStream { letter, there });
                        }
                    }
                }
                FlexCommand::ReadSlice(letter) | FlexCommand::TuneSlice { letter, .. } => {
                    if let FlexCommand::TuneSlice {
                        dial_frequency_hz,
                        radio_mode,
                        ..
                    } = command
                    {
                        let kept = f.dial_kept.get(&letter).copied();
                        if let Some(slice) = f.slices.get_mut(&letter) {
                            slice.0 = kept.or(dial_frequency_hz).unwrap_or(slice.0);
                            slice.1 = radio_mode;
                        }
                        // No status shows the dial asked: the setting fails ('CL-013-07').
                        if kept.is_some_and(|k| dial_frequency_hz.is_some_and(|d| d != k)) {
                            end = Err(
                                wsjt_rust_radiocontroller::FlexCommandFailure::ReadbackMismatch,
                            );
                        }
                    }
                    if let Some(&(dial_frequency_hz, radio_mode)) = f.slices.get(&letter) {
                        f.reports.push(FlexReport::DialFrequency {
                            letter,
                            dial_frequency_hz,
                        });
                        f.reports.push(FlexReport::RadioMode { letter, radio_mode });
                    }
                }
                FlexCommand::MoveTransmitter(letter) => {
                    f.reports.push(FlexReport::TransmitterSlice(Some(letter)));
                }
                FlexCommand::Key => f.transmitting = true,
                FlexCommand::Release => f.transmitting = false,
                FlexCommand::ReadTransmitting => {
                    f.reports.push(FlexReport::Transmitting(f.transmitting));
                }
            }
            f.reports.push(FlexReport::CommandEnded(end));
        });
    }

    fn close(&mut self) {
        self.record.push(Happened::FlexClose);
        self.set(|f| {
            f.transmitting = false;
            f.streams.clear();
            f.search_answers_at = None;
            f.reports.clear();
            f.reports.push(FlexReport::Closed);
        });
    }

    fn reports(&mut self) -> Vec<FlexReport> {
        let now = self.clock.now();
        let mut flex = lock(&self.state);
        if flex.search_answers_at.is_some_and(|at| now >= at) {
            flex.search_answers_at = None;
            let answer = flex.search_answer();
            flex.reports.push(answer);
        }
        std::mem::take(&mut flex.reports)
    }

    fn audio_packets(&mut self, letter: char, now: TimeOfDayMs) -> Vec<AudioPacket> {
        let mut flex = lock(&self.state);
        let Some((opened_ms, given)) = flex.streams.get(&letter).copied() else {
            return Vec::new();
        };
        let due = ((now.0 - opened_ms).max(0) * 48) as u64;
        if due <= given {
            return Vec::new();
        }
        let frames = (due - given) as usize;
        flex.streams.insert(letter, (opened_ms, due));
        drop(flex);
        vec![AudioPacket {
            samples: self.band.frames(opened_ms, given, frames),
            first_frame: given,
            // When the first of its frames came, however late it is read ('AudioPacket').
            arrival_time_ms: Some(opened_ms as f64 + given as f64 / 48.0),
            silent: false,
            discontinuity: false,
        }]
    }
}

// ---------------------------------------------------------------------------------------------
// The PC.

/// The pace of the shack's threads and of the decoders: a test holds a thread of the shack, and the
/// events sent to it wait. A thread rests until an event comes or the clock goes on, and the clock
/// goes on as soon as the threads and the DecoderRuns at work have done what the step before gave
/// them.
#[derive(Default)]
pub struct TestPace {
    held: Mutex<BTreeSet<String>>,
    waiting: Mutex<BTreeSet<String>>,
    /// The rounds a held thread may still take ('let_one_round').
    passes: Mutex<BTreeMap<String, u32>>,
    changed: Condvar,
    rounds: Arc<Rounds>,
    /// The DecoderRuns at work: each from its order until its end is given, but for the time it
    /// waits at a hold. Those of several stations may agree in period and run, and any of them stands
    /// for the others. Nobody waits while holding it, so that neither a station nor a decoder ever
    /// waits for a step of the clock.
    decoding: Mutex<Vec<DecoderStep>>,
    /// Before a DecoderRun decodes ('TestPace::hold_run').
    run_hold: RunHold,
    /// Before a DecoderRun gives its end ('TestPace::hold_run_end').
    run_end_hold: RunHold,
}

/// A place at which the DecoderRuns of one period wait until the test lets them go.
#[derive(Default)]
struct RunHold {
    now: Mutex<RunsHeld>,
    changed: Condvar,
}

#[derive(Default)]
struct RunsHeld {
    /// The start of the period.
    period_start_ms: Option<i64>,
    /// The runs that wait, each on its decoder's thread.
    waiting: Vec<(ThreadId, DecoderStep)>,
}

/// The rounds of the threads and their rests.
#[derive(Default)]
struct Rounds {
    now: Mutex<RoundsNow>,
    /// Wakes who waits for the threads: a round, a rest, the end of a thread, or the end or the hold
    /// of a DecoderRun.
    came: Condvar,
    /// Wakes the threads at rest: the clock has gone on, or a thread that worked may have sent them
    /// an event.
    wake: Condvar,
}

#[derive(Default)]
struct RoundsNow {
    /// By the names of the threads.
    of: BTreeMap<String, Round>,
    /// The steps of the clock so far.
    steps: u64,
    /// How often a thread has gone from its work to its rest.
    works: u64,
    /// The threads beside the shack's that wait on the clock ('TestPace::waits_until').
    beside: HashMap<ThreadId, Beside>,
}

/// A thread beside the shack's, such as one that resolves a name.
struct Beside {
    clock: TestClock,
    until_ms: i64,
    /// Its wait is over, and it has not ended yet.
    works: bool,
}

impl Beside {
    /// Whether it has something to do at the clock as it is now.
    fn is_due(&self) -> bool {
        self.works || self.until_ms <= self.clock.now()
    }
}

/// Stands in the storage of a thread beside the shack's, and is dropped as that thread ends.
struct BesideEnd {
    rounds: Weak<Rounds>,
    thread: ThreadId,
}

impl Drop for BesideEnd {
    fn drop(&mut self) {
        if let Some(rounds) = self.rounds.upgrade() {
            lock(&rounds.now).beside.remove(&self.thread);
            rounds.came.notify_all();
        }
    }
}

#[derive(Default)]
struct Round {
    begun: u64,
    /// Whether a thread that is started for them has not begun its first one.
    starting: bool,
    /// The thread that takes them; none once it has ended.
    on: Option<ThreadId>,
    /// The steps of the clock that its work since its last rest has seen.
    step: u64,
    /// None while it works. At rest, `RoundsNow::works` as it was before the thread last looked for
    /// an event and found none.
    looked: Option<u64>,
}

impl Round {
    /// Whether a thread is there for the rounds, or is being started.
    fn runs(&self) -> bool {
        self.starting || self.on.is_some()
    }
}

impl RoundsNow {
    /// Whether the thread has done its work after the last step of the clock, and nothing any
    /// thread sent waits for it.
    fn has_done(&self, round: &Round) -> bool {
        let nothing_waits = round.looked.is_some_and(|works| works == self.works);
        !round.runs() || (round.step == self.steps && nothing_waits)
    }
}

/// Stands in the thread's own storage, which the PC drops as the thread ends, however it ends.
struct RoundsEnd {
    rounds: Weak<Rounds>,
    name: String,
    thread: ThreadId,
}

impl Drop for RoundsEnd {
    fn drop(&mut self) {
        let Some(rounds) = self.rounds.upgrade() else {
            return;
        };
        if let Some(round) = lock(&rounds.now).of.get_mut(&self.name) {
            // The name may be another thread's already.
            if round.on == Some(self.thread) {
                round.on = None;
                round.looked = None;
            }
        }
        rounds.came.notify_all();
    }
}

thread_local! {
    static ROUNDS_ENDS: RefCell<Vec<RoundsEnd>> = const { RefCell::new(Vec::new()) };
    static BESIDE_END: RefCell<Option<BesideEnd>> = const { RefCell::new(None) };
}

impl Rounds {
    /// How long a thread at rest waits before it looks again for an event from outside the shack's
    /// threads, whose coming nothing tells.
    const LOOKS: Duration = Duration::from_millis(1);

    /// The rest of the thread of this name, on the thread that calls: until an event comes or the
    /// clock goes on, and never longer than the product's rest. That last end is the wake where the
    /// clock stands and no event comes: at an answer of the settings' fillers, and while the shack
    /// waits for the PC or closes its windows.
    fn rest(&self, name: &str, rest: Rest<'_>) {
        let began = Instant::now();
        let mut now = lock(&self.now);
        now.works += 1;
        self.wake.notify_all();
        loop {
            let works = now.works;
            drop(now);
            let event_came = (rest.event_comes)(Duration::ZERO);
            now = lock(&self.now);
            let steps = now.steps;
            let works_now = now.works;
            // The shack's thread rests before its first round, while it waits for the PC.
            let round = now.of.entry(name.to_owned()).or_default();
            if event_came || round.step != steps || began.elapsed() >= rest.length {
                round.step = steps;
                round.looked = None;
                return;
            }
            round.looked = Some(works);
            self.came.notify_all();
            if works_now == works {
                now = self
                    .wake
                    .wait_timeout(now, Self::LOOKS)
                    .unwrap_or_else(|p| p.into_inner())
                    .0;
            }
        }
    }

    /// Waits a moment for a step of the clock; the state is let go meanwhile.
    fn moment<'a>(&self, now: MutexGuard<'a, RoundsNow>) -> MutexGuard<'a, RoundsNow> {
        let waited = self.wake.wait_timeout(now, Self::LOOKS);
        waited.unwrap_or_else(|p| p.into_inner()).0
    }

    /// 'TestPace::waits_until' on a thread of the shack: it counts as at rest at every step.
    fn thread_waits(&self, name: &str, is_over: impl Fn() -> bool) {
        let mut now = lock(&self.now);
        // What it has sent before goes to the others.
        now.works += 1;
        self.wake.notify_all();
        loop {
            let (steps, works) = (now.steps, now.works);
            let round = now.of.entry(name.to_owned()).or_default();
            round.step = steps;
            round.looked = (!is_over()).then_some(works);
            if round.looked.is_none() {
                return;
            }
            self.came.notify_all();
            now = self.moment(now);
        }
    }

    /// 'TestPace::waits_until' on any other thread: from the end of its wait on, a step of the clock
    /// waits for the end of the thread.
    fn beside_waits(
        self: &Arc<Self>,
        clock: &TestClock,
        until_ms: i64,
        is_over: impl Fn() -> bool,
    ) {
        let thread = thread::current().id();
        BESIDE_END.with(|end| {
            end.borrow_mut().get_or_insert_with(|| BesideEnd {
                rounds: Arc::downgrade(self),
                thread,
            });
        });
        let mut now = lock(&self.now);
        let waits = |works| Beside {
            clock: clock.clone(),
            until_ms,
            works,
        };
        now.beside.insert(thread, waits(false));
        self.came.notify_all();
        while !is_over() {
            now = self.moment(now);
        }
        now.beside.insert(thread, waits(true));
    }

    /// The thread of this name begins a round, on the thread that calls.
    fn begin(self: &Arc<Self>, name: &str) {
        let thread = thread::current().id();
        let is_new = {
            let mut now = lock(&self.now);
            let steps = now.steps;
            let round = now.of.entry(name.to_owned()).or_default();
            round.begun += 1;
            let is_new = round.on.replace(thread) != Some(thread);
            if is_new {
                round.starting = false;
                round.step = steps;
                round.looked = None;
            }
            is_new
        };
        if is_new {
            let end = RoundsEnd {
                rounds: Arc::downgrade(self),
                name: name.to_owned(),
                thread,
            };
            ROUNDS_ENDS.with(|ends| ends.borrow_mut().push(end));
        }
        self.came.notify_all();
    }
}

fn thread_name(thread: ShackThread) -> String {
    format!("{thread:?}")
}

impl TestPace {
    /// Takes the step of the clock, then waits until every thread that runs and is not held has
    /// done its work after the step and rests with no event of another thread waiting for it, or
    /// has ended, and until no DecoderRun is at work: the decoder works in real time, and its
    /// stall time passes on the clock ('CL-007-05'). It waits for neither once the shack is
    /// `over`: its threads begin no more rounds then, and may wait for each other's end. With no
    /// thread to wait for the step takes at least its own length in real time.
    #[track_caller]
    pub fn follow(&self, step_ms: i64, step: impl FnOnce(), over: impl Fn() -> bool) {
        let began = Instant::now();
        if let Err(missing) = self.try_follow(step_ms, step, over, HANGS) {
            // Far more than HANGS says that the process stood still ('HangGuard').
            let passed = began.elapsed();
            panic!("after a step of the clock did not come: {missing:?}, in {passed:.1?}");
        }
    }

    /// The same; what did not come within `max` of a HangGuard, where anything did not.
    pub fn try_follow(
        &self,
        step_ms: i64,
        step: impl FnOnce(),
        over: impl Fn() -> bool,
        max: Duration,
    ) -> Result<(), Vec<String>> {
        step();
        let mut guard = HangGuard::new(max);
        let held = lock(&self.held).clone();
        let mut rounds = lock(&self.rounds.now);
        // Counted after the clock has gone on, so that the work that sees the step reads it.
        rounds.steps += 1;
        self.rounds.wake.notify_all();
        let runs = |(name, round): &(&String, &Round)| round.runs() && !held.contains(*name);
        let none_runs = !rounds.of.iter().any(|thread| runs(&thread));
        if none_runs || over() {
            drop(rounds);
            thread::sleep(Duration::from_millis(step_ms as u64));
            rounds = lock(&self.rounds.now);
        }
        let behind = |now: &RoundsNow| -> Vec<String> {
            let running = now.of.iter().filter(runs);
            let behind = running.filter(|(_, round)| !now.has_done(round));
            let works = behind.map(|(name, _)| format!("the end of the work of {name}"));
            let beside = now.beside.values().filter(|beside| beside.is_due());
            let beside = beside.map(|_| "the end of a thread beside the shack's".to_owned());
            works.chain(beside).chain(self.decoders_at_work()).collect()
        };
        loop {
            let waited = behind(&rounds);
            if waited.is_empty() || over() {
                return Ok(());
            }
            if guard.is_over() {
                return Err(waited);
            }
            // A rest, the end of a thread, or the end or the hold of a DecoderRun wakes it. In
            // between it looks at `over`, and at a DecoderRun that ended just before the wait.
            rounds = self
                .rounds
                .came
                .wait_timeout(rounds, Duration::from_millis(20))
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }

    /// The thread that calls waits until the clock is there, or until `let_go`, and the clock goes on
    /// meanwhile, as where the network or the disk gives no answer. On a thread of the shack nothing
    /// is done until then: neither its events nor its parts have their turn.
    pub fn waits_until(&self, clock: &TestClock, until_ms: i64, let_go: impl Fn() -> bool) {
        let thread = thread::current().id();
        let of_shack = {
            let now = lock(&self.rounds.now);
            let mut threads = now.of.iter();
            let found = threads.find(|(_, round)| round.on == Some(thread));
            found.map(|(name, _)| name.clone())
        };
        let is_over = || clock.now() >= until_ms || let_go();
        match of_shack {
            Some(name) => self.rounds.thread_waits(&name, is_over),
            None => self.rounds.beside_waits(clock, until_ms, is_over),
        }
    }

    /// The ends of DecoderRuns still to come, one for each DecoderRun at work.
    pub fn decoders_at_work(&self) -> Vec<String> {
        let decoding = lock(&self.decoding);
        let ends = decoding.iter().map(|step| {
            let run = step.ft8_decoder_run;
            let run = run.map_or("FT4".to_owned(), |run| format!("FT8 {run:?}"));
            let period = step.period_start_ms;
            format!("the end of the decoder run {run} of the period {period}")
        });
        ends.collect()
    }

    /// The DecoderRun of this period gives its messages and then waits before its end, so that the
    /// list of the period does not come, until `release_run_end`. The clock goes on meanwhile.
    pub fn hold_run_end(&self, period_start_ms: i64) {
        lock(&self.run_end_hold.now).period_start_ms = Some(period_start_ms);
    }

    /// The DecoderRun gives its end, and the next step of the clock waits for it.
    pub fn release_run_end(&self) {
        self.let_go(&self.run_end_hold);
    }

    /// The DecoderRun of this period waits before it decodes, so that neither its messages nor the
    /// list of the period come, until `release_run`. The clock goes on meanwhile.
    pub fn hold_run(&self, period_start_ms: i64) {
        lock(&self.run_hold.now).period_start_ms = Some(period_start_ms);
    }

    /// Waits until the DecoderRun has come to its hold.
    pub fn wait_run_held(&self) {
        wait_until("the decoder run held", || {
            !lock(&self.run_hold.now).waiting.is_empty()
        });
    }

    /// The DecoderRun goes on, and the next step of the clock waits for its end.
    pub fn release_run(&self) {
        self.let_go(&self.run_hold);
    }

    /// The DecoderRun waits here, on its thread that calls, where its period is held; it is not at
    /// work meanwhile.
    fn wait_at(&self, hold: &RunHold, step: DecoderStep) {
        let mut held = lock(&hold.now);
        if held.period_start_ms != Some(step.period_start_ms) {
            return;
        }
        let thread = thread::current().id();
        held.waiting.push((thread, step));
        self.ends_work(step);
        while held.waiting.iter().any(|(waits, _)| *waits == thread) {
            held = hold.changed.wait(held).unwrap_or_else(|p| p.into_inner());
        }
    }

    /// The runs that wait here are at work again before any of them goes on.
    fn let_go(&self, hold: &RunHold) {
        let mut held = lock(&hold.now);
        held.period_start_ms = None;
        let runs = held.waiting.drain(..).map(|(_, step)| step);
        lock(&self.decoding).extend(runs);
        hold.changed.notify_all();
    }

    /// The work of one DecoderRun of this period and kind is over, or stops at a hold.
    fn ends_work(&self, step: DecoderStep) {
        let run = |step: &DecoderStep| (step.period_start_ms, step.ft8_decoder_run);
        let mut decoding = lock(&self.decoding);
        if let Some(at) = decoding.iter().position(|one| run(one) == run(&step)) {
            decoding.swap_remove(at);
        }
        drop(decoding);
        self.rounds.came.notify_all();
    }

    /// The thread waits before its next events until `release`.
    pub fn hold(&self, thread: ShackThread) {
        lock(&self.held).insert(thread_name(thread));
    }

    /// Whether the held thread may take one round ('let_one_round'); that pass is used up.
    fn pass_once(&self, name: &str) -> bool {
        let mut passes = lock(&self.passes);
        let Some(left) = passes.get_mut(name) else {
            return false;
        };
        *left -= 1;
        if *left == 0 {
            passes.remove(name);
        }
        true
    }

    /// Waits until the thread is held.
    pub fn wait_held(&self, thread: ShackThread) {
        let name = thread_name(thread);
        wait_until("the thread held", || lock(&self.waiting).contains(&name));
    }

    pub fn release(&self, thread: ShackThread) {
        lock(&self.held).remove(&thread_name(thread));
        self.changed.notify_all();
    }

    /// Every thread and DecoderRun held goes on: a test that ends, also by a failure, holds nothing.
    pub fn release_all(&self) {
        lock(&self.held).clear();
        lock(&self.passes).clear();
        self.changed.notify_all();
        self.release_run();
        self.release_run_end();
    }

    /// The held thread takes the events that wait for it in one round, then waits again; returns
    /// once it waits again.
    pub fn let_one_round(&self, thread: ShackThread) {
        let name = thread_name(thread);
        let before = self.rounds(thread);
        *lock(&self.passes).entry(name.clone()).or_insert(0) += 1;
        self.changed.notify_all();
        wait_until("the thread held again after one round", || {
            self.rounds(thread) > before
                && lock(&self.waiting).contains(&name)
                && !lock(&self.passes).contains_key(&name)
        });
    }

    /// The rounds the thread has begun so far.
    pub fn rounds(&self, thread: ShackThread) -> u64 {
        lock(&self.rounds.now)
            .of
            .get(&thread_name(thread))
            .map_or(0, |round| round.begun)
    }
}

impl ThreadPaceSeam for TestPace {
    fn starts(&self, thread: ShackThread) {
        let mut now = lock(&self.rounds.now);
        let round = now.of.entry(thread_name(thread)).or_default();
        round.starting = true;
        round.looked = None;
    }

    fn before_events(&self, thread: ShackThread) {
        let name = thread_name(thread);
        self.rounds.begin(&name);
        let mut held = lock(&self.held);
        while held.contains(&name) {
            if self.pass_once(&name) {
                break;
            }
            lock(&self.waiting).insert(name.clone());
            held = self
                .changed
                .wait_timeout(held, Duration::from_millis(20))
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
        lock(&self.waiting).remove(&name);
    }

    fn rest(&self, thread: ShackThread, rest: Rest<'_>) {
        self.rounds.rest(&thread_name(thread), rest);
    }
}

impl DecoderPaceSeam for TestPace {
    /// A DecoderRun is at work from Ordered to EndGiven, however late its thread takes it or gives
    /// its end. EndGiven comes also once Receive has restarted or dropped the decoder.
    fn reached(&self, step: DecoderStep) {
        match step.point {
            DecoderPoint::Ordered => lock(&self.decoding).push(step),
            DecoderPoint::Begun => self.wait_at(&self.run_hold, step),
            DecoderPoint::BeforeEnd => self.wait_at(&self.run_end_hold, step),
            DecoderPoint::EndGiven => self.ends_work(step),
            DecoderPoint::MessageGiven | DecoderPoint::HaltPoint => {}
        }
    }
}

#[derive(Clone)]
pub struct TestSession {
    pub ends: Arc<AtomicBool>,
    record: Record,
}

impl PcSessionSeam for TestSession {
    fn ends(&self) -> bool {
        self.ends.load(Ordering::SeqCst)
    }

    fn released(&mut self) {
        self.record.push(Happened::PcReleased);
    }
}

/// The product's own OperatingSystemPcSession, its release recorded. The flag of the TestSession
/// ends it too, so that a program whose test failed can be closed.
struct ProductSession {
    product: Arc<Mutex<OperatingSystemPcSession>>,
    test: TestSession,
}

impl PcSessionSeam for ProductSession {
    fn ends(&self) -> bool {
        lock(&self.product).ends() || self.test.ends()
    }

    fn released(&mut self) {
        // Recorded first: the PC's call of the session's end returns as soon as it is released.
        self.test.released();
        lock(&self.product).released();
    }
}

/// The never shown window by which one program of this process follows the end of the PC's session.
/// Messages go to this window alone, never to that of another test or of a shack that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionWindow(isize);

impl SessionWindow {
    /// The product's session, and the window it made.
    pub fn made_by_the_product() -> (OperatingSystemPcSession, SessionWindow) {
        // One at a time in this process, so that the window that is new is this session's.
        static MAKING: Mutex<()> = Mutex::new(());
        let _making = lock(&MAKING);
        let before = Self::of_this_process();
        let product = OperatingSystemPcSession::new();
        let mut new = Self::of_this_process();
        new.retain(|window| !before.contains(window));
        assert_eq!(new.len(), 1, "one new session window: {new:?}");
        (product, new[0])
    }

    #[allow(unsafe_code, reason = "std has nothing for the windows of a process")]
    fn of_this_process() -> Vec<SessionWindow> {
        unsafe extern "system" fn take(window: HWND, found: LPARAM) -> BOOL {
            let window = SessionWindow(window as isize);
            if window.is_there() {
                // SAFETY: `found` is the Vec of the call below, which alone uses it meanwhile.
                unsafe { (*(found as *mut Vec<SessionWindow>)).push(window) };
            }
            1
        }
        let mut found: Vec<SessionWindow> = Vec::new();
        // SAFETY: `take` has the form Windows calls, and `found` lives through the call.
        unsafe { EnumWindows(Some(take), std::ptr::addr_of_mut!(found) as LPARAM) };
        found
    }

    /// Whether it is a session window of this process.
    #[allow(unsafe_code, reason = "std has nothing for the windows of a process")]
    pub fn is_there(self) -> bool {
        let mut process = 0;
        let mut class = [0; 64];
        // SAFETY: both take any handle, and write into variables that live through the calls.
        let length = unsafe {
            GetWindowThreadProcessId(self.0 as HWND, &mut process);
            GetClassNameW(self.0 as HWND, class.as_mut_ptr(), class.len() as i32)
        };
        process == std::process::id()
            && String::from_utf16_lossy(&class[..length as usize]) == "WsjtRustShackSession"
    }

    #[allow(unsafe_code, reason = "std has nothing for the windows of a process")]
    #[track_caller]
    fn send(self, message: u32, wparam: usize) -> isize {
        assert!(self.is_there(), "the session window is there");
        // SAFETY: SendMessageW takes any handle, and none of these messages carries a pointer.
        unsafe { SendMessageW(self.0 as HWND, message, wparam, 0) }
    }

    /// The PC asks the window to close; returns once the window has answered.
    #[track_caller]
    pub fn close_request(self) {
        self.send(WM_CLOSE, 0);
    }

    /// The PC's session ends, as at a logoff: the window agrees and is told the end. Returns once
    /// the end has reached the window's `session`, so that the PC's call waits from then on. That
    /// call returns only once the shack has ended; the receiver then has its sign.
    #[track_caller]
    pub fn session_ends(self, session: &Mutex<OperatingSystemPcSession>) -> Receiver<()> {
        let agreed = self.send(WM_QUERYENDSESSION, 0);
        assert_eq!(agreed, 1, "the session may end");
        let (returned, returns) = mpsc::channel();
        thread::spawn(move || {
            self.send(WM_ENDSESSION, 1);
            let _ = returned.send(());
        });
        wait_until("the end of the session at its window", || {
            lock(session).ends()
        });
        returns
    }
}

/// The session window of a program and the product's session, which goes with the shack.
type MadeSession = (SessionWindow, Weak<Mutex<OperatingSystemPcSession>>);

struct TestStartError(Record);

impl StartErrorSeam for TestStartError {
    fn tell(&mut self, text: &str) {
        self.0.push(Happened::Told(text.to_owned()));
    }
}

/// What an AppWindow of a TestDesktop shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    Main { connected: bool },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TestWindow {
    pub id: AppWindowId,
    pub origin: String,
    pub kind: WindowKind,
    pub place: WindowPlace,
    /// It takes no request to close, as one whose browser asks the operator first.
    stays: bool,
    link: PageLink,
}

/// How the page of a MainWindow that is connected goes with the link of its shack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PageLink {
    /// It shows at once that the link has ended.
    Follows,
    /// It has lost the link and connects again once its origin is served.
    Lost,
}

impl TestWindow {
    fn loses_the_link(&mut self) {
        self.kind = WindowKind::Main { connected: false };
        self.link = PageLink::Lost;
    }
}

#[derive(Default)]
struct Desktop {
    /// The foremost first.
    windows: Vec<TestWindow>,
    windows_made: isize,
    seams_made: u32,
    /// Which seam says that a MainWindow is asked for.
    asks: Option<u32>,
}

/// The desktop of one Windows user, on which the programs of the test that are given it find each
/// other's AppWindows: a TestFake at AppWindowSeam. A page opened stands at once and is connected;
/// it loses its socket when the shack has stopped listening and opens it again when that origin is
/// served anew; and a window asked to close is gone at once, unless the test says otherwise.
#[derive(Clone, Default)]
pub struct TestDesktop(Arc<Mutex<Desktop>>);

impl TestDesktop {
    /// Where a window stands that nobody has placed.
    pub const FIRST_PLACE: WindowPlace = WindowPlace {
        left: 10,
        top: 20,
        right: 1290,
        bottom: 820,
        maximised: false,
    };

    /// The seam of one program, what it does written down in this record.
    pub fn seam(&self, record: Record) -> Box<dyn AppWindowSeam> {
        let mut desktop = lock(&self.0);
        desktop.seams_made += 1;
        Box::new(TestAppWindow {
            number: desktop.seams_made,
            desktop: self.clone(),
            record,
        })
    }

    /// A window comes to stand, before all others.
    pub fn stands(&self, origin: &str, kind: WindowKind) -> AppWindowId {
        let mut desktop = lock(&self.0);
        desktop.windows_made += 1;
        let id = AppWindowId(desktop.windows_made);
        let window = TestWindow {
            id,
            origin: origin.into(),
            kind,
            place: Self::FIRST_PLACE,
            stays: false,
            link: PageLink::Follows,
        };
        desktop.windows.insert(0, window);
        id
    }

    #[track_caller]
    fn change(&self, id: AppWindowId, change: impl FnOnce(&mut TestWindow)) {
        let mut desktop = lock(&self.0);
        let window = desktop.windows.iter_mut().find(|window| window.id == id);
        change(window.expect("the window stands"));
    }

    /// The shack that serves the origin has stopped listening.
    fn link_ends(&self, origin: &str) {
        let connected = WindowKind::Main { connected: true };
        for window in &mut lock(&self.0).windows {
            let is_of_it = window.origin == origin && window.kind == connected;
            if is_of_it {
                window.loses_the_link();
            }
        }
    }

    /// A shack serves the origin: the pages that have lost it connect again.
    fn link_serves(&self, origin: &str) {
        for window in &mut lock(&self.0).windows {
            if window.origin == origin && window.link == PageLink::Lost {
                window.kind = WindowKind::Main { connected: true };
                window.link = PageLink::Follows;
            }
        }
    }

    /// From now on the window does not close when it is asked to.
    #[track_caller]
    pub fn stays(&self, id: AppWindowId) {
        self.change(id, |window| window.stays = true);
    }

    /// The window is gone, as when the operator closes it.
    #[track_caller]
    pub fn goes(&self, id: AppWindowId) {
        let mut desktop = lock(&self.0);
        let at = desktop.windows.iter().position(|window| window.id == id);
        desktop.windows.remove(at.expect("the window stands"));
    }

    /// Every window that stands, the foremost first.
    pub fn windows(&self) -> Vec<TestWindow> {
        lock(&self.0).windows.clone()
    }

    pub fn ids(&self) -> Vec<AppWindowId> {
        self.windows().iter().map(|window| window.id).collect()
    }
}

/// The product's OtherShackSeam of a program on a TestDesktop, whose pages have the link as long as the
/// shack gives its origin.
pub struct OtherShackOnDesktop {
    product: OperatingSystemOtherShack,
    desktop: TestDesktop,
    served: Option<String>,
}

impl OtherShackOnDesktop {
    pub fn new(lock_file: PathBuf, desktop: TestDesktop) -> Self {
        Self {
            product: OperatingSystemOtherShack::at(lock_file),
            desktop,
            served: None,
        }
    }
}

impl OtherShackSeam for OtherShackOnDesktop {
    fn claim(&mut self) -> bool {
        self.product.claim()
    }

    fn origin(&self) -> Option<String> {
        self.product.origin()
    }

    fn give_origin(&mut self, origin: Option<&str>) {
        self.product.give_origin(origin);
        if let Some(served) = self.served.take() {
            self.desktop.link_ends(&served);
        }
        if let Some(origin) = origin {
            self.desktop.link_serves(origin);
            self.served = Some(origin.to_owned());
        }
    }
}

/// The AppWindowSeam of one program on a TestDesktop.
struct TestAppWindow {
    number: u32,
    desktop: TestDesktop,
    record: Record,
}

impl AppWindowSeam for TestAppWindow {
    fn look(&mut self, origin: &str) -> AppWindowsThere {
        let desktop = lock(&self.desktop.0);
        let mut there = AppWindowsThere {
            asked_for: desktop.asks.is_some(),
            ..AppWindowsThere::default()
        };
        for window in desktop.windows.iter().filter(|w| w.origin == origin) {
            let id = window.id;
            match window.kind {
                WindowKind::Main { connected } => there.main.push(MainWindow { id, connected }),
            }
        }
        there
    }

    fn ask(&mut self, _origin: &str) -> bool {
        let mut desktop = lock(&self.desktop.0);
        let is_free = desktop.asks.is_none();
        if is_free {
            desktop.asks = Some(self.number);
        }
        is_free
    }

    fn ask_over(&mut self) {
        let mut desktop = lock(&self.desktop.0);
        if desktop.asks == Some(self.number) {
            desktop.asks = None;
        }
    }

    fn open(&mut self, origin: &str) -> PageOpening {
        self.record.push(Happened::AppWindow(origin.into()));
        let connected = WindowKind::Main { connected: true };
        self.desktop.stands(origin, connected);
        PageOpening::AppWindow
    }

    fn bring_to_front(&mut self, window: AppWindowId) {
        self.record.push(Happened::WindowToFront(window));
        let mut desktop = lock(&self.desktop.0);
        if let Some(at) = desktop.windows.iter().position(|w| w.id == window) {
            let window = desktop.windows.remove(at);
            desktop.windows.insert(0, window);
        }
    }

    fn close(&mut self, window: AppWindowId) {
        self.record.push(Happened::WindowToClose(window));
        let mut desktop = lock(&self.desktop.0);
        desktop.windows.retain(|w| w.id != window || w.stays);
    }

    fn place(&self, window: AppWindowId) -> Option<WindowPlace> {
        let mut windows = self.desktop.windows().into_iter();
        windows.find(|w| w.id == window).map(|w| w.place)
    }

    fn set_place(&mut self, window: AppWindowId, place: WindowPlace) {
        self.record.push(Happened::WindowPlaced(window, place));
        let mut desktop = lock(&self.desktop.0);
        if let Some(window) = desktop.windows.iter_mut().find(|w| w.id == window) {
            window.place = place;
        }
    }
}

/// The end of the process gives back what it says to the others.
impl Drop for TestAppWindow {
    fn drop(&mut self) {
        self.ask_over();
    }
}

/// The standard output or error, kept as text.
#[derive(Clone, Default)]
pub struct Text(Arc<Mutex<Vec<u8>>>);

impl Text {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&lock(&self.0)).into_owned()
    }
}

impl Write for Text {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        lock(&self.0).extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The list of the PC's AudioEndpoints as its TestUsb has them. One that a test takes away with
/// `TestAudio::input_there` or `output_there` stays in it.
struct PcAudio {
    answers: Sender<AudioEndpointsReading>,
    usb: TestUsb,
}

impl PcAudioSeam for PcAudio {
    fn read_audio_endpoints(&mut self, read: ReadAudioEndpoints) {
        let reading = AudioEndpointsReading {
            read: read.read,
            endpoints: self.usb.audio_endpoints(),
            failed: false,
        };
        let _ = self.answers.send(reading);
    }
}

/// Club Log and country-files.com, never reached: there is no connection.
pub struct TestDownload<A>(Sender<A>);

impl MostWantedListSeam for TestDownload<MostWantedDownload> {
    fn most_wanted_query(&mut self, query: MostWantedQuery) {
        let download = MostWantedDownload {
            query: query.query,
            status: None,
            body: None,
        };
        let _ = self.0.send(download);
    }
}

impl CountryFileSeam for TestDownload<CountryFileDownload> {
    fn country_file_query(&mut self, query: CountryFileQuery) {
        let download = CountryFileDownload {
            query: query.query,
            status: None,
            body: None,
        };
        let _ = self.0.send(download);
    }
}

/// The names of the network: none resolves but PSK Reporter's collector, and that only where the
/// test has a socket for it.
#[derive(Default)]
struct TestNames {
    collector: Option<SocketAddr>,
}

impl NameResolutionSeam for TestNames {
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        let is_collector = (host, port) == (COLLECTOR_HOST, COLLECTOR_PORT);
        match self.collector.filter(|_| is_collector) {
            Some(address) => Ok(vec![address]),
            None => Err(io::Error::new(io::ErrorKind::NotFound, host.to_owned())),
        }
    }
}

/// The product's link to the broker of the spots, which finds no name.
fn spots_without_a_name() -> Box<dyn PskSpotsSeam> {
    let names = Arc::new(TestNames::default());
    Box::new(PSKSpotLink::new(names, Box::new(BuiltInRoots)))
}

struct NoFoxVerifier;

impl FoxVerificationSeam for NoFoxVerifier {
    fn query(&mut self, _url: &str, _query: FoxVerificationQuery) {}

    fn answers(&mut self) -> Vec<FoxVerificationAnswer> {
        Vec::new()
    }
}

/// The external logs: each link opens at once, what it sends is kept, and nothing arrives on it.
#[derive(Clone, Default)]
pub struct TestUdp(Arc<Mutex<Vec<SentDatagram>>>);

/// The port it was sent to, and its bytes.
type SentDatagram = (u16, Vec<u8>);

impl TestUdp {
    /// The datagrams sent to the port, in order.
    pub fn sent_to(&self, port: u16) -> Vec<Vec<u8>> {
        let sent = lock(&self.0);
        let to_it = sent.iter().filter(|(to, _)| *to == port);
        to_it.map(|(_, datagram)| datagram.clone()).collect()
    }
}

#[derive(Clone)]
struct TestUdpLink {
    udp: TestUdp,
    port: u16,
}

impl UdpSeam for TestUdp {
    fn open(&mut self, opening: &LinkOpening) -> Box<dyn UdpOpening> {
        Box::new(TestUdpLink {
            udp: self.clone(),
            port: opening.port,
        })
    }
}

impl UdpOpening for TestUdpLink {
    fn ended(&mut self) -> Option<io::Result<Box<dyn UdpLink>>> {
        Some(Ok(Box::new(self.clone())))
    }
}

impl UdpLink for TestUdpLink {
    fn send(&mut self, datagram: &[u8]) -> io::Result<()> {
        lock(&self.udp.0).push((self.port, datagram.to_vec()));
        Ok(())
    }

    fn received(&mut self) -> Vec<Vec<u8>> {
        Vec::new()
    }
}

/// TQSL: its first run goes on until the test lets it end, and signs every QSO of its file; those
/// after it end at once.
#[derive(Clone)]
pub struct TestTqsl {
    pub ends: Arc<AtomicBool>,
    /// Every run fails: it writes no signed file and ends with TQSL_FAILS.
    pub fails: Arc<AtomicBool>,
    record: Record,
}

/// An exit code of TQSL that ends no run well: none of 0, 8 and 9, with which it has signed or
/// had nothing to sign.
pub const TQSL_FAILS: i32 = 4;

struct TqslRun {
    tqsl: TestTqsl,
    arguments: Vec<OsString>,
}

impl TqslRun {
    /// Writes the signed file `-o` names, where the run signs: a gzip with a tCONTACT record for
    /// each QSO of the file given.
    fn sign(&self) {
        let mut after = self.arguments.iter().skip_while(|a| *a != "-o");
        let Some(signed) = after.nth(1).map(PathBuf::from) else {
            return;
        };
        let given = self.arguments.last().expect("the file for TQSL");
        let given = std::fs::read_to_string(given).expect("the file for TQSL");
        let contacts: String = given.lines().filter_map(signed_contact).collect();
        let file = std::fs::File::create(&signed).expect("the signed file");
        let mut gzip = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        gzip.write_all(contacts.as_bytes())
            .expect("the signed file");
        gzip.finish().expect("the signed file");
    }
}

/// The tCONTACT record TQSL writes for the QSO of this line of an ADIF file.
fn signed_contact(line: &str) -> Option<String> {
    let field = |name: &str| {
        let (_, rest) = line.split_once(&format!("<{name}:"))?;
        let (length, value) = rest.split_once('>')?;
        value.get(..length.parse().ok()?)
    };
    let (call, band, mode) = (field("call")?, field("band")?, field("mode")?);
    let (date, time) = (field("qso_date")?, field("time_on")?);
    let fields = [
        ("Rec_Type", "tCONTACT".to_owned()),
        ("CALL", call.to_uppercase()),
        ("BAND", band.to_uppercase()),
        ("MODE", mode.to_owned()),
        (
            "QSO_DATE",
            format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..]),
        ),
        (
            "QSO_TIME",
            format!("{}:{}:{}Z", &time[..2], &time[2..4], &time[4..]),
        ),
    ];
    let lines = fields.map(|(name, value)| format!("<{name}:{}>{value}\n", value.len()));
    Some(lines.concat() + "<eor>\n")
}

impl TestTqsl {
    pub fn new(record: Record) -> Self {
        TestTqsl {
            ends: Arc::default(),
            fails: Arc::default(),
            record,
        }
    }
}

impl TqslSeam for TestTqsl {
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>> {
        self.record.push(Happened::TqslStarted);
        Ok(Box::new(TqslRun {
            tqsl: self.clone(),
            arguments: command.arguments.clone(),
        }))
    }
}

impl TqslProcess for TqslRun {
    fn exit_code(&mut self) -> Option<i32> {
        if self.tqsl.ends.load(Ordering::SeqCst) {
            let fails = self.tqsl.fails.load(Ordering::SeqCst);
            if !fails {
                self.sign();
            }
            self.tqsl.record.push(Happened::TqslEnded);
            if fails {
                return Some(TQSL_FAILS);
            }
            return Some(0);
        }
        None
    }

    fn end(&mut self) {
        self.tqsl.ends.store(true, Ordering::SeqCst);
    }
}

// ---------------------------------------------------------------------------------------------
// The settings files.

/// The ports `free_port` takes from: below Windows' dynamic range 49152-65535, so that the PC
/// hands none of them to another socket between the test's choice and the shack's bind.
const TEST_PORTS: std::ops::Range<u32> = 20_000..49_000;

/// A port the listener takes ('CL-003-07'), from TEST_PORTS: each process begins at its own place
/// by its process id, and each call of a process takes the next one. The process keeps the port
/// from the other test processes until it ends, by a UDP socket of the loopback on the same
/// number, which is in no TCP listener's way.
pub fn free_port() -> u16 {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    static KEPT: Mutex<Vec<UdpSocket>> = Mutex::new(Vec::new());
    let count = TEST_PORTS.end - TEST_PORTS.start;
    let first = std::process::id().wrapping_mul(7919) % count;
    for _ in 0..count {
        let next = NEXT.fetch_add(1, Ordering::SeqCst) as u32;
        let port = (TEST_PORTS.start + first.wrapping_add(next) % count) as u16;
        // Kept first: a port another test process keeps is not even tried.
        let Ok(kept) = UdpSocket::bind((Ipv4Addr::LOCALHOST, port)) else {
            continue;
        };
        if listener_takes(port) {
            lock(&KEPT).push(kept);
            return port;
        }
    }
    panic!("no free port in {TEST_PORTS:?}");
}

/// Whether no program has the port now, neither at 127.0.0.1 nor at every address of the PC:
/// Windows lets one be bound beside the other, and the listener refuses both ('CL-003-07').
pub fn listener_takes(port: u16) -> bool {
    [Ipv4Addr::LOCALHOST, Ipv4Addr::UNSPECIFIED]
        .into_iter()
        .all(|address| bound_tcp(address, port).is_ok())
}

/// A TCP socket bound there. It never listens, so that no firewall asks for it.
pub fn bound_tcp(address: Ipv4Addr, port: u16) -> io::Result<Socket> {
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None)?;
    socket.bind(&SocketAddr::from((address, port)).into())?;
    Ok(socket)
}

/// The settings a test begins with, where the dataDirectory holds none: those of the first
/// start, with our callsign, the test's AudioEndpoints and nothing that reaches the network.
pub fn first_settings(web_bind: String) -> KeptShackSettings {
    let frequency = |operating_mode, band: &str, hz| WorkingFrequency {
        operating_mode,
        band: band.into(),
        dial_frequency_hz: hz,
    };
    KeptShackSettings {
        callsign: CALLSIGN.into(),
        grid_locator: GRID.into(),
        operator_callsign: None,
        qso_comment: None,
        retain_qso_comment: ShackSettings::RETAIN_QSO_COMMENT,
        retain_tx_power: ShackSettings::RETAIN_TX_POWER,
        retain_propagation_mode: ShackSettings::RETAIN_PROPAGATION_MODE,
        station_records: Vec::new(),
        display_settings: DisplaySettings {
            theme: DisplaySettings::THEME,
            waterfall_rows: DisplaySettings::WATERFALL_ROWS,
            zero_db: DisplaySettings::ZERO_DB,
            gain_db: DisplaySettings::GAIN_DB,
            speed: DisplaySettings::SPEED,
            flatten: DisplaySettings::FLATTEN,
            spectrum_line: DisplaySettings::SPECTRUM_LINE,
            signal_height_px: None,
            distance_in_miles: DisplaySettings::DISTANCE_IN_MILES,
            alert_sound: DisplaySettings::ALERT_SOUND,
            alert_notification: DisplaySettings::ALERT_NOTIFICATION,
            tx_messages_to_rx_frequency: DisplaySettings::TX_MESSAGES_TO_RX_FREQUENCY,
            show_fox_codes: DisplaySettings::SHOW_FOX_CODES,
            waterfall_callsigns: DisplaySettings::WATERFALL_CALLSIGNS,
        },
        radio: None,
        slice_count: ShackSettings::SLICE_COUNT,
        gui_client: None,
        station_ui_places: Vec::new(),
        station_ui_shown: None,
        shack_id: "0a1b2c3".into(),
        psk_spots_read: false,
        psk_spots_broker: None,
        reception_reports_sent: false,
        revision: ShackSettings::REVISION,
        contest_keys: Vec::new(),
        shack_continent: None,
        cq_words: Vec::new(),
        cabrillo_header: CabrilloHeader {
            location: None,
            contest_name: None,
            header_callsign: None,
            category_operator: None,
            category_transmitter: None,
            category_power: None,
            category_assisted: None,
            category_band: None,
            claimed_score: None,
            operators: None,
            club: None,
            operator_name: None,
            address1: None,
            address2: None,
        },
        working_frequencies: vec![
            frequency(OperatingMode::Ft8, "20m", 14_074_000),
            frequency(OperatingMode::Ft4, "20m", 14_080_000),
            frequency(OperatingMode::Ft8, "40m", 7_074_000),
            frequency(OperatingMode::Ft4, "40m", 7_047_500),
        ],
<<<<<<< HEAD
=======
        hold_tx: ShackSettings::HOLD_TX,
        answer_callers: ShackSettings::ANSWER_CALLERS,
>>>>>>> 054f4c937df71ec89a59fee492a90585ea5e50ad
        fox_verification_url: ShackSettings::FOX_VERIFICATION_URL.into(),
        enable_ap: ShackSettings::ENABLE_AP,
        decode_depth: ShackSettings::DECODE_DEPTH,
        super_fox_tolerance: ShackSettings::SUPER_FOX_TOLERANCE,
        split: ShackSettings::SPLIT,
        remember_tune_level: ShackSettings::REMEMBER_TUNE_LEVEL,
        kept_audio_drives: Vec::new(),
        kept_tune_levels: Vec::new(),
        kept_tx_powers: Vec::new(),
        kept_common_audio_drive: ShackSettings::KEPT_COMMON_AUDIO_DRIVE,
        input_audio_endpoint: Some(INPUT.into()),
        output_audio_endpoint: Some(OUTPUT.into()),
        cat_place: None,
        flex_radio_address: None,
        flex_discovery_address: None,
        flex_register_port: None,
        udp_targets: Vec::new(),
        tqsl_path: None,
        lotw_station_locations: Vec::new(),
        web_bind,
        web_origin: None,
        selected_contest: None,
        contest_selected_at: None,
    }
}

/// The product's settings files in the dataDirectory. A read of shackSettings has the
/// test's listener port; where the directory holds none, or none that can be used, the settings of
/// `first_settings`, so that no test listens on the product's own port. The settings ask then all
/// the same ('CL-005-24'), and a CreateSettings keeps those. A keeping's end waits while the test
/// holds it, and `ends_held` counts each end that waited so.
pub struct TestStorage {
    files: FileStorage,
    web_bind: String,
    /// The callsign of the settings of `first_settings` it gives; the operator's first start has none.
    pub first_callsign: String,
    keepings: Arc<Keepings>,
}

/// How many keepings the settings have asked for, how many of them the files have ended, and the ends
/// of how many the settings were given.
#[derive(Default)]
pub struct Keepings {
    begun: AtomicUsize,
    ended: AtomicUsize,
    given: AtomicUsize,
}

impl Keepings {
    /// The keepings whose end the settings were not given yet.
    pub fn open(&self) -> usize {
        // Read in this order, so that one that goes on meanwhile never counts below none.
        let given = self.given.load(Ordering::SeqCst);
        self.begun.load(Ordering::SeqCst) - given
    }

    /// Whether the PC is still at a keeping. None is under way while the test holds an end back
    /// (`hold`): that one, and what waits behind it, goes on only when the test says so.
    pub fn under_way(&self, hold: bool) -> bool {
        let given = self.given.load(Ordering::SeqCst);
        let is_held = hold && self.ended.load(Ordering::SeqCst) > given;
        self.begun.load(Ordering::SeqCst) > given && !is_held
    }

    /// What `read` gives of the files where no keeping ran from its beginning to its end; none
    /// where one did.
    pub fn read_between<T>(&self, read: impl FnOnce() -> T) -> Option<T> {
        let ended = self.ended.load(Ordering::SeqCst);
        if self.begun.load(Ordering::SeqCst) != ended {
            return None;
        }
        let found = read();
        (self.begun.load(Ordering::SeqCst) == ended).then_some(found)
    }
}

impl TestStorage {
    /// `web_bind`: the listener's address the test gives.
    pub fn new(
        data_directory: PathBuf,
        ends: Sender<(KeepingId, KeepOutcome)>,
        hold: Arc<AtomicBool>,
        ends_held: Arc<AtomicUsize>,
        keepings: Arc<Keepings>,
        web_bind: String,
    ) -> Self {
        let (own, kept) = mpsc::channel::<(KeepingId, KeepOutcome)>();
        let counted = Arc::clone(&keepings);
        thread::spawn(move || {
            for end in kept {
                counted.ended.fetch_add(1, Ordering::SeqCst);
                let mut waited = false;
                while hold.load(Ordering::SeqCst) {
                    if !waited {
                        waited = true;
                        ends_held.fetch_add(1, Ordering::SeqCst);
                    }
                    thread::sleep(Duration::from_millis(5));
                }
                let is_taken = ends.send(end).is_ok();
                counted.given.fetch_add(1, Ordering::SeqCst);
                if !is_taken {
                    return;
                }
            }
        });
        TestStorage {
            files: FileStorage::new(data_directory, own),
            web_bind,
            first_callsign: CALLSIGN.into(),
            keepings,
        }
    }
}

impl StorageSeam for TestStorage {
    fn named_directory(&self) -> NamedDirectory {
        self.files.named_directory()
    }

    fn holds_settings(&self, directory: Option<&str>) -> bool {
        self.files.holds_settings(directory)
    }

    fn absolute_path(&self, directory: Option<&str>) -> String {
        self.files.absolute_path(directory)
    }

    fn read(&self, directory: Option<&str>, part: KeptPartKind) -> KeptRead {
        let read = self.files.read(directory, part);
        if part != KeptPartKind::ShackSettings {
            return read;
        }
        match read {
            KeptRead::Read(KeptPart::ShackSettings(mut kept)) => {
                kept.web_bind = self.web_bind.clone();
                KeptRead::Read(KeptPart::ShackSettings(kept))
            }
            KeptRead::Absent | KeptRead::Unreadable => {
                let mut first = first_settings(self.web_bind.clone());
                first.callsign = self.first_callsign.clone();
                KeptRead::Read(KeptPart::ShackSettings(Box::new(first)))
            }
            other => other,
        }
    }

    fn keep(&mut self, keeping: KeepingId, step: KeepStep) {
        self.keepings.begun.fetch_add(1, Ordering::SeqCst);
        self.files.keep(keeping, step);
    }
}

/// What the product's settings files in the directory hold of shackSettings, read as the product
/// reads them; none where the directory holds none.
pub fn kept_settings(directory: &Path) -> Option<KeptShackSettings> {
    let (ends, _) = mpsc::channel();
    let files = FileStorage::new(directory.to_owned(), ends);
    match files.read(None, KeptPartKind::ShackSettings) {
        KeptRead::Read(KeptPart::ShackSettings(kept)) => Some(*kept),
        _ => None,
    }
}

/// Puts the settings into the directory before a start, as the product keeps them.
pub fn put_settings(directory: &Path, kept: KeptShackSettings) {
    std::fs::create_dir_all(directory).expect("the directory of the settings");
    let (ends, done) = mpsc::channel();
    let mut files = FileStorage::new(directory.to_owned(), ends);
    let step = KeepStep::Parts {
        directory: None,
        set_aside: Vec::new(),
        removed: Vec::new(),
        parts: vec![KeptPart::ShackSettings(Box::new(kept))],
    };
    files.keep(KeepingId(1), step);
    let (_, outcome) = receive(&done, HANGS).expect("the keeping's end");
    assert_eq!(outcome, KeepOutcome::Kept, "the test's settings kept");
}

/// The record of the letter in the settings the directory holds.
pub fn kept_record(directory: &Path, letter: &str) -> Option<StationRecord> {
    let kept = kept_settings(directory)?;
    kept.station_records
        .into_iter()
        .find(|r| r.station_letter == letter)
}

// ---------------------------------------------------------------------------------------------
// The program.

/// The radio the program meets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioSetup {
    /// The IC-7300 stand-in over CAT on COM4, one station.
    Cat,
    /// The stand-in FlexRadio with this many slices offered.
    Flex(i64),
}

/// What a test starts the program with; the folder and the lock file outlive a start, so that a
/// second start meets the first's files.
pub struct Start {
    pub radio: RadioSetup,
    /// Not made by the test: the shack creates it.
    pub data_directory: PathBuf,
    /// The file by which a shack claims the PC.
    pub lock_file: PathBuf,
    /// The callsign the shack has while the settings ask, and after a CreateSettings.
    pub first_callsign: String,
    /// The threads held from the program's first moment, until the test releases them.
    pub hold_at_start: Vec<ShackThread>,
    /// The listener's address; none, a free port of the loopback.
    pub web_bind: Option<String>,
    /// The desktop of the Windows user who starts the program. Starts of one `Start` are of one user.
    pub desktop: TestDesktop,
    /// What is plugged into the PC. Starts of one `Start` are on one PC.
    pub usb: TestUsb,
    /// The end of the PC's session comes by the product's own window
    /// ('TestProgram::session_window'), in place of the TestSession.
    pub product_session: bool,
    /// The socket of the test that stands for PSK Reporter's collector; none, its name does not
    /// resolve.
    pub collector: Option<SocketAddr>,
    /// Puts the test's own stand-ins in place of those of this file.
    pub put_in: Option<PutIn>,
}

/// It is given the seams with the stand-ins of this file, the clock and the pace of the program.
pub type PutIn = Box<dyn Fn(&mut ProgramSeams, &TestClock, &Arc<TestPace>) + Send + Sync>;

impl Start {
    /// The dataDirectory `data` and the lock file in the test's folder.
    pub fn in_folder(folder: &TestFolder, radio: RadioSetup) -> Start {
        Self::in_folder_at(folder.path(), radio)
    }

    pub fn in_folder_at(folder: &Path, radio: RadioSetup) -> Start {
        Start {
            radio,
            data_directory: folder.join("data"),
            lock_file: folder.join("shack.lock"),
            first_callsign: CALLSIGN.into(),
            hold_at_start: Vec::new(),
            web_bind: None,
            desktop: TestDesktop::default(),
            usb: TestUsb::default(),
            product_session: false,
            collector: None,
            put_in: None,
        }
    }

    /// The dataDirectory holds the settings of `first_settings`, so that the settings ask nothing
    /// ('CL-005-24') and the shack comes into service by itself.
    pub fn with_settings(self) -> Start {
        self.settings_there();
        self
    }

    /// `with_settings`, with this kept AudioDrive for the band.
    pub fn with_audio_drive(self, band: &str, drive_db: i64) -> Start {
        let mut first = first_settings("127.0.0.1:8080".into());
        first.reception_reports_sent = false;
        first.kept_audio_drives = vec![BandLevel {
            band: band.into(),
            drive_db,
        }];
        put_settings(&self.data_directory, first);
        self
    }

    /// Puts the settings of `first_settings` where the directory holds none yet. They allow no
    /// ReceptionReports.
    fn settings_there(&self) {
        let (ends, _) = mpsc::channel();
        let files = FileStorage::new(self.data_directory.clone(), ends);
        if !files.holds_settings(None) {
            // The listener's address is the test's at each read ('TestStorage').
            let mut first = first_settings("127.0.0.1:8080".into());
            first.reception_reports_sent = false;
            put_settings(&self.data_directory, first);
        }
    }
}

/// The FlexRadio model that offers this many slices, with the slices it offers ('defaults').
pub fn flex_model(slices: i64) -> (&'static str, i64) {
    match slices {
        ..=2 => ("FLEX-6400", 2),
        3..=4 => (FLEX_6600, 4),
        _ => ("FLEX-6700", 8),
    }
}

pub struct TestProgram {
    pub program: Option<ShackProgram>,
    pub uis: Arc<dyn UisSeam>,
    pub clock: TestClock,
    pub record: Record,
    pub band: Band,
    pub cat: CatRadio,
    pub audio: TestAudio,
    pub udp: TestUdp,
    pub flex: FlexStandIn,
    pub pace: Arc<TestPace>,
    pub session: TestSession,
    window: Arc<Mutex<Option<MadeSession>>>,
    pub tqsl: TestTqsl,
    pub storage_hold: Arc<AtomicBool>,
    /// The ends of keepings that waited for `storage_hold`, so far.
    pub storage_ends_held: Arc<AtomicUsize>,
    pub keepings: Arc<Keepings>,
    pub standard_output: Text,
    pub data_directory: PathBuf,
    pub radio: RadioSetup,
    shown: Arc<Mutex<Shown>>,
    _follow: Option<Sender<()>>,
}

/// What the UIs have shown, and the changes on their way to it. A read takes in every change the
/// program has sent before it, so that it is in step with the program's answers: the program
/// sends a change to every follower before it answers the act that made it.
struct Shown {
    changes: Vec<Arc<UiChange>>,
    coming: Receiver<Arc<UiChange>>,
}

impl Shown {
    /// Follows the UIs of one run of the shack, until that run ends or the `Sender` is dropped.
    fn follow(uis: &dyn UisSeam) -> (Arc<Mutex<Shown>>, Sender<()>) {
        let (changes, coming) = mpsc::channel();
        let first = uis.follow(changes);
        let shown = Arc::new(Mutex::new(Shown {
            changes: first,
            coming,
        }));
        let (stop, stopped) = mpsc::channel::<()>();
        let kept = Arc::clone(&shown);
        thread::spawn(move || loop {
            if !lock(&kept).take_in() {
                return;
            }
            if !matches!(stopped.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        });
        (shown, stop)
    }

    /// Takes in what has come; false once the program has closed the channel.
    fn take_in(&mut self) -> bool {
        loop {
            match self.coming.try_recv() {
                Ok(change) => self.changes.push(change),
                Err(mpsc::TryRecvError::Empty) => return true,
                Err(mpsc::TryRecvError::Disconnected) => return false,
            }
        }
    }
}

impl std::ops::Deref for Shown {
    type Target = Vec<Arc<UiChange>>;

    fn deref(&self) -> &Self::Target {
        &self.changes
    }
}

impl TestProgram {
    /// Starts the program and returns at once, the shack in startup.
    pub fn start(start: &Start) -> TestProgram {
        Self::start_at(start, TestClock::at(T0))
    }

    /// The same at a clock the test gives, for a second start later in the day.
    pub fn start_at(start: &Start, clock: TestClock) -> TestProgram {
        let record = Record::default();
        let band = Band::default();
        let usb = start.usb.clone();
        let audio = TestAudio::new(clock.clone(), band.clone(), record.clone(), usb.clone());
        let cat = CatRadio::new(clock.clone(), record.clone(), audio.clone());
        let slices = match start.radio {
            RadioSetup::Cat => 0,
            RadioSetup::Flex(n) => n,
        };
        let flex = FlexStandIn::new(slices, clock.clone(), band.clone(), record.clone());
        let udp = TestUdp::default();
        let pace = Arc::new(TestPace::default());
        let session = TestSession {
            ends: Arc::default(),
            record: record.clone(),
        };
        let tqsl = TestTqsl::new(record.clone());
        let window: Arc<Mutex<Option<MadeSession>>> = Arc::default();
        let storage_hold: Arc<AtomicBool> = Arc::default();
        let storage_ends_held: Arc<AtomicUsize> = Arc::default();
        let keepings: Arc<Keepings> = Arc::default();
        let standard_output = Text::default();
        let directory = start.data_directory.clone();
        // One for every start of the shack in this program, which listens there again.
        let web_bind = start.web_bind.clone();
        let web_bind = web_bind.unwrap_or_else(|| format!("127.0.0.1:{}", free_port()));
        let lock_file = start.lock_file.clone();
        for &thread in &start.hold_at_start {
            pace.hold(thread);
        }
        let mut seams = {
            let (cat, flex, audio_in, audio_out) =
                (cat.clone(), flex.clone(), audio.clone(), audio.clone());
            let (session, tqsl, hold) = (session.clone(), tqsl.clone(), storage_hold.clone());
            let ends_held = storage_ends_held.clone();
            let counted = keepings.clone();
            let (r1, r2, r3) = (record.clone(), record.clone(), record.clone());
            let (pc_time, links) = (clock.clone(), udp.clone());
            let storage_directory = directory.clone();
            let first_callsign = start.first_callsign.clone();
            let desktop = start.desktop.clone();
            let linked_desktop = start.desktop.clone();
            let (product_session, made) = (start.product_session, window.clone());
            let listed = usb.clone();
            ProgramSeams {
                data_directory: directory.clone(),
                tls_cert: None,
                tls_key: None,
                standard_output: Box::new(standard_output.clone()),
                standard_error: Box::new(io::sink()),
                pc_time: Arc::new(move || Box::new(pc_time.clone())),
                passed_time: Arc::new(clock.clone()),
                thread_pace: pace.clone(),
                decoder_pace: pace.clone(),
                other_shack: Arc::new(move || {
                    let desktop = linked_desktop.clone();
                    Box::new(OtherShackOnDesktop::new(lock_file.clone(), desktop))
                }),
                pc_session: Arc::new(move || -> Box<dyn PcSessionSeam> {
                    let test = session.clone();
                    if !product_session {
                        return Box::new(test);
                    }
                    let (product, window) = SessionWindow::made_by_the_product();
                    let product = Arc::new(Mutex::new(product));
                    *lock(&made) = Some((window, Arc::downgrade(&product)));
                    Box::new(ProductSession { product, test })
                }),
                start_error: Arc::new(move || Box::new(TestStartError(r1.clone()))),
                app_window: Arc::new(move || desktop.seam(r2.clone())),
                settings_timer: Arc::new(|elapsed| Box::new(OperatingSystemTimer::new(elapsed))),
                settings_storage: Arc::new(move |ends| {
                    let mut storage = TestStorage::new(
                        storage_directory.clone(),
                        ends,
                        hold.clone(),
                        ends_held.clone(),
                        counted.clone(),
                        web_bind.clone(),
                    );
                    storage.first_callsign = first_callsign.clone();
                    Box::new(storage)
                }),
                pc_audio: Arc::new(move |answers| {
                    let usb = listed.clone();
                    Box::new(PcAudio { answers, usb })
                }),
                most_wanted_list: Arc::new(|answers| Box::new(TestDownload(answers))),
                country_file: Arc::new(|answers| Box::new(TestDownload(answers))),
                hamlib: Arc::new(move || Box::new(cat.linked_anew())),
                serial_ports: Arc::new(move || Box::new(PcPorts::new(usb.clone(), r3.clone()))),
                flex_session: Arc::new(move || Box::new(flex.linked_anew())),
                audio_input: Arc::new(move || Box::new(audio_in.clone())),
                audio_output: Arc::new(move || Box::new(audio_out.clone())),
                psk_spots: Arc::new(spots_without_a_name),
                name_resolution: Arc::new(TestNames {
                    collector: start.collector,
                }),
                fox_verification: Arc::new(|| Box::new(NoFoxVerifier)),
                udp: Arc::new(move || Box::new(links.clone())),
                tqsl: Arc::new(move || Box::new(tqsl.clone())),
            }
        };
        if let Some(put_in) = &start.put_in {
            put_in(&mut seams, &clock, &pace);
        }
        let program = ShackProgram::start(seams);
        let uis = program.uis();
        let (shown, stop) = Shown::follow(uis.as_ref());
        TestProgram {
            program: Some(program),
            uis,
            clock,
            record,
            band,
            cat,
            audio,
            udp,
            flex,
            pace,
            session,
            window,
            tqsl,
            storage_hold,
            storage_ends_held,
            keepings,
            standard_output,
            data_directory: directory,
            radio: start.radio,
            shown,
            _follow: Some(stop),
        }
    }

    /// Starts the program over settings, those of `first_settings` where there are none, names the
    /// radio and waits until every station it offers is active.
    pub fn start_active(start: &Start) -> TestProgram {
        start.settings_there();
        let program = Self::start(start);
        program.wait_in_service();
        program.name_radio();
        program.wait_stations_active();
        program
    }

    /// Starts the program over a directory without settings, whose question the operator answers
    /// with new ones, and waits until it is in service.
    #[track_caller]
    pub fn start_new(start: &Start) -> TestProgram {
        let program = Self::start(start);
        program.wait_asking();
        let answer = program.create_settings();
        assert!(taken(&answer), "the settings created: {answer:?}");
        program.wait_in_service();
        program
    }

    pub fn program(&self) -> &ShackProgram {
        self.program.as_ref().expect("the program")
    }

    pub fn life(&self) -> ShackLife {
        self.program().life()
    }

    /// The product's session window of a start with `product_session`, once it is made.
    #[track_caller]
    pub fn session_window(&self) -> SessionWindow {
        self.made_session().0
    }

    #[track_caller]
    fn made_session(&self) -> MadeSession {
        wait_for("the session window", || lock(&self.window).clone())
    }

    /// The PC's session ends by the product's window ('SessionWindow::session_ends').
    #[track_caller]
    pub fn session_ends(&self) -> Receiver<()> {
        let (window, session) = self.made_session();
        // Kept until the end has reached it, also where the shack ends at once.
        let session = session.upgrade().expect("the shack has its session");
        window.session_ends(&session)
    }

    pub fn start_refusal(&self) -> Option<ShackStartRefusal> {
        self.program().start_refusal()
    }

    /// The texts the operator was shown on the PC so far.
    pub fn texts(&self) -> Vec<String> {
        let all = self.record.all().into_iter();
        all.filter_map(|h| match h {
            Happened::Told(text) => Some(text),
            _ => None,
        })
        .collect()
    }

    /// The clock goes on by `ms`, a step at a time, and each step waits until every thread of the
    /// shack has done its work after it and no DecoderRun is at work ('TestPace'). Before each
    /// step the clock stands until no keeping of the settings is under way
    /// ('Keepings::under_way'), as long as the shack has not ended.
    #[track_caller]
    pub fn run(&self, ms: i64) {
        self.run_by(ms, STEP_MS);
    }

    /// The same in steps of another length, longer where nothing is due.
    #[track_caller]
    pub fn run_by(&self, ms: i64, step_ms: i64) {
        let over = || self.life() == ShackLife::Ended;
        let mut left = ms;
        while left > 0 {
            wait_until("the end of the settings' keeping under way", || {
                let hold = self.storage_hold.load(Ordering::SeqCst);
                !self.keepings.under_way(hold) || over()
            });
            let step = left.min(step_ms);
            self.pace.follow(step, || self.clock.step(step), over);
            left -= step;
        }
    }

    /// The clock goes on until `holds`, a step at a time.
    #[track_caller]
    pub fn run_until(&self, what: &str, mut holds: impl FnMut(&Self) -> bool) {
        let limit = self.clock.now() + 20 * PERIOD_MS;
        while !holds(self) {
            assert!(self.clock.now() < limit, "{what} did not come");
            self.run(STEP_MS);
        }
    }

    /// What the end of the shack waits for now, of the radio over CAT and the settings, for the
    /// message of a test that fails.
    pub fn waits_for(&self) -> String {
        let link = match self.cat.open() {
            true => "open",
            false => "closed",
        };
        let waits_for = match (self.life(), self.keepings.open()) {
            (ShackLife::Finishing, 0) => {
                "it waits for the radio link or an upload to LoTW".to_owned()
            }
            (ShackLife::Finishing, open) => format!("it waits for {open} open keepings"),
            (life, open) => format!("it is in {life:?}, with {open} open keepings"),
        };
        format!("{waits_for}; the radio has the link {link}")
    }

    /// Another station gives these signals from the next period on ('Calls'), and the clock goes on
    /// until `holds`, which is given the starts of the periods called in so far.
    #[track_caller]
    pub fn called_until(
        &self,
        what: &str,
        mode: OperatingMode,
        signals: &[Signal],
        mut holds: impl FnMut(&Self, &[i64]) -> bool,
    ) {
        let period = period_ms(mode);
        let next = (self.clock.now().div_euclid(period) + 1) * period;
        let mut calls = Calls::begin(&self.band, next, mode, signals);
        self.run_until(what, |p| {
            let answered = holds(p, calls.periods());
            if !answered {
                calls.unanswered(p.clock.now());
            }
            answered
        });
        calls.answered(self.clock.now());
    }

    /// The start of the FT8 period the clock stands in.
    pub fn period_start(&self) -> i64 {
        self.clock.now().div_euclid(PERIOD_MS) * PERIOD_MS
    }

    // --- What the UIs show.

    pub fn shown(&self) -> Vec<Arc<UiChange>> {
        self.seen().changes.clone()
    }

    /// What the UIs have shown up to now, every change the program sent before taken in, and those
    /// it shows together whole: it sends them under one lock, which `has_station` waits for. What
    /// comes after that wait may be the rest of such a group, or the beginning of the next; with
    /// nothing after it, every group taken in is whole.
    fn seen(&self) -> MutexGuard<'_, Shown> {
        let mut shown = lock(&self.shown);
        loop {
            let before = shown.changes.len();
            let _ = self.uis.has_station(LETTERS[0]);
            shown.take_in();
            if shown.changes.len() == before {
                return shown;
            }
        }
    }

    pub fn shack_value(&self, name: ShackValueName) -> Option<ShackValue> {
        let shown = self.seen();
        shown.iter().rev().find_map(|change| match &**change {
            UiChange::ShackValue(value) if value.name() == name => Some(value.clone()),
            _ => None,
        })
    }

    pub fn station_value(
        &self,
        letter: StationLetter,
        name: StationValueName,
    ) -> Option<StationValue> {
        let shown = self.seen();
        shown.iter().rev().find_map(|change| match &**change {
            UiChange::StationValue(at, value) if *at == letter && value.name() == name => {
                Some(value.clone())
            }
            _ => None,
        })
    }

    /// The stations of the shack, as the UIs show them now.
    pub fn stations(&self) -> Vec<StationLetter> {
        LETTERS
            .into_iter()
            .filter(|&l| self.uis.has_station(l))
            .collect()
    }

    pub fn slice_live(&self, letter: StationLetter) -> bool {
        self.station_value(letter, StationValueName::SliceLive)
            == Some(StationValue::SliceLive(true))
    }

    /// What the ShackUI shows as radioNotReady.
    pub fn radio_not_ready(&self) -> Vec<RadioNotReady> {
        match self.shack_value(ShackValueName::RadioNotReady) {
            Some(ShackValue::RadioNotReady(reasons)) => reasons,
            other => panic!("radioNotReady given: {other:?}"),
        }
    }

    /// The OutputPower of the band the page shows, in percent.
    pub fn tx_power(&self, band: &str) -> Option<i64> {
        match self.shack_value(ShackValueName::TxPowers) {
            Some(ShackValue::TxPowers(powers)) => {
                let of_band = powers.into_iter().find(|p| p.band == band);
                of_band.map(|p| p.power_pct)
            }
            _ => None,
        }
    }

    /// The AudioDrive of the band the page shows, in dB.
    pub fn audio_drive(&self, band: &str) -> Option<i64> {
        match self.shack_value(ShackValueName::AudioDrives) {
            Some(ShackValue::AudioDrives(drives)) => {
                let of_band = drives.into_iter().find(|d| d.band == band);
                of_band.map(|d| d.drive_db)
            }
            _ => None,
        }
    }

    /// The warnings of the transmit signal the page shows.
    pub fn warnings(&self) -> Vec<LevelWarning> {
        match self.shack_value(ShackValueName::Warnings) {
            Some(ShackValue::Warnings(warnings)) => warnings,
            other => panic!("warnings given: {other:?}"),
        }
    }

    /// Whether the page shows that an AudioDrive is being found.
    pub fn finding(&self) -> bool {
        self.shack_value(ShackValueName::Finding) == Some(ShackValue::Finding(true))
    }

    /// How the last finding of an AudioDrive ended, as the page shows it.
    pub fn level_result(&self) -> Option<LevelResult> {
        match self.shack_value(ShackValueName::Result) {
            Some(ShackValue::Result(result)) => result,
            other => panic!("result given: {other:?}"),
        }
    }

    pub fn on_air(&self, letter: StationLetter) -> bool {
        self.station_value(letter, StationValueName::OnAir) == Some(StationValue::OnAir(true))
    }

    pub fn tune_on(&self, letter: StationLetter) -> bool {
        self.station_value(letter, StationValueName::TuneOn) == Some(StationValue::TuneOn(true))
    }

    pub fn auto_on(&self, letter: StationLetter) -> bool {
        self.station_value(letter, StationValueName::AutoOn) == Some(StationValue::AutoOn(true))
    }

    pub fn message_to_send(&self, letter: StationLetter) -> Option<String> {
        match self.station_value(letter, StationValueName::MessageToSend) {
            Some(StationValue::MessageToSend(message)) => message,
            _ => None,
        }
    }

    /// The other station of the QSO.
    pub fn other_callsign(&self, letter: StationLetter) -> Option<String> {
        match self.station_value(letter, StationValueName::OtherCallsign) {
            Some(StationValue::OtherCallsign(callsign)) => callsign,
            _ => None,
        }
    }

    /// The DialFrequency the page shows.
    pub fn dial_shown(&self, letter: StationLetter) -> Option<f64> {
        match self.station_value(letter, StationValueName::ActualDialFrequency) {
            Some(StationValue::ActualDialFrequency(hz)) => hz,
            _ => None,
        }
    }

    /// The attenuator the page shows, in dB; none where the radio does not tell it.
    pub fn attenuator_shown(&self, letter: StationLetter) -> Option<i64> {
        match self.station_value(letter, StationValueName::ActualAttenuatorDb) {
            Some(StationValue::ActualAttenuatorDb(db)) => db,
            _ => None,
        }
    }

    pub fn halt_cause(&self, letter: StationLetter) -> Option<HaltCause> {
        match self.station_value(letter, StationValueName::EmergencyHaltCause) {
            Some(StationValue::EmergencyHaltCause(cause)) => cause,
            _ => None,
        }
    }

    pub fn operating_mode(&self, letter: StationLetter) -> Option<OperatingMode> {
        match self.station_value(letter, StationValueName::OperatingMode) {
            Some(StationValue::OperatingMode(mode)) => Some(mode),
            _ => None,
        }
    }

    pub fn band_of(&self, letter: StationLetter) -> Option<String> {
        match self.station_value(letter, StationValueName::Band) {
            Some(StationValue::Band(band)) => band,
            _ => None,
        }
    }

    /// Whether anything is keyed at the radio now.
    pub fn keyed(&self) -> bool {
        self.cat.transmitting() || self.flex.transmitting()
    }

    // --- Acts.

    /// Gives the act and returns the receiver of its answer at once.
    pub fn act_later(&self, act: UiAct) -> Receiver<ActAnswer> {
        let (answer, answered) = mpsc::channel();
        self.uis.act(
            act,
            Box::new(move |a| {
                let _ = answer.send(a);
            }),
        );
        answered
    }

    /// Gives the act and waits for its answer, the clock going on meanwhile.
    #[track_caller]
    pub fn act(&self, act: UiAct) -> ActAnswer {
        let answered = self.act_later(act);
        wait_answer(self, &answered)
    }

    pub fn station_act(&self, letter: StationLetter, act: StationAct) -> ActAnswer {
        self.act(UiAct::Station(letter, act))
    }

    pub fn shack_act(&self, act: ShackAct) -> ActAnswer {
        self.act(UiAct::Shack(act))
    }

    /// A SaveShack in the ShackUI with these changes, as the operator gives it: a view change
    /// without a revision, any other against the revision shown ('CL-005-07').
    ///
    /// After a revisionConflict it reads the revision anew and saves again, as the operator does:
    /// the radio controller saves its Radio choice after its search ('CL-044-15') on its own, which
    /// raises the revision, so the one read may be gone by the save. A test of the
    /// revisionConflict itself gives its one SaveShack by `shack_act`.
    pub fn save(&self, changes: Vec<SettingChange>) -> ActAnswer {
        let mut conflicts = 0;
        loop {
            let read = self.revision();
            let answer = wait_answer(self, &self.save_later(changes.clone()));
            if !revision_conflict(&answer) {
                return answer;
            }
            conflicts += 1;
            assert!(conflicts < 5, "the revision keeps changing: {answer:?}");
            self.run_until("the revision anew", |p| p.revision() != read);
        }
    }

    /// One SaveShack of `save`, given once; the receiver of its answer at once.
    pub fn save_later(&self, changes: Vec<SettingChange>) -> Receiver<ActAnswer> {
        let expected_revision = match is_view_change(&changes) {
            true => None,
            false => self.revision(),
        };
        let save = SaveShack {
            expected_revision,
            changes,
        };
        self.act_later(UiAct::Shack(ShackAct::SaveShack(save)))
    }

    /// The revision of the settings the ShackUI shows.
    pub fn revision(&self) -> Option<i64> {
        match self.shack_value(ShackValueName::Revision) {
            Some(ShackValue::Revision(revision)) => Some(revision),
            _ => None,
        }
    }

    /// Names the radio of the setup, as the radio list offers it, with as many slices.
    pub fn name_radio(&self) {
        self.name_radio_as(self.radio);
    }

    /// The radio choice of a setup, as the radio list offers it.
    pub fn radio_choice(&self, radio: RadioSetup) -> RadioChoice {
        wait_for("the radio in the radio list", || {
            let list = self.uis.radio_list();
            list.into_iter().find(|c| match radio {
                RadioSetup::Cat => c.kind == RadioKind::Cat && c.model.contains("IC-7300"),
                RadioSetup::Flex(n) => c.kind == RadioKind::FlexRadio && c.model == flex_model(n).0,
            })
        })
    }

    /// Names this radio with as many slices as it has stations.
    ///
    /// A sliceCount is judged against the slices of the radio the radio controller gives now
    /// ('CL-005-02'): more slices than shown follow once the radio named is the controller's. Like
    /// the operator, it names them only once the ShackUI shows slicesOffered ('CL-010-31'); the
    /// radio list has the FlexRadio models before that.
    pub fn name_radio_as(&self, radio: RadioSetup) {
        self.run_until("the slices offered shown", |p| {
            p.shack_value(ShackValueName::SlicesOffered).is_some()
        });
        let slices = match radio {
            RadioSetup::Cat => 1,
            RadioSetup::Flex(n) => n,
        };
        let choice = SettingChange::Radio(Some(self.radio_choice(radio)));
        let more = self.slice_count().is_none_or(|shown| slices > shown);
        if !more {
            let answer = self.save(vec![choice, SettingChange::SliceCount(slices)]);
            assert!(taken(&answer), "the radio named: {answer:?}");
            return;
        }
        let answer = self.save(vec![choice]);
        assert!(taken(&answer), "the radio named: {answer:?}");
        self.run_until("the slices of the radio named", |p| {
            let answer = p.save(vec![SettingChange::SliceCount(slices)]);
            let Some(refused) = settings_refused(&answer) else {
                assert!(taken(&answer), "the slices named: {answer:?}");
                return true;
            };
            let by_slices = refused.reason == SettingsRefusal::InvalidSettings
                && refused.field.as_deref() == Some("sliceCount");
            assert!(by_slices, "the slices named: {answer:?}");
            false
        });
    }

    /// The sliceCount the ShackUI shows.
    pub fn slice_count(&self) -> Option<i64> {
        match self.shack_value(ShackValueName::SliceCount) {
            Some(ShackValue::SliceCount(count)) => Some(count),
            _ => None,
        }
    }

    /// Waits until the shack awaits its settings, and gives the directory it asks for.
    #[track_caller]
    pub fn wait_asking(&self) -> String {
        self.run_until("the shack awaiting its settings", |p| {
            p.life() == ShackLife::AwaitingSettings
        });
        assert_eq!(self.settings_question(), Some(SettingsQuestion::Open));
        match self.shack_value(ShackValueName::QuestionDirectory) {
            Some(ShackValue::QuestionDirectory(Some(directory))) => directory,
            other => panic!("questionDirectory given: {other:?}"),
        }
    }

    /// What the settings ask, as the ShackUI has it.
    pub fn settings_question(&self) -> Option<SettingsQuestion> {
        match self.shack_value(ShackValueName::SettingsQuestion) {
            Some(ShackValue::SettingsQuestion(question)) => Some(question),
            _ => None,
        }
    }

    /// The operator's word for new settings ('CL-005-24').
    pub fn create_settings(&self) -> ActAnswer {
        self.shack_act(ShackAct::CreateSettings(CreateSettings))
    }

    /// Waits until the shack is in service; fails at once where its start was refused or asks for
    /// settings.
    #[track_caller]
    pub fn wait_in_service(&self) {
        let program = self.program();
        self.run_until("the shack in service", |p| {
            let life = program.life();
            assert!(
                life != ShackLife::AwaitingSettings
                    || p.settings_question() == Some(SettingsQuestion::None),
                "the shack waits for the answer to its question for settings"
            );
            assert!(
                life != ShackLife::Ended,
                "the shack ended before it was in service, its start refused: {:?}",
                program.start_refusal()
            );
            life == ShackLife::InService
        });
    }

    /// Waits until each station the radio offers is there and active.
    pub fn wait_stations_active(&self) {
        self.wait_stations_active_of(self.radio);
    }

    /// Waits until the stations of this radio are there, as many as it offers slices, and those
    /// of the SliceCount `name_radio_as` gives are active and no other ('CL-005-09').
    pub fn wait_stations_active_of(&self, radio: RadioSetup) {
        self.wait_stations_live_of(radio);
        self.wait_audio_drives_kept();
    }

    /// The same in a run whose settings asked at its start: a level the transmitter twin took
    /// meanwhile is kept only with its next change of one ('CL-005-24'), so none is waited for.
    pub fn wait_stations_active_after_asking(&self) {
        self.wait_stations_live_of(self.radio);
    }

    fn wait_stations_live_of(&self, radio: RadioSetup) {
        let (offered, count) = match radio {
            RadioSetup::Cat => (1, 1),
            RadioSetup::Flex(n) => (flex_model(n).1, n),
        };
        self.wait_stations_live(offered, count);
    }

    /// Waits until the transmitter twin's audioDrives are kept: a band without an entry takes
    /// commonAudioDrive when a station's band becomes it, and the twin asks the settings to keep
    /// each change ('CL-044-12'), its own request, which leaves the revision as it is
    /// ('CL-005-07'). Kept: the shown audioDrives hold the band of each active station, the
    /// directory keeps those bands, and the revision shown is the one kept, so that a radio found,
    /// which raises it, is kept too.
    pub fn wait_audio_drives_kept(&self) {
        let directory = self.data_directory.clone();
        self.run_until("the audioDrives of the stations' bands kept", |p| {
            let shown: BTreeSet<String> = match p.shack_value(ShackValueName::AudioDrives) {
                Some(ShackValue::AudioDrives(levels)) => {
                    levels.into_iter().map(|l| l.band).collect()
                }
                _ => return false,
            };
            let bands: BTreeSet<String> = p
                .stations()
                .into_iter()
                .filter(|&l| p.slice_live(l))
                .filter_map(|l| p.band_of(l))
                .collect();
            if !bands.is_subset(&shown) {
                return false;
            }
            let Some(kept) = kept_settings(&directory) else {
                // Nothing kept yet: nothing asked to be kept either.
                return shown.is_empty();
            };
            let kept_bands: BTreeSet<String> =
                kept.kept_audio_drives.into_iter().map(|l| l.band).collect();
            kept_bands == shown && p.revision() == Some(kept.revision)
        });
    }

    /// What the settings files hold of shackSettings, while the program runs. The program's own
    /// saves (the CatPlace, the audioDrives) may be being kept at the read: their file is then away
    /// for a moment and `kept_settings` finds none. The first read that finds them counts.
    pub fn settings_kept(&self) -> KeptShackSettings {
        let mut found = None;
        self.run_until("the settings files readable", |p| {
            found = kept_settings(&p.data_directory);
            found.is_some()
        });
        found.expect("the settings read")
    }

    /// The record of the letter the settings files hold, read while no keeping runs: none means
    /// that none was kept, not that a file is away for the moment.
    pub fn record_kept(&self, letter: &str) -> Option<StationRecord> {
        let mut found = None;
        self.run_until("the settings files at rest", |p| {
            let read = || kept_record(&p.data_directory, letter);
            found = p.keepings.read_between(read);
            found.is_some()
        });
        found.expect("the settings files read")
    }

    /// Waits until the stations are the first `offered` letters, at most six, and the first
    /// `live` of them are active and the others in startup.
    pub fn wait_stations_live(&self, offered: i64, live: i64) {
        let letters = &LETTERS[..offered.min(6) as usize];
        self.run_until("the stations, active as many as the slice count", |p| {
            p.stations() == letters
                && letters
                    .iter()
                    .enumerate()
                    .all(|(at, &l)| p.slice_live(l) == ((at as i64) < live))
        });
    }

    // --- What a station does.

    /// The station calls CQ, and the clock goes on until its transmission has started: the
    /// approval holds (onAir) and the audio plays from the confirmed key, which the station shows
    /// as its sentMessage ('CL-009-03', 'CL-009-06'). onAir alone is the approval, before the audio.
    pub fn calls_cq_on_air(&self, letter: StationLetter) {
        let sent = self.sent_messages(letter);
        let answer = self.station_act(letter, StationAct::StartCq(StartCQ));
        assert!(taken(&answer), "StartCQ: {answer:?}");
        self.run_until("the CQ on the air", |p| {
            p.on_air(letter) && p.sent_messages(letter) > sent
        });
    }

    /// How many sentMessages the station has shown: one at the start of each transmission.
    pub fn sent_messages(&self, letter: StationLetter) -> usize {
        self.sent(letter).len()
    }

    /// The contents of the sentMessages the station has shown, in order.
    pub fn sent(&self, letter: StationLetter) -> Vec<String> {
        let sent = self.sent_items(letter).into_iter();
        sent.map(|message| message.content).collect()
    }

    /// The sentMessages the station has shown, in order.
    pub fn sent_items(&self, letter: StationLetter) -> Vec<Message> {
        let shown = self.seen();
        shown
            .iter()
            .filter_map(|change| match &**change {
                UiChange::StationItem(at, sourced) if *at == letter => match &sourced.item {
                    StationItem::SentMessage(message) => Some(message.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    /// The station calls CQ and is not on the air: over CAT it has sent the CQ and listens in the
    /// period after it, the next CQ still to send. The stand-in FlexRadio keys nothing
    /// ('CL-013-09'), so there the CQ is to send and nothing goes out.
    pub fn calls_cq(&self, letter: StationLetter) {
        match self.radio {
            RadioSetup::Cat => {
                self.calls_cq_on_air(letter);
                self.run_until("the CQ sent", |p| !p.on_air(letter) && !p.keyed());
            }
            RadioSetup::Flex(_) => {
                let answer = self.station_act(letter, StationAct::StartCq(StartCQ));
                assert!(taken(&answer), "StartCQ: {answer:?}");
            }
        }
        self.run_until("the CQ to send", |p| p.message_to_send(letter).is_some());
    }

    /// The station calls CQ, OTHER answers it, and the operator double-clicks the answer: the QSO
    /// has started, with OTHER's report to send.
    pub fn qso_started(&self, letter: StationLetter) {
        self.calls_cq_on_air(letter);
        let own = self.own_callsign();
        let reply = format!("{own} {OTHER} {OTHER_GRID}");
        let mode = self.operating_mode(letter).unwrap_or(OperatingMode::Ft8);
        let signals = [signal::signal(&reply, 1200.0).snr(-5.0)];
        let earlier = self.ranked(letter, &reply);
        let mut found = None;
        self.called_until("OTHER's answer ranked", mode, &signals, |p, _| {
            found = p.ranked(letter, &reply).filter(|r| Some(*r) != earlier);
            found.is_some()
        });
        let answer = self.double_click(letter, found.expect("the ranked answer"));
        assert!(taken(&answer), "the double-click: {answer:?}");
        let ours = format!("{OTHER} {own}");
        self.run_until("the QSO started", |p| {
            p.message_to_send(letter)
                .is_some_and(|m| m.starts_with(&ours))
        });
    }

    /// The operator double-clicks this message in Band Activity.
    pub fn double_click(
        &self,
        letter: StationLetter,
        ranked_message: RankedMessageRef,
    ) -> ActAnswer {
        let chosen = StationChosen { ranked_message };
        self.station_act(letter, StationAct::StationChosen(chosen))
    }

    /// The clock goes on until a message that `is_it` is on the air. A reply decoded late finds
    /// the station's message before it on the air again: that one is not awaited.
    #[track_caller]
    pub fn on_air_with(&self, letter: StationLetter, what: &str, is_it: impl Fn(&str) -> bool) {
        self.run_until(what, |p| {
            p.on_air(letter) && p.sent(letter).last().is_some_and(|m| is_it(m))
        });
    }

    /// The clock goes on until our report to OTHER is on the air, in a QSO of `qso_started`.
    #[track_caller]
    pub fn report_on_air(&self, letter: StationLetter) {
        let ours = format!("{OTHER} {}", self.own_callsign());
        self.on_air_with(letter, "our report on the air", |m| m.starts_with(&ours));
    }

    /// A QSO with OTHER from our CQ to its end.
    pub fn qso_completed(&self, letter: StationLetter) {
        self.qso_started(letter);
        self.qso_goes_to_its_end(letter);
    }

    /// The QSO of `qso_started` goes on to its end: OTHER gives its report, our RR73 goes out, with
    /// which the QSO is logged, and OTHER gives its 73.
    pub fn qso_goes_to_its_end(&self, letter: StationLetter) {
        let mode = self.operating_mode(letter).unwrap_or(OperatingMode::Ft8);
        self.report_on_air(letter);
        let own = self.own_callsign();
        let report = format!("{own} {OTHER} R-10");
        let report = [signal::signal(&report, 1200.0).snr(-5.0)];
        // Tx4 ('CL-010-12').
        let is_rr73 = |m: &str| m.ends_with(" RR73");
        self.called_until("our RR73", mode, &report, |p, _| {
            p.message_to_send(letter).is_some_and(|m| is_rr73(&m))
        });
        self.on_air_with(letter, "our RR73 on the air", is_rr73);
        let end = format!("{own} {OTHER} 73");
        let end = [signal::signal(&end, 1200.0).snr(-5.0)];
        self.called_until("the QSO ended", mode, &end, |p, _| {
            let is_over = p.message_to_send(letter).is_none() && p.other_callsign(letter).is_none();
            is_over && !p.on_air(letter)
        });
    }

    pub fn halt_qso(&self, letter: StationLetter) -> ActAnswer {
        self.station_act(letter, StationAct::HaltQso(HaltQSO))
    }

    /// OTHER calls CQ from the next period on, and the clock goes on until the station ranks it;
    /// the RankedMessage as an act names it.
    pub fn hears_cq(&self, letter: StationLetter) -> RankedMessageRef {
        let mode = self.operating_mode(letter).unwrap_or(OperatingMode::Ft8);
        let cq = format!("CQ {OTHER} {OTHER_GRID}");
        let signals = [signal::signal(&cq, 1200.0).snr(-5.0)];
        let mut found = None;
        self.called_until("OTHER's CQ ranked", mode, &signals, |p, _| {
            found = p.ranked(letter, &cq);
            found.is_some()
        });
        found.expect("the ranked CQ")
    }

    /// The last RankedMessage of the station whose content is `content`.
    pub fn ranked(&self, letter: StationLetter, content: &str) -> Option<RankedMessageRef> {
        let shown = self.seen();
        shown.iter().rev().find_map(|change| match &**change {
            UiChange::StationItem(at, sourced) if *at == letter => match &sourced.item {
                StationItem::RankedMessage(ranked) if ranked.decoded_message.content == content => {
                    Some(RankedMessageRef {
                        source: sourced.source.unwrap_or(0),
                        message_number: ranked.decoded_message.message_number,
                        dxpedition_addressee: ranked.dxpedition_addressee,
                    })
                }
                _ => None,
            },
            _ => None,
        })
    }

    /// The last message of this content the station has decoded and ranked.
    pub fn heard(&self, letter: StationLetter, content: &str) -> Option<DecodedMessage> {
        let shown = self.seen();
        shown.iter().rev().find_map(|change| match &**change {
            UiChange::StationItem(at, sourced) if *at == letter => match &sourced.item {
                StationItem::RankedMessage(ranked) => {
                    Some(ranked.decoded_message.clone()).filter(|m| m.content == content)
                }
                _ => None,
            },
            _ => None,
        })
    }

    /// What Band Activity of the station shows now, as a BrowserPage that opens is given it
    /// ('CL-003-08'): the contents of its messages. One that Rx Frequency shows too stays in what is
    /// given when Band Activity is empty.
    pub fn band_activity(&self, letter: StationLetter) -> Vec<String> {
        let (changes, _) = mpsc::channel();
        let given = self.uis.follow(changes);
        let ranked = given.iter().filter_map(|change| match &**change {
            UiChange::StationItem(at, sourced) if *at == letter => match &sourced.item {
                StationItem::RankedMessage(ranked) => Some(ranked.decoded_message.content.clone()),
                _ => None,
            },
            _ => None,
        });
        ranked.collect()
    }

    /// The last ranking of this message, with what is known of the station that sent it.
    pub fn ranking_of(&self, letter: StationLetter, content: &str) -> Option<RankedMessage> {
        let shown = self.seen();
        shown.iter().rev().find_map(|change| match &**change {
            UiChange::StationItem(at, sourced) if *at == letter => match &sourced.item {
                StationItem::RankedMessage(ranked) if ranked.decoded_message.content == content => {
                    Some((**ranked).clone())
                }
                _ => None,
            },
            _ => None,
        })
    }

    /// Whether the last list of a period that names this message gives it a rank.
    pub fn is_ranked(&self, letter: StationLetter, content: &str) -> bool {
        let shown = self.seen();
        let ranked = shown.iter().rev().find_map(|change| match &**change {
            UiChange::StationItem(at, sourced) if *at == letter => match &sourced.item {
                StationItem::RankedList(list) => {
                    let mut messages = list.ranked_messages.iter();
                    messages.find(|ranked| ranked.decoded_message.content == content)
                }
                _ => None,
            },
            _ => None,
        });
        ranked.is_some_and(|ranked| ranked.rank.is_some())
    }

    /// Whether the station has shown the list of the period that starts then.
    pub fn is_listed(&self, letter: StationLetter, period_start_ms: i64) -> bool {
        let shown = self.seen();
        shown.iter().any(|change| {
            matches!(&**change, UiChange::StationItem(at, sourced)
                if *at == letter && matches!(&sourced.item, StationItem::RankedList(list)
                    if list.period_decoded.period_start_ms == period_start_ms))
        })
    }

    /// The rows on top of the lists of the period that starts then, in the order in which the lists
    /// were given: each with the reference by which the page names it.
    pub fn top_rows(
        &self,
        letter: StationLetter,
        period_start_ms: i64,
    ) -> Vec<(RankedMessage, RankedMessageRef)> {
        let shown = self.seen();
        let tops = shown.iter().filter_map(|change| match &**change {
            UiChange::StationItem(at, sourced) if *at == letter => match &sourced.item {
                StationItem::RankedList(list)
                    if list.period_decoded.period_start_ms == period_start_ms =>
                {
                    let top = list.ranked_messages.first()?;
                    let named = RankedMessageRef {
                        source: *sourced.sources.first()?,
                        message_number: top.decoded_message.message_number,
                        dxpedition_addressee: top.dxpedition_addressee,
                    };
                    Some((top.clone(), named))
                }
                _ => None,
            },
            _ => None,
        });
        tops.collect()
    }

    /// The operator clicks once on a row of station A of this callsign.
    pub fn click(&self, callsign: &str) -> ActAnswer {
        let given = DXCallGiven {
            station_letter: "A".into(),
            callsign: callsign.into(),
        };
        self.station_act(StationLetter::A, StationAct::DxCallGiven(given))
    }

    /// Whether the station was given a QsoKept: a QSO of it was logged.
    pub fn logged(&self, letter: StationLetter) -> bool {
        let shown = self.seen();
        shown.iter().any(|change| {
            matches!(&**change, UiChange::StationItem(at, sourced)
                if *at == letter && matches!(sourced.item, StationItem::QsoKept(_)))
        })
    }

    /// The callsigns of the station's QSOs logged, one for each QsoKept, in order.
    pub fn logged_calls(&self, letter: StationLetter) -> Vec<String> {
        let shown = self.seen();
        let kept = shown.iter().filter_map(|change| match &**change {
            UiChange::StationItem(at, sourced) if *at == letter => match &sourced.item {
                StationItem::QsoKept(kept) => Some(kept.qso.call.clone()),
                _ => None,
            },
            _ => None,
        });
        kept.collect()
    }

    /// The callsigns the station's controls were told are in the log already, one for each
    /// QSOInLogAlready, in order.
    pub fn in_log_already(&self, letter: StationLetter) -> Vec<String> {
        let shown = self.seen();
        let told = shown.iter().filter_map(|change| match &**change {
            UiChange::StationItem(at, sourced) if *at == letter => match &sourced.item {
                StationItem::QsoInLogAlready(told) => Some(told.other_callsign.clone()),
                _ => None,
            },
            _ => None,
        });
        told.collect()
    }

    /// The station's Tune is switched on or off.
    pub fn tune(&self, letter: StationLetter, enabled: bool) -> ActAnswer {
        let set_tune = SetTune {
            enabled,
            tx_offset_hz: None,
        };
        self.station_act(letter, StationAct::SetTune(set_tune))
    }

    pub fn set_mode(&self, letter: StationLetter, operating_mode: OperatingMode) -> ActAnswer {
        let set = SetOperatingMode { operating_mode };
        self.station_act(letter, StationAct::SetOperatingMode(set))
    }

    pub fn choose_band(&self, letter: StationLetter, band: &str) -> ActAnswer {
        let choose = ChooseBand {
            band: Some(band.into()),
            dial_frequency_hz: None,
        };
        self.station_act(letter, StationAct::ChooseBand(choose))
    }

    pub fn set_attenuator(&self, letter: StationLetter, on: bool) -> ActAnswer {
        self.station_act(letter, StationAct::SetAttenuator(SetAttenuator { on }))
    }

    /// The contests the settings hold, once they are shown.
    pub fn contests(&self) -> Vec<Contest> {
        wait_for("the contests", || {
            match self.shack_value(ShackValueName::Contests) {
                Some(ShackValue::Contests(contests)) if !contests.is_empty() => Some(contests),
                _ => None,
            }
        })
    }

    /// The operating strategies the settings hold, once they are shown.
    pub fn strategies(&self) -> Vec<OperatingStrategy> {
        let shown = || match self.shack_value(ShackValueName::OperatingStrategies) {
            Some(ShackValue::OperatingStrategies(held)) if !held.is_empty() => Some(held),
            _ => None,
        };
        wait_for("the operating strategies", shown)
    }

    /// The operating strategy the station works by.
    pub fn selected_strategy(&self, letter: StationLetter) -> OperatingStrategy {
        *wait_for("the selected strategy", || {
            match self.station_value(letter, StationValueName::SelectedStrategy) {
                Some(StationValue::SelectedStrategy(strategy)) => Some(strategy),
                _ => None,
            }
        })
    }

    /// The operator selects this operating strategy for the station.
    #[track_caller]
    pub fn strategy_selected(&self, letter: StationLetter, name: &str) {
        let set = SetOperatingStrategy { name: name.into() };
        let answer = self.station_act(letter, StationAct::SetOperatingStrategy(set));
        assert!(taken(&answer), "the strategy {name}: {answer:?}");
        self.run_until("the strategy selected", |p| {
            p.selected_strategy(letter).name == name
        });
    }

    /// The operator changes the operating strategy the station works by, as the settings page does.
    #[track_caller]
    pub fn strategy_changed(
        &self,
        letter: StationLetter,
        change: impl FnOnce(&mut OperatingStrategy),
    ) {
        let mut strategy = self.selected_strategy(letter);
        change(&mut strategy);
        let expected_revision = match self.shack_value(ShackValueName::StrategiesRevision) {
            Some(ShackValue::StrategiesRevision(revision)) => Some(revision),
            _ => None,
        };
        let update = UpdateEntry {
            collection: SettingsCollection::OperatingStrategies,
            expected_revision,
            key: strategy.name.clone(),
            operating_strategy: Some(strategy.clone()),
            frequency: None,
            station_record: None,
            contest_keys: None,
        };
        let answer = self.shack_act(ShackAct::UpdateEntry(Box::new(update)));
        assert!(taken(&answer), "the strategy changed: {answer:?}");
        self.run_until("the strategy at the station", |p| {
            p.selected_strategy(letter) == strategy
        });
    }

    /// The operator brings a ContestFile that holds this contest alone, and selects it.
    #[track_caller]
    pub fn contest_selected(&self, letter: StationLetter, contest: Contest) {
        let contest_id = Some(contest.id.clone());
        let activity = contest.contest_special_activity;
        let contests = vec![contest];
        let answer = self.shack_act(ShackAct::ReplaceContestFile(ReplaceContestFile {
            contests,
        }));
        assert!(taken(&answer), "the ContestFile: {answer:?}");
        let select = StationAct::SelectContest(SelectContest { contest_id });
        let answer = self.station_act(letter, select);
        assert!(taken(&answer), "the contest selected: {answer:?}");
        self.run_until("the contest in force", |p| {
            p.activity_in_force(letter) == Some(activity)
        });
    }

    /// The patterns of the wanted list the UIs show.
    pub fn wanted_patterns(&self) -> Vec<String> {
        match self.shack_value(ShackValueName::WantedList) {
            Some(ShackValue::WantedList(entries)) => {
                entries.into_iter().map(|e| e.pattern).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The operator adds this entry to the wanted list.
    #[track_caller]
    pub fn wants(&self, pattern: &str) {
        let create = CreateEntry {
            collection: SettingsCollection::WantedList,
            expected_revision: self.wanted_list_revision(),
            operating_strategy: None,
            wanted: Some(WantedEntry {
                pattern: pattern.into(),
                added_utc_ms: self.clock.now(),
            }),
            frequency: None,
        };
        let answer = self.shack_act(ShackAct::CreateEntry(Box::new(create)));
        assert!(taken(&answer), "the entry added: {answer:?}");
        self.run_until("the entry on the wanted list", |p| {
            p.wanted_patterns().iter().any(|p| p == pattern)
        });
    }

    pub fn receive_ready(&self, letter: StationLetter) -> bool {
        self.station_value(letter, StationValueName::ReceiveReady)
            == Some(StationValue::ReceiveReady(true))
    }

    pub fn activity_in_force(&self, letter: StationLetter) -> Option<Activity> {
        match self.station_value(letter, StationValueName::ActivityInForce) {
            Some(StationValue::ActivityInForce(activity)) => Some(activity),
            _ => None,
        }
    }

    pub fn set_special_activity(
        &self,
        letter: StationLetter,
        special_activity: Activity,
        qso_exchange: Option<&str>,
    ) -> ActAnswer {
        let set = SetSpecialActivity {
            special_activity,
            qso_exchange: qso_exchange.map(str::to_owned),
        };
        self.station_act(letter, StationAct::SetSpecialActivity(set))
    }

    pub fn set_tx_offset(&self, letter: StationLetter, frequency_hz: f64) -> ActAnswer {
        let set = SetTxOffset { frequency_hz };
        self.station_act(letter, StationAct::SetTxOffset(set))
    }

    pub fn wanted_list_revision(&self) -> Option<i64> {
        match self.shack_value(ShackValueName::WantedListRevision) {
            Some(ShackValue::WantedListRevision(revision)) => Some(revision),
            _ => None,
        }
    }

    /// The operator closes the program, and it starts again on the same directory a minute later,
    /// its stations active again.
    pub fn restart(&mut self, start: &Start) -> TestProgram {
        self.close();
        self.started_again(start)
    }

    /// The start of `restart`, of a program that has ended.
    pub fn started_again(&self, start: &Start) -> TestProgram {
        let clock = TestClock::at(self.clock.now() + 60_000);
        let program = TestProgram::start_at(start, clock);
        program.wait_in_service();
        program.wait_stations_active();
        program
    }

    pub fn set_auto(&self, letter: StationLetter, on: bool) -> ActAnswer {
        self.station_act(letter, StationAct::SetAuto(SetAuto { on }))
    }

    pub fn emergency_halt(&self) -> ActAnswer {
        self.shack_act(ShackAct::EmergencyHaltRequest(EmergencyHaltRequest))
    }

    /// The operator confirms the closing.
    pub fn confirm_closing(&self) -> Receiver<ActAnswer> {
        self.act_later(UiAct::Shack(ShackAct::ShackCloseAnswer(ShackCloseAnswer)))
    }

    /// The clock goes on until the shack has ended; then waits for the program's threads. A shack
    /// that starts again instead of ending the program is a failure ('CL-005-09').
    #[track_caller]
    pub fn run_to_end(&mut self) -> ExitCode {
        let limit = self.clock.now() + 4 * PERIOD_MS;
        while self.life() != ShackLife::Ended {
            assert!(self.clock.now() < limit, "the shack did not end");
            self.run(STEP_MS);
        }
        self.ends_within(HANGS)
    }

    /// The program ends within this real time of a HangGuard, the clock standing still.
    #[track_caller]
    pub fn ends_within(&mut self, max: Duration) -> ExitCode {
        let ended = waited_for(self.program.take().expect("the program"));
        receive(&ended, max).unwrap_or_else(|| {
            // The run that goes on is ended, so that it holds nothing of the test's.
            self.end_what_runs(&ended);
            panic!("the program did not end with the shack")
        })
    }

    /// Waits until the shack's thread has worked off what there is, the clock as it is now.
    #[track_caller]
    pub fn shack_settles(&self) {
        let before = self.pace.rounds(ShackThread::Shack);
        // A round begins before its work: the third one says that a whole one is over.
        wait_until("two rounds of the shack", || {
            self.pace.rounds(ShackThread::Shack) >= before + 3
        });
    }

    /// The operator confirms the closing, and the clock goes on until the shack's life has ended;
    /// the shack may still close its AppWindows then ('CL-103-02').
    #[track_caller]
    pub fn closes_to_its_windows(&self) {
        let _answer = self.confirm_closing();
        self.life_ends();
    }

    /// Returns once the closing of the windows has begun, at the clock as it is now.
    #[track_caller]
    pub fn life_ends(&self) {
        let limit = self.clock.now() + 4 * PERIOD_MS;
        while self.life() != ShackLife::Ended {
            assert!(self.clock.now() < limit, "the shack did not end");
            self.run(STEP_MS);
        }
        self.closes_on(0);
    }

    /// Whether the PC's session may go on with its end, which is the shack's last act.
    pub fn pc_released(&self) -> bool {
        self.record.first(|h| *h == Happened::PcReleased).is_some()
    }

    /// The clock of a shack whose life has ended goes on by `ms`, and the shack's thread has looked
    /// at its windows since; whether it still closes them.
    #[track_caller]
    pub fn closes_on(&self, ms: i64) -> bool {
        self.clock.step(ms);
        let before = self.pace.rounds(ShackThread::Shack);
        wait_until("two rounds of the shack, or its end", || {
            self.pc_released() || self.pace.rounds(ShackThread::Shack) >= before + 3
        });
        !self.pc_released()
    }

    /// Whether the run whose UIs `uis` gives has ended.
    pub fn run_ended(&self) -> bool {
        !lock(&self.shown).take_in()
    }

    /// The clock goes on until the shack has ended and started again in the same program, which a
    /// change of the callsign makes it do ('CL-005-09'). `uis` and what the test reads as shown are
    /// then those of the new run; returns once it runs, or once its start is refused.
    #[track_caller]
    pub fn runs_again(&mut self) {
        self.run_until("the end of the run before", |p| p.run_ended());
        let mut guard = HangGuard::new(HANGS);
        loop {
            // Only a run that has not ended takes a follower, so one that is taken is the new run's.
            let uis = self.program().uis();
            let (shown, stop) = Shown::follow(uis.as_ref());
            let runs = lock(&shown).take_in();
            if runs || self.start_refusal().is_some() {
                (self.uis, self.shown, self._follow) = (uis, shown, Some(stop));
                return;
            }
            assert!(
                !guard.is_over(),
                "the shack did not start again after its end: {}",
                guard.times()
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Another callsign is kept, or none, as the operator gives it, and the shack starts again.
    #[track_caller]
    pub fn callsign_changed(&mut self, callsign: &str) {
        let answer = self.save(vec![SettingChange::Callsign(callsign.into())]);
        assert!(taken(&answer), "the callsign {callsign:?}: {answer:?}");
        self.runs_again();
    }

    /// The callsign the UIs show.
    pub fn callsign(&self) -> Option<String> {
        match self.shack_value(ShackValueName::Callsign) {
            Some(ShackValue::Callsign(callsign)) => Some(callsign),
            _ => None,
        }
    }

    /// The callsign the shack has now, by which the other stations answer it.
    #[track_caller]
    fn own_callsign(&self) -> String {
        self.callsign().expect("the shack's callsign")
    }

    /// Ends the program by the end of the PC's session, everything the test held let go, and steps
    /// the clock until `ended` has its end, for a minute on the clock at most.
    fn end_what_runs(&self, ended: &Receiver<ExitCode>) {
        self.pace.release_all();
        self.session.ends.store(true, Ordering::SeqCst);
        self.tqsl.ends.store(true, Ordering::SeqCst);
        self.storage_hold.store(false, Ordering::SeqCst);
        self.cat.call_returns();
        let is_over = Cell::new(false);
        let over = || {
            is_over.set(is_over.get() || ended.try_recv().is_ok());
            is_over.get()
        };
        for _ in 0..600 {
            if over() {
                return;
            }
            let step = || self.clock.step(STEP_MS);
            let followed = self.pace.try_follow(STEP_MS, step, over, HANGS);
            if followed.is_err() {
                return;
            }
        }
    }

    /// The operator closes the program, and it ends.
    pub fn close(&mut self) -> ExitCode {
        let _answer = self.confirm_closing();
        self.run_to_end()
    }
}

/// Waits for an answer, the clock of the program going on meanwhile. HANGS is a hang guard, no time
/// of the product.
#[track_caller]
pub fn wait_answer<T>(program: &TestProgram, answered: &Receiver<T>) -> T {
    let mut guard = HangGuard::new(HANGS);
    loop {
        match answered.recv_timeout(Duration::from_millis(5)) {
            Ok(answer) => return answer,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                assert!(!guard.is_over(), "no answer came: {}", guard.times());
                program.run(STEP_MS);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => panic!("the act was dropped"),
        }
    }
}

/// A BrowserPage of the program, open: its socket has given the whole opening.
#[track_caller]
pub fn page(program: &TestProgram) -> web::Socket {
    page_opened(program).0
}

/// The same, with every message of the opening.
#[track_caller]
pub fn page_opened(program: &TestProgram) -> (web::Socket, Vec<Json>) {
    let origin = program.program().origin().expect("the origin");
    let address = origin.trim_start_matches("http://").to_owned();
    let (path, subprotocol) = (socket_protocol::PATH, socket_protocol::SUBPROTOCOL);
    let socket = web::Socket::open(&address, &origin, path, subprotocol);
    let opening = socket.messages_to("values.whole");
    (socket, opening)
}

/// The refusal of the settings the answer is, if it is one.
pub fn settings_refused(answer: &ActAnswer) -> Option<SettingsRefused> {
    match answer {
        ActAnswer::Item(item) => match &**item {
            wsjt_rust_ui::AnswerItem::SettingsRefused(refused) => Some(refused.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the answer refuses a save with revisionConflict.
pub fn revision_conflict(answer: &ActAnswer) -> bool {
    settings_refused(answer).is_some_and(|r| r.reason == SettingsRefusal::RevisionConflict)
}

/// Whether these changes are a view change: one view value at least and no other
/// ('CL-005-07': stationUIShown, stationUIPlaces and the waterfall's Zero, Gain, Speed, height and
/// callsigns).
pub fn is_view_change(changes: &[SettingChange]) -> bool {
    use wsjt_rust_settings::DisplaySettingChange as D;
    !changes.is_empty()
        && changes.iter().all(|change| {
            matches!(
                change,
                SettingChange::StationUIShown(_)
                    | SettingChange::StationUIPlaces(_)
                    | SettingChange::DisplaySetting(
                        D::ZeroDb(_)
                            | D::GainDb(_)
                            | D::Speed(_)
                            | D::SignalHeightPx(_)
                            | D::WaterfallCallsigns(_)
                    )
            )
        })
}

/// Whether the answer takes the act: Given, or a SettingsTaken.
pub fn taken(answer: &ActAnswer) -> bool {
    match answer {
        ActAnswer::Given => true,
        ActAnswer::Item(item) => matches!(**item, wsjt_rust_ui::AnswerItem::SettingsTaken(_)),
        ActAnswer::NotFound => false,
    }
}

impl Drop for TestProgram {
    fn drop(&mut self) {
        // A test that failed leaves a program that runs: it is closed so that its threads end and
        // its folder can go. Each step lets the threads see the time go on. A thread the test held
        // when it failed goes on, else the program could not end.
        self.pace.release_all();
        if let Some(program) = self.program.take() {
            self.end_what_runs(&waited_for(program));
        }
    }
}

/// Waits for the program's end on a thread of its own: the receiver has its exit code then.
fn waited_for(program: ShackProgram) -> Receiver<ExitCode> {
    let (ended, end) = mpsc::channel();
    thread::spawn(move || {
        let _ = ended.send(program.wait());
    });
    end
}

// ---------------------------------------------------------------------------------------------
// The program on the simulators, in the PC's own time.

/// One exchange of the linked Hamlib as it ended.
pub type HamlibEnd = (HamlibExchange, Result<HamlibAnswer, ExchangeFailure>);

/// The serial port in the list of a program that reaches the IC-7300 simulator at an address:
/// wsjt-rust opens only a port of its list. No PC has it.
pub const MADE_UP_PORT: &str = "COM200";

/// The address, where the simulator's port given is an IP address with a port; none for the name of
/// a serial port.
pub fn simulator_address(port: &str) -> Option<SocketAddr> {
    port.parse().ok()
}

/// The one port in the list of serial ports of a program that is given this port or address.
fn listed_port(port: &str) -> &str {
    simulator_address(port).map_or(port, |_| MADE_UP_PORT)
}

/// The linked Hamlib, each exchange written down as it ends; it opens its one port alone, and where
/// it is given an address, that address in place of MADE_UP_PORT.
pub struct WrittenDown {
    /// The port or the address given.
    port: String,
    hamlib: Box<dyn HamlibSeam>,
    running: Option<HamlibExchange>,
    ends: Arc<Mutex<Vec<HamlibEnd>>>,
}

impl WrittenDown {
    pub fn new(port: &str, hamlib: Box<dyn HamlibSeam>, ends: Arc<Mutex<Vec<HamlibEnd>>>) -> Self {
        WrittenDown {
            port: port.into(),
            hamlib,
            running: None,
            ends,
        }
    }
}

impl HamlibSeam for WrittenDown {
    fn rigs(&self) -> Vec<RegisteredRig> {
        self.hamlib.rigs()
    }

    fn begin(&mut self, mut exchange: HamlibExchange, times: ExchangeTimes) {
        self.running = Some(exchange.clone());
        if let HamlibExchange::Open { serial_port, .. } = &mut exchange {
            let listed = listed_port(&self.port);
            assert_eq!(serial_port, listed, "no other port is opened");
            serial_port.clone_from(&self.port);
        }
        self.hamlib.begin(exchange, times);
    }

    fn ended(&mut self) -> Option<Result<HamlibAnswer, ExchangeFailure>> {
        let end = self.hamlib.ended()?;
        if let Some(exchange) = self.running.take() {
            lock(&self.ends).push((exchange, end.clone()));
        }
        Some(end)
    }

    fn ready(&self) -> bool {
        self.hamlib.ready()
    }
}

/// What the program on the simulators is started with, and what the test reads of it.
pub struct OnThePc {
    pub seams: ProgramSeams,
    pub hamlib_ends: Arc<Mutex<Vec<HamlibEnd>>>,
    /// Set, the PC's session ends: the shack ends without the operator's closing.
    pub pc_session_ends: Arc<AtomicBool>,
}

/// The variable by which `project-settings/tools/ic7300_simulator.py` alone gives the serial port or
/// the address of the IC-7300 simulator, and the one that names the real IC-7300's port to other
/// tests.
pub const SIMULATOR_PORT_VARIABLE: &str = "WSJT_RUST_TEST_SIMULATOR_PORT";
pub const RADIO_PORT_VARIABLE: &str = "WSJT_RUST_TEST_RADIO_PORT";

/// The one serial port or address of a test that calls CQ or installs the program, from the values
/// of SIMULATOR_PORT_VARIABLE and RADIO_PORT_VARIABLE; else why it stops. Only the simulator's port
/// counts: these tests complete a QSO without a limit on the RF power, so none may run while the
/// real radio's port is named. An empty value counts as not set.
pub fn simulator_port(simulator: Option<&str>, radio: Option<&str>) -> Result<String, String> {
    let set = |value: &&str| !value.is_empty();
    let why = match (simulator.filter(set), radio.filter(set)) {
        (Some(port), None) => return Ok(port.to_owned()),
        (_, Some(_)) => "the real IC-7300's port is named, and this test never runs on that radio",
        (None, None) => "no port of the IC-7300 simulator is given",
    };
    Err(format!(
        "inconclusive: {why}: run it inside project-settings/tools/ic7300_simulator.py, which sets \
         {SIMULATOR_PORT_VARIABLE}, with {RADIO_PORT_VARIABLE} unset"
    ))
}

/// `simulator_port` of the environment; the test stops here where there is none. Called before
/// anything is joined, opened or started.
#[track_caller]
pub fn simulator_port_given() -> String {
    let read = |name| std::env::var(name).ok();
    let (simulator, radio) = (read(SIMULATOR_PORT_VARIABLE), read(RADIO_PORT_VARIABLE));
    simulator_port(simulator.as_deref(), radio.as_deref()).unwrap_or_else(|why| panic!("{why}"))
}

/// The seams of `on_the_pc_at` at the simulator's port or address, with the band simulator's
/// `sound` in place of the PC's audio: its two AudioEndpoints are INPUT and OUTPUT, and no sound
/// device is opened.
pub fn on_the_pc(
    sound: &BandSound,
    port: &str,
    data_directory: PathBuf,
    lock_file: PathBuf,
    hamlib: impl Fn() -> Box<dyn HamlibSeam> + Send + Sync + 'static,
) -> OnThePc {
    let mut on = on_the_pc_at(port, data_directory, lock_file, hamlib);
    let (input, output) = (sound.clone(), sound.clone());
    on.seams.pc_audio = Arc::new(|answers| {
        let usb = TestUsb::default();
        Box::new(PcAudio { answers, usb })
    });
    on.seams.audio_input = Arc::new(move || Box::new(input.clone()));
    on.seams.audio_output = Arc::new(move || Box::new(output.clone()));
    on
}

/// The seams of the program on the PC: the PC's own clocks and audio, the linked Hamlib made by
/// `hamlib` and written down, and the list of serial ports that holds `port` alone, the one port
/// Hamlib may open, or MADE_UP_PORT where `port` is an address. Nothing else reaches the network,
/// and the settings are the product's files in the dataDirectory, which the test fills before.
pub fn on_the_pc_at(
    port: &str,
    data_directory: PathBuf,
    lock_file: PathBuf,
    hamlib: impl Fn() -> Box<dyn HamlibSeam> + Send + Sync + 'static,
) -> OnThePc {
    let record = Record::default();
    let hamlib_ends: Arc<Mutex<Vec<HamlibEnd>>> = Arc::default();
    let session = TestSession {
        ends: Arc::default(),
        record: record.clone(),
    };
    let tqsl = TestTqsl::new(record.clone());
    let pc_session_ends = Arc::clone(&session.ends);
    let (r1, r2, r3) = (record.clone(), record.clone(), record);
    let ends = Arc::clone(&hamlib_ends);
    let storage_directory = data_directory.clone();
    let (port, hamlib_port) = (listed_port(port).to_owned(), port.to_owned());
    let seams = ProgramSeams {
        data_directory,
        tls_cert: None,
        tls_key: None,
        standard_output: Box::new(io::sink()),
        standard_error: Box::new(io::sink()),
        pc_time: Arc::new(|| Box::new(wsjt_rust_shacktime::OperatingSystemPcTime)),
        passed_time: Arc::new(wsjt_rust_shack::OperatingSystemPassedTime::new()),
        thread_pace: Arc::new(OperatingSystemThreadPace),
        decoder_pace: Arc::new(OperatingSystemDecoderPace),
        other_shack: Arc::new(move || Box::new(OperatingSystemOtherShack::at(lock_file.clone()))),
        pc_session: Arc::new(move || Box::new(session.clone())),
        start_error: Arc::new(move || Box::new(TestStartError(r1.clone()))),
        app_window: Arc::new(move || TestDesktop::default().seam(r2.clone())),
        settings_timer: Arc::new(|elapsed| Box::new(OperatingSystemTimer::new(elapsed))),
        settings_storage: Arc::new(move |ends| {
            Box::new(FileStorage::new(storage_directory.clone(), ends))
        }),
        pc_audio: Arc::new(|answers| {
            Box::new(wsjt_rust_settings::OperatingSystemPcAudio::new(answers))
        }),
        most_wanted_list: Arc::new(|answers| Box::new(TestDownload(answers))),
        country_file: Arc::new(|answers| Box::new(TestDownload(answers))),
        hamlib: Arc::new(move || {
            Box::new(WrittenDown::new(&hamlib_port, hamlib(), Arc::clone(&ends)))
        }),
        serial_ports: Arc::new(move || {
            let usb = TestUsb::with_radio_on(&port);
            Box::new(PcPorts::new(usb, r3.clone()))
        }),
        // No FlexRadio on the network: a search finds none at once.
        flex_session: Arc::new(|| {
            let none = FlexStandIn::new(0, TestClock::at(T0), Band::default(), Record::default());
            Box::new(none)
        }),
        audio_input: Arc::new(|| Box::new(wsjt_rust_radiocontroller::WindowsAudio)),
        audio_output: Arc::new(|| Box::new(wsjt_rust_radiocontroller::WindowsAudio)),
        psk_spots: Arc::new(spots_without_a_name),
        name_resolution: Arc::new(TestNames::default()),
        fox_verification: Arc::new(|| Box::new(NoFoxVerifier)),
        udp: Arc::new(|| Box::new(TestUdp::default())),
        tqsl: Arc::new(move || Box::new(tqsl.clone())),
    };
    OnThePc {
        seams,
        hamlib_ends,
        pc_session_ends,
    }
}

/// `TestProgram::save` in the PC's own time: the changes saved against the revision shown,
/// read anew and given again after a revisionConflict. The radio controller saves its Radio choice
/// ('CL-044-15') on its own, which raises the revision, so the one read right after the start may
/// be gone by the save.
#[track_caller]
pub fn save_anew_on_the_pc(
    revision: impl Fn() -> Option<i64>,
    save: impl Fn(SaveShack) -> ActAnswer,
    changes: Vec<SettingChange>,
) -> ActAnswer {
    let mut conflicts = 0;
    loop {
        let read = revision();
        let answer = save(SaveShack {
            expected_revision: read,
            changes: changes.clone(),
        });
        if !revision_conflict(&answer) {
            return answer;
        }
        conflicts += 1;
        assert!(conflicts < 5, "the revision keeps changing: {answer:?}");
        wait_until("the revision anew", || revision() != read);
    }
}

/// The change of the settings that gives each of these callsigns its station location of TQSL, and
/// no other callsign one.
pub fn station_locations(of: &[(&str, &str)]) -> SettingChange {
    let locations = of.iter().map(|(callsign, name)| LoTWStationLocation {
        callsign: (*callsign).into(),
        name: (*name).into(),
    });
    SettingChange::LotwStationLocations(locations.collect())
}

/// The path of the file of our callsign's shack log in the directory.
pub fn log_file(directory: &Path) -> PathBuf {
    log_file_of(directory, CALLSIGN)
}

/// The path of the file of this callsign's shack log in the directory.
pub fn log_file_of(directory: &Path, callsign: &str) -> PathBuf {
    LogFolder::new(directory.to_owned()).path(&ShackLogFile::OfCallsign(callsign.into()))
}
