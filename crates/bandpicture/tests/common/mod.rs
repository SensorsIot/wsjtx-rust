//! TestFakes and fixtures of the tests of the VerificationCases of
//! WsjtRustBandPicture::BandPicture.
//!
//! Each TestFake fills one CodeSeam of the ModuleAPI and is built from the SysmlModel's promises
//! of that neighbour:
//! - Receive (CL-007-01, CL-007-05, CL-006-02): a NewSource before the first decoded message of a
//!   source, numbers from 0 without a gap, decoder runs only at their places in a period and each
//!   once, decoded messages only of a decoder run in work, before its time limit and its stall
//!   time, `decoding` true from the making of a run to its end, also after a withdrawal, and a
//!   PeriodDecoded at the end of the last decoder run of a period (common/receive.rs). A test makes
//!   only the decoder runs it needs; the band picture is not told of the others, those at the
//!   places the test passes, neither by `decoding` nor by a PeriodDecoded.
//! - OwnStation (CL-005-09): it starts inactive; while it is not active its slice has no dial
//!   frequency and receive is not ready; its band, OperatingMode and letter stay.
//! - The settings: the callsign, the grid locator, the shack's id and the broker only in the forms
//!   the rules of their values allow.
//! - The pskSpots connection (CL-039-27): spots only while the feed is connected.
//!
//! A TestFake that is asked to break such a promise panics: the test is wrong then.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod broker;
pub mod ipfix;
pub mod receive;

use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use receive::{schedule, DecoderRun};
use wsjt_rust_bandpicture::*;

/// A noon in ms of UTC: a period start of FT8 and of FT4, months away from every moment of
/// ECLIPSE_MOMENTS.
pub const T0: i64 = 1_797_249_600_000;
/// The monotonic time at T0: an origin of its own.
pub const MONO0: i64 = 7_000_000;
/// The dial frequency of the bench on 20m.
pub const DIAL: f64 = 14_074_000.0;
/// Another dial frequency on 20m.
pub const DIAL_2: f64 = 14_090_000.0;
/// A third one.
pub const DIAL_3: f64 = 14_095_000.0;
pub const SHACK: &str = "HB9BLA";
pub const OTHER: &str = "K1ABC";
pub const SHACK_ID: &str = "0a1b2c3";
pub const PROGRAM_VERSION: &str = "0.0.1-test";
pub const OBSERVATION_DOMAIN: u32 = 0xDEAD_BEEF;
/// The longest a test waits for the network or a thread: a protection against hanging.
pub const HANGS: Duration = Duration::from_secs(20);
/// The real time in which something that must not happen is given the chance to happen.
const QUIET: Duration = Duration::from_millis(40);

// ---------------------------------------------------------------------------------------------
// The TestFakes' states.

#[derive(Debug, Clone)]
pub struct SettingsState {
    pub callsign: String,
    pub grid_locator: String,
    pub radio_model: Option<String>,
    pub psk_spots_read: bool,
    pub psk_spots_used: bool,
    pub shack_id: String,
    pub psk_spots_broker: Option<String>,
    pub reception_reports_sent: bool,
}

impl Default for SettingsState {
    fn default() -> Self {
        SettingsState {
            callsign: SHACK.into(),
            grid_locator: "JN37VL".into(),
            radio_model: Some("IC-7300".into()),
            psk_spots_read: true,
            psk_spots_used: true,
            shack_id: SHACK_ID.into(),
            psk_spots_broker: None,
            reception_reports_sent: false,
        }
    }
}

/// Empty, or 3 to 12 characters of A to Z, 0 to 9 and "/" with a letter and a digit.
pub fn is_shacks_callsign(text: &str) -> bool {
    let has = |is: fn(u8) -> bool| text.bytes().any(is);
    let allowed = |b: u8| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'/';
    text.is_empty()
        || ((3..=12).contains(&text.len())
            && text.bytes().all(allowed)
            && has(|b| b.is_ascii_uppercase())
            && has(|b| b.is_ascii_digit()))
}

/// Empty, or a Maidenhead locator of 4, 6 or 8 characters in capitals.
pub fn is_shacks_grid_locator(text: &str) -> bool {
    let pairs: [fn(&u8) -> bool; 4] = [
        |b| (b'A'..=b'R').contains(b),
        |b| b.is_ascii_digit(),
        |b| (b'A'..=b'X').contains(b),
        |b| b.is_ascii_digit(),
    ];
    text.is_empty()
        || (matches!(text.len(), 4 | 6 | 8)
            && text.bytes().enumerate().all(|(n, b)| pairs[n / 2](&b)))
}

/// Seven lower-case hexadecimal digits.
pub fn is_shack_id(text: &str) -> bool {
    text.len() == 7 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A host name, an IPv4 address or an IPv6 address in brackets, with or without a port.
pub fn is_broker(text: &str) -> bool {
    let is_port = |port: &str| port.parse::<u16>().is_ok_and(|port| port > 0);
    if let Some(rest) = text.strip_prefix('[') {
        let Some((address, after)) = rest.split_once(']') else {
            return false;
        };
        return address.parse::<std::net::Ipv6Addr>().is_ok()
            && (after.is_empty() || after.strip_prefix(':').is_some_and(is_port));
    }
    let (host, port) = match text.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (text, None),
    };
    (1..=253).contains(&host.len())
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && port.is_none_or(is_port)
}

