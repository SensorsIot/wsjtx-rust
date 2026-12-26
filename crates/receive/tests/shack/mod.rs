//! A shack of one station, A, whose Receive works with the real BandPicture, Ranking, ShackTime
//! and Settings, connected as docs/sysml/shack/Shack.sysml connects them (decodedMessages,
//! rankingBandPicture, receiveShackTime, receiveSettings, bandPictureSettings, rankingSettings,
//! settingsShackTime and the station's binds). TestFakes stand in for the parts that are not
//! built, the radio's slice, the PC clock, the files of the settings and PSK Reporter's collector.
//!
//! The entry point's part is done here: an item one part gives another is handed on after the call
//! that gave it, in the order given, and each part is told each change before the next.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

mod convert;
#[path = "../../../bandpicture/tests/common/ipfix.rs"]
pub mod ipfix;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_bandpicture as bp;
use wsjt_rust_ranking as rk;
use wsjt_rust_receive as rx;
use wsjt_rust_settings as st;
use wsjt_rust_shacktime as sh;

use crate::common::{Bench, Event, World, SHACK, T0};
use convert::To;

pub const GRID: &str = "JN37";
pub const BAND: &str = "20m";
/// The longest a test waits for the network: a protection against hanging.
const HANGS: Duration = Duration::from_secs(20);
/// The real time in which something that must not happen is given the chance to happen.
const QUIET: Duration = Duration::from_millis(40);

/// The shack time now, for the parts that only read it.
pub type Clock = Rc<dyn Fn() -> i64>;

/// What the band picture and ranking gave their readers, in the order given.
#[derive(Debug, Clone, PartialEq)]
pub enum Given {
    Qso(bp::DecodedMessage),
    RankingNewSource,
    RankingMessage(bp::DecodedMessage),
    RankingPeriodDecoded(bp::PeriodDecoded),
    ShackLogDecode(bp::StationDecode),
    ShackLogCleared(bp::DecodesCleared),
    AutoList(rk::RankedList),
    BandActivityList(rk::RankedList),
}

type Log = Rc<RefCell<Vec<Given>>>;
type Queue<T> = Rc<RefCell<VecDeque<T>>>;

/// The station's own values that no TestFake of `World` has.
struct Station {
    band: Option<String>,
    ready: Cell<bool>,
    decoding: Cell<bool>,
    rx_offset_hz: Cell<f64>,
}

// ---------------------------------------------------------------------------------------------
// Settings.

/// The files of the settings: only the operating strategies are kept, with none of the operator's,
/// so every value is that of new settings; and each keeping ends Kept.
#[derive(Clone, Default)]
struct Files(Queue<st::KeepingId>);

impl st::StorageSeam for Files {
    fn named_directory(&self) -> st::NamedDirectory {
        st::NamedDirectory::NoneNamed
    }
    fn holds_settings(&self, _: Option<&str>) -> bool {
        true
    }
    fn absolute_path(&self, directory: Option<&str>) -> String {
        directory.unwrap_or("D:/data").to_owned()
    }
    fn read(&self, _: Option<&str>, part: st::KeptPartKind) -> st::KeptRead {
        match part {
            st::KeptPartKind::OperatingStrategies => {
                st::KeptRead::Read(st::KeptPart::OperatingStrategies {
                    strategies: Vec::new(),
                    strategies_revision: 0,
                })
            }
            _ => st::KeptRead::Absent,
        }
    }
    fn keep(&mut self, keeping: st::KeepingId, _: st::KeepStep) {
        self.0.borrow_mut().push_back(keeping);
    }
}

struct SettingsClock(Clock);

impl st::ShackTimeSeam for SettingsClock {
    fn current_time_ms(&self) -> i64 {
        (self.0)()
    }
}

/// The shack as the settings see it: nothing runs at its station.
struct ShackOfSettings;

impl st::ShackSeam for ShackOfSettings {
    fn auto_on_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
    fn qso_active_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
    fn on_air_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
    fn tune_on_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
    fn slices_offered(&self) -> i64 {
        1
    }
    fn hamlib_rigs(&self) -> Vec<st::HamlibRig> {
        Vec::new()
    }
    fn radio_place(&self) -> Option<st::RadioPlace> {
        None
    }
    fn selected_strategies(&self) -> Vec<st::OperatingStrategy> {
        Vec::new()
    }
}

