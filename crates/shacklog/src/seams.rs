//! The CodeSeams of the shack log: its ports to the neighbour parts, the attributes the shack
//! binds, its clock, its store, and what its connections to the external logs and to LoTW need of
//! the PC.
//!
//! The filler of a seam calls no operation of ShackLog while ShackLog calls it: an item whose
//! reader acts on the shack log is handed on after the call.

use std::ffi::OsString;
use std::io;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use wsjt_rust_bandpicture::StationStatus;
use wsjt_rust_settings::{CabrilloHeader, Contest, LoTWStationLocation, UDPTarget};
use wsjt_rust_shacktime::CurrentTimeMs;

use crate::port::{
    ADIFFile, CabrilloFile, CabrilloRefused, ImportRefused, ImportResult, LogAgainAnswer, QSOKept,
    ShackLogValue,
};

/// ShackLog::settingsPort (~WsjtRustSettings::SettingsPort), connection shackLogSettings. The shack
/// log reads each value when it needs it; of their changes it is told only that of udpTargets
/// (ShackLog::udp_targets_changed) and those of selectedContest and contestSelectedAt
/// (ShackLog::contest_selection_changed).
pub trait SettingsSeam {
    /// SettingsPort::callsign; empty: the shack has none.
    fn callsign(&self) -> String;
    /// SettingsPort::cabrilloHeader.
    fn cabrillo_header(&self) -> CabrilloHeader;
    /// SettingsPort::udpTargets, in their order.
    fn udp_targets(&self) -> Vec<UDPTarget>;
    /// SettingsPort::tqslPath.
    fn tqsl_path(&self) -> Option<String>;
    /// SettingsPort::lotwStationLocations, in their order.
    fn lotw_station_locations(&self) -> Vec<LoTWStationLocation>;
    /// SettingsPort::selectedContest.
    fn selected_contest(&self) -> Option<Contest>;
    /// SettingsPort::contestSelectedAt, YYYY-MM-DDTHH:MM:SSZ; present with selectedContest.
    fn contest_selected_at(&self) -> Option<String>;
}

/// The attributes of ShackLog the shack binds to its stations (WsjtRustShack::Shack, the binds of
/// shackLog). The shack log reads them when it needs them and is told no change of them.
/// ShackLog::shackInService is no value here: its two turns come as
/// ShackLog::shack_in_service_turns_true and ShackLog::shack_in_service_turns_false.
pub trait ShackSeam {
    /// ShackLog::autoOnAtStations, in the order of the stations.
    fn auto_on_at_stations(&self) -> Vec<bool>;
}

/// ShackLog::stationReportsPort (~WsjtRustBandPicture::StationReportsPort), its attribute; its
/// items come to ShackLog as wsjt_rust_bandpicture::ShackLogSeam.
pub trait StationReportsSeam {
    /// StationReportsPort::stationStatus of every station of the shack, one each.
    fn station_statuses(&self) -> Vec<StationStatus>;
}

/// ShackLog::shackTimePort (~WsjtRustShackTime::ShackTimePort), connection shackLogShackTime. It
/// dates a record's 'created_timestamp' and 'lotw_qslsdate' and nothing else.
pub trait ShackTimeSeam {
    /// ShackTimePort::currentTimeMs, read now.
    fn current_time(&self) -> CurrentTimeMs;
}

/// The time that has passed, in ms from an origin of its own. It never goes back, and no change
/// of the PC clock or of the shack time moves it. The time the PC sleeps counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PassedTimeMs(pub i64);

/// The passed time of the heartbeat's pulse, the decode hold, the wait for a locked log file and
/// TQSL's time limit ('CL-040-01', 'CL-040-04', 'CL-010-23', 'CL-010-33'). OperatingSystemPassedTime
/// fills it.
pub trait PassedTimeSeam {
    /// The passed time, read now. After the PC has slept it has gone on by the time of the sleep.
    fn read(&self) -> PassedTimeMs;
}

/// ShackLog::logAgainPort (LogAgainPort), its out items, connection logAgain. The entry point
/// gives a LogAgainAnswer to the controls of the station its request names, and a QSOKept to the
/// controls of every station.
pub trait ControlsSeam {
    /// LogAgainPort::logAgainAnswer.
    fn log_again_answer(&mut self, log_again_answer: LogAgainAnswer);
    /// LogAgainPort::qsoKept.
    fn qso_kept(&mut self, qso_kept: QSOKept);
}

