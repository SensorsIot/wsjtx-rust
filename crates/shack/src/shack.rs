//! WstxShack::Shack: its life, the one emergency halt and what it gives its parts ('CL-005-09',
//! 'CL-008-20').
//!
//! The parts of the shack stand behind its CodeSeams. A seam gives a value at once and hands an
//! order on without waiting; none calls the shack while the shack calls it.

use wstx_radiocontroller::HaltCause;
use wstx_shacklog::LogFileRead;
use wstx_ui::ShackCloseAnswer;

/// The CodeSeams of WstxShack::Shack, filled by the entry point.
pub struct ShackSeams {
    /// Shack::radioHaltPort and what the shack reads of and orders Shack::radioController.
    pub radio_controller: Box<dyn RadioControllerSeam>,
    /// Shack::emergencyHaltPort and what the shack reads of and orders Shack::stations.
    pub stations: Box<dyn StationsSeam>,
    /// Shack::ownSettingsPort and what the shack reads of Shack::settings.
    pub settings: Box<dyn SettingsSeam>,
    /// What the shack reads of and orders Shack::shackLog.
    pub shack_log: Box<dyn ShackLogSeam>,
    /// Shack::shackLifePort, its question.
    pub shack_ui: Box<dyn ShackUISeam>,
    /// Whether another shack runs on the PC; in the product OperatingSystemOtherShack.
    pub other_shack: Box<dyn OtherShackSeam>,
    /// The end of the PC's session; in the product OperatingSystemPcSession.
    pub pc_session: Box<dyn PcSessionSeam>,
    /// Where the read error of the shack log is told.
    pub read_error: Box<dyn ReadErrorSeam>,
    /// The time that has passed; in the product OperatingSystemPassedTime.
    pub passed_time: Box<dyn PassedTimeSeam>,
}

/// WstxRadioController::RadioHaltPort and RadioController, as the shack uses them.
pub trait RadioControllerSeam {
    /// RadioHaltPort::haltTransmitter. It overtakes everything that waits for the radio thread. At
    /// the operator's halt the shack gives it first, before the stations their EmergencyHalt
    /// ('CL-008-20').
    fn halt_transmitter(&mut self);
    /// ShackEnds.
    fn shack_ends(&mut self);
    /// RadioController::noRadio.
    fn no_radio(&self) -> bool;
    /// RadioController::linkClosed.
    fn link_closed(&self) -> bool;
}

/// Shack::stations, all of them.
pub trait StationsSeam {
    /// EmergencyHaltPort::haltGiven, to every station.
    fn emergency_halt(&mut self, halt_cause: HaltCause);
    /// ShutDownStation, to every station.
    fn shut_down_station(&mut self);
    /// Whether every station is in shutdown. What a station hands over last has then reached the
    /// shack log and the settings, so that their ShackEnds comes after it ('CL-005-09').
    fn all_in_shutdown(&self) -> bool;
    /// Whether a station has a selected contest.
    fn contest_selected(&self) -> bool;
}

/// WstxSettings::SettingsPort over shackOwnSettings, and ShackSettings.
pub trait SettingsSeam {
    /// The SaveShack of stationsPausedAtEnd, a part's own request.
    fn save_stations_paused_at_end(&mut self, stations_paused_at_end: bool);
    /// ShackSettings::stationsPausedAtEnd.
    fn stations_paused_at_end(&self) -> bool;
    /// ShackSettings::saving.
    fn saving(&self) -> bool;
}

/// WstxShackLog::ShackLog, as the shack uses it.
pub trait ShackLogSeam {
    /// ShackLog::logFileRead.
    fn log_file_read(&self) -> Option<LogFileRead>;
    /// ShackLog::lotwUploadDone.
    fn lotw_upload_done(&self) -> bool;
    /// ShackEnds.
    fn shack_ends(&mut self);
}

/// WstxUI::ShackLifePort, what goes to the ShackUI beside the values of ShackValue.
pub trait ShackUISeam {
    /// shackCloseQuestion.
    fn shack_close_question(&mut self);
}

/// Whether another shack runs on the PC, under whichever user and from whichever directory.
pub trait OtherShackSeam {
    /// Claims the PC for this shack until the process ends, however it ends; false: another shack
    /// has it.
    fn claim(&mut self) -> bool;
}

/// The PC's session: the user logs off or the PC shuts down, which counts as a confirmed closing.
pub trait PcSessionSeam {
    /// Whether the PC has asked the program to end.
    fn ends(&self) -> bool;
    /// The shack has ended: the PC may go on with its end.
    fn released(&mut self);
}

/// Where the operator at the PC is told that the shack log could not be read: the shack ends then,
/// and no BrowserPage is there to show it.
pub trait ReadErrorSeam {
    /// Tells it, with the path of the log file.
    fn log_file_read_error(&mut self);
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
    /// stationsStarted.
    StationsStarted,
    /// stationsPaused.
    StationsPaused,
    /// ending.
    Ending,
    /// ended.
    Ended,
}

/// WstxShack::ShackStartRefusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackStartRefusal {
    /// otherShack.
    OtherShack,
    /// shackLogUnusable.
    ShackLogUnusable,
    /// listenerRefused.
    ListenerRefused,
}

/// The attributes the shack owns and its parts read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackValue {
    /// stationsRunning.
    StationsRunning(bool),
    /// shackClosing.
    ShackClosing(bool),
    /// shackInService.
    ShackInService(bool),
    /// contestInForce.
    ContestInForce(bool),
}

/// WstxShack::Shack.
pub struct Shack {
    _seams: ShackSeams,
}

impl Shack {
    /// WstxShack::Shack at the start of the program: it claims the PC, and is in startup, or ended
    /// where another shack runs.
    pub fn new(seams: ShackSeams) -> Self {
        todo!()
    }

    /// Takes the changes of what it reads and the passed time; to be called at each of them and at
    /// most 100 ms apart. It gives the values that changed, for whoever reads them.
    pub fn run(&mut self) -> Vec<ShackValue> {
        todo!()
    }

    /// The operator link cannot listen ('CL-003-07').
    pub fn listener_refused(&mut self) {
        todo!()
    }

    /// HaltRequestPort::emergencyHaltRequest, from the ShackUI or a StationUI.
    pub fn emergency_halt_request(&mut self) {
        todo!()
    }

    /// RadioHaltPort::haltCauseSeen.
    pub fn halt_cause_seen(&mut self, halt_cause: HaltCause) {
        todo!()
    }

    /// ShackLifePort::startStations.
    pub fn start_stations(&mut self) {
        todo!()
    }

    /// ShackLifePort::pauseStations.
    pub fn pause_stations(&mut self) {
        todo!()
    }

    /// ShackLifePort::shackCloseRequest.
    pub fn shack_close_request(&mut self) {
        todo!()
    }

    /// ShackLifePort::shackCloseAnswer.
    pub fn shack_close_answer(&mut self, shack_close_answer: ShackCloseAnswer) {
        todo!()
    }

    /// life.
    pub fn life(&self) -> ShackLife {
        todo!()
    }

    /// startRefusal.
    pub fn start_refusal(&self) -> Option<ShackStartRefusal> {
        todo!()
    }
}
