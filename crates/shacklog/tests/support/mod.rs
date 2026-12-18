//! The TestFakes of the shack log's CodeSeams and a bench that starts the part with them.
//!
//! Each TestFake is built from the interface the SysmlModel gives its port
//! (docs/sysml/shacklog/ShackLog.sysml): it keeps the promises of the neighbour it stands for,
//! records what the shack log gives it and lets a test inject the failures the model names. The
//! store is the product's LogFolder on a folder of the test's own, behind a TestFake that refuses
//! a call, or ends the run during one, where the test asks. No TestFake reaches the network, TQSL
//! or a file outside the test's folder.

#![allow(dead_code)]

pub mod adif;
pub mod folder;
pub mod real;
pub mod wire;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use wstx_bandpicture as bp;
use wstx_ranking::shack_log::ShackLogRecord;
use wstx_settings::{CabrilloHeader, Contest, RunDirectory, UDPMessage, UDPTarget};
use wstx_shacklog::*;
use wstx_shacktime::CurrentTimeMs;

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

/// The message a TestFake panics with when the run of the shack ends during a call.
pub const RUN_ENDS: &str = "the run of the shack ends here";

// ---------------------------------------------------------------------------------------------
// The neighbours' values.

/// SettingsPort's values the shack log reads.
#[derive(Debug, Clone)]
pub struct SettingsValues {
    pub callsign: String,
    pub cabrillo_header: CabrilloHeader,
    pub udp_targets: Vec<UDPTarget>,
    pub tqsl_path: Option<String>,
    pub lotw_station_location: Option<String>,
    pub run_directory: RunDirectory,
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
    fn lotw_station_location(&self) -> Option<String> {
        self.0.borrow().lotw_station_location.clone()
    }
    fn run_directory(&self) -> RunDirectory {
        self.0.borrow().run_directory.clone()
    }
}

/// The shack's binds: the stations' contests and the moments of their selection, absent
/// together (CL-063-03), and Auto of each station.
#[derive(Debug, Clone, Default)]
pub struct ShackBinds {
    pub selected_contests: Vec<Contest>,
    pub contest_selected_at: Vec<String>,
    pub auto_on: Vec<bool>,
}

#[derive(Clone, Default)]
pub struct Shack(pub Rc<RefCell<ShackBinds>>);

