//! WsjtRustShack::Shack: its life, the one emergency halt and what it gives its parts ('CL-005-09',
//! 'CL-008-20').
//!
//! The parts of the shack stand behind its CodeSeams. A seam gives a value at once and hands an
//! order on without waiting; none calls the shack while the shack calls it.

use std::path::{Path, PathBuf};

use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_settings::StationLetter;
use wsjt_rust_shacklog::LogFileRead;
use wsjt_rust_ui::ShackCloseAnswer;

use crate::limits::shack_end_limits;

/// The CodeSeams of WsjtRustShack::Shack, filled by the entry point.
pub struct ShackSeams {
    /// Shack::radioHaltPort and what the shack reads of and orders Shack::radioController.
    pub radio_controller: Box<dyn RadioControllerSeam>,
    /// Shack::emergencyHaltPort and what the shack reads of and orders Shack::stations.
    pub stations: Box<dyn StationsSeam>,
    /// What the shack reads of Shack::settings.
    pub settings: Box<dyn SettingsSeam>,
    /// What the shack reads of and orders Shack::shackLog.
    pub shack_log: Box<dyn ShackLogSeam>,
    /// What the shack has of the PC.
    pub pc: PcSeams,
    /// The time that has passed; in the product OperatingSystemPassedTime.
    pub passed_time: Box<dyn PassedTimeSeam>,
}

/// What the shack has of the PC. A run hands it on to the one that starts after it, so that the PC
/// stays claimed between the two and the end of its session is not missed ('CL-005-09').
pub struct PcSeams {
    /// Whether another shack runs on the PC; in the product OperatingSystemOtherShack.
    pub other_shack: Box<dyn OtherShackSeam>,
    /// The end of the PC's session; in the product OperatingSystemPcSession.
    pub pc_session: Box<dyn PcSessionSeam>,
    /// Where the operator is told why the start ended.
    pub start_error: Box<dyn StartErrorSeam>,
}

/// WsjtRustRadioController::RadioHaltPort and RadioController, as the shack uses them.
pub trait RadioControllerSeam {
    /// RadioHaltPort::haltTransmitter. It overtakes everything that waits for the radio thread. At
    /// the operator's halt the shack gives it first, before the stations their EmergencyHalt
    /// ('CL-008-20').
    fn halt_transmitter(&mut self);
    /// ShackEnds.
    fn shack_ends(&mut self);
    /// RadioController::slicesOffered: as many stations the shack has, at most six
    /// (stationsAsSlices).
    fn slices_offered(&self) -> i64;
    /// RadioController::linkClosed.
    fn link_closed(&self) -> bool;
}

/// Shack::stations, all of them.
pub trait StationsSeam {
    /// The station of the letter starts, in startup, with Auto off and with what its StationRecord
    /// keeps: at the shack's start, and when slicesOffered rises ('CL-005-09').
    fn add_station(&mut self, letter: StationLetter);
    /// The station of the letter ends, when slicesOffered falls below its place; its StationRecord
    /// stays ('CL-005-09').
    fn end_station(&mut self, letter: StationLetter);
    /// EmergencyHaltPort::haltGiven, to every station.
    fn emergency_halt(&mut self, halt_cause: HaltCause);
    /// ShutDownStation, to every station.
    fn shut_down_station(&mut self);
    /// Whether every station is in shutdown. What a station hands over last has then reached the
    /// shack log and the settings, so that the shack log's ShackEnds and the reading of `saving`
    /// come after it ('CL-005-09').
    fn all_in_shutdown(&self) -> bool;
}

/// WsjtRustSettings::ShackSettings, as the shack uses it.
pub trait SettingsSeam {
    /// ShackSettings::saving.
    fn saving(&self) -> bool;
    /// ShackSettings::callsign, as last kept.
    fn callsign(&self) -> String;
}

/// WsjtRustShackLog::ShackLog, as the shack uses it.
pub trait ShackLogSeam {
    /// ShackLog::logFileRead.
    fn log_file_read(&self) -> Option<LogFileRead>;
    /// ShackLog::unusableLogFile, there with LogFileRead::ReadError.
    fn unusable_log_file(&self) -> Option<PathBuf>;
    /// ShackLog::lotwUploadDone.
    fn lotw_upload_done(&self) -> bool;
    /// ShackEnds.
    fn shack_ends(&mut self);
}

/// Whether another shack runs on the PC, under whichever user and from whichever directory.
pub trait OtherShackSeam {
    /// Claims the PC for this shack until the process ends, however it ends; false: another shack
    /// has it. Each run of the shack claims it on the same seam, and one that has it keeps it.
    fn claim(&mut self) -> bool;
}

