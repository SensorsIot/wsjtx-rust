//! The TestFakes of the shack log's CodeSeams and a bench that starts the part with them.
//!
//! Each TestFake is built from the interface the SysmlModel gives its port
//! (docs/sysml/shacklog/ShackLog.sysml): it keeps the promises of the neighbour it stands for and
//! records what the tests read of what the shack log gives it. The store is the product's LogFolder
//! on a folder of the test's own, unless a test puts another there. No TestFake reaches the network,
//! TQSL or a file outside the test's folder.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod adif;
pub mod folder;
pub mod import;
pub mod real;
mod real_port;
pub mod wire;

use std::cell::{Cell, RefCell};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use wsjt_rust_bandpicture as bp;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::{CabrilloHeader, Contest, LoTWStationLocation, UDPMessage, UDPTarget};
use wsjt_rust_shacklog::*;
use wsjt_rust_shacktime::CurrentTimeMs;

use adif::*;
use folder::TestFolder;
use real::SharedMs;

/// Every message a UDPTarget can select.
pub const ALL_MESSAGES: [UDPMessage; 7] = [
    UDPMessage::Heartbeat,
    UDPMessage::Status,
    UDPMessage::Decode,
    UDPMessage::Clear,
    UDPMessage::QsoLogged,
    UDPMessage::LoggedAdif,
    UDPMessage::Close,
];

/// How long the shack log waits at most for a file another program has locked, in ms.
pub const FILE_WAIT_MS: i64 = log_limits::FILE_WAIT_SECONDS * 1000;

// ---------------------------------------------------------------------------------------------
// The neighbours' values.

/// SettingsPort's values that a test sets; it names no UDPTarget and no TQSL, which the tests that
/// need them set in the real settings.
#[derive(Debug, Clone)]
pub struct SettingsValues {
    callsign: String,
    /// The shack's contest and the moment of its selection, absent together ('CL-063-10').
    pub selected_contest: Option<Contest>,
    pub contest_selected_at: Option<String>,
    /// None at first, so that nothing is uploaded.
    pub lotw_station_locations: Vec<LoTWStationLocation>,
}

#[derive(Clone)]
pub struct Settings(pub Rc<RefCell<SettingsValues>>);

impl SettingsSeam for Settings {
    fn callsign(&self) -> String {
        self.0.borrow().callsign.clone()
    }
    fn cabrillo_header(&self) -> CabrilloHeader {
        full_header()
    }
    fn udp_targets(&self) -> Vec<UDPTarget> {
        Vec::new()
    }
    fn tqsl_path(&self) -> Option<String> {
        None
    }
    fn lotw_station_locations(&self) -> Vec<LoTWStationLocation> {
        self.0.borrow().lotw_station_locations.clone()
    }
    fn selected_contest(&self) -> Option<Contest> {
        self.0.borrow().selected_contest.clone()
    }
    fn contest_selected_at(&self) -> Option<String> {
        self.0.borrow().contest_selected_at.clone()
    }
}

/// StationReportsPort::stationStatus of each OwnStation.
#[derive(Clone, Default)]
pub struct Reports(pub Rc<RefCell<Vec<bp::StationStatus>>>);

impl StationReportsSeam for Reports {
    fn station_statuses(&self) -> Vec<bp::StationStatus> {
        self.0.borrow().clone()
    }
}

/// An OwnStation's Status with values of its own.
pub fn status(letter: &str) -> bp::StationStatus {
    bp::StationStatus {
        station_letter: letter.into(),
        dial_frequency_hz: Some(14_074_000.0),
        operating_mode: bp::OperatingMode::Ft8,
        other_callsign: None,
        other_grid: None,
        report_sent: None,
        auto_on: false,
        on_air: false,
        decoding: false,
        rx_offset_hz: 1500.0,
        tx_offset_hz: 1200.0,
        callsign: SHACK_CALL.into(),
        grid_locator: SHACK_GRID.into(),
        activity_in_force: bp::Activity::None,
        message_to_send: None,
    }
}

/// The shack time, as Unix time in ms (UTC).
#[derive(Clone)]
pub struct ShackClock(pub SharedMs);

impl ShackTimeSeam for ShackClock {
    fn current_time(&self) -> CurrentTimeMs {
        CurrentTimeMs(self.0.get())
    }
}

/// The TimeThatHasPassed: a TestFake of the TwinPart of the clock, which the test steps.
#[derive(Clone)]
struct Passed(Rc<Cell<i64>>);

impl PassedTimeSeam for Passed {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.get())
    }
}