struct FakeSettings(Rc<RefCell<SettingsState>>);

impl FakeSettings {
    /// The settings as they stand, each value in a form the settings take.
    fn read(&self) -> Ref<'_, SettingsState> {
        let s = self.0.borrow();
        assert!(is_shacks_callsign(&s.callsign), "{:?}", s.callsign);
        assert!(
            is_shacks_grid_locator(&s.grid_locator),
            "{:?}",
            s.grid_locator
        );
        assert!(is_shack_id(&s.shack_id), "{:?}", s.shack_id);
        let broker = &s.psk_spots_broker;
        assert!(broker.as_deref().is_none_or(is_broker), "{broker:?}");
        s
    }
}

impl SettingsSeam for FakeSettings {
    fn callsign(&self) -> String {
        self.read().callsign.clone()
    }
    fn grid_locator(&self) -> String {
        self.read().grid_locator.clone()
    }
    fn radio_model(&self) -> Option<String> {
        self.read().radio_model.clone()
    }
    fn psk_spots_read(&self) -> bool {
        self.read().psk_spots_read
    }
    fn psk_spots_used(&self) -> bool {
        self.read().psk_spots_used
    }
    fn shack_id(&self) -> String {
        self.read().shack_id.clone()
    }
    fn psk_spots_broker(&self) -> Option<String> {
        self.read().psk_spots_broker.clone()
    }
    fn reception_reports_sent(&self) -> bool {
        self.read().reception_reports_sent
    }
}

#[derive(Debug, Clone)]
pub struct StationState {
    pub slice_live: bool,
    pub band: Option<String>,
    pub operating_mode: OperatingMode,
    pub station_letter: String,
    pub other_callsign: Option<String>,
    pub dial_frequency_hz: Option<f64>,
    pub decoding: bool,
    pub other_grid: Option<String>,
    pub report_sent: Option<QSOExchange>,
    pub auto_on: bool,
    pub on_air: bool,
    pub rx_offset_hz: f64,
    pub tx_offset_hz: f64,
    pub activity_in_force: Activity,
    pub message_to_send: Option<String>,
}

impl Default for StationState {
    /// A station as it starts with the shack: not active, with what its StationRecord keeps.
    fn default() -> Self {
        StationState {
            slice_live: false,
            band: Some("20m".into()),
            operating_mode: OperatingMode::Ft8,
            station_letter: "A".into(),
            other_callsign: Some(OTHER.into()),
            dial_frequency_hz: None,
            decoding: false,
            other_grid: None,
            report_sent: None,
            auto_on: false,
            on_air: false,
            rx_offset_hz: 1500.0,
            tx_offset_hz: 1700.0,
            activity_in_force: Activity::None,
            message_to_send: None,
        }
    }
}

struct FakeStation(Rc<RefCell<StationState>>);

impl StationSeam for FakeStation {
    fn slice_live(&self) -> bool {
        self.0.borrow().slice_live
    }
    fn band(&self) -> Option<String> {
        self.0.borrow().band.clone()
    }
    fn operating_mode(&self) -> OperatingMode {
        self.0.borrow().operating_mode
    }
    fn station_letter(&self) -> String {
        self.0.borrow().station_letter.clone()
    }
    fn other_callsign(&self) -> Option<String> {
        self.0.borrow().other_callsign.clone()
    }
    fn dial_frequency_hz(&self) -> Option<f64> {
        self.0.borrow().dial_frequency_hz
    }
    fn other_grid(&self) -> Option<String> {
        self.0.borrow().other_grid.clone()
    }
    fn report_sent(&self) -> Option<QSOExchange> {
        self.0.borrow().report_sent.clone()
    }
    fn auto_on(&self) -> bool {
        self.0.borrow().auto_on
    }
    fn on_air(&self) -> bool {
        self.0.borrow().on_air
    }
    fn decoding(&self) -> bool {
        self.0.borrow().decoding
    }
    fn rx_offset_hz(&self) -> f64 {
        self.0.borrow().rx_offset_hz
    }
    fn tx_offset_hz(&self) -> f64 {
        self.0.borrow().tx_offset_hz
    }
    fn activity_in_force(&self) -> Activity {
        self.0.borrow().activity_in_force
    }
    fn message_to_send(&self) -> Option<String> {
        self.0.borrow().message_to_send.clone()
    }
}

struct FakeReceive(Rc<Cell<bool>>);

impl ReceiveSeam for FakeReceive {
    fn receive_ready(&self) -> bool {
        self.0.get()
    }
}

/// The TwinPart of the two clocks: a test sets each on its own.
struct FakeShackTime(Rc<Cell<ShackTimeReading>>);

impl ShackTimeSeam for FakeShackTime {
    fn read(&self) -> ShackTimeReading {
        self.0.get()
    }
}