/// The settings' answers, their reads of the PC's audio, and what they ask of outside things.
#[derive(Clone, Default)]
struct Outside {
    answers: Rc<RefCell<Vec<st::SettingsAnswer>>>,
    reads: Queue<st::ReadId>,
}

impl st::SettingsPortSeam for Outside {
    fn answer(&mut self, _: st::SettingsConnection, answer: st::SettingsAnswer) {
        self.answers.borrow_mut().push(answer);
    }
}

impl st::PcAudioSeam for Outside {
    fn read_audio_endpoints(&mut self, read: st::ReadAudioEndpoints) {
        self.reads.borrow_mut().push_back(read.read);
    }
}

impl st::MostWantedListSeam for Outside {
    fn most_wanted_query(&mut self, _: st::MostWantedQuery) {
        panic!("no test asks for the list");
    }
}

impl st::CountryFileSeam for Outside {
    fn country_file_query(&mut self, _: st::CountryFileQuery) {
        panic!("no test asks for the file");
    }
}

impl st::TimerSeam for Outside {
    fn start_timer(&mut self, _: st::TimerId, _: i64) {}
}

impl st::RandomSeam for Outside {
    fn random_u32(&mut self) -> u32 {
        0x0123_4567
    }
}

/// The real settings, and the operator at them.
struct Settings {
    part: RefCell<st::ShackSettings>,
    files: Files,
    outside: Outside,
}

impl Settings {
    /// A start of the shack with the values of new settings; then the operator gives his values.
    fn start(clock: Clock, values: Vec<st::SettingChange>) -> Rc<Settings> {
        let (files, outside) = (Files::default(), Outside::default());
        let part = st::ShackSettings::new(st::SettingsSeams {
            settings_port: Box::new(outside.clone()),
            shack: Box::new(ShackOfSettings),
            shack_time: Box::new(SettingsClock(clock)),
            pc_audio: Box::new(outside.clone()),
            most_wanted_list: Box::new(outside.clone()),
            country_file: Box::new(outside.clone()),
            storage: Box::new(files.clone()),
            timer: Box::new(outside.clone()),
            random: Box::new(outside.clone()),
        });
        let settings = Rc::new(Settings {
            part: RefCell::new(part),
            files,
            outside,
        });
        let read = settings.outside.reads.borrow_mut().pop_front();
        let mut part = settings.part.borrow_mut();
        part.audio_endpoints_reading(st::AudioEndpointsReading {
            read: read.expect("the read at the start"),
            endpoints: Vec::new(),
            failed: false,
        });
        drop(part);
        settings.save(values);
        settings
    }

    /// The operator's SaveShack in the ShackUI, which the settings take.
    fn save(&self, changes: Vec<st::SettingChange>) {
        let expected_revision = Some(self.values(|v| v.revision));
        let request = st::SettingsRequest::SaveShack(st::SaveShack {
            expected_revision,
            changes,
        });
        let mut part = self.part.borrow_mut();
        part.request(st::SettingsConnection::ShackSettingsUI, request);
        loop {
            let keeping = self.files.0.borrow_mut().pop_front();
            let Some(keeping) = keeping else { break };
            part.kept(keeping, st::KeepOutcome::Kept);
        }
        let answer = self.outside.answers.borrow_mut().pop();
        assert!(
            matches!(answer, Some(st::SettingsAnswer::Taken(_))),
            "{answer:?}"
        );
    }

    fn values<T>(&self, of: impl FnOnce(&st::SettingsValues) -> T) -> T {
        of(self.part.borrow().values())
    }
}

/// The settings as each part reads them. No test changes the country file.
#[derive(Clone)]
struct SettingsPort(Rc<Settings>, Arc<rk::settings::CountryFile>);

impl SettingsPort {
    fn new(settings: Rc<Settings>) -> SettingsPort {
        let country_file = settings.values(|v| v.country_file_in_use.clone()).to();
        SettingsPort(settings, Arc::new(country_file))
    }
}