// ---------------------------------------------------------------------------------------------
// The readers.

/// The QSOKepts logAgainPort gave out, in the order given.
#[derive(Clone, Default)]
struct Controls(Rc<RefCell<Vec<QSOKept>>>);

impl ControlsSeam for Controls {
    fn log_again_answer(&mut self, _: LogAgainAnswer) {}
    fn qso_kept(&mut self, qso_kept: QSOKept) {
        self.0.borrow_mut().push(qso_kept);
    }
}

/// One out item of logFilePort.
#[derive(Debug, Clone, PartialEq)]
pub enum UiItem {
    Cabrillo(CabrilloFile),
    CabrilloRefused(CabrilloRefused),
    Adif(ADIFFile),
    Result(ImportResult),
    Refused(ImportRefused),
}

/// What logFilePort gave out, in the order given.
#[derive(Clone, Default)]
pub struct Ui(Rc<RefCell<Vec<UiItem>>>);

impl Ui {
    /// What was given since the last take.
    pub fn take(&self) -> Vec<UiItem> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}

impl ShackUISeam for Ui {
    fn cabrillo_file(&mut self, cabrillo_file: CabrilloFile) {
        self.0.borrow_mut().push(UiItem::Cabrillo(cabrillo_file));
    }
    fn cabrillo_refused(&mut self, cabrillo_refused: CabrilloRefused) {
        self.0
            .borrow_mut()
            .push(UiItem::CabrilloRefused(cabrillo_refused));
    }
    fn adif_file(&mut self, adif_file: ADIFFile) {
        self.0.borrow_mut().push(UiItem::Adif(adif_file));
    }
    fn import_result(&mut self, import_result: ImportResult) {
        self.0.borrow_mut().push(UiItem::Result(import_result));
    }
    fn import_refused(&mut self, import_refused: ImportRefused) {
        self.0.borrow_mut().push(UiItem::Refused(import_refused));
    }
}

/// The readers of the attributes the shack log owns, whose values the tests read themselves.
struct Readers;

impl ReadersSeam for Readers {
    fn changed(&mut self, _: ShackLogValue) {}
}

// ---------------------------------------------------------------------------------------------
// UDP.

/// The TestFake of the PC's UDP: each opening ends at once with a link, which takes every datagram,
/// sends none on any network and receives none.
struct Udp;

struct Opening;

struct Link;

impl UdpSeam for Udp {
    fn open(&mut self, _: &LinkOpening) -> Box<dyn UdpOpening> {
        Box::new(Opening)
    }
}

impl UdpOpening for Opening {
    fn ended(&mut self) -> Option<io::Result<Box<dyn UdpLink>>> {
        Some(Ok(Box::new(Link)))
    }
}

impl UdpLink for Link {
    fn send(&mut self, _: &[u8]) -> io::Result<()> {
        Ok(())
    }
    fn received(&mut self) -> Vec<Vec<u8>> {
        Vec::new()
    }
}

/// The Id of an OwnStation ('CL-040-01').
pub fn station_id(letter: &str) -> String {
    format!("{} - {letter}", protocol_values::INSTANCE_NAME)
}

// ---------------------------------------------------------------------------------------------
// TQSL and the upload file.

/// In place of TQSL and of the files for it, where a test has no TQSL simulator: such a test uploads
/// nothing, and an upload ends it, so that none reaches the PC's own TQSL.
struct NoUpload;

const UPLOADS: &str = "a test without the TQSL simulator uploads";

impl TqslSeam for NoUpload {
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>> {
        panic!("{UPLOADS}: {:?}", command.arguments)
    }
}

impl UploadFileSeam for NoUpload {
    fn write(&mut self, text: &str) -> Result<PathBuf, FileNotWritten> {
        panic!("{UPLOADS}: {text}")
    }
    fn remove(&mut self, path: &Path) -> io::Result<()> {
        panic!("{UPLOADS}: {}", path.display())
    }
}

/// The PC's random source: numbers of a fixed sequence, every value as likely. The sequence goes on
/// over the starts of a bench, as no PC gives the same numbers again after a start.
#[derive(Clone)]
struct Numbers(Rc<Cell<u32>>);

impl RandomSeam for Numbers {
    fn random_u32(&mut self) -> u32 {
        let next = self.0.get().wrapping_mul(1_664_525);
        self.0.set(next.wrapping_add(1_013_904_223));
        self.0.get()
    }
}

// ---------------------------------------------------------------------------------------------
// The TQSL simulator, which the PC's processes run for the shack log.

