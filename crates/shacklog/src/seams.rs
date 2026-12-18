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

use wstx_bandpicture::StationStatus;
use wstx_settings::{CabrilloHeader, Contest, RunDirectory, UDPTarget};
use wstx_shacktime::CurrentTimeMs;

use crate::port::{
    ADIFFile, CabrilloFile, CabrilloRefused, ImportRefused, ImportResult, LogAgainAnswer,
    LogFailed, QSOKept, ShackLogValue,
};

/// ShackLog::settingsPort (~WstxSettings::SettingsPort), connection shackLogSettings. The shack
/// log reads each value when it needs it; of their changes it is told only that of udpTargets
/// (ShackLog::udp_targets_changed).
pub trait SettingsSeam {
    /// SettingsPort::callsign; empty: the shack has none.
    fn callsign(&self) -> String;
    /// SettingsPort::cabrilloHeader.
    fn cabrillo_header(&self) -> CabrilloHeader;
    /// SettingsPort::udpTargets, in their order.
    fn udp_targets(&self) -> Vec<UDPTarget>;
    /// SettingsPort::tqslPath.
    fn tqsl_path(&self) -> Option<String>;
    /// SettingsPort::lotwStationLocation.
    fn lotw_station_location(&self) -> Option<String>;
    /// SettingsPort::runDirectory, the same for the whole run.
    fn run_directory(&self) -> RunDirectory;
}

/// The attributes of ShackLog the shack binds to its stations (WstxShack::Shack, the binds of
/// shackLog). The shack log reads them when it needs them; of their changes it is told only
/// those of the contests' selection (ShackLog::contest_selection_changed). ShackLog::shackInService
/// is no value here: its two turns come as ShackLog::shack_in_service_turns_true and
/// ShackLog::shack_in_service_turns_false.
pub trait ShackSeam {
    /// ShackLog::selectedContests: the contests selected at the stations, in the order of the
    /// stations.
    fn selected_contests(&self) -> Vec<Contest>;
    /// ShackLog::contestSelectedAt: the moment of each selection, YYYY-MM-DDTHH:MM:SSZ, in the
    /// same order.
    fn contest_selected_at(&self) -> Vec<String>;
    /// ShackLog::autoOnAtStations, in the order of the stations.
    fn auto_on_at_stations(&self) -> Vec<bool>;
}

/// ShackLog::stationReportsPort (~WstxBandPicture::StationReportsPort), its attribute; its items
/// come to ShackLog as wstx_bandpicture::ShackLogSeam.
pub trait StationReportsSeam {
    /// StationReportsPort::stationStatus of every station of the shack, one each.
    fn station_statuses(&self) -> Vec<StationStatus>;
}

/// ShackLog::shackTimePort (~WstxShackTime::ShackTimePort), connection shackLogShackTime. It
/// dates a record's 'created_timestamp' and 'lotw_qslsdate' and nothing else.
pub trait ShackTimeSeam {
    /// ShackTimePort::currentTimeMs, read now.
    fn current_time(&self) -> CurrentTimeMs;
}

/// The time that has passed, in ms from an origin of its own. It never goes back, and no change
/// of the PC clock or of the shack time moves it. The time the PC sleeps counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PassedTimeMs(pub i64);

/// The passed time of the heartbeat's pulse, the decode hold, the tries of the store and TQSL's
/// time limit ('CL-040-01', 'CL-040-04', 'CL-010-23', 'CL-010-33'). OperatingSystemPassedTime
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
    /// LogFilePort::logFailed.
    fn log_failed(&mut self, log_failed: LogFailed);
}

/// The readers of the attributes the shack log owns: Ranking over workedBeforePort, the QSOs over
/// completedQSOPort, the controls, the ShackUI and the shack.
pub trait ReadersSeam {
    /// The value has changed; it is read from ShackLog after the call. A change made and undone
    /// within one call of ShackLog may go untold.
    fn changed(&mut self, value: ShackLogValue);
}

/// The folder in which the shack log keeps its records from one run to the next ('CL-010-23'),
/// file by file; the shack log names the files. The product fills it with a LogFolder. In a run
/// whose runDirectory is missing the shack log calls none of it.
///
/// An error is a refusal of the store. A run of the shack may end, by a crash or a loss of power,
/// during any call: what each call promises for that case is said at the call.
pub trait StoreSeam {
    /// The whole content of the file `name`; `Ok(None)` where the folder holds no such file.
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>>;
    /// Makes `content` the whole content of the file `name`, created where it is not there,
    /// durable before `Ok`. After an error or an end of the run during the call, the file
    /// holds anything.
    fn write(&mut self, name: &str, content: &[u8]) -> io::Result<()>;
    /// Adds `content` at the end of the file `name`, durable before `Ok`. A file that is not
    /// there is an error (`NotFound`), and the call creates nothing: a file is created only by
    /// `write`. After an error or an end of the run during the call, the file holds its content
    /// before and any beginning of `content`.
    fn append(&mut self, name: &str, content: &[u8]) -> io::Result<()>;
    /// Puts the file `from` in the place of the file `to` in one step, durable before `Ok`;
    /// `from` is then gone. After an error or an end of the run during the call, `to` holds
    /// either its content before or that of `from`.
    fn replace(&mut self, from: &str, to: &str) -> io::Result<()>;
    /// Takes the file `name` out of the folder, durable before `Ok`; a file that is not there
    /// is no error.
    fn remove(&mut self, name: &str) -> io::Result<()>;
}

/// The UDP of the PC, by which the externalLogMessages connection (WstxShackLog::ExternalLogLink)
/// reaches each UDPTarget. The product fills it with an OperatingSystemUdp.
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

/// The running of TQSL by the lotwUpload connection (WstxShackLog::LoTWUploadLink). The product
/// fills it with an OperatingSystemTqsl.
pub trait TqslSeam {
    /// Starts TQSL and gives its process without waiting for it. An error: TQSL could not be
    /// started (tqslNotFound).
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>>;
}

/// TQSL's process of one upload. Dropping it leaves nothing of it running that `end` did not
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

/// The ADIF file of an upload to LoTW, which TQSL reads. Where it stands is the filler's. The
/// product fills it with an UploadFolder.
pub trait UploadFileSeam {
    /// Writes `text` as UTF-8 into a new file and gives its path.
    fn write(&mut self, text: &str) -> Result<PathBuf, FileNotWritten>;
    /// Takes the file out; a file that is not there is no error.
    fn remove(&mut self, path: &Path) -> io::Result<()>;
}

/// The upload file could not be written whole (fileNotWritten).
#[derive(Debug)]
pub struct FileNotWritten {
    /// The file that stands, not written whole; absent where none stands.
    pub path: Option<PathBuf>,
    /// Why.
    pub error: io::Error,
}

/// The PC's random source, from which the shack log draws the 'app_wstxrust_contact_id' of a
/// record added by a log import ('CL-010-18'). The product fills it with
/// wstx_settings::OperatingSystemRandom.
pub trait RandomSeam {
    /// A number drawn at random, every value equally likely.
    fn random_u32(&mut self) -> u32;
}