impl rx::SettingsSeam for SettingsPort {
    fn callsign(&self) -> String {
        self.0.values(|v| v.callsign.clone())
    }
    fn enable_ap(&self) -> bool {
        self.0.values(|v| v.enable_ap)
    }
    fn decode_depth(&self) -> rx::DecodeDepth {
        self.0.values(|v| v.decode_depth).to()
    }
    fn flatten(&self) -> bool {
        self.0.values(|v| v.display_settings.flatten)
    }
}

impl bp::SettingsSeam for SettingsPort {
    fn callsign(&self) -> String {
        self.0.values(|v| v.callsign.clone())
    }
    fn grid_locator(&self) -> String {
        self.0.values(|v| v.grid_locator.clone())
    }
    fn radio_model(&self) -> Option<String> {
        self.0.values(|v| v.radio.clone().map(|r| r.model))
    }
    fn psk_spots_read(&self) -> bool {
        self.0.values(|v| v.psk_spots_read)
    }
    fn psk_spots_used(&self) -> bool {
        self.0.values(|v| v.psk_spots_used)
    }
    fn shack_id(&self) -> String {
        self.0.values(|v| v.shack_id.clone())
    }
    fn psk_spots_broker(&self) -> Option<String> {
        self.0.values(|v| v.psk_spots_broker.clone())
    }
    fn reception_reports_sent(&self) -> bool {
        self.0.values(|v| v.reception_reports_sent)
    }
}