/// A station location no operator has: WSJT-RUST-TEST- and a UUID of this run.
pub fn station_location() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "WSJT-RUST-TEST-{:08x}-0000-4000-8000-{:012x}",
        std::process::id(),
        nanos as u64 & 0xffff_ffff_ffff
    )
}

/// The TQSL simulator as tqsl.exe in a folder of the test (simulators/tqsl_simulator.rs).
pub struct TqslSimulator {
    pub folder: TestFolder,
}

/// One run of the TQSL simulator: the arguments and the file it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulatorRun {
    arguments: Vec<String>,
    text: String,
}

impl SimulatorRun {
    pub fn uploads(&self) -> bool {
        self.arguments.iter().any(|a| a == "-u")
    }
    /// The argument behind this option.
    pub fn argument_of(&self, option: &str) -> Option<&str> {
        let at = self.arguments.iter().position(|a| a == option)?;
        self.arguments.get(at + 1).map(String::as_str)
    }
    /// The QSOs it was given, in their order.
    pub fn qsos(&self) -> Vec<Fields> {
        qsos_for_tqsl(&self.text)
    }
}

impl TqslSimulator {
    /// A copy of it whose control file holds these lines; without one TQSL signs every QSO and
    /// takes every upload.
    pub fn new(control: &str) -> TqslSimulator {
        let folder = TestFolder::new();
        let program = folder.join("tqsl.exe");
        std::fs::copy(env!("CARGO_BIN_EXE_tqsl-simulator"), program)
            .unwrap_or_else(|e| panic!("inconclusive: the TQSL simulator cannot be copied: {e}"));
        let simulator = TqslSimulator { folder };
        simulator.control(control);
        simulator
    }

    /// Its later runs go by these lines.
    pub fn control(&self, lines: &str) {
        let file = self.folder.join("tqsl-simulator-control.txt");
        std::fs::write(file, lines).expect("the control file");
    }

    pub fn program(&self) -> PathBuf {
        self.folder.join("tqsl.exe")
    }

