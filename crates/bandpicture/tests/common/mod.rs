//! TestFakes of the tests of the VerificationCases of WsjtRustBandPicture::BandPicture.
//!
//! Each TestFake fills one CodeSeam of the ModuleAPI and is built from the SysmlModel's promises
//! of that neighbour:
//! - Receive (CL-007-01): a NewSource when it becomes ready. It decodes no message.
//! - OwnStation (CL-005-09): it starts inactive; while it is not active its slice has no DialFrequency
//!   and receive is not ready; its band, OperatingMode and letter stay.
//! - The settings: the callsign, the grid locator and the shack's id in the forms the rules of
//!   their values allow, and no broker, so that the feed goes to PSK Reporter's.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod broker;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use wsjt_rust_bandpicture::*;

/// A noon in ms of UTC: a period start of FT8 and of FT4.
const T0: i64 = 1_797_249_600_000;
/// The monotonic time at the shack's start: an origin of its own.
const MONO0: i64 = 7_000_000;
/// The DialFrequency of the bench on 20m.
const DIAL: f64 = 14_074_000.0;
const SHACK: &str = "HB9BLA";
pub const OTHER: &str = "K1ABC";
/// The longest a test waits for the network or a thread: a protection against hanging.
pub const HANGS: Duration = Duration::from_secs(20);

// ---------------------------------------------------------------------------------------------
// The TestFakes.

#[derive(Clone, Default)]
struct FakeSettings {
    reports: Rc<Cell<bool>>,
    spots_off: Rc<Cell<bool>>,
}

impl SettingsSeam for FakeSettings {
    fn callsign(&self) -> String {
        SHACK.into()
    }
    fn grid_locator(&self) -> String {
        "JN37VL".into()
    }
    fn radio_model(&self) -> Option<String> {
        Some("IC-7300".into())
    }
    fn psk_spots_read(&self) -> bool {
        !self.spots_off.get()
    }
    fn shack_id(&self) -> String {
        "0a1b2c3".into()
    }
    fn psk_spots_broker(&self) -> Option<String> {
        None
    }
    fn reception_reports_sent(&self) -> bool {
        self.reports.get()
    }
}