/// ShackLog::logFilePort (LogFilePort), its out items, connection logFiles.
pub trait ShackUISeam {
    /// LogFilePort::cabrilloFile.
    fn cabrillo_file(&mut self, cabrillo_file: CabrilloFile);
    /// LogFilePort::cabrilloRefused.
    fn cabrillo_refused(&mut self, cabrillo_refused: CabrilloRefused);
    /// LogFilePort::adifFile.
    fn adif_file(&mut self, adif_file: ADIFFile);
    /// LogFilePort::importResult.
    fn import_result(&mut self, import_result: ImportResult);
    /// LogFilePort::importRefused.
    fn import_refused(&mut self, import_refused: ImportRefused);
}

/// The readers of the attributes the shack log owns: Ranking over workedBeforePort, the QSOs over
/// completedQSOPort, the controls, the ShackUI and the shack.
pub trait ReadersSeam {
    /// The value has changed; it is read from ShackLog after the call. A change made and undone
    /// within one call of ShackLog may go untold.
    fn changed(&mut self, value: ShackLogValue);
}

/// One of the files the shack log keeps from one run to the next (WsjtRustShackLog::LogFile).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShackLogFile {
    /// The file of the callsign log of this callsign, in capitals (fileName).
    OfCallsign(String),
    /// The log file without a callsign (fileNameWithoutCallsign).
    WithoutCallsign,
}

/// The log files, which the shack log keeps from one run to the next ('CL-010-23'). The product
/// fills it with a LogFolder.
///
/// No call waits: for a file another program has locked it answers StoreError::Locked at once,
/// and the shack log waits, by asking again. No call creates a directory. A write is made in one
/// step: after an error the file is as it was before the call.
pub trait StoreSeam {
    /// The path of `file`, whether or not it stands there.
    fn path(&self, file: &ShackLogFile) -> PathBuf;
    /// The callsigns, in capitals, of which a file stands there. None where the directory does not
    /// exist; every other failure is an error.
    fn callsigns(&mut self) -> Result<Vec<String>, StoreError>;
    /// The whole content of `file`. `Ok(None)` only where the PC's operating system answers
    /// that the file or its directory does not exist; every other failed read is an error.
    fn read(&mut self, file: &ShackLogFile) -> Result<Option<Vec<u8>>, StoreError>;
    /// Creates `file` with `content`. One that stands there, locked or not, is
    /// StoreError::Failed and is left as it is. The shack log calls it for each write of a file
    /// that was not there at the start until one succeeds, and one of the next two for every
    /// other write.
    fn create(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError>;
    /// Makes `content` the whole content of `file`, whether or not it still stands there.
    fn replace(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError>;
    /// `replace` where the file read is of an earlier form, the one of number `form`: the file
    /// that stands there stays beside it, unchanged, as its copy under the next free name
    /// ('CL-010-39'). A copy that cannot be kept is an error, and an error leaves no copy but one
    /// that cannot be taken away. Without a file there it keeps none. The shack log calls it
    /// for each write after the read of such a file until one succeeds.
    fn replace_with_copy(
        &mut self,
        file: &ShackLogFile,
        content: &[u8],
        form: i64,
    ) -> Result<(), StoreError>;
    /// Keeps the log file without a callsign aside, unchanged, under the next free name
    /// ('CL-010-38'). With `waiting`, a file of that content takes its place in the same step: a
    /// run that ends within the call leaves the one or the other in that place.
    fn keep_aside(&mut self, waiting: Option<&[u8]>) -> Result<(), StoreError>;
}

/// Why a call of StoreSeam did nothing.
#[derive(Debug)]
pub enum StoreError {
    /// Another program has the file locked.
    Locked,
    /// Every other failure: a read error or a write error at once.
    Failed(io::Error),
}

/// The UDP of the PC, by which the externalLogMessages connection
/// (WsjtRustShackLog::ExternalLogLink) reaches each UDPTarget. The product fills it with an
/// OperatingSystemUdp.
pub trait UdpSeam {
    /// Begins to open a link to one UDPTarget and gives the opening, without waiting for the
    /// network. The opening may already have ended when the call returns; the shack log asks it
    /// in the same call, and in each later `run` while it has not ended.
    fn open(&mut self, opening: &LinkOpening) -> Box<dyn UdpOpening>;
}

/// The opening of one link of the externalLogMessages connection. Dropping it before its end
/// gives it up: no link opens from it, and nothing is sent.
pub trait UdpOpening {
    /// The end of the opening, once it has ended; absent while it runs. It does not wait. Its
    /// link, or an error: the link cannot be opened (socketUnavailable), an address that does
    /// not resolve among them. After its end the shack log asks it no more.
    fn ended(&mut self) -> Option<io::Result<Box<dyn UdpLink>>>;
}

/// One open link of the externalLogMessages connection. Dropping it closes it, without waiting
/// for the network, and sends nothing.
pub trait UdpLink {
    /// Sends one datagram to the link's UDPTarget, without waiting for the network. An error:
    /// it could not be sent (sendFailed).
    fn send(&mut self, datagram: &[u8]) -> io::Result<()>;
    /// The datagrams that arrived on the link since the last call, from any address, in the
    /// order they arrived; it waits for none.
    fn received(&mut self) -> Vec<Vec<u8>>;
}

/// What a link of the externalLogMessages connection opens with: a UDPTarget's address and port,
/// and the options of a multicast address.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LinkOpening {
    /// UDPTarget::address, as the settings give it: an IPv4 address, an IPv6 address without
    /// brackets, or a host name.
    pub address: String,
    /// UDPTarget::port.
    pub port: u16,
    /// What the link sends with where `address` is, or resolves to, a multicast address; else
    /// it is not used.
    pub multicast: MulticastOptions,
}

/// The options of a link to a multicast address ('CL-040-01').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MulticastOptions {
    /// UDPTarget::multicastTtl: the TTL, or the hop limit for IPv6, from 0 to 255.
    pub ttl: u32,
    /// UDPTarget::multicastInterface; absent: the system chooses.
    pub interface: Option<MulticastInterface>,
    /// Multicast loopback.
    pub loopback: bool,
}