    /// Its runs until now, in their order.
    pub fn runs(&self) -> Vec<SimulatorRun> {
        let read = |run: usize, name: &str| {
            let file = format!("tqsl-simulator-run-{run}-{name}");
            std::fs::read_to_string(self.folder.join(&file))
        };
        let recorded = (1..).map_while(|run| Some((run, read(run, "arguments.txt").ok()?)));
        recorded
            .map(|(run, arguments)| SimulatorRun {
                arguments: arguments.lines().map(String::from).collect(),
                text: read(run, "file.adi").expect("the file TQSL was given"),
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------
// The bench.

/// The shack log with its TestFakes. The folder of its records lasts as long as the bench, so a
/// restart finds what the run before kept.
pub struct Bench {
    log: Option<ShackLog>,
    /// SettingsPort::runDirectory, of which the entry point makes the LogFolder.
    pub folder: Rc<TestFolder>,
    pub settings: Settings,
    pub reports: Reports,
    pub clock: ShackClock,
    passed: Passed,
    controls: Controls,
    numbers: Numbers,
    pub ui: Ui,
    /// The PC's own fillers in place of TestFakes, for the tests on a simulator.
    pub pc: PcSeams,
}

/// Gives a test's own fillers of the seams of the store, of TQSL and of the files for it.
pub type OwnSeams = Rc<
    dyn Fn() -> (
        Box<dyn StoreSeam>,
        Box<dyn TqslSeam>,
        Box<dyn UploadFileSeam>,
    ),
>;

/// Which seams the PC, the test or a real neighbour fills at the next start.
#[derive(Clone, Default)]
pub struct PcSeams {
    /// OperatingSystemUdp in place of the UDP TestFake.
    pub udp: bool,
    /// OperatingSystemTqsl, and an UploadFolder on this folder, in place of NoUpload.
    pub tqsl_upload_folder: Option<PathBuf>,
    /// The test's own in place of the LogFolder, of TQSL and of the files for it.
    pub own: Option<OwnSeams>,
    /// The real settings in place of their TestFake.
    settings: Option<Rc<real::RealSettings>>,
    /// The real ShackTime in place of the TestFake of the shack time.
    shack_time: Option<Rc<RefCell<wsjt_rust_shacktime::ShackTime>>>,
}

impl Bench {
    /// The bench with the real settings and the real ShackTime, whose PC clock is the bench's
    /// shack time; the operator's values given, udpTargets empty.
    pub fn with_real_neighbours(values: Vec<wsjt_rust_settings::SettingChange>) -> Bench {
        let mut b = Bench::unstarted();
        let shack_time = real::shack_time(b.clock.0.clone());
        let settings = real::RealSettings::start(shack_time.clone(), b.folder.path(), values);
        b.pc.settings = Some(settings);
        b.pc.shack_time = Some(shack_time);
        b
    }

    /// The real settings of the bench.
    pub fn real_settings(&self) -> Rc<real::RealSettings> {
        self.pc.settings.clone().expect("the real settings")
    }

    /// The TestFakes, before the shack log starts: one OwnStation A, the shack time two hours after
    /// T0, no contest selected, and the run's directory the bench's folder.
    pub fn unstarted() -> Bench {
        Bench {
            log: None,
            folder: Rc::new(TestFolder::new()),
            settings: Settings(Rc::new(RefCell::new(SettingsValues {
                callsign: SHACK_CALL.into(),
                selected_contest: None,
                contest_selected_at: None,
                lotw_station_locations: Vec::new(),
            }))),
            reports: Reports(Rc::new(RefCell::new(vec![status("A")]))),
            clock: ShackClock(SharedMs::new(T0 + 120 * MINUTE_MS)),
            passed: Passed(Rc::new(Cell::new(1_000_000))),
            controls: Controls::default(),
            numbers: Numbers(Rc::new(Cell::new(7))),
            ui: Ui::default(),
            pc: PcSeams::default(),
        }
    }

    /// The shack log at the shack's start, with no log file in its runDirectory.
    pub fn started() -> Bench {
        let mut b = Bench::unstarted();
        b.start();
        b
    }

    /// The shack log started, with these QSOs of OwnStation A kept in this run; what went to the
    /// controls until then is forgotten.
    #[track_caller]
    pub fn keeping(qsos: &[CompletedQSO]) -> Bench {
        let mut b = Bench::started();
        for q in qsos {
            b.complete("A", q.clone());
        }
        assert_eq!(b.kept().len(), qsos.len(), "each QSO of the test is kept");
        b.controls.0.borrow_mut().clear();
        b
    }

    /// The LogFolder the entry point makes of the runDirectory.
    fn log_folder(&self) -> LogFolder {
        LogFolder::new(self.folder.path().to_path_buf())
    }

    /// The path of the file of the callsign log of SHACK_CALL.
    pub fn log_file(&self) -> PathBuf {
        self.file_of(SHACK_CALL)
    }

    /// The path of the file of the callsign log of this callsign.
    pub fn file_of(&self, callsign: &str) -> PathBuf {
        let file = ShackLogFile::OfCallsign(callsign.into());
        self.log_folder().path(&file)
    }

    /// The path of the log file without a callsign.
    pub fn file_without_callsign(&self) -> PathBuf {
        self.log_folder().path(&ShackLogFile::WithoutCallsign)
    }

    /// Puts a file of the callsign log of `callsign` in the present form there, with these records.
    pub fn put_log(&self, callsign: &str, records: &[ShackLogRecord]) {
        std::fs::write(self.file_of(callsign), kept_text(records)).expect("a file of the test");
    }

    /// The settings' callsign, which counts from the next start.
    pub fn set_callsign(&self, callsign: &str) {
        self.settings.0.borrow_mut().callsign = callsign.into();
    }

    /// The shack ends and starts again with this callsign in the settings.
    pub fn restart_as(&mut self, callsign: &str) {
        self.set_callsign(callsign);
        self.restart();
    }

    /// Starts the shack log, which reads its log file.
    pub fn start(&mut self) {
        assert!(self.log.is_none(), "one shack log at a time");
        let mut seams = ShackLogSeams {
            settings: match &self.pc.settings {
                Some(real) => Box::new(real_port::RealSettingsPort(real.clone())),
                None => Box::new(self.settings.clone()),
            },
            station_reports: Box::new(self.reports.clone()),
            shack_time: match &self.pc.shack_time {
                Some(real) => Box::new(real.clone()),
                None => Box::new(self.clock.clone()),
            },
            passed_time: Box::new(self.passed.clone()),
            controls: Box::new(self.controls.clone()),
            shack_ui: Box::new(self.ui.clone()),
            readers: Box::new(Readers),
            store: Box::new(self.log_folder()),
            udp: match self.pc.udp {
                true => Box::new(OperatingSystemUdp::new()),
                false => Box::new(Udp),
            },
            tqsl: match &self.pc.tqsl_upload_folder {
                Some(_) => Box::new(OperatingSystemTqsl::new()),
                None => Box::new(NoUpload),
            },
            upload_file: match &self.pc.tqsl_upload_folder {
                Some(folder) => Box::new(UploadFolder::new(folder.clone())),
                None => Box::new(NoUpload),
            },
            random: Box::new(self.numbers.clone()),
            program_version: "0.1.0-test".into(),
        };
        if let Some(own) = &self.pc.own {
            (seams.store, seams.tqsl, seams.upload_file) = own();
        }
        self.log = Some(ShackLog::new(seams));
    }

    /// The shack has ended: the entry point drops the shack log; then a new start.
    pub fn restart(&mut self) {
        self.stop();
        self.start();
    }

    /// The shack log is dropped as the entry point drops it.
    pub fn stop(&mut self) {
        self.log = None;
    }

    pub fn log(&mut self) -> &mut ShackLog {
        self.log.as_mut().expect("the shack log runs")
    }

    pub fn run(&mut self) {
        self.log().run();
    }

    /// Lets `ms` of time pass, on the passed time and the shack time alike, with a `run` at
    /// least every RUN_INTERVAL_MS.
    pub fn wait(&mut self, ms: i64) {
        let step = ShackLog::RUN_INTERVAL_MS as i64;
        let mut left = ms;
        while left > 0 {
            let now = left.min(step);
            self.passed.0.set(self.passed.0.get() + now);
            self.clock.0.set(self.clock.0.get() + now);
            left -= now;
            self.run();
        }
    }

    /// Lets `ms` pass at the pace of the PC's clock, for a neighbour outside the test's process.
    pub fn wait_real(&mut self, ms: i64) {
        let step = ShackLog::RUN_INTERVAL_MS as i64;
        let mut left = ms;
        while left > 0 {
            std::thread::sleep(std::time::Duration::from_millis(step as u64));
            self.wait(step.min(left));
            left -= step;
        }
    }

    /// An OwnStation's QSO hands over a CompletedQSO.
    pub fn complete(&mut self, letter: &str, qso: CompletedQSO) {
        self.log().completed_qso(letter.into(), qso);
    }

    /// The records of an OwnStation's QSOs as the shack log keeps them.
    pub fn records(&mut self) -> Vec<ShackLogRecord> {
        self.log().records().to_vec()
    }

    /// The QSOKepts since the shack log started, as LogQSOs.
    pub fn kept(&self) -> Vec<LogQSO> {
        let kept = self.controls.0.borrow();
        kept.iter().map(|k| k.qso.clone()).collect()
    }

    /// The text of an ExportLog's ADIFFile.
    #[track_caller]
    pub fn export_text(&mut self) -> String {
        self.ui.take();
        self.log().export_log(ExportLog);
        match self.ui.take().as_slice() {
            [UiItem::Adif(file)] => file.text.clone(),
            other => panic!("one ADIFFile: {other:?}"),
        }
    }

    /// A LogImport of the bytes of a file; its answer, none while it waits for a locked file.
    pub fn import(&mut self, file: &[u8]) -> Vec<UiItem> {
        self.ui.take();
        self.log().log_import(LogImport {
            file: file.to_vec(),
        });
        self.ui.take()
    }
}

/// The file as another program has it open: others read it, and until this is dropped Windows lets
/// nobody replace it, so that a write of the shack log finds it locked.
#[cfg(windows)]
pub fn open_in_another_program(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    /// FILE_SHARE_READ and FILE_SHARE_WRITE of CreateFileW, without FILE_SHARE_DELETE.
    const READ_AND_WRITTEN_NOT_REPLACED: u32 = 1 | 2;
    let mut options = std::fs::OpenOptions::new();
    let options = options.read(true).share_mode(READ_AND_WRITTEN_NOT_REPLACED);
    options.open(path).expect("the file opened by the test")
}

/// The LogQSO the controls get of a CompletedQSO of an OwnStation.
pub fn log_qso(letter: &str, q: &CompletedQSO) -> LogQSO {
    LogQSO {
        contact_id: q.app_wsjtrust_contact_id.clone(),
        station_letter: letter.into(),
        call: q.call.clone(),
        qso_date: q.qso_date.clone(),
        time_on: q.time_on.clone(),
    }
}

/// A contest of the tests whose QSOs are logged with `adif` ('CL-085-02': its adifContestId,
/// else its id).
pub fn contest(id: &str, adif: Option<&str>) -> Contest {
    let mut c = wsjt_rust_settings::contest_table()[0].clone();
    c.id = id.into();
    c.adif_contest_id = adif.map(String::from);
    c.name = format!("Contest {id}");
    c
}