/// What the band picture gave its readers, in the order given.
#[derive(Debug, Clone, PartialEq)]
pub enum Given {
    Qso(DecodedMessage),
    QsoPeriodDecoded(PeriodDecoded),
    Ranking(DecodedMessage),
    RankingPeriodDecoded(PeriodDecoded),
    RankingNewSource,
    RxFrequency(DecodedMessage),
    RxFrequencyNewSource,
    ShackLogDecode(StationDecode),
    ShackLogCleared(DecodesCleared),
}

#[derive(Clone)]
struct Reader(Rc<RefCell<Vec<Given>>>);

impl Reader {
    fn push(&self, given: Given) {
        self.0.borrow_mut().push(given);
    }
}

impl QsoSeam for Reader {
    fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        self.push(Given::Qso(decoded_message));
    }
    fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        self.push(Given::QsoPeriodDecoded(period_decoded));
    }
}

impl RankingSeam for Reader {
    fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        self.push(Given::Ranking(decoded_message));
    }
    fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        self.push(Given::RankingPeriodDecoded(period_decoded));
    }
    fn new_source(&mut self, _: NewSource) {
        self.push(Given::RankingNewSource);
    }
}

impl RxFrequencySeam for Reader {
    fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        self.push(Given::RxFrequency(decoded_message));
    }
    fn new_source(&mut self, _: NewSource) {
        self.push(Given::RxFrequencyNewSource);
    }
}

impl ShackLogSeam for Reader {
    fn station_decode(&mut self, station_decode: StationDecode) {
        self.push(Given::ShackLogDecode(station_decode));
    }
    fn decodes_cleared(&mut self, decodes_cleared: DecodesCleared) {
        self.push(Given::ShackLogCleared(decodes_cleared));
    }
}

/// The TestFake of the pskSpots connection: off while the feed is not wanted, else connected,
/// or error once `ended`.
#[derive(Debug, Default)]
pub struct FeedState {
    /// The spots the broker sends; they come with the next run while the feed is connected.
    pub sent: Vec<PSKSpot>,
    /// The session has ended by itself and none follows.
    pub ended: bool,
    pub condition: Option<FeedCondition>,
    /// The inputs of the last run.
    pub inputs: Option<FeedInputs>,
}

struct FakeFeed(Rc<RefCell<FeedState>>);

impl PskSpotsSeam for FakeFeed {
    fn run(&mut self, inputs: &FeedInputs, _: MonotonicMs) -> Vec<PSKSpot> {
        let mut state = self.0.borrow_mut();
        state.inputs = Some(inputs.clone());
        let condition = if !(inputs.slice_live && inputs.psk_spots_read) {
            FeedCondition::Off
        } else if state.ended {
            FeedCondition::Error
        } else {
            FeedCondition::Connected
        };
        state.condition = Some(condition);
        let sent = std::mem::take(&mut state.sent);
        assert!(
            sent.is_empty() || condition == FeedCondition::Connected,
            "the test sends a spot over a feed that is not connected"
        );
        sent
    }
    fn feed_condition(&self) -> FeedCondition {
        self.0.borrow().condition.unwrap_or(FeedCondition::Off)
    }
}

struct FakeRandom(Rc<Cell<u32>>);

impl RandomSeam for FakeRandom {
    /// OBSERVATION_DOMAIN first, then another number at each draw.
    fn random_u32(&mut self) -> u32 {
        let draw = self.0.get();
        self.0.set(draw + 1);
        OBSERVATION_DOMAIN.wrapping_add(draw)
    }
}

/// How the fake of the PC's name resolution answers for a host.
#[derive(Debug, Clone)]
pub enum Resolved {
    To(Vec<SocketAddr>),
    Nothing,
    Failure,
}

/// The PC's resolution of names. It knows only the hosts a test names, so that no test reaches
/// a live service; every other name does not resolve.
#[derive(Default)]
pub struct Names {
    asked: Mutex<Vec<(String, u16)>>,
    answers: Mutex<HashMap<String, Resolved>>,
    held: Mutex<bool>,
    released: Condvar,
}

impl Names {
    pub fn set(&self, host: &str, answer: Resolved) {
        self.answers.lock().unwrap().insert(host.into(), answer);
    }
    /// The hosts and ports asked for, in order.
    pub fn asked(&self) -> Vec<(String, u16)> {
        self.asked.lock().unwrap().clone()
    }
    /// How often this host was asked for.
    pub fn count(&self, host: &str) -> usize {
        self.asked().iter().filter(|(h, _)| h == host).count()
    }
    /// Every resolution from now on waits until `release`.
    pub fn hold(&self) {
        *self.held.lock().unwrap() = true;
    }
    pub fn release(&self) {
        *self.held.lock().unwrap() = false;
        self.released.notify_all();
    }
}