impl rk::SettingsSeam for SettingsPort {
    fn callsign(&self) -> String {
        self.0.values(|v| v.callsign.clone())
    }
    fn grid_locator(&self) -> String {
        self.0.values(|v| v.grid_locator.clone())
    }
    fn operating_strategies(&self) -> Vec<rk::settings::OperatingStrategy> {
        self.0.values(|v| v.operating_strategies.clone()).to()
    }
    fn contests(&self) -> Vec<rk::settings::Contest> {
        self.0.values(|v| v.contests.clone()).to()
    }
    fn selected_contest(&self) -> Option<rk::settings::Contest> {
        self.0.values(|v| v.selected_contest.clone()).to()
    }
    fn contest_selected_at(&self) -> Option<String> {
        self.0.values(|v| v.contest_selected_at.clone())
    }
    fn most_wanted_list_in_use(&self) -> Option<rk::settings::MostWantedList> {
        self.0.values(|v| v.most_wanted_list_in_use.clone()).to()
    }
    fn country_file_in_use(&self) -> Arc<rk::settings::CountryFile> {
        self.1.clone()
    }
    fn wanted_list(&self) -> Vec<rk::settings::WantedEntry> {
        self.0.values(|v| v.wanted_list.clone()).to()
    }
    fn shack_continent(&self) -> Option<rk::settings::Continent> {
        self.0.values(|v| v.shack_continent).to()
    }
    fn cq_words(&self) -> Vec<String> {
        self.0.values(|v| v.cq_words.clone())
    }
    fn display_settings(&self) -> rk::settings::DisplaySettings {
        self.0.values(|v| v.display_settings).to()
    }
    fn wanted_worked(&mut self, worked: rk::settings::WantedWorked) {
        panic!("the shack log has no QSO: {worked:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// ShackTime.

/// The PC clock's time of day, as ShackTimeInWorld sets it.
struct PcClock(Arc<AtomicI64>);

impl sh::PcTimeSeam for PcClock {
    fn time_of_day(&self) -> sh::TimeOfDayMs {
        sh::TimeOfDayMs(self.0.load(SeqCst))
    }
}

/// The real ShackTime, whose PC clock is that of `World` at each call.
#[derive(Clone)]
struct ShackTimeInWorld {
    part: Rc<RefCell<sh::ShackTime>>,
    pc_clock: Arc<AtomicI64>,
    world: Rc<RefCell<World>>,
}

impl ShackTimeInWorld {
    fn new(world: &Rc<RefCell<World>>) -> ShackTimeInWorld {
        let pc_clock = Arc::new(AtomicI64::new(0));
        let part = sh::ShackTime::new(sh::ShackTimeSeams {
            pc_time: Box::new(PcClock(pc_clock.clone())),
        });
        ShackTimeInWorld {
            part: Rc::new(RefCell::new(part)),
            pc_clock,
            world: world.clone(),
        }
    }

    fn at<T>(&self, call: impl FnOnce(&mut sh::ShackTime) -> T) -> T {
        let pc_ms = self.world.borrow().pc_ms.floor() as i64;
        self.pc_clock.store(pc_ms, SeqCst);
        call(&mut self.part.borrow_mut())
    }
}

/// Receive's end of the connection receiveShackTime.
struct ReceiveShackTime(ShackTimeInWorld);

impl rx::ShackTimeSeam for ReceiveShackTime {
    fn read(&self) -> rx::ShackTimeReading {
        let values = self.0.at(|part| part.read_receive_shack_time());
        rx::ShackTimeReading {
            current_time: rx::CurrentTimeMs(values.current_time.0),
            clock_correction: rx::ClockCorrectionMs(values.clock_correction.0),
        }
    }
    fn band_timing(&mut self, band_timing: rx::BandTiming) {
        let event = Event::Timing(band_timing.evidence);
        self.0.world.borrow_mut().events.push(event);
        let evidence = match band_timing.evidence {
            rx::TimingEvidence::StationDecoded => sh::TimingEvidence::StationDecoded,
            rx::TimingEvidence::RhythmOff => sh::TimingEvidence::RhythmOff,
            rx::TimingEvidence::NoEvidence => sh::TimingEvidence::NoEvidence,
        };
        let band_timing = sh::BandTiming { evidence };
        self.0
            .at(|part| part.band_timing(sh::StationLetter::A, band_timing));
    }
    fn clock_correction_request(&mut self, request: rx::ClockCorrectionRequest) {
        let asked = request.clock_correction.0;
        let world = &self.0.world;
        world.borrow_mut().events.push(Event::Request(asked));
        let clock_correction = sh::ClockCorrectionMs(asked);
        let request = sh::ClockCorrectionRequest { clock_correction };
        let in_force = self.0.at(|part| {
            part.clock_correction_request(sh::StationLetter::A, request);
            part.read_receive_shack_time().clock_correction.0
        });
        // The Bench finds its times by it.
        world.borrow_mut().clock_correction_ms = in_force;
    }
}

// ---------------------------------------------------------------------------------------------
// The band picture.

/// Receive's end of the connection decodedMessages.
struct ToBandPicture {
    world: Rc<RefCell<World>>,
    items: Queue<Event>,
}

impl ToBandPicture {
    fn push(&self, event: Event) {
        self.world.borrow_mut().events.push(event.clone());
        self.items.borrow_mut().push_back(event);
    }
}

impl rx::BandPictureSeam for ToBandPicture {
    fn receive_ready_changed(&mut self, receive_ready: bool) {
        self.push(Event::ReadyChanged(receive_ready));
    }
    fn decoder_run_in_work_changed(&mut self, decoder_run_in_work: bool) {
        self.push(Event::InWork(decoder_run_in_work));
    }
    fn new_source(&mut self, _: rx::NewSource) {
        self.push(Event::NewSource);
    }
    fn decoded_message(&mut self, decoded_message: rx::DecodedMessage) {
        self.push(Event::Message(decoded_message));
    }
    fn period_decoded(&mut self, period_decoded: rx::PeriodDecoded) {
        self.push(Event::PeriodDecoded(period_decoded));
    }
}

#[derive(Clone)]
struct StationOfBandPicture {
    station: Rc<RefCell<Station>>,
    world: Rc<RefCell<World>>,
}

impl bp::ReceiveSeam for StationOfBandPicture {
    fn receive_ready(&self) -> bool {
        self.station.borrow().ready.get()
    }
}

impl bp::StationSeam for StationOfBandPicture {
    fn slice_live(&self) -> bool {
        true
    }
    fn band(&self) -> Option<String> {
        self.station.borrow().band.clone()
    }
    fn operating_mode(&self) -> bp::OperatingMode {
        self.world.borrow().mode.to()
    }
    fn station_letter(&self) -> String {
        "A".into()
    }
    fn other_callsign(&self) -> Option<String> {
        self.world.borrow().context.other_callsign.clone()
    }
    fn dial_frequency_hz(&self) -> Option<f64> {
        self.world.borrow().dial
    }
    fn other_grid(&self) -> Option<String> {
        self.world.borrow().context.other_grid.clone()
    }
    fn report_sent(&self) -> Option<bp::QSOExchange> {
        None
    }
    fn auto_on(&self) -> bool {
        self.world.borrow().auto_on
    }
    fn on_air(&self) -> bool {
        self.world.borrow().on_air
    }
    fn decoding(&self) -> bool {
        self.station.borrow().decoding.get()
    }
    fn rx_offset_hz(&self) -> f64 {
        self.station.borrow().rx_offset_hz.get()
    }
    fn tx_offset_hz(&self) -> f64 {
        self.world.borrow().tx_offset_hz
    }
    fn activity_in_force(&self) -> bp::Activity {
        self.world.borrow().activity.to()
    }
    fn message_to_send(&self) -> Option<String> {
        None
    }
}

struct BandPictureClock {
    clock: Clock,
    world: Rc<RefCell<World>>,
}

impl bp::ShackTimeSeam for BandPictureClock {
    fn read(&self) -> bp::ShackTimeReading {
        bp::ShackTimeReading {
            current_time: bp::CurrentTimeMs((self.clock)()),
            monotonic: bp::MonotonicMs(self.world.borrow().passed_ms.floor() as i64),
        }
    }
}

/// The readers of the band picture and of ranking that are not built, and the band picture's end
/// of the connection rankingBandPicture.
#[derive(Clone)]
struct Readers {
    log: Log,
    to_ranking: Queue<Given>,
}

impl Readers {
    fn push(&self, given: Given) {
        self.log.borrow_mut().push(given);
    }
    fn push_to_ranking(&self, given: Given) {
        self.push(given.clone());
        self.to_ranking.borrow_mut().push_back(given);
    }
}

impl bp::QsoSeam for Readers {
    fn decoded_message(&mut self, decoded_message: bp::DecodedMessage) {
        self.push(Given::Qso(decoded_message));
    }
}

impl bp::RankingSeam for Readers {
    fn decoded_message(&mut self, decoded_message: bp::DecodedMessage) {
        self.push_to_ranking(Given::RankingMessage(decoded_message));
    }
    fn period_decoded(&mut self, period_decoded: bp::PeriodDecoded) {
        self.push_to_ranking(Given::RankingPeriodDecoded(period_decoded));
    }
    fn new_source(&mut self, _: bp::NewSource) {
        self.push_to_ranking(Given::RankingNewSource);
    }
}

impl bp::RxFrequencySeam for Readers {
    fn decoded_message(&mut self, _: bp::DecodedMessage) {}
    fn new_source(&mut self, _: bp::NewSource) {}
}

impl bp::ShackLogSeam for Readers {
    fn station_decode(&mut self, station_decode: bp::StationDecode) {
        self.push(Given::ShackLogDecode(station_decode));
    }
    fn decodes_cleared(&mut self, decodes_cleared: bp::DecodesCleared) {
        self.push(Given::ShackLogCleared(decodes_cleared));
    }
}

impl rk::AutoSeam for Readers {
    fn ranked_list(&mut self, ranked_list: rk::RankedList) {
        self.push(Given::AutoList(ranked_list));
    }
}

impl rk::BandActivitySeam for Readers {
    fn ranked_list(&mut self, ranked_list: rk::RankedList) {
        self.push(Given::BandActivityList(ranked_list));
    }
    fn ranked_message(&mut self, _: rk::RankedMessage) {}
}

impl rk::RxFrequencySeam for Readers {
    fn ranked_message(&mut self, _: rk::RankedMessage) {}
}

/// The spots of PSK Reporter: the operator has switched their reading off.
struct NoSpots;

impl bp::PskSpotsSeam for NoSpots {
    fn run(&mut self, inputs: &bp::FeedInputs, _: bp::MonotonicMs) -> Vec<bp::PSKSpot> {
        assert!(!inputs.psk_spots_read);
        Vec::new()
    }
    fn feed_condition(&self) -> bp::FeedCondition {
        bp::FeedCondition::Off
    }
}

struct FixedNumber;

impl bp::RandomSeam for FixedNumber {
    fn random_u32(&mut self) -> u32 {
        0xDEAD_BEEF
    }
}

/// PSK Reporter's collector: a socket on 127.0.0.1, at which every name ends. So no test reaches
/// PSK Reporter.
#[derive(Clone)]
pub struct Collector {
    address: SocketAddr,
    got: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Collector {
    fn start() -> Collector {
        let socket = UdpSocket::bind("127.0.0.1:0").expect("a free port");
        let address = socket.local_addr().expect("its address");
        let got = Arc::new(Mutex::new(Vec::new()));
        let log = got.clone();
        // It ends with the test's process.
        thread::spawn(move || {
            let mut buffer = [0u8; 65_536];
            while let Ok((length, _)) = socket.recv_from(&mut buffer) {
                log.lock().unwrap().push(buffer[..length].to_vec());
            }
        });
        Collector { address, got }
    }
}

impl bp::NameResolutionSeam for Collector {
    fn resolve(&self, _: &str, _: u16) -> io::Result<Vec<SocketAddr>> {
        Ok(vec![self.address])
    }
}

// ---------------------------------------------------------------------------------------------
// Ranking.

struct BandPictureOfRanking(Rc<RefCell<bp::BandPicture>>);

impl rk::BandPictureSeam for BandPictureOfRanking {
    fn receive_ready(&self) -> bool {
        self.0.borrow().receive_ready()
    }
    fn psk_spots_in_use(&self) -> bool {
        self.0.borrow().psk_spots_in_use()
    }
    fn heard_by(&self) -> Vec<String> {
        self.0.borrow().heard_by()
    }
    fn sending_psk_spots(&self) -> Vec<String> {
        self.0.borrow().sending_psk_spots()
    }
}

/// The shack log without a record.
#[derive(Default)]
struct EmptyLog(Arc<Vec<rk::shack_log::ShackLogRecord>>);

impl rk::WorkedBeforeSeam for EmptyLog {
    fn records(&self) -> Arc<Vec<rk::shack_log::ShackLogRecord>> {
        self.0.clone()
    }
}

/// The station selects the strategy the settings hold first.
struct StationOfRanking {
    station: Rc<RefCell<Station>>,
    world: Rc<RefCell<World>>,
    settings: SettingsPort,
}

impl rk::StationSeam for StationOfRanking {
    fn selected_strategy(&self) -> rk::settings::OperatingStrategy {
        let settings = &self.settings.0;
        settings.values(|v| v.operating_strategies[0].clone()).to()
    }
    fn band(&self) -> Option<String> {
        self.station.borrow().band.clone()
    }
    fn operating_mode(&self) -> rk::settings::OperatingMode {
        self.world.borrow().mode.to()
    }
    fn auto_on(&self) -> bool {
        self.world.borrow().auto_on
    }
    fn other_callsign(&self) -> Option<String> {
        self.world.borrow().context.other_callsign.clone()
    }
    /// No QSO stands here, so none is kept.
    fn kept_callsigns(&self) -> Vec<String> {
        Vec::new()
    }
}

// ---------------------------------------------------------------------------------------------
// The shack.

/// What receive works with: the real parts but ShackTime, which the clock reads.
pub struct Parts {
    settings: Rc<Settings>,
    station: Rc<RefCell<Station>>,
    pub band_picture: Rc<RefCell<bp::BandPicture>>,
    ranking: RefCell<rk::Ranking>,
    /// What receive gave the band picture and is not handed on.
    items: Queue<Event>,
    readers: Readers,
    collector: Collector,
}

impl Parts {
    /// The parts at the shack's start, with the operator's values and the switch of the reception
    /// reports.
    pub fn start(world: &Rc<RefCell<World>>, clock: Clock, reports_sent: bool) -> Parts {
        let values = vec![
            st::SettingChange::Callsign(SHACK.into()),
            st::SettingChange::GridLocator(GRID.into()),
            st::SettingChange::PskSpotsRead(false),
            st::SettingChange::ReceptionReportsSent(reports_sent),
        ];
        let settings = Settings::start(clock.clone(), values);
        let port = SettingsPort::new(settings.clone());
        let station = Rc::new(RefCell::new(Station {
            band: Some(BAND.into()),
            ready: Cell::new(false),
            decoding: Cell::new(false),
            rx_offset_hz: Cell::new(1500.0),
        }));
        let readers = Readers {
            log: Log::default(),
            to_ranking: Queue::default(),
        };
        let collector = Collector::start();
        let of_band_picture = StationOfBandPicture {
            station: station.clone(),
            world: world.clone(),
        };
        let band_picture = bp::BandPicture::new(bp::BandPictureSeams {
            receive: Box::new(of_band_picture.clone()),
            settings: Box::new(port.clone()),
            station: Box::new(of_band_picture),
            shack_time: Box::new(BandPictureClock {
                clock,
                world: world.clone(),
            }),
            qso: Box::new(readers.clone()),
            ranking: Box::new(readers.clone()),
            rx_frequency: Box::new(readers.clone()),
            shack_log: Box::new(readers.clone()),
            psk_spots: Box::new(NoSpots),
            name_resolution: Arc::new(collector.clone()),
            random: Box::new(FixedNumber),
            program_version: "0.0.1-test".into(),
        });
        let band_picture = Rc::new(RefCell::new(band_picture));
        let ranking = rk::Ranking::new(rk::RankingSeams {
            settings: Box::new(port.clone()),
            band_picture: Box::new(BandPictureOfRanking(band_picture.clone())),
            worked_before: Box::<EmptyLog>::default(),
            station: Box::new(StationOfRanking {
                station: station.clone(),
                world: world.clone(),
                settings: port,
            }),
            auto: Box::new(readers.clone()),
            band_activity: Box::new(readers.clone()),
            rx_frequency: Box::new(readers.clone()),
        });
        Parts {
            settings,
            station,
            band_picture,
            ranking: RefCell::new(ranking),
            items: Queue::default(),
            readers,
            collector,
        }
    }

    /// What receive gives the band picture next.
    pub fn give(&self, event: Event) {
        self.items.borrow_mut().push_back(event);
    }

    /// Hands on what receive has given, and then the band picture does what the clocks brought.
    pub fn hand_on(&self) {
        loop {
            let event = self.items.borrow_mut().pop_front();
            let Some(event) = event else { break };
            self.to_band_picture(event);
        }
        self.at_band_picture(bp::BandPicture::run);
    }

    fn to_band_picture(&self, event: Event) {
        match event {
            Event::ReadyChanged(ready) => {
                self.station.borrow().ready.set(ready);
                self.at_band_picture(bp::BandPicture::receive_ready_changed);
                let changed = rk::BandPictureAttribute::ReceiveReady;
                self.ranking.borrow_mut().band_picture_changed(changed);
            }
            Event::InWork(in_work) => {
                self.station.borrow().decoding.set(in_work);
                self.station_changed(bp::StationAttribute::Decoding);
            }
            Event::NewSource => self.at_band_picture(|b| b.new_source(bp::NewSource)),
            Event::Message(m) => self.at_band_picture(|b| b.decoded_message(m.to())),
            Event::PeriodDecoded(p) => self.at_band_picture(|b| b.period_decoded(p.to())),
            other => panic!("nothing for the band picture: {other:?}"),
        }
    }

    /// A call of the band picture, and then ranking takes what it was given.
    fn at_band_picture(&self, call: impl FnOnce(&mut bp::BandPicture)) {
        call(&mut self.band_picture.borrow_mut());
        loop {
            let given = self.readers.to_ranking.borrow_mut().pop_front();
            let mut ranking = self.ranking.borrow_mut();
            match given {
                None => break,
                Some(Given::RankingNewSource) => ranking.new_source(rk::receive::NewSource),
                Some(Given::RankingMessage(m)) => ranking.decoded_message(m.to()),
                Some(Given::RankingPeriodDecoded(p)) => ranking.period_decoded(p.to()),
                Some(other) => panic!("nothing for ranking: {other:?}"),
            }
        }
    }

    fn station_changed(&self, changed: bp::StationAttribute) {
        self.at_band_picture(|b| b.station_changed(changed));
    }

    /// The slice twin gives the station another band.
    fn change_band(&self, band: &str) {
        self.station.borrow_mut().band = Some(band.into());
        self.station_changed(bp::StationAttribute::Band);
        let changed = rk::StationAttribute::Band;
        self.ranking.borrow_mut().station_changed(changed);
    }

    /// The operator switches the reception reports on or off.
    pub fn send_reports(&self, on: bool) {
        let change = st::SettingChange::ReceptionReportsSent(on);
        self.settings.save(vec![change]);
        let changed = bp::SettingsAttribute::ReceptionReportsSent;
        self.at_band_picture(|b| b.settings_changed(changed));
    }

    pub fn given(&self) -> Vec<Given> {
        self.readers.log.borrow().clone()
    }

    /// What the band picture gave ranking, in the order given.
    pub fn given_to_ranking(&self) -> Vec<Given> {
        let mut given = self.given();
        given.retain(|g| {
            matches!(
                g,
                Given::RankingNewSource | Given::RankingMessage(_) | Given::RankingPeriodDecoded(_)
            )
        });
        given
    }

    /// The RankedLists ranking gave Auto; Band Activity got the same ones.
    #[track_caller]
    pub fn ranked_lists(&self) -> Vec<rk::RankedList> {
        let (mut auto, mut band_activity) = (Vec::new(), Vec::new());
        for given in self.given() {
            match given {
                Given::AutoList(list) => auto.push(list),
                Given::BandActivityList(list) => band_activity.push(list),
                _ => {}
            }
        }
        assert_eq!(auto, band_activity);
        auto
    }

    pub fn decoded_messages(&self) -> Vec<bp::DecodedMessage> {
        self.band_picture.borrow().decoded_messages().to_vec()
    }

    /// The ReceptionReports since the shack's start, once there are n; the clocks stand still.
    #[track_caller]
    pub fn reports(&self, n: usize) -> Vec<ipfix::Report> {
        let begun = Instant::now();
        let got = || self.collector.got.lock().unwrap().clone();
        while got().len() < n {
            assert!(begun.elapsed() < HANGS, "{} of {n} reports", got().len());
            self.at_band_picture(bp::BandPicture::run);
            thread::sleep(Duration::from_millis(1));
        }
        let quiet = Instant::now();
        while quiet.elapsed() < QUIET {
            self.at_band_picture(bp::BandPicture::run);
            thread::sleep(Duration::from_millis(1));
        }
        let reports: Vec<ipfix::Report> = got()
            .iter()
            .map(|d| ipfix::read(d).unwrap_or_else(|e| panic!("{e}: {d:02X?}")))
            .collect();
        assert_eq!(reports.len(), n, "{reports:#?}");
        reports
    }
}

pub struct Shack {
    /// Receive with its slice audio, its clocks and its decoder's pace.
    pub b: Bench,
    pub parts: Rc<Parts>,
    shack_time: ShackTimeInWorld,
}

impl Shack {
    /// The shack's start 2 s before T0; the slice audio starts at T0.
    pub fn start(reports_sent: bool) -> Shack {
        let mut made = None;
        let mut b = Bench::filled(
            None,
            |_| (),
            |seams, world| {
                let shack_time = ShackTimeInWorld::new(world);
                let read = shack_time.clone();
                let clock: Clock = Rc::new(move || read.at(|part| part.read_shack_time().0));
                let parts = Rc::new(Parts::start(world, clock, reports_sent));
                seams.shack_time = Box::new(ReceiveShackTime(shack_time.clone()));
                seams.settings = Box::new(SettingsPort::new(parts.settings.clone()));
                seams.band_picture = Box::new(ToBandPicture {
                    world: world.clone(),
                    items: parts.items.clone(),
                });
                made = Some((shack_time, parts.clone()));
                Box::new(move |receive| {
                    let rx_offset_hz = receive.rx_offset_hz() as f64;
                    parts.station.borrow().rx_offset_hz.set(rx_offset_hz);
                    parts.hand_on();
                })
            },
        );
        b.start_audio_at(T0);
        let (shack_time, parts) = made.expect("the seams are filled");
        Shack {
            b,
            parts,
            shack_time,
        }
    }

    /// The operator chooses another band, and the slice has its dial frequency.
    pub fn change_band(&mut self, band: &str, dial_hz: f64) {
        self.parts.change_band(band);
        self.b.dial(Some(dial_hz));
        let changed = bp::StationAttribute::DialFrequency;
        self.parts.station_changed(changed);
    }

    /// The condition and the clock correction as the ShackUI shows them.
    pub fn time_condition(&self) -> (sh::ShackTimeCondition, i64) {
        self.shack_time.at(|part| {
            let correction = part.read_receive_shack_time().clock_correction;
            (part.read_time_condition().time_condition, correction.0)
        })
    }
}