/// The PC's session: the user logs off or the PC shuts down, which counts as a confirmed closing.
pub trait PcSessionSeam {
    /// Whether the PC has asked the program to end.
    fn ends(&self) -> bool;
    /// The shack has ended and starts no more: the PC may go on with its end.
    fn released(&mut self);
}

/// Where the operator at the PC is told why the start ends with it: no BrowserPage is there to show
/// it ('CL-005-09').
pub trait StartErrorSeam {
    /// Tells 'Log file read error · <path of the log file>'.
    fn log_file_read_error(&mut self, log_file: &Path);
    /// Tells 'Data folder not ready · <path>', the directory or file that caused it.
    fn data_folder_not_ready(&mut self, path: &Path);
}

/// The time that has passed, in ms from an origin of its own. It never goes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PassedTimeMs(pub i64);

/// The passed time of ShackEndLimits and of SocketProtocol.
pub trait PassedTimeSeam: Send + Sync {
    /// The passed time, read now.
    fn read(&self) -> PassedTimeMs;
}

/// Shack::life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackLife {
    /// startup.
    Startup,
    /// inService.
    InService,
    /// ending.
    Ending,
    /// finishing.
    Finishing,
    /// ended.
    Ended,
}

/// WsjtRustShack::ShackStartRefusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackStartRefusal {
    /// otherShack.
    OtherShack,
    /// dataDirectoryNotReady.
    DataDirectoryNotReady,
    /// shackLogUnusable.
    ShackLogUnusable,
    /// listenerRefused.
    ListenerRefused,
}

/// The attributes the shack owns and its parts read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackValue {
    /// shackClosing.
    ShackClosing(bool),
    /// shackInService.
    ShackInService(bool),
}

/// The letters of the stations, in the order of the slices.
pub(crate) const STATION_LETTERS: [StationLetter; 6] = [
    StationLetter::A,
    StationLetter::B,
    StationLetter::C,
    StationLetter::D,
    StationLetter::E,
    StationLetter::F,
];

/// WsjtRustShack::Shack.
pub struct Shack {
    seams: ShackSeams,
    life: ShackLife,
    start_refusal: Option<ShackStartRefusal>,
    /// How many stations it has: those of the first letters.
    stations: usize,
    /// The passed time of its order to the radio controller to end.
    ends_since: PassedTimeMs,
    /// callsignAtStart, once the settings are read.
    callsign_at_start: Option<String>,
    starts_again: bool,
    /// The values that changed since the last `run` gave them.
    changed: Vec<ShackValue>,
}

impl Shack {
    /// WsjtRustShack::Shack at its start: it claims the PC, and is in startup, or ended where
    /// another shack runs.
    pub fn new(mut seams: ShackSeams) -> Self {
        let claimed = seams.pc.other_shack.claim();
        let mut shack = Self {
            seams,
            life: ShackLife::Startup,
            start_refusal: None,
            stations: 0,
            ends_since: PassedTimeMs(0),
            callsign_at_start: None,
            starts_again: false,
            changed: Vec::new(),
        };
        if !claimed {
            shack.refuse_start(ShackStartRefusal::OtherShack);
        }
        shack
    }

    /// The settings are read: the callsign they hold now is callsignAtStart. To be called once,
    /// before any request reaches them.
    pub fn settings_read(&mut self) {
        self.callsign_at_start = Some(self.seams.settings.callsign());
    }

    /// Takes the changes of what it reads and the passed time; to be called at each of them and at
    /// most 100 ms apart. It gives the values that changed, for whoever reads them.
    pub fn run(&mut self) -> Vec<ShackValue> {
        if self.life == ShackLife::Startup {
            self.run_startup();
        }
        if matches!(self.life, ShackLife::Startup | ShackLife::InService) {
            self.follow_slices();
        }
        if self.seams.pc.pc_session.ends() {
            self.confirmed_closing();
        }
        if self.life == ShackLife::InService && self.callsign_changed() {
            self.starts_again = true;
            self.close();
        }
        if self.life == ShackLife::Ending && self.seams.stations.all_in_shutdown() {
            self.seams.shack_log.shack_ends();
            self.life = ShackLife::Finishing;
        }
        if self.life == ShackLife::Finishing && self.all_finished() {
            self.changed.push(ShackValue::ShackInService(false));
            self.end();
        }
        std::mem::take(&mut self.changed)
    }

    /// The dataDirectory cannot be made ready ('CL-005-20'), because of the directory or file
    /// `path`: the operator is told, and the start ends.
    pub fn data_directory_not_ready(&mut self, path: &Path) {
        if self.life == ShackLife::Startup {
            self.seams.pc.start_error.data_folder_not_ready(path);
            self.refuse_start(ShackStartRefusal::DataDirectoryNotReady);
        }
    }