impl ShackSeam for Shack {
    fn selected_contests(&self) -> Vec<Contest> {
        self.0.borrow().selected_contests.clone()
    }
    fn contest_selected_at(&self) -> Vec<String> {
        self.0.borrow().contest_selected_at.clone()
    }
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

/// The shack time, as Unix time in ms (UTC).
#[derive(Clone)]
pub struct ShackClock(pub Rc<Cell<i64>>);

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
    Failed(LogFailed),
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
    fn log_failed(&mut self, log_failed: LogFailed) {
        self.0.borrow_mut().push(UiItem::Failed(log_failed));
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreCall {
    Read(String),
    Write(String),
    Append(String),
    Replace(String, String),
    Remove(String),
}

impl StoreCall {
    pub fn is_change(&self) -> bool {
        !matches!(self, StoreCall::Read(_))
    }
}

/// How the run ends during a call of the store, with what the call promises for that case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The program ends: a write or an append has written the first half of its content, a
    /// replace and a remove have not happened.
    RunEnded,
    /// The power goes: a write leaves garbage, an append its first byte, a replace and a remove
    /// have happened.
    PowerLost,
}

#[derive(Debug, Default)]
pub struct StoreState {
    /// Every call, in order.
    pub calls: Vec<StoreCall>,
    /// The passed time of each call, in the order of `calls`.
    pub called_at: Vec<i64>,
    /// Every read is refused while true.
    pub refuse_reads: bool,
    /// Every change is refused while true.
    pub refuse_changes: bool,
    /// The next this many changes are refused.
    pub refuse_next_changes: usize,
    /// Every change is refused while this passed time is before this moment.
    pub refuse_changes_until: Option<(Rc<Cell<i64>>, i64)>,
    /// The run ends during the change with this number from now (0: the next one).
    pub end_at_change: Option<(usize, Ending)>,
    /// The number of refusals given.
    pub refusals: usize,
    /// The passed time of each refusal, read from this clock.
    pub refused_at: Vec<i64>,
    pub clock: Rc<Cell<i64>>,
}

#[derive(Clone, Default)]
pub struct StoreControl(pub Rc<RefCell<StoreState>>);

impl StoreControl {
    pub fn calls(&self) -> Vec<StoreCall> {
        self.0.borrow().calls.clone()
    }
    /// The calls from the call with this number on.
    pub fn calls_from(&self, n: usize) -> Vec<StoreCall> {
        self.0.borrow().calls[n..].to_vec()
    }
    /// The passed time of the first call from the call with this number on.
    pub fn first_call_from(&self, n: usize) -> Option<i64> {
        self.0.borrow().called_at.get(n).copied()
    }
    /// Forgets the calls recorded until now.
    pub fn forget_calls(&self) {
        let mut s = self.0.borrow_mut();
        s.calls.clear();
        s.called_at.clear();
    }
    pub fn refuse_all(&self, refuse: bool) {
        let mut s = self.0.borrow_mut();
        s.refuse_reads = refuse;
        s.refuse_changes = refuse;
    }
    pub fn refuse_reads(&self, refuse: bool) {
        self.0.borrow_mut().refuse_reads = refuse;
    }
    pub fn refuse_changes(&self, refuse: bool) {
        self.0.borrow_mut().refuse_changes = refuse;
    }
    pub fn refuse_next_changes(&self, n: usize) {
        self.0.borrow_mut().refuse_next_changes = n;
    }
    /// Every change is refused until `ms` of passed time have passed from now.
    pub fn refuse_changes_for(&self, passed: &Passed, ms: i64) {
        self.0.borrow_mut().refuse_changes_until = Some((passed.0.clone(), passed.0.get() + ms));
    }
    pub fn refusals(&self) -> usize {
        self.0.borrow().refusals
    }
    /// The passed time of the first refusal since the last `forget_refusals`.
    pub fn first_refusal(&self) -> Option<i64> {
        self.0.borrow().refused_at.first().copied()
    }
    pub fn forget_refusals(&self) {
        let mut s = self.0.borrow_mut();
        s.refusals = 0;
        s.refused_at.clear();
    }
    pub fn end_at_change(&self, n: usize, ending: Ending) {
        self.0.borrow_mut().end_at_change = Some((n, ending));
    }
}

/// The product's LogFolder behind the TestFake of the store's failures.
pub struct Store {
    pub control: StoreControl,
    pub inner: LogFolder,
}

fn refused() -> io::Error {
    io::Error::other("the store refuses")
}

impl Store {
    /// Whether this change is refused; counts the refusal.
    fn refuses_change(&self) -> bool {
        let mut s = self.control.0.borrow_mut();
        let until = match &s.refuse_changes_until {
            Some((passed, until)) => passed.get() < *until,
            None => false,
        };
        let refuse = s.refuse_changes || s.refuse_next_changes > 0 || until;
        if s.refuse_next_changes > 0 {
            s.refuse_next_changes -= 1;
        }
        if refuse {
            s.refusals += 1;
            let at = s.clock.get();
            s.refused_at.push(at);
        }
        refuse
    }

    /// How the run ends during this change, if it does.
    fn ends_now(&self) -> Option<Ending> {
        let mut s = self.control.0.borrow_mut();
        match s.end_at_change {
            Some((0, ending)) => {
                s.end_at_change = None;
                Some(ending)
            }
            Some((n, ending)) => {
                s.end_at_change = Some((n - 1, ending));
                None
            }
            None => None,
        }
    }

    fn record(&self, call: StoreCall) {
        let mut s = self.control.0.borrow_mut();
        s.calls.push(call);
        let at = s.clock.get();
        s.called_at.push(at);
    }
}

impl StoreSeam for Store {
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.record(StoreCall::Read(name.into()));
        let refuse = {
            let mut s = self.control.0.borrow_mut();
            if s.refuse_reads {
                s.refusals += 1;
                let at = s.clock.get();
                s.refused_at.push(at);
            }
            s.refuse_reads
        };
        if refuse {
            return Err(refused());
        }
        self.inner.read(name)
    }

    fn write(&mut self, name: &str, content: &[u8]) -> io::Result<()> {
        self.record(StoreCall::Write(name.into()));
        if self.refuses_change() {
            return Err(refused());
        }
        match self.ends_now() {
            Some(Ending::RunEnded) => {
                let _ = self.inner.write(name, &content[..content.len() / 2]);
                panic!("{RUN_ENDS}");
            }
            Some(Ending::PowerLost) => {
                let _ = self.inner.write(name, b"\0\0garbage\0");
                panic!("{RUN_ENDS}");
            }
            None => self.inner.write(name, content),
        }
    }