impl NameResolutionSeam for Names {
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        self.asked.lock().unwrap().push((host.into(), port));
        let held = self.held.lock().unwrap();
        let (held, _) = self
            .released
            .wait_timeout_while(held, HANGS * 2, |held| *held)
            .unwrap();
        drop(held);
        let answer = self.answers.lock().unwrap().get(host).cloned();
        match answer {
            Some(Resolved::To(addresses)) => Ok(addresses),
            Some(Resolved::Nothing) => Ok(Vec::new()),
            Some(Resolved::Failure) | None => {
                Err(io::Error::new(io::ErrorKind::NotFound, "no such host"))
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The bench: a band picture with its TestFakes.

/// The shack and the station at the shack's start.
pub struct Setup {
    pub settings: SettingsState,
    pub station: StationState,
    /// The shack time at the shack's start.
    pub start_ms: i64,
    /// The dial frequency of the slice when it goes live.
    pub dial: Option<f64>,
    /// The station becomes active at the shack's start.
    pub active: bool,
    pub program_version: String,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            settings: SettingsState::default(),
            station: StationState::default(),
            start_ms: T0,
            dial: Some(DIAL),
            active: true,
            program_version: PROGRAM_VERSION.into(),
        }
    }
}

/// The decoder run in work at the TestFake of Receive.
struct RunInWork {
    period_start_ms: i64,
    run: DecoderRun,
    /// The monotonic time at which it was made or decoded its last message.
    progress_ms: i64,
    /// The run belongs to the source that is current; a withdrawn one gives no message.
    of_source: bool,
}

/// The last period in which receive made a decoder run, for the test or at a place passed.
struct PeriodInWork {
    period_start_ms: i64,
    /// Which source it belongs to.
    source: u32,
    last_run: DecoderRun,
    first_number: u32,
}

pub struct Bench {
    pub bp: BandPicture,
    pub settings: Rc<RefCell<SettingsState>>,
    pub station: Rc<RefCell<StationState>>,
    pub given: Rc<RefCell<Vec<Given>>>,
    pub feed: Rc<RefCell<FeedState>>,
    pub names: Arc<Names>,
    /// How many numbers the band picture drew from the PC's random source.
    pub draws: Rc<Cell<u32>>,
    clock: Rc<Cell<ShackTimeReading>>,
    ready: Rc<Cell<bool>>,
    has_source: bool,
    /// How many sources receive has begun.
    sources: u32,
    next_number: u32,
    run_in_work: Option<RunInWork>,
    period: Option<PeriodInWork>,
    /// A decoder run has gone to its end since the shack's start or the decoder's last restart.
    one_ended: bool,
    /// Since when, in ms since the shack's start, receive has had a source and no decoder run of
    /// the test's in work.
    waiting_since: i64,
    /// The dial frequency the slice has when it is live.
    slice_dial: Option<f64>,
}

impl Default for Bench {
    fn default() -> Self {
        Self::new(Setup::default())
    }
}

impl Bench {
    pub fn new(setup: Setup) -> Self {
        Self::filled(setup, |_, _| ())
    }

    /// The shack's start with CodeSeams `fill` fills otherwise, such as with the product's own
    /// filler.
    pub fn filled(setup: Setup, fill: impl FnOnce(&mut BandPictureSeams, &Arc<Names>)) -> Self {
        let settings = Rc::new(RefCell::new(setup.settings));
        let station = Rc::new(RefCell::new(setup.station));
        let given = Rc::new(RefCell::new(Vec::new()));
        let feed = Rc::new(RefCell::new(FeedState::default()));
        let names = Arc::new(Names::default());
        let draws = Rc::new(Cell::new(0));
        let ready = Rc::new(Cell::new(false));
        let clock = Rc::new(Cell::new(ShackTimeReading {
            current_time: CurrentTimeMs(setup.start_ms),
            monotonic: MonotonicMs(MONO0),
        }));
        let reader = Reader(given.clone());
        let mut seams = BandPictureSeams {
            receive: Box::new(FakeReceive(ready.clone())),
            settings: Box::new(FakeSettings(settings.clone())),
            station: Box::new(FakeStation(station.clone())),
            shack_time: Box::new(FakeShackTime(clock.clone())),
            qso: Box::new(reader.clone()),
            ranking: Box::new(reader.clone()),
            rx_frequency: Box::new(reader.clone()),
            shack_log: Box::new(reader),
            psk_spots: Box::new(FakeFeed(feed.clone())),
            name_resolution: names.clone(),
            random: Box::new(FakeRandom(draws.clone())),
            program_version: setup.program_version,
        };
        fill(&mut seams, &names);
        let mut bench = Bench {
            bp: BandPicture::new(seams),
            settings,
            station,
            given,
            feed,
            names,
            draws,
            clock,
            ready,
            has_source: false,
            sources: 0,
            next_number: 0,
            run_in_work: None,
            period: None,
            one_ended: false,
            waiting_since: 0,
            slice_dial: setup.dial,
        };
        bench.run();
        if setup.active {
            bench.activate();
        }
        bench
    }

    // --- The clocks.

    pub fn run(&mut self) {
        self.bp.run();
    }

    pub fn shack_time(&self) -> i64 {
        self.clock.get().current_time.0
    }

    /// The monotonic ms since the shack's start.
    pub fn since_start(&self) -> i64 {
        self.clock.get().monotonic.0 - MONO0
    }