    /// The operator link cannot listen ('CL-003-07').
    pub fn listener_refused(&mut self) {
        if self.life == ShackLife::Startup {
            self.refuse_start(ShackStartRefusal::ListenerRefused);
        }
    }

    /// HaltRequestPort::emergencyHaltRequest, from the ShackUI or a StationUI.
    pub fn emergency_halt_request(&mut self) {
        if self.halts() {
            self.seams.radio_controller.halt_transmitter();
            self.seams.stations.emergency_halt(HaltCause::OperatorAsked);
        }
    }

    /// RadioHaltPort::haltCauseSeen.
    pub fn halt_cause_seen(&mut self, halt_cause: HaltCause) {
        if self.halts() {
            self.seams.stations.emergency_halt(halt_cause);
        }
    }

    /// ShackLifePort::shackCloseAnswer: the closing is confirmed.
    pub fn shack_close_answer(&mut self, _shack_close_answer: ShackCloseAnswer) {
        self.confirmed_closing();
    }

    /// startsAgain: once this run has ended, a new one follows.
    pub fn starts_again(&self) -> bool {
        self.starts_again
    }

    /// The run is over: what the shack has of the PC, for the run that follows.
    pub fn into_pc(self) -> PcSeams {
        self.seams.pc
    }

    /// life.
    pub fn life(&self) -> ShackLife {
        self.life
    }

    /// startRefusal.
    pub fn start_refusal(&self) -> Option<ShackStartRefusal> {
        self.start_refusal
    }

    fn halts(&self) -> bool {
        matches!(self.life, ShackLife::Startup | ShackLife::InService)
    }

    fn run_startup(&mut self) {
        match self.seams.shack_log.log_file_read() {
            None => {}
            Some(LogFileRead::RecordsRead | LogFileRead::NoLogFile) => {
                self.life = ShackLife::InService;
                self.changed.push(ShackValue::ShackInService(true));
            }
            Some(LogFileRead::ReadError) => {
                let log_file = self.seams.shack_log.unusable_log_file();
                let log_file = log_file.unwrap_or_default();
                self.seams.pc.start_error.log_file_read_error(&log_file);
                self.refuse_start(ShackStartRefusal::ShackLogUnusable);
            }
        }
    }

    /// stationsAsSlices, in startup and in service: a start ended at once, before the first run,
    /// starts no station ('CL-005-09').
    fn follow_slices(&mut self) {
        let offered = usize::try_from(self.seams.radio_controller.slices_offered())
            .unwrap_or(0)
            .min(STATION_LETTERS.len());
        while self.stations < offered {
            self.seams
                .stations
                .add_station(STATION_LETTERS[self.stations]);
            self.stations += 1;
        }
        while self.stations > offered {
            self.stations -= 1;
            self.seams
                .stations
                .end_station(STATION_LETTERS[self.stations]);
        }
    }

    fn callsign_changed(&self) -> bool {
        let at_start = self.callsign_at_start.as_ref();
        at_start.is_some_and(|callsign| *callsign != self.seams.settings.callsign())
    }

    /// In service the shack closes; one that closes already starts no more.
    fn confirmed_closing(&mut self) {
        match self.life {
            ShackLife::InService => self.close(),
            ShackLife::Ending | ShackLife::Finishing => self.starts_again = false,
            ShackLife::Startup | ShackLife::Ended => {}
        }
    }

    /// The entry into `ending`.
    fn close(&mut self) {
        self.life = ShackLife::Ending;
        self.changed.push(ShackValue::ShackClosing(true));
        self.seams.stations.shut_down_station();
        self.seams.radio_controller.halt_transmitter();
        self.seams.radio_controller.shack_ends();
        self.ends_since = self.seams.passed_time.read();
    }

    fn all_finished(&self) -> bool {
        let close_wait_over =
            self.seams.passed_time.read().0 - self.ends_since.0 >= shack_end_limits::CLOSE_WAIT_MS;
        (self.seams.radio_controller.link_closed() || close_wait_over)
            && !self.seams.settings.saving()
            && self.seams.shack_log.lotw_upload_done()
    }

    fn refuse_start(&mut self, start_refusal: ShackStartRefusal) {
        self.start_refusal = Some(start_refusal);
        self.end();
    }

    fn end(&mut self) {
        self.life = ShackLife::Ended;
        if !self.starts_again {
            self.seams.pc.pc_session.released();
        }
    }
}

#[cfg(test)]
mod tests;