/// UDPTarget::multicastInterface, in its two forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MulticastInterface {
    /// An IPv4 address of the interface.
    V4Address(Ipv4Addr),
    /// An IPv6 interface index, from 1.
    V6Index(u32),
}

/// The running of TQSL by the lotwUpload connection (WsjtRustShackLog::LoTWUploadLink). The product
/// fills it with an OperatingSystemTqsl.
pub trait TqslSeam {
    /// Starts TQSL and gives its process without waiting for it. An error: TQSL could not be
    /// started (tqslNotFound).
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>>;
}

/// TQSL's process of one run. Dropping it leaves nothing of it running that `end` did not
/// end.
pub trait TqslProcess {
    /// TQSL's exit code once it has ended; absent while it runs. It does not wait.
    fn exit_code(&mut self) -> Option<i32>;
    /// Ends the process.
    fn end(&mut self);
}

/// The command by which TQSL is started.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TqslCommand {
    /// The program.
    pub program: TqslProgram,
    /// Its arguments, as LoTWUploadLink gives them, the file last.
    pub arguments: Vec<OsString>,
}

/// Which program is TQSL.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TqslProgram {
    /// The program SettingsPort::tqslPath names.
    Path(PathBuf),
    /// `tqsl`, as the PC finds it by its search path.
    SearchPath,
}

/// The files of an upload to LoTW: the ADIF file of each run of TQSL, which TQSL reads, and the
/// signed file, which it writes. Where they stand is the filler's. The product fills it with an
/// UploadFolder.
pub trait UploadFileSeam {
    /// Writes `text` as UTF-8 into a new file and gives its path. It has an extension, and no file
    /// stands at the path with `.tq8` in its place, that of the signed file.
    fn write(&mut self, text: &str) -> Result<PathBuf, FileNotWritten>;
    /// The whole content of the signed file at `path`, once TQSL's run has ended; an error where
    /// none stands there or it cannot be read. A filler that starts no TQSL has none.
    fn read_signed(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        let _ = path;
        Err(io::ErrorKind::NotFound.into())
    }
    /// Takes an ADIF file or a signed file out; a file that is not there is no error.
    fn remove(&mut self, path: &Path) -> io::Result<()>;
}

/// The path of the signed file of the run of TQSL that is given the ADIF file at `path`
/// (LoTWUploadLink).
pub(crate) fn signed_path(path: &Path) -> PathBuf {
    path.with_extension("tq8")
}

/// An ADIF file for TQSL could not be written whole (fileNotWritten).
#[derive(Debug)]
pub struct FileNotWritten {
    /// The file that stands, not written whole; absent where none stands.
    pub path: Option<PathBuf>,
    /// Why.
    pub error: io::Error,
}

/// The PC's random source, from which the shack log draws the 'app_wsjtrust_contact_id' of a
/// record added by a log import ('CL-010-18'). The product fills it with
/// wsjt_rust_settings::OperatingSystemRandom.
pub trait RandomSeam {
    /// A number drawn at random, every value equally likely.
    fn random_u32(&mut self) -> u32;
}
