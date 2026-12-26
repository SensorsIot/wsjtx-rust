//! The TestFakes of the shack log's CodeSeams and a bench that starts the part with them.
//!
//! Each TestFake is built from the interface the SysmlModel gives its port
//! (docs/sysml/shacklog/ShackLog.sysml): it keeps the promises of the neighbour it stands for,
//! records what the shack log gives it and lets a test inject the failures the model names. The
//! store is the product's LogFolder on a folder of the test's own, behind a TestFake that answers
//! as for a locked file or with a failure where the test asks. No TestFake reaches the network,
//! TQSL or a file outside the test's folder.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod adif;
pub mod folder;
pub mod import;
pub mod real;
pub mod wire;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::Arc;

use wsjt_rust_bandpicture as bp;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::{CabrilloHeader, Contest, LoTWStationLocation, UDPMessage, UDPTarget};
use wsjt_rust_shacklog::*;
use wsjt_rust_shacktime::CurrentTimeMs;

use adif::*;
use folder::TestFolder;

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

/// A port of the tests' UDPTargets: never 2237, and the UDP TestFake reaches no network anyway.
pub const TARGET_PORT: i64 = 52_001;

/// LogLimits::fileWaitSeconds in ms.
pub const FILE_WAIT_MS: i64 = log_limits::FILE_WAIT_SECONDS * 1000;

// ---------------------------------------------------------------------------------------------
// The neighbours' values.

/// SettingsPort's values the shack log reads.
#[derive(Debug, Clone)]
pub struct SettingsValues {
    pub callsign: String,
    pub cabrillo_header: CabrilloHeader,
    pub udp_targets: Vec<UDPTarget>,
    pub tqsl_path: Option<String>,
    pub lotw_station_locations: Vec<LoTWStationLocation>,
    /// The shack's contest and the moment of its selection, absent together ('CL-063-10').
    pub selected_contest: Option<Contest>,
    pub contest_selected_at: Option<String>,
}

#[derive(Clone)]
pub struct Settings(pub Rc<RefCell<SettingsValues>>);