    /// The PC sleeps: both clocks go on by `ms`, and the band picture runs once, after it.
    pub fn sleep(&mut self, ms: i64) {
        self.step(ms);
    }

    fn step(&mut self, ms: i64) {
        let now = self.clock.get();
        self.clock.set(ShackTimeReading {
            current_time: CurrentTimeMs(now.current_time.0 + ms),
            monotonic: MonotonicMs(now.monotonic.0 + ms),
        });
        self.run();
    }

    /// Both clocks go on by `ms`, with a run at most RUN_INTERVAL_MS apart and one at the end.
    pub fn advance(&mut self, ms: i64) {
        self.advance_with(ms, || ());
    }

    /// As `advance`, at a pace at which a peer on the network keeps up.
    pub fn advance_live(&mut self, ms: i64) {
        self.advance_with(ms, || thread::sleep(Duration::from_millis(1)));
    }

    fn advance_with(&mut self, ms: i64, pause: impl Fn()) {
        let interval = BandPicture::RUN_INTERVAL_MS as i64;
        let mut left = ms;
        while left > 0 {
            let step = left.min(interval);
            self.step(step);
            left -= step;
            pause();
        }
    }

    /// Goes on to this monotonic time since the shack's start.
    pub fn at(&mut self, since_start_ms: i64) {
        let ms = since_start_ms - self.since_start();
        assert!(ms >= 0, "{since_start_ms} ms has passed");
        self.advance(ms);
    }

    /// The shack time alone leaps, as after a clock correction.
    pub fn leap_shack_time(&mut self, ms: i64) {
        let now = self.clock.get();
        self.clock.set(ShackTimeReading {
            current_time: CurrentTimeMs(now.current_time.0 + ms),
            monotonic: now.monotonic,
        });
        self.run();
    }

