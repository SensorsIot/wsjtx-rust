//! TestFakes and fixtures of the tests of the VerificationCases of WstxBandPicture::BandPicture.
//!
//! Each TestFake fills one CodeSeam of the ModuleAPI and is built from the SysmlModel's promises
//! of that neighbour:
//! - Receive (CL-007-01, CL-007-05, CL-006-02): a NewSource before the first decoded message of a
//!   source, numbers from 0 without a gap, decoded messages only of a decoder run in work,
//!   `decoding` true from the making of a run to its end, also after a withdrawal, and a
//!   PeriodDecoded only for a period whose decoding is done.
//! - OwnStation (CL-005-09): it starts inactive; while it is not active its slice has no dial
//!   frequency and receive is not ready; its band, OperatingMode and letter stay.
//! - The pskSpots connection (CL-039-27): spots only while the feed is connected.
//!
//! A TestFake that is asked to break such a promise panics: the test is wrong then.

#![allow(dead_code)]

pub mod broker;
pub mod ipfix;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use wstx_bandpicture::*;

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

struct FakeSettings(Rc<RefCell<SettingsState>>);

impl SettingsSeam for FakeSettings {
    fn callsign(&self) -> String {
        self.0.borrow().callsign.clone()
    }
    fn grid_locator(&self) -> String {
        self.0.borrow().grid_locator.clone()
    }
    fn radio_model(&self) -> Option<String> {
        self.0.borrow().radio_model.clone()
    }
    fn psk_spots_read(&self) -> bool {
        self.0.borrow().psk_spots_read
    }
    fn psk_spots_used(&self) -> bool {
        self.0.borrow().psk_spots_used
    }
    fn shack_id(&self) -> String {
        self.0.borrow().shack_id.clone()
    }
    fn psk_spots_broker(&self) -> Option<String> {
        self.0.borrow().psk_spots_broker.clone()
    }
    fn reception_reports_sent(&self) -> bool {
        self.0.borrow().reception_reports_sent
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
        None
    }
    fn report_sent(&self) -> Option<QSOExchange> {
        None
    }
    fn auto_on(&self) -> bool {
        false
    }
    fn on_air(&self) -> bool {
        false
    }
    fn decoding(&self) -> bool {
        self.0.borrow().decoding
    }
    fn rx_offset_hz(&self) -> f64 {
        1500.0
    }
    fn tx_offset_hz(&self) -> f64 {
        1500.0
    }
    fn activity_in_force(&self) -> Activity {
        Activity::None
    }
    fn message_to_send(&self) -> Option<String> {
        None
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
    Ranking(DecodedMessage),
    RankingPeriodDecoded(PeriodDecoded),
    RankingNewSource,
    RxFrequency(DecodedMessage),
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
    first_number: u32,
    /// The run belongs to the source that is current; a withdrawn one gives no message.
    of_source: bool,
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
    next_number: u32,
    run_in_work: Option<RunInWork>,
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
            next_number: 0,
            run_in_work: None,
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

    /// The station's OperatingMode changes; receive begins a new source for it.
    pub fn operating_mode(&mut self, mode: OperatingMode) {
        self.station.borrow_mut().operating_mode = mode;
        if self.ready.get() {
            self.new_source();
        }
    }

    // --- Receive.

    fn new_source(&mut self) {
        if let Some(run) = &mut self.run_in_work {
            run.of_source = false;
        }
        self.has_source = true;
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
        if let Some(run) = &mut self.run_in_work {
            run.of_source = false;
        }
        self.has_source = false;
        self.ready.set(false);
        self.bp.receive_ready_changed();
    }

    /// The start of the period the shack time is in.
    pub fn period_start(&self) -> i64 {
        let length = match self.station.borrow().operating_mode {
            OperatingMode::Ft8 => 15_000,
            OperatingMode::Ft4 => 7_500,
        };
        self.shack_time() - self.shack_time().rem_euclid(length)
    }

    /// Receive makes a decoder run of the period in progress.
    pub fn make_run(&mut self) {
        assert!(self.has_source, "a decoder run belongs to a source");
        assert!(self.run_in_work.is_none(), "one decoder run at a time");
        self.run_in_work = Some(RunInWork {
            period_start_ms: self.period_start(),
            first_number: self.next_number,
            of_source: true,
        });
        self.tell(StationAttribute::Decoding, |s| s.decoding = true);
    }

    /// The decoder run in work finds a message; it comes back with its number.
    pub fn decode(&mut self, message: DecodedMessage) -> DecodedMessage {
        let run = self.run_in_work.as_ref().expect("a decoder run in work");
        assert!(run.of_source, "a message of an old source is dropped");
        let message = DecodedMessage {
            period_start_ms: run.period_start_ms,
            message_number: self.next_number,
            ..message
        };
        self.next_number += 1;
        self.bp.decoded_message(message.clone());
        message
    }

    /// The decoder run in work ends.
    pub fn end_run(&mut self) {
        self.run_in_work.take().expect("a decoder run in work");
        self.tell(StationAttribute::Decoding, |s| s.decoding = false);
    }

    /// The decoder run in work ends and with it the decoding of its period.
    pub fn end_period(&mut self, complete: bool) -> PeriodDecoded {
        let run = self.run_in_work.as_ref().expect("a decoder run in work");
        assert!(run.of_source, "the decoding of its period is never done");
        let decoded = PeriodDecoded {
            period_start_ms: run.period_start_ms,
            first_number: run.first_number,
            next_number: self.next_number,
            complete,
            transmit_period: false,
            decoded_late: !complete,
        };
        self.end_run();
        self.bp.period_decoded(decoded);
        decoded
    }

    /// One decoder run that finds these messages.
    pub fn hear(&mut self, messages: Vec<DecodedMessage>) -> Vec<DecodedMessage> {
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

    pub fn heard_by(&self) -> Vec<String> {
        let heard_by = sorted(self.bp.heard_by());
        assert_eq!(self.bp.heard_by_count(), heard_by.len(), "heardByCount");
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

/// A UDP socket on a free port of 127.0.0.1 that keeps every datagram it gets, in order.
pub struct Collector {
    pub address: SocketAddr,
    got: Arc<Mutex<Vec<Vec<u8>>>>,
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
        // It reads at once, so that the socket's buffer never fills; it ends with the test's
        // process.
        thread::spawn(move || {
            let mut buffer = [0u8; 65_536];
            while let Ok(length) = socket.recv(&mut buffer) {
                log.lock().unwrap().push(buffer[..length].to_vec());
            }
        });
        Collector { address, got }
    }

    pub fn datagrams(&self) -> Vec<Vec<u8>> {
        self.got.lock().unwrap().clone()
    }
}