impl SettingsSeam for Settings {
    fn callsign(&self) -> String {
        self.0.borrow().callsign.clone()
    }
    fn cabrillo_header(&self) -> CabrilloHeader {
        self.0.borrow().cabrillo_header.clone()
    }
    fn udp_targets(&self) -> Vec<UDPTarget> {
        self.0.borrow().udp_targets.clone()
    }
    fn tqsl_path(&self) -> Option<String> {
        self.0.borrow().tqsl_path.clone()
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

/// The shack's binds: Auto of each station.
#[derive(Debug, Clone, Default)]
pub struct ShackBinds {
    pub auto_on: Vec<bool>,
}

#[derive(Clone, Default)]
pub struct Shack(pub Rc<RefCell<ShackBinds>>);

impl ShackSeam for Shack {
    fn auto_on_at_stations(&self) -> Vec<bool> {
        self.0.borrow().auto_on.clone()
    }
}

/// StationReportsPort::stationStatus of each station.
#[derive(Clone, Default)]
pub struct Reports(pub Rc<RefCell<Vec<bp::StationStatus>>>);

impl StationReportsSeam for Reports {
    fn station_statuses(&self) -> Vec<bp::StationStatus> {
        self.0.borrow().clone()
    }
}

/// A station's Status with values of its own.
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

/// A time in ms that the test moves, read from any thread.
#[derive(Clone)]
pub struct SharedMs(Arc<AtomicI64>);

impl SharedMs {
    pub fn get(&self) -> i64 {
        self.0.load(SeqCst)
    }
    pub fn set(&self, ms: i64) {
        self.0.store(ms, SeqCst);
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

/// The time that has passed: a TestFake of the TwinPart of the clock, which the test steps.
#[derive(Clone)]
pub struct Passed(pub Rc<Cell<i64>>);

impl PassedTimeSeam for Passed {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.get())
    }
}

// ---------------------------------------------------------------------------------------------
// The readers.

/// What logAgainPort gave out, in the order given.
#[derive(Clone, Default)]
pub struct Controls {
    pub answers: Rc<RefCell<Vec<LogAgainAnswer>>>,
    pub kept: Rc<RefCell<Vec<QSOKept>>>,
}

impl ControlsSeam for Controls {
    fn log_again_answer(&mut self, log_again_answer: LogAgainAnswer) {
        self.answers.borrow_mut().push(log_again_answer);
    }
    fn qso_kept(&mut self, qso_kept: QSOKept) {
        self.kept.borrow_mut().push(qso_kept);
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
pub struct Ui(pub Rc<RefCell<Vec<UiItem>>>);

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

/// The changes of the attributes the shack log owns, in the order told.
#[derive(Clone, Default)]
pub struct Readers(pub Rc<RefCell<Vec<ShackLogValue>>>);

impl ReadersSeam for Readers {
    fn changed(&mut self, value: ShackLogValue) {
        self.0.borrow_mut().push(value);
    }
}

// ---------------------------------------------------------------------------------------------
// The store.

/// What the store answers to each call until the test says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoreAnswer {
    /// As the product's LogFolder answers.
    #[default]
    Product,
    /// Another program has the log file locked, or the new file that takes its place.
    Locked,
    /// The call fails and leaves the file as it is.
    Failed,
    /// The copy of the log file cannot be kept, which leaves the file as it is; every call that
    /// keeps none is answered as the product's LogFolder answers.
    CopyNotKept,
    /// The file is read as ever; each write of it, and the keeping aside, fails and leaves it.
    NotWritten,
}

#[derive(Clone, Default)]
pub struct StoreControl {
    answer: Rc<Cell<StoreAnswer>>,
    /// The answers for one file each, before the one for all.
    answers_at: Rc<RefCell<HashMap<ShackLogFile, StoreAnswer>>>,
    /// The files the calls named, in their order.
    called: Rc<RefCell<Vec<ShackLogFile>>>,
    writes: Rc<Cell<usize>>,
}

impl StoreControl {
    /// The answer for every file that has none of its own. The list of the files is answered as
    /// the product's LogFolder answers it.
    pub fn answers(&self, answer: StoreAnswer) {
        self.answer.set(answer);
    }
    /// The answer for this file alone, until `answers_at` says another.
    pub fn answers_at(&self, file: &ShackLogFile, answer: StoreAnswer) {
        self.answers_at.borrow_mut().insert(file.clone(), answer);
    }
    fn answer_at(&self, file: &ShackLogFile) -> StoreAnswer {
        let own = self.answers_at.borrow().get(file).copied();
        own.unwrap_or(self.answer.get())
    }
    /// The number of calls, reads and writes alike.
    pub fn calls(&self) -> usize {
        self.called.borrow().len()
    }
    /// The number of calls for this file.
    pub fn calls_at(&self, file: &ShackLogFile) -> usize {
        self.called.borrow().iter().filter(|f| *f == file).count()
    }
    /// The number of writes asked for.
    pub fn writes(&self) -> usize {
        self.writes.get()
    }
}

/// The product's LogFolder behind the TestFake of the store's failures.
pub struct Store {
    pub control: StoreControl,
    pub inner: LogFolder,
}

impl Store {
    fn called(&self, file: &ShackLogFile) -> Result<(), StoreError> {
        self.control.called.borrow_mut().push(file.clone());
        match self.control.answer_at(file) {
            StoreAnswer::Product | StoreAnswer::CopyNotKept | StoreAnswer::NotWritten => Ok(()),
            StoreAnswer::Locked => Err(StoreError::Locked),
            StoreAnswer::Failed => Err(refused()),
        }
    }
    fn written(&self, file: &ShackLogFile) -> Result<(), StoreError> {
        self.control.writes.set(self.control.writes.get() + 1);
        self.called(file)?;
        match self.control.answer_at(file) {
            StoreAnswer::NotWritten => Err(refused()),
            _ => Ok(()),
        }
    }
}

fn refused() -> StoreError {
    StoreError::Failed(io::ErrorKind::PermissionDenied.into())
}

impl StoreSeam for Store {
    fn path(&self, file: &ShackLogFile) -> PathBuf {
        self.inner.path(file)
    }
    fn callsigns(&mut self) -> Result<Vec<String>, StoreError> {
        self.inner.callsigns()
    }
    fn read(&mut self, file: &ShackLogFile) -> Result<Option<Vec<u8>>, StoreError> {
        self.called(file)?;
        self.inner.read(file)
    }
    fn create(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError> {
        self.written(file)?;
        self.inner.create(file, content)
    }
    fn replace(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError> {
        self.written(file)?;
        self.inner.replace(file, content)
    }
    fn replace_with_copy(
        &mut self,
        file: &ShackLogFile,
        content: &[u8],
        form: i64,
    ) -> Result<(), StoreError> {
        self.written(file)?;
        if self.control.answer_at(file) == StoreAnswer::CopyNotKept {
            return Err(refused());
        }
        self.inner.replace_with_copy(file, content, form)
    }
    fn keep_aside(&mut self, waiting: Option<&[u8]>) -> Result<(), StoreError> {
        self.written(&ShackLogFile::WithoutCallsign)?;
        self.inner.keep_aside(waiting)
    }
}

// ---------------------------------------------------------------------------------------------
// UDP.

#[derive(Debug, Clone, PartialEq)]
pub enum UdpEvent {
    Opened(usize, LinkOpening),
    Sent(usize, Vec<u8>),
    Closed(usize),
}

/// A UDPTarget as the UDP TestFake tells them apart: its address and its port.
pub type Endpoint = (String, i64);

/// The endpoint of a UDPTarget.
pub fn endpoint(address: &str, port: i64) -> Endpoint {
    (address.to_string(), port)
}

fn endpoint_of(opening: &LinkOpening) -> Endpoint {
    (opening.address.clone(), i64::from(opening.port))
}

#[derive(Debug, Default)]
pub struct UdpState {
    pub events: Vec<UdpEvent>,
    /// Each opening begun, in order, whether it has ended or not.
    pub begun: Vec<LinkOpening>,
    /// The endpoints whose opening has not ended while they stand here, as a host name whose
    /// lookup has not answered.
    pub pending: Vec<Endpoint>,
    /// The endpoints whose link cannot be opened.
    pub refuse_open: Vec<Endpoint>,
    /// The endpoints to which a datagram cannot be sent.
    pub fail_send: Vec<Endpoint>,
    /// The endpoint of each link, by its number.
    pub links: Vec<Endpoint>,
    /// What arrives on each link next, by its number.
    pub incoming: HashMap<usize, Vec<Vec<u8>>>,
}

/// The TestFake of the PC's UDP: it records each opening, link, datagram and closing, ends an
/// opening at once or when the test lets it, and gives a link the datagrams a test puts there.
/// It sends nothing on any network.
#[derive(Clone, Default)]
pub struct Udp(pub Rc<RefCell<UdpState>>);

struct Link {
    number: usize,
    udp: Udp,
}

/// One opening of the UDP TestFake: it has ended unless its endpoint is pending.
struct Opening {
    opening: LinkOpening,
    udp: Udp,
    ended: bool,
}

impl UdpSeam for Udp {
    fn open(&mut self, opening: &LinkOpening) -> Box<dyn UdpOpening> {
        self.0.borrow_mut().begun.push(opening.clone());
        Box::new(Opening {
            opening: opening.clone(),
            udp: self.clone(),
            ended: false,
        })
    }
}

impl UdpOpening for Opening {
    fn ended(&mut self) -> Option<io::Result<Box<dyn UdpLink>>> {
        assert!(!self.ended, "an opening is asked no more after its end");
        let key = endpoint_of(&self.opening);
        let mut s = self.udp.0.borrow_mut();
        if s.pending.contains(&key) {
            return None;
        }
        self.ended = true;
        if s.refuse_open.contains(&key) {
            return Some(Err(io::Error::other("the link cannot be opened")));
        }
        let number = s.links.len();
        s.links.push(key);
        s.events
            .push(UdpEvent::Opened(number, self.opening.clone()));
        Some(Ok(Box::new(Link {
            number,
            udp: self.udp.clone(),
        })))
    }
}

impl UdpLink for Link {
    fn send(&mut self, datagram: &[u8]) -> io::Result<()> {
        let mut s = self.udp.0.borrow_mut();
        if s.fail_send.contains(&s.links[self.number]) {
            return Err(io::Error::other("it cannot be sent"));
        }
        s.events
            .push(UdpEvent::Sent(self.number, datagram.to_vec()));
        Ok(())
    }
    fn received(&mut self) -> Vec<Vec<u8>> {
        let mut s = self.udp.0.borrow_mut();
        s.incoming.remove(&self.number).unwrap_or_default()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let mut s = self.udp.0.borrow_mut();
        s.events.push(UdpEvent::Closed(self.number));
    }
}

/// Another UDP, passed through unchanged, which counts the datagrams its links give the shack log:
/// the sign that a datagram sent to it has been taken.
pub struct TakenUdp {
    pub inner: Box<dyn UdpSeam>,
    pub taken: Rc<Cell<usize>>,
}

struct TakenOpening(Box<dyn UdpOpening>, Rc<Cell<usize>>);

struct TakenLink(Box<dyn UdpLink>, Rc<Cell<usize>>);

impl UdpSeam for TakenUdp {
    fn open(&mut self, opening: &LinkOpening) -> Box<dyn UdpOpening> {
        let opening = self.inner.open(opening);
        Box::new(TakenOpening(opening, self.taken.clone()))
    }
}

impl UdpOpening for TakenOpening {
    fn ended(&mut self) -> Option<io::Result<Box<dyn UdpLink>>> {
        let link = self.0.ended()?;
        Some(link.map(|link| Box::new(TakenLink(link, self.1.clone())) as Box<dyn UdpLink>))
    }
}

impl UdpLink for TakenLink {
    fn send(&mut self, datagram: &[u8]) -> io::Result<()> {
        self.0.send(datagram)
    }
    fn received(&mut self) -> Vec<Vec<u8>> {
        let datagrams = self.0.received();
        self.1.set(self.1.get() + datagrams.len());
        datagrams
    }
}

impl Udp {
    pub fn events(&self) -> Vec<UdpEvent> {
        self.0.borrow().events.clone()
    }

    /// The links opened, each with what it opened with.
    pub fn openings(&self) -> Vec<LinkOpening> {
        let events = self.events();
        events
            .into_iter()
            .filter_map(|e| match e {
                UdpEvent::Opened(_, o) => Some(o),
                _ => None,
            })
            .collect()
    }

    /// Every datagram sent, with its link, read.
    pub fn datagrams(&self) -> Vec<(usize, wire::Datagram)> {
        let events = self.events();
        events
            .into_iter()
            .filter_map(|e| match e {
                UdpEvent::Sent(link, bytes) => Some((link, wire::read_sent(&bytes))),
                _ => None,
            })
            .collect()
    }

    /// The datagrams sent on one link, read.
    pub fn on_link(&self, link: usize) -> Vec<wire::Datagram> {
        let all = self.datagrams();
        all.into_iter()
            .filter(|(l, _)| *l == link)
            .map(|(_, d)| d)
            .collect()
    }

    /// The kinds and Ids of the datagrams sent on one link.
    pub fn kinds_on(&self, link: usize) -> Vec<(String, String)> {
        let on = self.on_link(link);
        on.iter()
            .map(|d| (d.kind().to_string(), d.id.clone()))
            .collect()
    }

    /// Forgets what was recorded until now.
    pub fn clear(&self) {
        self.0.borrow_mut().events.clear();
    }

    /// The links open now: opened and not closed.
    pub fn open_links(&self) -> Vec<usize> {
        let mut open = Vec::new();
        for e in self.events() {
            match e {
                UdpEvent::Opened(n, _) => open.push(n),
                UdpEvent::Closed(n) => open.retain(|o| *o != n),
                UdpEvent::Sent(..) => {}
            }
        }
        open
    }

    /// A datagram arrives on a link.
    pub fn arrive(&self, link: usize, bytes: Vec<u8>) {
        let mut s = self.0.borrow_mut();
        s.incoming.entry(link).or_default().push(bytes);
    }

    /// Ends the openings to this endpoint at the next time they are asked.
    pub fn resolve(&self, at: &Endpoint) {
        self.0.borrow_mut().pending.retain(|p| p != at);
    }

    /// The openings begun.
    pub fn begun(&self) -> Vec<LinkOpening> {
        self.0.borrow().begun.clone()
    }
}

/// A UDPTarget at a unicast address of the tests.
pub fn target(address: &str, messages: &[UDPMessage]) -> UDPTarget {
    UDPTarget {
        address: address.into(),
        port: TARGET_PORT,
        enabled: true,
        messages: messages.to_vec(),
        multicast_ttl: 1,
        multicast_interface: None,
    }
}

/// The Id of a station ('CL-040-01').
pub fn station_id(letter: &str) -> String {
    format!("{} - {letter}", protocol_values::INSTANCE_NAME)
}

// ---------------------------------------------------------------------------------------------
// TQSL and the upload file.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TqslEnd {
    /// TQSL cannot be started.
    NotFound,
    /// It ends once this much time has passed from its start, with the exit code of what it did:
    /// 0 for every QSO signed, 9 for some and 8 for none.
    Done { after_ms: i64 },
    /// It ends then with this exit code.
    Exit { after_ms: i64, code: i32 },
    /// It does not end until it is ended.
    NoEnd,
}

/// How the runs of TQSL of one kind end.
#[derive(Debug)]
pub struct TqslEnds {
    pub end: TqslEnd,
    /// How the next ones end, the first one first, before `end` holds again.
    pub next: VecDeque<TqslEnd>,
}

impl TqslEnds {
    fn done_after_2_s() -> TqslEnds {
        TqslEnds {
            end: TqslEnd::Done { after_ms: 2000 },
            next: VecDeque::new(),
        }
    }
}

/// The signed file that a run which signs leaves when it ends with 0 or 9.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignedFile {
    /// The QSOs TQSL signed, in its form.
    OfTheQSOs,
    /// These bytes.
    Of(Vec<u8>),
    /// None.
    Missing,
    /// One the PC cannot read.
    CannotBeRead,
}

#[derive(Debug)]
pub struct TqslState {
    /// The ends of the runs that sign and upload nothing.
    pub sign: TqslEnds,
    /// The ends of the runs that upload.
    pub upload: TqslEnds,
    /// The calls TQSL cannot sign.
    pub left_out: Vec<String>,
    /// TQSL writes 00 for the seconds of every QSO.
    pub no_seconds: bool,
    /// Each QSO signed stands twice in the signed file.
    pub twice: bool,
    pub signed_file: SignedFile,
    pub commands: Vec<TqslCommand>,
    /// The passed time of each start.
    pub started_at: Vec<i64>,
    /// The calls of TqslProcess::end.
    pub ended: usize,
    /// Whether a process runs now.
    pub running: bool,
}

/// The TestFake of TQSL's running: it starts nothing; its process ends as the test says. It reads
/// the ADIF file its command names from the TestFake of the files, and there it leaves the signed
/// file: whole after exit code 0 or 9, a part of one when it is ended.
#[derive(Clone)]
pub struct Tqsl {
    pub state: Rc<RefCell<TqslState>>,
    pub passed: Passed,
    pub files: UploadFile,
}

struct TqslRun {
    tqsl: Tqsl,
    started_at: i64,
    end: TqslEnd,
    /// Where it writes the signed file; none for a run that uploads.
    signed_path: Option<PathBuf>,
    /// The exit code of what it does, and the signed file.
    done: (i32, SignedFile),
    ended_by_shack_log: bool,
}

/// The band TQSL signs a record of the tests with: its band, else that of its frequency; without
/// both it signs none.
fn band_for_tqsl(r: &ShackLogRecord) -> Option<String> {
    let of_freq = || r.freq.as_ref().filter(|f| f.starts_with("14."));
    let band = r.band.clone();
    band.or_else(|| of_freq().map(|_| "20m".into()))
}

impl TqslState {
    /// The exit code TQSL has for these records, and their signed file.
    fn signed(&self, records: &[ShackLogRecord]) -> (i32, SignedFile) {
        let mut content = signed_head(SHACK_CALL);
        let mut signed = 0;
        for r in records {
            let Some(band) = band_for_tqsl(r).filter(|_| !self.left_out.contains(&r.call)) else {
                continue;
            };
            signed += 1;
            for _ in 0..if self.twice { 2 } else { 1 } {
                content += &signed_contact(r, &band, self.no_seconds);
            }
        }
        let code = match signed {
            0 => 8,
            _ if signed == records.len() => 0,
            _ => 9,
        };
        let file = match &self.signed_file {
            SignedFile::OfTheQSOs => SignedFile::Of(gzip(&[content.as_bytes()])),
            other => other.clone(),
        };
        (code, file)
    }
}

/// These members of a gzip, one behind the other.
pub fn gzip(members: &[&[u8]]) -> Vec<u8> {
    let mut all = Vec::new();
    for member in members {
        let mut encoder = flate2::write::GzEncoder::new(&mut all, flate2::Compression::fast());
        encoder.write_all(member).expect("a member of the gzip");
        encoder.finish().expect("a member of the gzip");
    }
    all
}

/// The argument of TQSL behind this option.
pub fn argument_of(command: &TqslCommand, option: &str) -> Option<String> {
    let mut after = command.arguments.iter().skip_while(|a| *a != option);
    after.nth(1).map(|a| a.to_string_lossy().into_owned())
}

/// Whether this run of TQSL uploads.
pub fn uploads(command: &TqslCommand) -> bool {
    command.arguments.iter().any(|a| a == "-u")
}

impl TqslSeam for Tqsl {
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>> {
        let mut s = self.state.borrow_mut();
        s.commands.push(command.clone());
        let ends = match uploads(command) {
            true => &mut s.upload,
            false => &mut s.sign,
        };
        let end = ends.next.pop_front().unwrap_or(ends.end);
        if end == TqslEnd::NotFound {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no TQSL"));
        }
        let started_at = self.passed.0.get();
        s.started_at.push(started_at);
        s.running = true;
        let file = command.arguments.last().map(PathBuf::from);
        let text = file.and_then(|f| self.files.text_at(&f));
        let records = text.map(|t| records_for_tqsl(&t)).unwrap_or_default();
        let done = s.signed(&records);
        let signed_path = argument_of(command, "-o").map(PathBuf::from);
        Ok(Box::new(TqslRun {
            tqsl: self.clone(),
            started_at,
            end,
            signed_path: signed_path.filter(|_| !uploads(command)),
            done,
            ended_by_shack_log: false,
        }))
    }
}

impl TqslRun {
    /// Leaves this signed file where its command says, once.
    fn leave(&mut self, file: SignedFile) {
        if let Some(path) = self
            .signed_path
            .take()
            .filter(|_| file != SignedFile::Missing)
        {
            let mut files = self.tqsl.files.0.borrow_mut();
            files.signed.push((path, file));
        }
    }
}

impl TqslProcess for TqslRun {
    fn exit_code(&mut self) -> Option<i32> {
        let (after_ms, code) = match self.end {
            _ if self.ended_by_shack_log => return Some(1),
            TqslEnd::Done { after_ms } => (after_ms, self.done.0),
            TqslEnd::Exit { after_ms, code } => (after_ms, code),
            TqslEnd::NotFound | TqslEnd::NoEnd => return None,
        };
        if self.tqsl.passed.0.get() < self.started_at + after_ms {
            return None;
        }
        self.tqsl.state.borrow_mut().running = false;
        if [0, 9].contains(&code) {
            self.leave(self.done.1.clone());
        }
        Some(code)
    }
    fn end(&mut self) {
        {
            let mut s = self.tqsl.state.borrow_mut();
            s.ended += 1;
            s.running = false;
        }
        self.leave(SignedFile::Of(b"a part".to_vec()));
        self.ended_by_shack_log = true;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadWrite {
    Written,
    /// It cannot be written whole; with `part`, a part of it stands.
    NotWritten {
        part: bool,
    },
}

#[derive(Debug)]
pub struct UploadState {
    pub write: UploadWrite,
    /// How the next writes end, the first one first, before `write` holds again.
    pub next_writes: VecDeque<UploadWrite>,
    /// Each file written whole, with its text.
    pub written: Vec<(PathBuf, String)>,
    /// Each file that stands not written whole.
    pub parts: Vec<PathBuf>,
    /// Each signed file TQSL has left.
    pub signed: Vec<(PathBuf, SignedFile)>,
    /// The paths of the signed files asked for.
    pub read: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
}

/// The TestFake of the files of an upload: it keeps the text, gives each file a path of its own,
/// with an extension and no signed file beside it, and has what TQSL's TestFake leaves.
#[derive(Clone)]
pub struct UploadFile(pub Rc<RefCell<UploadState>>);

impl UploadFile {
    /// The files that stand now, the signed ones among them.
    pub fn standing(&self) -> Vec<PathBuf> {
        let s = self.0.borrow();
        let written = s.written.iter().map(|(p, _)| p.clone());
        let signed = s.signed.iter().map(|(p, _)| p.clone());
        let all = written.chain(s.parts.clone()).chain(signed);
        all.filter(|p| !s.removed.contains(p)).collect()
    }
    /// The text of the file at this path while it stands.
    fn text_at(&self, path: &Path) -> Option<String> {
        let s = self.0.borrow();
        let stands = !s.removed.iter().any(|p| p == path);
        let at = s.written.iter().find(|(p, _)| p == path && stands);
        at.map(|(_, text)| text.clone())
    }
    pub fn texts(&self) -> Vec<String> {
        self.0
            .borrow()
            .written
            .iter()
            .map(|(_, t)| t.clone())
            .collect()
    }
}

impl UploadFileSeam for UploadFile {
    fn write(&mut self, text: &str) -> Result<PathBuf, FileNotWritten> {
        let mut s = self.0.borrow_mut();
        let n = s.written.len() + s.parts.len();
        let path = PathBuf::from(format!("upload-{n}.adi"));
        match s.next_writes.pop_front().unwrap_or(s.write) {
            UploadWrite::Written => {
                s.written.push((path.clone(), text.to_string()));
                Ok(path)
            }
            UploadWrite::NotWritten { part } => {
                if part {
                    s.parts.push(path.clone());
                }
                Err(FileNotWritten {
                    path: part.then_some(path),
                    error: io::Error::other("the disk is full"),
                })
            }
        }
    }
    fn read_signed(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        let mut s = self.0.borrow_mut();
        s.read.push(path.to_path_buf());
        let stands = !s.removed.iter().any(|p| p == path);
        match s.signed.iter().rfind(|(p, _)| p == path && stands) {
            Some((_, SignedFile::Of(bytes))) => Ok(bytes.clone()),
            Some((_, SignedFile::CannotBeRead)) => Err(io::ErrorKind::PermissionDenied.into()),
            _ => Err(io::ErrorKind::NotFound.into()),
        }
    }
    fn remove(&mut self, path: &Path) -> io::Result<()> {
        self.0.borrow_mut().removed.push(path.to_path_buf());
        Ok(())
    }
}

/// The PC's random source: numbers of a fixed sequence, every value as likely.
pub struct Numbers(pub u32);

impl RandomSeam for Numbers {
    fn random_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0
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
    pub arguments: Vec<String>,
    pub text: String,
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
    /// The calls of the records it was given, in their order.
    pub fn calls(&self) -> Vec<String> {
        let records = records_for_tqsl(&self.text);
        records.into_iter().map(|r| r.call).collect()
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
    pub folder: Rc<TestFolder>,
    /// SettingsPort::runDirectory's path, of which the entry point makes the LogFolder.
    run_directory: PathBuf,
    pub settings: Settings,
    pub shack: Shack,
    pub reports: Reports,
    pub clock: ShackClock,
    pub passed: Passed,
    pub controls: Controls,
    pub ui: Ui,
    pub readers: Readers,
    pub store: StoreControl,
    pub udp: Udp,
    pub tqsl: Tqsl,
    pub upload: UploadFile,
    /// The PC's own fillers in place of TestFakes, for the tests on a simulator.
    pub pc: PcSeams,
}

/// Which seams the PC or a real neighbour fills at the next start.
#[derive(Clone, Default)]
pub struct PcSeams {
    /// OperatingSystemUdp in place of the UDP TestFake.
    pub udp: bool,
    /// How many datagrams the shack log has taken from the PC's UDP ('TakenUdp').
    pub udp_taken: Rc<Cell<usize>>,
    /// OperatingSystemTqsl, and an UploadFolder on this folder, in place of their TestFakes.
    pub tqsl_upload_folder: Option<PathBuf>,
    /// The real settings in place of their TestFake.
    pub settings: Option<Rc<real::RealSettings>>,
    /// The real ShackTime in place of the TestFake of the shack time.
    pub shack_time: Option<Rc<RefCell<wsjt_rust_shacktime::ShackTime>>>,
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
}

impl Default for Bench {
    fn default() -> Self {
        Self::unstarted()
    }
}

impl Bench {
    /// The TestFakes, before the shack log starts: one station A, the shack time two hours after
    /// T0, no UDPTarget, no LoTW station location, and the run's directory the bench's folder.
    pub fn unstarted() -> Bench {
        let folder = Rc::new(TestFolder::new());
        let passed = Passed(Rc::new(Cell::new(1_000_000)));
        let upload = UploadFile(Rc::new(RefCell::new(UploadState {
            write: UploadWrite::Written,
            next_writes: VecDeque::new(),
            written: Vec::new(),
            parts: Vec::new(),
            signed: Vec::new(),
            read: Vec::new(),
            removed: Vec::new(),
        })));
        Bench {
            log: None,
            settings: Settings(Rc::new(RefCell::new(SettingsValues {
                callsign: SHACK_CALL.into(),
                cabrillo_header: full_header(),
                udp_targets: Vec::new(),
                tqsl_path: None,
                lotw_station_locations: Vec::new(),
                selected_contest: None,
                contest_selected_at: None,
            }))),
            run_directory: folder.path().to_path_buf(),
            folder,
            shack: Shack(Rc::new(RefCell::new(ShackBinds {
                auto_on: vec![false],
            }))),
            reports: Reports(Rc::new(RefCell::new(vec![status("A")]))),
            clock: ShackClock(SharedMs(Arc::new(AtomicI64::new(T0 + 120 * MINUTE_MS)))),
            passed: passed.clone(),
            controls: Controls::default(),
            ui: Ui::default(),
            readers: Readers::default(),
            store: StoreControl::default(),
            udp: Udp::default(),
            tqsl: Tqsl {
                state: Rc::new(RefCell::new(TqslState {
                    sign: TqslEnds::done_after_2_s(),
                    upload: TqslEnds::done_after_2_s(),
                    left_out: Vec::new(),
                    no_seconds: false,
                    twice: false,
                    signed_file: SignedFile::OfTheQSOs,
                    commands: Vec::new(),
                    started_at: Vec::new(),
                    ended: 0,
                    running: false,
                })),
                passed,
                files: upload.clone(),
            },
            upload,
            pc: PcSeams::default(),
        }
    }

    /// The shack log at the shack's start, with no log file in its runDirectory.
    pub fn started() -> Bench {
        let mut b = Bench::unstarted();
        b.start();
        b
    }

    /// The shack log started, with these QSOs of station A kept in this run; what went to the
    /// controls and the readers until then is forgotten.
    #[track_caller]
    pub fn keeping(qsos: &[CompletedQSO]) -> Bench {
        let mut b = Bench::started();
        for q in qsos {
            b.complete("A", q.clone());
        }
        assert_eq!(b.kept().len(), qsos.len(), "each QSO of the test is kept");
        b.controls.kept.borrow_mut().clear();
        b.readers.0.borrow_mut().clear();
        b
    }

    /// The LogFolder the entry point makes of the runDirectory.
    pub fn log_folder(&self) -> LogFolder {
        LogFolder::new(self.run_directory.clone())
    }

    /// The path of the file of the callsign log of SHACK_CALL.
    pub fn log_file(&self) -> PathBuf {
        self.file_of(SHACK_CALL)
    }

    /// The path of the file of the callsign log of this callsign.
    pub fn file_of(&self, callsign: &str) -> PathBuf {
        self.log_folder().path(&of_callsign(callsign))
    }

    /// The path of the log file without a callsign.
    pub fn file_without_callsign(&self) -> PathBuf {
        self.log_folder().path(&ShackLogFile::WithoutCallsign)
    }

    /// Puts a file of the callsign log of `callsign` in the present form there, with these records.
    pub fn put_log(&self, callsign: &str, records: &[ShackLogRecord]) {
        let text = kept_text(Some(PRESENT_FORM), "", records);
        std::fs::write(self.file_of(callsign), text).expect("a file of the test");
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

    /// Each of these callsigns has a LoTWStationLocation, and no other has one.
    pub fn station_locations(&self, of: &[(&str, &str)]) {
        self.settings.0.borrow_mut().lotw_station_locations = of
            .iter()
            .map(|(callsign, name)| LoTWStationLocation {
                callsign: callsign.to_string(),
                name: name.to_string(),
            })
            .collect();
    }

    /// The runDirectory at the next start is this one, which does not exist.
    pub fn run_in_missing(&mut self, directory: &Path) {
        assert!(!directory.exists(), "inconclusive: it stands there");
        self.run_directory = directory.to_path_buf();
    }

    /// Whether the readers were told a change of this value.
    pub fn told(&self, value: ShackLogValue) -> bool {
        self.readers.0.borrow().contains(&value)
    }

    /// Starts the shack log, which reads its log file.
    pub fn start(&mut self) {
        assert!(self.log.is_none(), "one shack log at a time");
        let seams = ShackLogSeams {
            settings: match &self.pc.settings {
                Some(real) => Box::new(real::RealSettingsPort(real.clone())),
                None => Box::new(self.settings.clone()),
            },
            shack: Box::new(self.shack.clone()),
            station_reports: Box::new(self.reports.clone()),
            shack_time: match &self.pc.shack_time {
                Some(real) => Box::new(real.clone()),
                None => Box::new(self.clock.clone()),
            },
            passed_time: Box::new(self.passed.clone()),
            controls: Box::new(self.controls.clone()),
            shack_ui: Box::new(self.ui.clone()),
            readers: Box::new(self.readers.clone()),
            store: Box::new(Store {
                control: self.store.clone(),
                inner: self.log_folder(),
            }),
            udp: match self.pc.udp {
                true => Box::new(TakenUdp {
                    inner: Box::new(OperatingSystemUdp::new()),
                    taken: self.pc.udp_taken.clone(),
                }),
                false => Box::new(self.udp.clone()),
            },
            tqsl: match &self.pc.tqsl_upload_folder {
                Some(_) => Box::new(OperatingSystemTqsl::new()),
                None => Box::new(self.tqsl.clone()),
            },
            upload_file: match &self.pc.tqsl_upload_folder {
                Some(folder) => Box::new(UploadFolder::new(folder.clone())),
                None => Box::new(self.upload.clone()),
            },
            random: Box::new(Numbers(7)),
            program_version: PROGRAM_VERSION.into(),
        };
        self.log = Some(ShackLog::new(seams));
    }

    /// The shack has ended: the entry point drops the shack log; then a new start.
    pub fn restart(&mut self) {
        self.log = None;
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

    /// Calls `run` and lets time pass until `done` holds; a protection against hanging well
    /// above every limit of the shack log.
    #[track_caller]
    pub fn until(&mut self, done: impl Fn(&ShackLog) -> bool) {
        let limit = 10 * (FILE_WAIT_MS + log_limits::LOTW_UPLOAD_MAX_SECONDS * 1000);
        let mut waited = 0;
        self.run();
        while !done(self.log.as_ref().expect("the shack log runs")) {
            assert!(waited < limit, "it did not happen within {limit} ms");
            self.wait(ShackLog::RUN_INTERVAL_MS as i64);
            waited += ShackLog::RUN_INTERVAL_MS as i64;
        }
    }

    /// A station's QSO hands over a CompletedQSO.
    pub fn complete(&mut self, letter: &str, qso: CompletedQSO) {
        self.log().completed_qso(letter.into(), qso);
    }

    /// The records of a station's QSOs as the shack log keeps them.
    pub fn records(&mut self) -> Vec<ShackLogRecord> {
        self.log().records().to_vec()
    }

    /// The QSOKepts since the shack log started, as LogQSOs.
    pub fn kept(&self) -> Vec<LogQSO> {
        self.controls
            .kept
            .borrow()
            .iter()
            .map(|k| k.qso.clone())
            .collect()
    }

    /// An ExportLog and its answer.
    pub fn export(&mut self) -> Vec<UiItem> {
        self.ui.take();
        self.log().export_log(ExportLog);
        self.ui.take()
    }

    /// The text of an ExportLog's ADIFFile.
    #[track_caller]
    pub fn export_text(&mut self) -> String {
        let answer = self.export();
        match answer.as_slice() {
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

    /// The shack comes into service with these UDPTargets; what went out until then is
    /// forgotten.
    pub fn in_service(&mut self, targets: Vec<UDPTarget>) {
        self.settings.0.borrow_mut().udp_targets = targets;
        self.log().shack_in_service_turns_true();
        self.run();
    }

    /// The stations of the shack, one Status each, with Auto off.
    pub fn stations(&mut self, letters: &[&str]) {
        *self.reports.0.borrow_mut() = letters.iter().map(|l| status(l)).collect();
        self.shack.0.borrow_mut().auto_on = vec![false; letters.len()];
    }

    /// A change of a station's Status, told as the entry point tells it.
    pub fn change_status(&mut self, letter: &str, change: impl FnOnce(&mut bp::StationStatus)) {
        {
            let mut reports = self.reports.0.borrow_mut();
            let s = reports
                .iter_mut()
                .find(|s| s.station_letter == letter)
                .expect("a station of the shack");
            change(s);
        }
        self.log().station_status_changed();
    }

    /// A station's band picture gives a decoded message.
    pub fn decode(&mut self, letter: &str, mode: bp::OperatingMode, message: bp::DecodedMessage) {
        bp::ShackLogSeam::station_decode(
            self.log(),
            bp::StationDecode {
                station_letter: letter.into(),
                operating_mode: mode,
                decoded_message: message,
            },
        );
    }

    /// A station's band picture gives DecodesCleared.
    pub fn cleared(&mut self, letter: &str) {
        bp::ShackLogSeam::decodes_cleared(
            self.log(),
            bp::DecodesCleared {
                station_letter: letter.into(),
            },
        );
    }

    /// The UDPTargets change, as the settings give them.
    pub fn targets(&mut self, targets: Vec<UDPTarget>) {
        self.settings.0.borrow_mut().udp_targets = targets;
        self.log().udp_targets_changed();
    }

    /// The shack's contest is selected at this moment, or its selection ends.
    pub fn select(&mut self, selection: Option<(Contest, i64)>) {
        {
            let mut settings = self.settings.0.borrow_mut();
            settings.contest_selected_at = selection.as_ref().map(|(_, at)| selected_at(*at));
            settings.selected_contest = selection.map(|(c, _)| c);
        }
        self.log().contest_selection_changed();
    }

    /// A message that carries this contest serial is on the air for the first time.
    pub fn serial_sent(&mut self, serial: i64) {
        self.log().contest_serial_sent(ContestSerialSent { serial });
    }
}

/// A decoded message of a period that starts at `period_start_ms`.
pub fn decoded(content: &str, period_start_ms: i64) -> bp::DecodedMessage {
    bp::DecodedMessage {
        content: content.into(),
        frequency_hz: 1234.0,
        period_start_ms,
        snr_db: -7,
        dt_s: 0.3,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: None,
        message_number: 0,
        for_rx_frequency: false,
    }
}

/// The file of the callsign log of this callsign.
pub fn of_callsign(callsign: &str) -> ShackLogFile {
    ShackLogFile::OfCallsign(callsign.into())
}

/// The LogQSO the controls get of a CompletedQSO of a station.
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