    /// Runs, the clocks standing still, until `done`.
    #[track_caller]
    pub fn until(&mut self, what: &str, mut done: impl FnMut(&Bench) -> bool) {
        let begun = Instant::now();
        loop {
            self.run();
            if done(self) {
                return;
            }
            assert!(begun.elapsed() < HANGS, "never came: {what}");
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// Runs, the clocks standing still, long enough for what must not happen to be seen.
    pub fn quiet(&mut self) {
        let begun = Instant::now();
        while begun.elapsed() < QUIET {
            self.run();
            thread::sleep(Duration::from_millis(1));
        }
    }

    // --- The settings and the station.

    pub fn set(&mut self, changed: SettingsAttribute, f: impl FnOnce(&mut SettingsState)) {
        f(&mut self.settings.borrow_mut());
        self.bp.settings_changed(changed);
    }

    pub fn callsign(&mut self, callsign: &str) {
        self.set(SettingsAttribute::Callsign, |s| {
            s.callsign = callsign.into()
        });
    }

    pub fn spots_read(&mut self, on: bool) {
        self.set(SettingsAttribute::PskSpotsRead, |s| s.psk_spots_read = on);
    }

    pub fn spots_used(&mut self, on: bool) {
        self.set(SettingsAttribute::PskSpotsUsed, |s| s.psk_spots_used = on);
    }

    pub fn reports_sent(&mut self, on: bool) {
        self.set(SettingsAttribute::ReceptionReportsSent, |s| {
            s.reception_reports_sent = on
        });
    }

    fn tell(&mut self, changed: StationAttribute, f: impl FnOnce(&mut StationState)) {
        f(&mut self.station.borrow_mut());
        self.bp.station_changed(changed);
    }

    pub fn band(&mut self, band: Option<&str>) {
        self.tell(StationAttribute::Band, |s| s.band = band.map(String::from));
    }

    pub fn other_station(&mut self, callsign: Option<&str>) {
        self.tell(StationAttribute::OtherCallsign, |s| {
            s.other_callsign = callsign.map(String::from)
        });
    }

    pub fn dial(&mut self, hz: Option<f64>) {
        assert!(
            self.station.borrow().slice_live,
            "only a live slice has a dial"
        );
        self.slice_dial = hz;
        self.tell(StationAttribute::DialFrequency, |s| {
            s.dial_frequency_hz = hz
        });
    }

    /// The slice goes live: the station is active, its dial frequency is there, receive becomes
    /// ready and begins a new source.
    pub fn activate(&mut self) {
        assert!(!self.station.borrow().slice_live);
        self.tell(StationAttribute::SliceLive, |s| s.slice_live = true);
        if let Some(hz) = self.slice_dial {
            self.dial(Some(hz));
        }
        self.receive_starts();
    }

    /// The slice is gone: receive halts, the dial frequency goes; the band stays.
    pub fn deactivate(&mut self) {
        self.receive_halts();
        let dial = self.slice_dial;
        if dial.is_some() {
            self.dial(None);
        }
        self.slice_dial = dial;
        self.tell(StationAttribute::SliceLive, |s| s.slice_live = false);
    }

    /// The station has this OperatingMode from now on; receive begins a new source when it is
    /// another one.
    pub fn operating_mode(&mut self, mode: OperatingMode) {
        if mode == self.mode() {
            return;
        }
        self.places_passed();
        self.station.borrow_mut().operating_mode = mode;
        if self.ready.get() {
            self.new_source();
        }
    }

    // --- Receive.

    /// A test makes only the decoder runs it needs. Receive made also those at the places passed
    /// since `waiting_since`: they went to their end without a message.
    fn places_passed(&mut self) {
        if !self.has_source || self.run_in_work.is_some() {
            return;
        }
        let now = self.shack_time();
        let since = now - self.since_start() + self.waiting_since;
        let mode = self.mode();
        let period = schedule().period_ms(mode);
        for start in (schedule().period_start(mode, since)..now).step_by(period as usize) {
            for (run, place) in schedule().runs(mode) {
                let passed = since < start + place && start + place < now;
                if passed && self.is_to_come(start, run) {
                    self.one_ended = true;
                    self.made(start, run);
                }
            }
        }
        self.waiting_since = self.since_start();
    }

    /// Receive has made this decoder run of this period for the source that is current.
    fn made(&mut self, period_start_ms: i64, run: DecoderRun) {
        let first_number = match &self.period {
            Some(p) if p.period_start_ms == period_start_ms => p.first_number,
            _ => self.next_number,
        };
        self.period = Some(PeriodInWork {
            period_start_ms,
            source: self.sources,
            last_run: run,
            first_number,
        });
    }

    fn new_source(&mut self) {
        self.places_passed();
        if let Some(run) = &mut self.run_in_work {
            run.of_source = false;
        }
        self.has_source = true;
        self.waiting_since = self.since_start();
        self.sources += 1;
        self.next_number = 0;
        self.bp.new_source(NewSource);
    }

    /// The slice audio starts: receive is ready and begins a new source.
    pub fn receive_starts(&mut self) {
        assert!(!self.ready.get());
        self.ready.set(true);
        self.bp.receive_ready_changed();
        self.new_source();
    }

    /// A new start of the slice audio while receive is ready.
    pub fn slice_audio_starts_anew(&mut self) {
        assert!(self.ready.get());
        self.new_source();
    }

    /// The slice audio is lost: receive halts being ready and withdraws the run in work.
    pub fn receive_halts(&mut self) {
        self.places_passed();
        if let Some(run) = &mut self.run_in_work {
            run.of_source = false;
        }
        self.has_source = false;
        self.ready.set(false);
        self.bp.receive_ready_changed();
    }

    fn mode(&self) -> OperatingMode {
        self.station.borrow().operating_mode
    }

    /// Whether receive may still make this decoder run of this period: after the ones it made, and
    /// in no period in which an earlier source had one, those at the places passed among them.
    fn is_to_come(&self, period_start_ms: i64, run: DecoderRun) -> bool {
        self.period.as_ref().is_none_or(|p| {
            p.period_start_ms != period_start_ms || (p.source == self.sources && p.last_run < run)
        })
    }

    /// The places, in ms since the shack's start, of the decoder runs to come that decode messages,
    /// in the period this time lies in, the one before and the one after. The second decoder run of
    /// FT8 decodes none (Protocol.md 3.5.1).
    fn places_around(&self, since_start_ms: i64) -> Vec<i64> {
        let shack_start = self.shack_time() - self.since_start();
        let mode = self.mode();
        let start = schedule().period_start(mode, shack_start + since_start_ms);
        let length = schedule().period_ms(mode);
        let mut places = Vec::new();
        for start in [start - length, start, start + length] {
            for (run, place) in schedule().runs(mode) {
                if run != DecoderRun::Second && self.is_to_come(start, run) {
                    places.push(start + place - shack_start);
                }
            }
        }
        places.retain(|place| *place >= self.since_start());
        places
    }

    /// Goes on to the first place of a decoder run that decodes messages at or after this time
    /// since the shack's start.
    pub fn at_decoder_run(&mut self, since_start_ms: i64) {
        let from = since_start_ms.max(self.since_start());
        let places = self.places_around(from);
        let place = places.into_iter().find(|place| *place >= from);
        self.at(place.expect("a decoder run in the next period"));
    }

    /// Goes on to the last place of a decoder run that decodes messages at or before this time
    /// since the shack's start.
    pub fn at_decoder_run_before(&mut self, since_start_ms: i64) {
        let places = self.places_around(since_start_ms);
        let place = places
            .into_iter()
            .rev()
            .find(|place| *place <= since_start_ms);
        self.at(place.expect("a decoder run in the period before"));
    }

    /// Receive makes the decoder run whose place the shack time is at.
    pub fn make_run(&mut self) {
        assert!(self.has_source, "a decoder run belongs to a source");
        assert!(self.run_in_work.is_none(), "one decoder run at a time");
        let (period_start_ms, run) = schedule()
            .run_at(self.mode(), self.shack_time())
            .expect("a decoder run is made at its place in the period");
        assert!(
            self.is_to_come(period_start_ms, run),
            "each decoder run of a period is made once"
        );
        self.places_passed();
        self.made(period_start_ms, run);
        self.run_in_work = Some(RunInWork {
            period_start_ms,
            run,
            progress_ms: self.since_start(),
            of_source: true,
        });
        self.tell(StationAttribute::Decoding, |s| s.decoding = true);
    }

    /// The decoder run in work finds a message; it comes back with its number.
    pub fn decode(&mut self, message: DecodedMessage) -> DecodedMessage {
        let (now, since_start) = (self.shack_time(), self.since_start());
        let one_ended = self.one_ended;
        let run = self.run_in_work.as_mut().expect("a decoder run in work");
        assert!(run.of_source, "a message of an old source is dropped");
        if let Some(limit) = schedule().limit(run.run) {
            assert!(
                now < run.period_start_ms + limit,
                "receive has ended the decoder run at its time limit"
            );
        }
        assert!(
            since_start - run.progress_ms < schedule().stall(run.run, one_ended),
            "receive has withdrawn the decoder run for lack of progress"
        );
        run.progress_ms = since_start;
        let message = DecodedMessage {
            period_start_ms: run.period_start_ms,
            message_number: self.next_number,
            ..message
        };
        self.next_number += 1;
        self.bp.decoded_message(message.clone());
        message
    }

    /// The decoder run in work goes to its end, or, where its source has gone, its withdrawal comes
    /// to its end. The end of the last decoder run of a period gives its PeriodDecoded.
    pub fn end_run(&mut self) -> Option<PeriodDecoded> {
        self.end(true)
    }

    /// Receive withdraws the decoder run in work for lack of progress and restarts its decoder.
    pub fn stall_run(&mut self) -> Option<PeriodDecoded> {
        let run = self.run_in_work.as_ref().expect("a decoder run in work");
        let stall = schedule().stall(run.run, self.one_ended);
        let left = run.progress_ms + stall - self.since_start();
        self.advance(left);
        self.end(false)
    }

    fn end(&mut self, complete: bool) -> Option<PeriodDecoded> {
        let run = self.run_in_work.take().expect("a decoder run in work");
        if !complete {
            self.one_ended = false;
        } else if run.of_source {
            self.one_ended = true;
        }
        self.waiting_since = self.since_start();
        self.tell(StationAttribute::Decoding, |s| s.decoding = false);
        if !(run.of_source && run.run.is_last_of_its_period()) {
            return None;
        }
        let period = self.period.as_ref().expect("the period of the run");
        let decoded = PeriodDecoded {
            period_start_ms: run.period_start_ms,
            first_number: period.first_number,
            next_number: self.next_number,
            complete,
            transmit_period: false,
            decoded_late: !complete,
        };
        self.bp.period_decoded(decoded);
        Some(decoded)
    }

    /// The next decoder run that decodes messages finds these.
    pub fn hear(&mut self, messages: Vec<DecodedMessage>) -> Vec<DecodedMessage> {
        self.at_decoder_run(self.since_start());
        self.make_run();
        let heard = messages.into_iter().map(|m| self.decode(m)).collect();
        self.end_run();
        heard
    }

    pub fn take_given(&self) -> Vec<Given> {
        std::mem::take(&mut self.given.borrow_mut())
    }

    // --- The TestFake of the pskSpots connection.

    /// The broker sends these spots; they come with the run that follows.
    pub fn spots(&mut self, spots: Vec<PSKSpot>) {
        self.feed.borrow_mut().sent = spots;
        self.run();
    }

    /// The broker ends the session for good.
    pub fn feed_ends(&mut self) {
        self.feed.borrow_mut().ended = true;
        self.run();
    }

    /// BandPicture::spotsWanted as the pskSpots connection got it last.
    pub fn spots_wanted(&self) -> FeedSpotsWanted {
        let feed = self.feed.borrow();
        feed.inputs.as_ref().expect("a run").spots_wanted.clone()
    }

    /// BandPicture::heardBy; heardByCount is its number, and with none it is 0 only where a spot of
    /// the shack's callsign could have come and counted, else absent (CL-039-20).
    #[track_caller]
    pub fn heard_by(&self) -> Vec<String> {
        let heard_by = sorted(self.bp.heard_by());
        // The settings give the shack's callsign only empty or in a form that may be asked for.
        let zero_is_known = self.bp.psk_spots_in_use()
            && self.bp.feed_condition() == FeedCondition::Connected
            && self.station.borrow().band.is_some()
            && !self.settings.borrow().callsign.is_empty();
        let count = (!heard_by.is_empty() || zero_is_known).then_some(heard_by.len());
        assert_eq!(self.bp.heard_by_count(), count, "heardByCount");
        heard_by
    }

    pub fn sending(&self) -> Vec<String> {
        sorted(self.bp.sending_psk_spots())
    }

    /// The HearingCondition of otherStationHearing, which names the QSO's other station.
    #[track_caller]
    pub fn hearing(&self) -> HearingCondition {
        let hearing = self.bp.other_station_hearing().expect("an other station");
        assert_eq!(
            Some(hearing.callsign),
            self.station.borrow().other_callsign,
            "otherStationHearing names the QSO's other station"
        );
        hearing.condition
    }
}

pub fn sorted(mut callsigns: Vec<String>) -> Vec<String> {
    callsigns.sort();
    callsigns
}

pub fn names(callsigns: &[&str]) -> Vec<String> {
    sorted(callsigns.iter().map(|c| c.to_string()).collect())
}

// ---------------------------------------------------------------------------------------------
// Decoded messages.

pub fn field(kind: CallsignFieldKind, text: Option<&str>) -> CallsignField {
    CallsignField {
        callsign_kind: kind,
        text: text.map(String::from),
        hash_bits: None,
        hash_value: None,
    }
}

pub fn callsign_field(callsign: &str) -> CallsignField {
    field(CallsignFieldKind::IsCallsign, Some(callsign))
}

pub fn message(content: &str, family: MessageFamily, fields: PayloadFields) -> DecodedMessage {
    DecodedMessage {
        content: content.into(),
        frequency_hz: 1500.0,
        period_start_ms: 0,
        snr_db: -10,
        dt_s: 0.2,
        a_priori: None,
        low_confidence: false,
        family: Some(family),
        fields: Some(fields),
        message_number: 0,
        for_rx_frequency: false,
    }
}

pub fn exchange(kind: QSOExchangeKind, text: Option<&str>, number: Option<i32>) -> QSOExchange {
    QSOExchange {
        exchange_kind: kind,
        text_value: text.map(String::from),
        numeric_value: number,
    }
}

pub fn standard(to: CallsignField, from: CallsignField, with: QSOExchange) -> DecodedMessage {
    let word = match with.exchange_kind {
        QSOExchangeKind::Report => format!("{:+03}", with.numeric_value.expect("a report")),
        _ => with.text_value.clone().unwrap_or_default(),
    };
    let text = |f: &CallsignField| f.text.clone().unwrap_or_else(|| "<...>".into());
    let content = format!("{} {} {word}", text(&to), text(&from));
    message(
        content.trim_end(),
        MessageFamily::Standard,
        PayloadFields::Standard(StandardFields {
            to_callsign: to,
            from_callsign: from,
            ack: false,
            exchange: with,
        }),
    )
}

/// `<to> <from> <grid>`.
pub fn with_grid(to: &str, from: &str, grid: &str) -> DecodedMessage {
    standard(
        callsign_field(to),
        callsign_field(from),
        exchange(QSOExchangeKind::Grid, Some(grid), None),
    )
}

/// `CQ <from> <grid>`, or without a grid locator.
pub fn cq(from: &str, grid: Option<&str>) -> DecodedMessage {
    standard(
        field(CallsignFieldKind::IsToken, Some("CQ")),
        callsign_field(from),
        match grid {
            Some(grid) => exchange(QSOExchangeKind::Grid, Some(grid), None),
            None => exchange(QSOExchangeKind::Blank, None, None),
        },
    )
}

/// `<to> <from> <signal report>`: neither a grid locator nor a CQ.
pub fn with_report(to: &str, from: &str) -> DecodedMessage {
    standard(
        callsign_field(to),
        callsign_field(from),
        exchange(QSOExchangeKind::Report, None, Some(-7)),
    )
}

// ---------------------------------------------------------------------------------------------
// Spots.

/// A spot on 20m in FT8, sent `age_s` before T0 with an SNR of -12 dB.
pub fn spot(heard: &str, receiver: &str, age_s: i64) -> PSKSpot {
    PSKSpot {
        heard_callsign: heard.into(),
        receiver: receiver.into(),
        operating_mode: Some(OperatingMode::Ft8),
        band: Some("20m".into()),
        sent_seconds: T0 / 1000 - age_s,
        snr_db: Some(-12),
    }
}

// ---------------------------------------------------------------------------------------------
// The collector's end of the receptionReports connection.

/// A datagram with the address and port it came from.
type Datagram = (SocketAddr, Vec<u8>);

/// A UDP socket on a free port of 127.0.0.1 that keeps every datagram it gets, in order. What waits
/// to be read must fit the socket's buffer, 64 KiB on Windows, which drops the rest unseen: a test
/// that sends more waits in between for what it sent.
pub struct Collector {
    pub address: SocketAddr,
    got: Arc<Mutex<Vec<Datagram>>>,
}

impl Default for Collector {
    fn default() -> Self {
        Self::start()
    }
}

impl Collector {
    pub fn start() -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").expect("a free port");
        let address = socket.local_addr().expect("its address");
        let got = Arc::new(Mutex::new(Vec::new()));
        let log = got.clone();
        // It ends with the test's process.
        thread::spawn(move || {
            let mut buffer = [0u8; 65_536];
            while let Ok((length, from)) = socket.recv_from(&mut buffer) {
                log.lock().unwrap().push((from, buffer[..length].to_vec()));
            }
        });
        Collector { address, got }
    }

    pub fn datagrams(&self) -> Vec<Vec<u8>> {
        let got = self.got.lock().unwrap();
        got.iter().map(|(_, datagram)| datagram.clone()).collect()
    }

    /// Where each datagram came from.
    pub fn origins(&self) -> Vec<SocketAddr> {
        let got = self.got.lock().unwrap();
        got.iter().map(|(from, _)| *from).collect()
    }
}