    fn append(&mut self, name: &str, content: &[u8]) -> io::Result<()> {
        self.record(StoreCall::Append(name.into()));
        if self.refuses_change() {
            return Err(refused());
        }
        match self.ends_now() {
            Some(Ending::RunEnded) => {
                let _ = self.inner.append(name, &content[..content.len() / 2]);
                panic!("{RUN_ENDS}");
            }
            Some(Ending::PowerLost) => {
                let _ = self.inner.append(name, &content[..content.len().min(1)]);
                panic!("{RUN_ENDS}");
            }
            None => self.inner.append(name, content),
        }
    }

    fn replace(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.record(StoreCall::Replace(from.into(), to.into()));
        if self.refuses_change() {
            return Err(refused());
        }
        match self.ends_now() {
            Some(Ending::RunEnded) => panic!("{RUN_ENDS}"),
            Some(Ending::PowerLost) => {
                let _ = self.inner.replace(from, to);
                panic!("{RUN_ENDS}");
            }
            None => self.inner.replace(from, to),
        }
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.record(StoreCall::Remove(name.into()));
        if self.refuses_change() {
            return Err(refused());
        }
        match self.ends_now() {
            Some(Ending::RunEnded) => panic!("{RUN_ENDS}"),
            Some(Ending::PowerLost) => {
                let _ = self.inner.remove(name);
                panic!("{RUN_ENDS}");
            }
            None => self.inner.remove(name),
        }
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
    /// It ends with this exit code once this much time has passed from its start.
    Exit { after_ms: i64, code: i32 },
    /// It does not end until it is ended.
    NoEnd,
}

#[derive(Debug)]
pub struct TqslState {
    pub end: TqslEnd,
    pub commands: Vec<TqslCommand>,
    /// The passed time of each start.
    pub started_at: Vec<i64>,
    /// The calls of TqslProcess::end.
    pub ended: usize,
    /// Whether a process runs now.
    pub running: bool,
}

/// The TestFake of TQSL's running: it starts nothing; its process ends as the test says.
#[derive(Clone)]
pub struct Tqsl {
    pub state: Rc<RefCell<TqslState>>,
    pub passed: Passed,
}

struct TqslRun {
    state: Rc<RefCell<TqslState>>,
    passed: Passed,
    started_at: i64,
    ended_by_shack_log: bool,
}

impl TqslSeam for Tqsl {
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>> {
        let mut s = self.state.borrow_mut();
        s.commands.push(command.clone());
        if s.end == TqslEnd::NotFound {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no TQSL"));
        }
        let started_at = self.passed.0.get();
        s.started_at.push(started_at);
        s.running = true;
        Ok(Box::new(TqslRun {
            state: self.state.clone(),
            passed: self.passed.clone(),
            started_at,
            ended_by_shack_log: false,
        }))
    }
}

impl TqslProcess for TqslRun {
    fn exit_code(&mut self) -> Option<i32> {
        let end = self.state.borrow().end;
        match end {
            _ if self.ended_by_shack_log => Some(1),
            TqslEnd::Exit { after_ms, code }
                if self.passed.0.get() >= self.started_at + after_ms =>
            {
                self.state.borrow_mut().running = false;
                Some(code)
            }
            _ => None,
        }
    }
    fn end(&mut self) {
        let mut s = self.state.borrow_mut();
        s.ended += 1;
        s.running = false;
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
    /// Each file written whole, with its text.
    pub written: Vec<(PathBuf, String)>,
    /// Each file that stands not written whole.
    pub parts: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
}

/// The TestFake of the upload file: it keeps the text and gives a path of its own.
#[derive(Clone)]
pub struct UploadFile(pub Rc<RefCell<UploadState>>);

impl UploadFile {
    /// The files that stand now.
    pub fn standing(&self) -> Vec<PathBuf> {
        let s = self.0.borrow();
        let all = s
            .written
            .iter()
            .map(|(p, _)| p.clone())
            .chain(s.parts.clone());
        all.filter(|p| !s.removed.contains(p)).collect()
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
        match s.write {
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
// The bench.

/// The shack log with its TestFakes. The folder of its records lasts as long as the bench, so a
/// restart finds what the run before kept.
pub struct Bench {
    log: Option<ShackLog>,
    pub folder: Rc<TestFolder>,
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
    /// OperatingSystemTqsl, and an UploadFolder on this folder, in place of their TestFakes.
    pub tqsl_upload_folder: Option<PathBuf>,
    /// The real settings in place of their TestFake.
    pub settings: Option<Rc<real::RealSettings>>,
    /// The real ShackTime in place of the TestFake of the shack time.
    pub shack_time: Option<Rc<RefCell<wstx_shacktime::ShackTime>>>,
}

impl Bench {
    /// The bench with the real settings and the real ShackTime, whose PC clock is the bench's
    /// shack time; the operator's values given, udpTargets empty.
    pub fn with_real_neighbours(values: Vec<wstx_settings::SettingChange>) -> Bench {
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
        Bench {
            log: None,
            settings: Settings(Rc::new(RefCell::new(SettingsValues {
                callsign: SHACK_CALL.into(),
                cabrillo_header: full_header(),
                udp_targets: Vec::new(),
                tqsl_path: None,
                lotw_station_location: None,
                run_directory: RunDirectory {
                    path: Some(folder.path().to_string_lossy().into_owned()),
                    missing: false,
                },
            }))),
            folder,
            shack: Shack(Rc::new(RefCell::new(ShackBinds {
                auto_on: vec![false],
                ..ShackBinds::default()
            }))),
            reports: Reports(Rc::new(RefCell::new(vec![status("A")]))),
            clock: ShackClock(Rc::new(Cell::new(T0 + 120 * MINUTE_MS))),
            passed: passed.clone(),
            controls: Controls::default(),
            ui: Ui::default(),
            readers: Readers::default(),
            store: StoreControl(Rc::new(RefCell::new(StoreState {
                clock: passed.0.clone(),
                ..StoreState::default()
            }))),
            udp: Udp::default(),
            tqsl: Tqsl {
                state: Rc::new(RefCell::new(TqslState {
                    end: TqslEnd::Exit {
                        after_ms: 2000,
                        code: 0,
                    },
                    commands: Vec::new(),
                    started_at: Vec::new(),
                    ended: 0,
                    running: false,
                })),
                passed,
            },
            upload: UploadFile(Rc::new(RefCell::new(UploadState {
                write: UploadWrite::Written,
                written: Vec::new(),
                parts: Vec::new(),
                removed: Vec::new(),
            }))),
            pc: PcSeams::default(),
        }
    }

    /// The shack log at the shack's start, its read ended: ready or not usable.
    pub fn started() -> Bench {
        let mut b = Bench::unstarted();
        b.start();
        b
    }

    /// A bench whose shack log has kept these QSOs of station A in one run and has started again
    /// on what is kept not as it keeps it: one of its files holds its content twice, so its
    /// records hold an 'app_wstxrust_contact_id' twice ('CL-010-23'). The start has ended with
    /// fileUsable false; the store's calls until then are forgotten.
    #[track_caller]
    pub fn started_not_as_kept(qsos: &[CompletedQSO]) -> Bench {
        assert!(!qsos.is_empty(), "an id twice needs a record");
        let mut b = Bench::started();
        for q in qsos {
            b.complete("A", q.clone());
        }
        b.until(|log| !log.saving());
        b.stop();
        let kept = b.folder.files();
        for (name, content) in &kept {
            for (other, other_content) in &kept {
                std::fs::write(b.folder.join(other), other_content).expect("a file of the test");
            }
            std::fs::write(b.folder.join(name), [content.as_slice(), content].concat())
                .expect("a file of the test");
            b.start();
            if !b.log().file_usable() {
                b.store.forget_calls();
                return b;
            }
            b.stop();
        }
        panic!("no file of what is kept, held twice, ended the start with fileUsable false");
    }

    /// Starts the shack log and calls `run` until its read at the start has ended.
    pub fn start(&mut self) {
        self.start_only();
        self.until(|log| log.log_ready() || !log.file_usable());
    }

    /// Starts the shack log; returns as `new` returns.
    pub fn start_only(&mut self) {
        assert!(self.log.is_none(), "one shack log at a time");
        let folder = PathBuf::from(self.folder.path());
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
                inner: LogFolder::new(folder),
            }),
            udp: match self.pc.udp {
                true => Box::new(OperatingSystemUdp::new()),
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

    pub fn has_log(&self) -> bool {
        self.log.is_some()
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
        let limit = 10 * (log_limits::RETRY_SECONDS + log_limits::LOTW_UPLOAD_MAX_SECONDS) * 1000;
        let mut waited = 0;
        self.run();
        while !done(self.log.as_ref().expect("the shack log runs")) {
            assert!(waited < limit, "it did not happen within {limit} ms");
            self.wait(ShackLog::RUN_INTERVAL_MS as i64);
            waited += ShackLog::RUN_INTERVAL_MS as i64;
        }
    }

    /// Does `act`; where the run of the shack ends during it (RUN_ENDS), the shack log is gone,
    /// as after a crash, and true is returned.
    pub fn ending_during(&mut self, act: impl FnOnce(&mut Bench)) -> bool {
        silence_run_ends();
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| act(&mut *self)));
        match outcome {
            Ok(()) => false,
            Err(payload) => {
                let text = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                if text != RUN_ENDS {
                    panic::resume_unwind(payload);
                }
                // After a crash no code of the shack log runs, nor a Drop the build may give it.
                if let Some(log) = self.log.take() {
                    #[allow(clippy::forget_non_drop)]
                    std::mem::forget(log);
                }
                true
            }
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
        self.until_answer();
        self.ui.take()
    }

    /// Calls `run` and lets time pass until the ShackUI has got an item, within the limit of
    /// `until`.
    #[track_caller]
    pub fn until_answer(&mut self) {
        let limit = 10 * (log_limits::RETRY_SECONDS + log_limits::LOTW_UPLOAD_MAX_SECONDS) * 1000;
        let mut waited = 0;
        self.run();
        while self.ui.0.borrow().is_empty() {
            assert!(waited < limit, "no answer within {limit} ms");
            self.wait(ShackLog::RUN_INTERVAL_MS as i64);
            waited += ShackLog::RUN_INTERVAL_MS as i64;
        }
    }

    /// Lets time pass one `run` at a time while the store refuses and checks the tries
    /// ('CL-010-23'): `given_up` holds after no `run` before LogLimits::retrySeconds have passed
    /// since the store's first refusal, and after the first `run` at or after them. It counts no
    /// tries and needs none at that moment. Gives the passed time from the first refusal to
    /// that `run`.
    #[track_caller]
    pub fn until_tries_spent(&mut self, given_up: impl Fn(&mut Bench) -> bool) -> i64 {
        self.until_tries_spent_from(|b| b.store.first_refusal(), given_up)
    }

    /// As `until_tries_spent`, with the first refusal at the passed time `first_refusal` gives
    /// once it has happened: for a refusal the shack log draws from what the store answers, as
    /// records kept that are not found ('CL-010-23').
    #[track_caller]
    pub fn until_tries_spent_from(
        &mut self,
        first_refusal: impl Fn(&Bench) -> Option<i64>,
        given_up: impl Fn(&mut Bench) -> bool,
    ) -> i64 {
        let retry = log_limits::RETRY_SECONDS * 1000;
        let from = self.passed.0.get();
        loop {
            let since = first_refusal(self).map(|at| self.passed.0.get() - at);
            let done = given_up(self);
            match since {
                Some(since) if since >= retry => {
                    assert!(
                        done,
                        "given up at the first run at or after retrySeconds: {since} ms"
                    );
                    return since;
                }
                _ => assert!(
                    !done,
                    "nothing given up before retrySeconds: {since:?} ms since the first refusal"
                ),
            }
            assert!(
                self.passed.0.get() - from < 10 * retry,
                "the store was not refused within {} ms",
                10 * retry
            );
            self.wait(ShackLog::RUN_INTERVAL_MS as i64);
        }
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

    /// A LogImport of the bytes of a file; the answer once given.
    pub fn import(&mut self, file: &[u8]) -> Vec<UiItem> {
        self.ui.take();
        self.log().log_import(LogImport {
            file: file.to_vec(),
        });
        self.until_answer();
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

    /// The contests' selection changes at the stations.
    pub fn select(&mut self, contests: Vec<(Contest, i64)>) {
        {
            let mut binds = self.shack.0.borrow_mut();
            binds.selected_contests = contests.iter().map(|(c, _)| c.clone()).collect();
            binds.contest_selected_at = contests.iter().map(|(_, at)| selected_at(*at)).collect();
        }
        self.log().contest_selection_changed();
    }
}

/// Installs, once for the process, a panic hook that is silent for the RUN_ENDS of a TestFake and
/// reports every other panic as the hook before it does. The hook is never swapped back, so tests
/// running in parallel keep their panic messages.
fn silence_run_ends() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let before = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let payload = info.payload();
            let text = payload
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| payload.downcast_ref::<&str>().copied());
            if text != Some(RUN_ENDS) {
                before(info);
            }
        }));
    });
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

/// The LogQSO the controls get of a CompletedQSO of a station.
pub fn log_qso(letter: &str, q: &CompletedQSO) -> LogQSO {
    LogQSO {
        contact_id: q.app_wstxrust_contact_id.clone(),
        station_letter: letter.into(),
        call: q.call.clone(),
        qso_date: q.qso_date.clone(),
        time_on: q.time_on.clone(),
    }
}

/// A contest of the tests whose QSOs are logged with `adif` ('CL-085-02': its adifContestId,
/// else its id).
pub fn contest(id: &str, adif: Option<&str>) -> Contest {
    let mut c = wstx_settings::contest_table()[0].clone();
    c.id = id.into();
    c.adif_contest_id = adif.map(String::from);
    c.name = format!("Contest {id}");
    c
}