/// What the OwnStation tells the band picture as the operator tunes and Receive decodes.
#[derive(Default)]
struct StationState {
    slice_live: bool,
    band: Option<String>,
    decoding: bool,
    dial_frequency_hz: Option<f64>,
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
        OperatingMode::Ft8
    }
    fn station_letter(&self) -> String {
        "A".into()
    }
    fn other_callsign(&self) -> Option<String> {
        Some(OTHER.into())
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
        1700.0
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

/// The TwinPart of the two clocks.
struct FakeShackTime(Rc<Cell<ShackTimeReading>>);

impl ShackTimeSeam for FakeShackTime {
    fn read(&self) -> ShackTimeReading {
        self.0.get()
    }
}

/// The readers of the band picture, which keep nothing of what it gives them.
struct Reader;

impl QsoSeam for Reader {
    fn decoded_message(&mut self, _: DecodedMessage) {}
}

impl RankingSeam for Reader {
    fn decoded_message(&mut self, _: DecodedMessage) {}
    fn period_decoded(&mut self, _: PeriodDecoded) {}
    fn new_source(&mut self, _: NewSource) {}
}

impl RxFrequencySeam for Reader {
    fn decoded_message(&mut self, _: DecodedMessage) {}
    fn new_source(&mut self, _: NewSource) {}
}

impl ShackLogSeam for Reader {
    fn station_decode(&mut self, _: StationDecode) {}
    fn decodes_cleared(&mut self, _: DecodesCleared) {}
}

/// The pskSpots connection where a test gives no other: it is off.
struct NoFeed;

impl PskSpotsSeam for NoFeed {
    fn run(&mut self, _: &FeedInputs, _: MonotonicMs) -> Vec<PSKSpot> {
        Vec::new()
    }
    fn feed_condition(&self) -> FeedCondition {
        FeedCondition::Off
    }
}

struct FakeRandom;

impl RandomSeam for FakeRandom {
    fn random_u32(&mut self) -> u32 {
        0xDEAD_BEEF
    }
}

/// How the fake of the PC's name resolution answers for a host.
#[derive(Debug, Clone)]
pub enum Resolved {
    To(Vec<SocketAddr>),
}

/// The PC's resolution of names. It knows only the hosts a test names, so that no test reaches
/// a live service; every other name does not resolve.
#[derive(Default)]
pub struct Names(Mutex<HashMap<String, Resolved>>);

impl Names {
    pub fn set(&self, host: &str, answer: Resolved) {
        self.0.lock().unwrap().insert(host.into(), answer);
    }
}

impl NameResolutionSeam for Names {
    fn resolve(&self, host: &str, _: u16) -> io::Result<Vec<SocketAddr>> {
        match self.0.lock().unwrap().get(host).cloned() {
            Some(Resolved::To(addresses)) => Ok(addresses),
            None => Err(io::Error::new(io::ErrorKind::NotFound, "no such host")),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The bench: a band picture with its TestFakes.

/// The shack and the OwnStation at the shack's start.
pub struct Setup {
    /// The shack time at the shack's start.
    pub start_ms: i64,
    /// The DialFrequency of the slice when it goes live.
    pub dial_hz: f64,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            start_ms: T0,
            dial_hz: DIAL,
        }
    }
}

pub struct Bench {
    pub bp: BandPicture,
    settings: FakeSettings,
    own_station: Rc<RefCell<StationState>>,
    clock: Rc<Cell<ShackTimeReading>>,
    ready: Rc<Cell<bool>>,
}

impl Bench {
    /// The shack's start with an active OwnStation, and with CodeSeams `fill` fills otherwise, such
    /// as with the product's own filler.
    pub fn filled(setup: Setup, fill: impl FnOnce(&mut BandPictureSeams, &Arc<Names>)) -> Self {
        let settings = FakeSettings::default();
        let own_station = Rc::new(RefCell::new(StationState {
            band: Some("20m".into()),
            ..StationState::default()
        }));
        let names = Arc::new(Names::default());
        let ready = Rc::new(Cell::new(false));
        let clock = Rc::new(Cell::new(ShackTimeReading {
            current_time: CurrentTimeMs(setup.start_ms),
            monotonic: MonotonicMs(MONO0),
        }));
        let mut seams = BandPictureSeams {
            receive: Box::new(FakeReceive(ready.clone())),
            settings: Box::new(settings.clone()),
            own_station: Box::new(FakeStation(own_station.clone())),
            shack_time: Box::new(FakeShackTime(clock.clone())),
            qso: Box::new(Reader),
            ranking: Box::new(Reader),
            rx_frequency: Box::new(Reader),
            shack_log: Box::new(Reader),
            psk_spots: Box::new(NoFeed),
            name_resolution: names.clone(),
            random: Box::new(FakeRandom),
            program_version: "0.0.1-test".into(),
        };
        fill(&mut seams, &names);
        let mut bench = Bench {
            bp: BandPicture::new(seams),
            settings,
            own_station,
            clock,
            ready,
        };
        bench.bp.run();
        bench.activate(setup.dial_hz);
        bench
    }

    pub fn send_reports(&mut self, on: bool) {
        self.settings.reports.set(on);
        self.bp
            .settings_changed(SettingsAttribute::ReceptionReportsSent);
    }

    pub fn read_spots(&mut self, on: bool) {
        self.settings.spots_off.set(!on);
        self.bp.settings_changed(SettingsAttribute::PskSpotsRead);
    }

    pub fn set_band(&mut self, band: Option<&str>) {
        self.own_station.borrow_mut().band = band.map(str::to_owned);
        self.bp.station_changed(StationAttribute::Band);
    }

    pub fn tune(&mut self, hz: Option<f64>) {
        self.own_station.borrow_mut().dial_frequency_hz = hz;
        self.bp.station_changed(StationAttribute::DialFrequency);
    }

    pub fn decoding(&mut self, on: bool) {
        self.own_station.borrow_mut().decoding = on;
        self.bp.station_changed(StationAttribute::Decoding);
    }

    pub fn deactivate(&mut self) {
        self.ready.set(false);
        self.bp.receive_ready_changed();
        self.own_station.borrow_mut().slice_live = false;
        self.bp.station_changed(StationAttribute::SliceLive);
        self.tune(None);
    }

    /// Both clocks go on by `ms`, with a run at most RUN_INTERVAL_MS apart and one at the end.
    pub fn advance(&mut self, ms: i64) {
        let mut left = ms;
        while left > 0 {
            let step = left.min(BandPicture::RUN_INTERVAL_MS as i64);
            let now = self.clock.get();
            self.clock.set(ShackTimeReading {
                current_time: CurrentTimeMs(now.current_time.0 + step),
                monotonic: MonotonicMs(now.monotonic.0 + step),
            });
            self.bp.run();
            left -= step;
        }
    }

    /// The slice goes live: the OwnStation is active, its DialFrequency is there, receive becomes
    /// ready and begins a new source.
    fn activate(&mut self, dial_hz: f64) {
        self.own_station.borrow_mut().slice_live = true;
        self.bp.station_changed(StationAttribute::SliceLive);
        self.own_station.borrow_mut().dial_frequency_hz = Some(dial_hz);
        self.bp.station_changed(StationAttribute::DialFrequency);
        self.ready.set(true);
        self.bp.receive_ready_changed();
        self.bp.new_source(NewSource);
    }

    /// BandPicture::heardBy; heardByCount is its number, and with none it is 0 only where a spot of
    /// the shack's callsign could have come and counted, else absent (CL-039-20).
    #[track_caller]
    pub fn heard_by(&self) -> Vec<String> {
        let heard_by = sorted(self.bp.heard_by());
        let zero_is_known =
            self.bp.psk_spots_in_use() && self.bp.feed_condition() == FeedCondition::Connected;
        let count = (!heard_by.is_empty() || zero_is_known).then_some(heard_by.len());
        assert_eq!(self.bp.heard_by_count(), count, "heardByCount");
        heard_by
    }
}

fn sorted(mut callsigns: Vec<String>) -> Vec<String> {
    callsigns.sort();
    callsigns
}

pub fn names(callsigns: &[&str]) -> Vec<String> {
    sorted(callsigns.iter().map(|c| c.to_string()).collect())
}
