//! WsjtRustShack::Shack: its life, the one emergency halt and what it gives its parts ('CL-005-09',
//! 'CL-008-20').
//!
//! The parts of the shack stand behind its CodeSeams. A seam gives a value at once and hands an
//! order on without waiting; none calls the shack while the shack calls it.

use std::path::{Path, PathBuf};

use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_settings::{SettingsQuestion, StationLetter};
use wsjt_rust_shacklog::LogFileRead;
use wsjt_rust_ui::ShackCloseAnswer;

use crate::limits::{app_window_limits, shack_end_limits};
use crate::operating_system::PlaceFile;
use crate::operator_link::{
    AppWindowId, AppWindowSeam, AppWindowsThere, ListenRefusalCode, PageOpening, WindowPlace,
};

/// The CodeSeams of WsjtRustShack::Shack, filled by the entry point.
pub struct ShackSeams {
    /// Shack::radioHaltPort and what the shack reads of and orders Shack::radioController.
    pub radio_controller: Box<dyn RadioControllerSeam>,
    /// Shack::emergencyHaltPort and what the shack reads of and orders Shack::ownStations.
    pub own_stations: Box<dyn StationsSeam>,
    /// What the shack reads of Shack::settings.
    pub settings: Box<dyn SettingsSeam>,
    /// What the shack reads of and orders Shack::shackLog.
    pub shack_log: Box<dyn ShackLogSeam>,
    /// What the shack has of the PC.
    pub pc: PcSeams,
    /// The TimeThatHasPassed; in the product OperatingSystemPassedTime.
    pub passed_time: Box<dyn PassedTimeSeam>,
}

/// What the shack has of the PC. A run hands it on to the one that starts after it, so that the PC
/// stays claimed between the two and the end of its session is not missed ('CL-005-09').
pub struct PcSeams {
    /// Whether another shack runs on the PC; in the product OperatingSystemOtherShack.
    pub other_shack: Box<dyn OtherShackSeam>,
    /// The end of the PC's session; in the product OperatingSystemPcSession.
    pub pc_session: Box<dyn PcSessionSeam>,
    /// Where the operator is told what failed at the start.
    pub start_error: Box<dyn StartErrorSeam>,
    /// The AppWindows on the PC.
    pub windows: ShackWindows,
}

/// WsjtRustRadioController::RadioHaltPort and RadioController, as the shack uses them.
pub trait RadioControllerSeam {
    /// RadioHaltPort::haltTransmitter. It overtakes everything that waits for the radio thread. At
    /// the operator's halt the shack gives it first, before the OwnStations their EmergencyHalt
    /// ('CL-008-20').
    fn halt_transmitter(&mut self);
    fn shack_ends(&mut self);
    /// RadioController::slicesOffered: as many OwnStations the shack has, at most six
    /// (stationsAsSlices).
    fn slices_offered(&self) -> i64;
    fn link_closed(&self) -> bool;
}

/// Shack::ownStations, all of them.
pub trait StationsSeam {
    /// The OwnStation of the letter starts, in startup, with Auto off and with what its
    /// StationRecord keeps: at the shack's start, and when slicesOffered rises ('CL-005-09').
    fn add_station(&mut self, letter: StationLetter);
    /// The OwnStation of the letter ends, when slicesOffered falls below its place; its
    /// StationRecord stays ('CL-005-09').
    fn end_station(&mut self, letter: StationLetter);
    /// EmergencyHaltPort::haltGiven, to every OwnStation.
    fn emergency_halt(&mut self, halt_cause: HaltCause);
    /// ShutDownStation, to every OwnStation.
    fn shut_down_station(&mut self);
    /// Whether every OwnStation is in shutdown. What an OwnStation hands over last has then reached
    /// the shack log and the settings, so that the shack log's ShackEnds and the reading of
    /// `saving` come after it ('CL-005-09').
    fn all_in_shutdown(&self) -> bool;
}

/// WsjtRustSettings::ShackSettings, as the shack uses it.
pub trait SettingsSeam {
    fn saving(&self) -> bool;
    /// ShackSettings::callsign, as last kept.
    fn callsign(&self) -> String;
    fn settings_question(&self) -> SettingsQuestion;
}

/// WsjtRustShackLog::ShackLog, as the shack uses it.
pub trait ShackLogSeam {
    fn log_file_read(&self) -> Option<LogFileRead>;
    /// ShackLog::unusableLogFile, there with LogFileRead::ReadError.
    fn unusable_log_file(&self) -> Option<PathBuf>;
    fn lotw_upload_done(&self) -> bool;
    fn shack_ends(&mut self);
}

/// The one shack that holds the PC, under whichever user and from whichever directory
/// ('CL-005-22'). The SysmlModel has no port or part for it.
pub trait OtherShackSeam {
    /// Claims the PC for this shack until the process ends, however it ends; false: another shack
    /// has it. Each run of the shack claims it on the same seam, and one that has it keeps it.
    fn claim(&mut self) -> bool;
    /// The origin under which the shack that holds the PC listens now; none while it gives none.
    fn origin(&self) -> Option<String>;
    /// This shack, which holds the PC, listens under `origin` from now on; none: it does not
    /// listen. An origin given ends with the process at the latest, however it ends.
    fn give_origin(&mut self, origin: Option<&str>);
}

/// The PC's session: the user logs off or the PC shuts down, which counts as a confirmed closing
/// (Shack::life). The SysmlModel has no port or part for it.
pub trait PcSessionSeam {
    /// Whether the PC has asked the program to end.
    fn ends(&self) -> bool;
    /// The shack has ended and starts no more: the PC may go on with its end.
    fn released(&mut self);
}

/// Where the operator at the PC is told what failed at the start: no BrowserPage is there to show
/// it ('CL-005-09'). The SysmlModel has no port or part for it.
pub trait StartErrorSeam {
    /// Shows him the text and returns without waiting until he closes it.
    fn tell(&mut self, text: &str);
}

/// The TimeThatHasPassed, in ms from an origin of its own. It never goes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PassedTimeMs(pub i64);

/// Window, link and shutdown waits must survive a change to the PC clock or shack time.
pub trait PassedTimeSeam: Send + Sync {
    /// The passed time, read now.
    fn read(&self) -> PassedTimeMs;
}

/// Shack::life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackLife {
    Startup,
    AwaitingSettings,
    InService,
    Ending,
    Finishing,
    Ended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackStartRefusal {
    OtherShack,
    DataDirectoryNotReady,
    ShackLogUnusable,
    ListenerRefused,
}

/// The attributes the shack owns and its parts read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackValue {
    ShackClosing(bool),
    ShackInService(bool),
}

/// The letters of the OwnStations, in the order of the slices.
pub(crate) const STATION_LETTERS: [StationLetter; 6] = [
    StationLetter::A,
    StationLetter::B,
    StationLetter::C,
    StationLetter::D,
    StationLetter::E,
    StationLetter::F,
];

pub struct Shack {
    seams: ShackSeams,
    life: ShackLife,
    start_refusal: Option<ShackStartRefusal>,
    /// The passed time of its start.
    started: PassedTimeMs,
    holds_pc: bool,
    ends_with_error: bool,
    /// How many OwnStations it has: those of the first letters.
    own_stations: usize,
    /// The passed time of its order to the radio controller to end.
    ends_since: PassedTimeMs,
    /// callsignAtStart, once the settings are read.
    callsign_at_start: Option<String>,
    starts_again: bool,
    /// Its life has ended after a confirmed closing, and its AppWindows are still to be closed.
    windows_to_close: bool,
    /// shackInService.
    in_service: bool,
    /// The values that changed since the last `run` gave them.
    changed: Vec<ShackValue>,
}

impl Shack {
    /// How long, in ms from its own start, a start waits for the origin of the shack that holds the
    /// PC, or for the PC ('CL-005-22').
    pub const ORIGIN_WAIT_MS: i64 = 10_000;

    /// WsjtRustShack::Shack at its start, in startup. It has not claimed the PC yet.
    pub fn new(seams: ShackSeams) -> Self {
        let started = seams.passed_time.read();
        Self {
            seams,
            life: ShackLife::Startup,
            start_refusal: None,
            started,
            holds_pc: false,
            ends_with_error: false,
            own_stations: 0,
            ends_since: PassedTimeMs(0),
            callsign_at_start: None,
            starts_again: false,
            windows_to_close: false,
            in_service: false,
            changed: Vec::new(),
        }
    }

    /// The first call of the shack ('CL-005-22'): it claims the PC, or shows the MainWindow of the
    /// shack that holds it and ends. True: it can do neither yet, and is to be called again, at most
    /// 100 ms later. Until it gives false nothing else of the program starts.
    // WSJT-X --rig-name permits separate instances with their own settings and logs.
    // One claim across Windows users and callsign restarts keeps a second launch from
    // competing for the same transmitter or writing another copy of the log.
    pub fn waits_for_pc(&mut self) -> bool {
        if self.holds_pc || self.life == ShackLife::Ended {
            return false;
        }
        let now = self.seams.passed_time.read();
        let pc = &mut self.seams.pc;
        // One that has asked for a MainWindow has done its work, whatever becomes of that shack.
        if !pc.windows.has_asked() {
            self.holds_pc = pc.other_shack.claim();
            if self.holds_pc {
                return false;
            }
            if let Some(origin) = pc.other_shack.origin() {
                pc.windows.origin = Some(origin);
            } else if now.0 - self.started.0 >= Self::ORIGIN_WAIT_MS {
                pc.start_error.tell(NO_ADDRESS);
                self.ends_with_error = true;
            } else {
                return true;
            }
        }
        if !self.ends_with_error {
            match self.seams.pc.windows.show(now) {
                Shown::NotYet => return true,
                Shown::Main => {}
                Shown::NotOpened => {
                    self.page_not_opened();
                    self.ends_with_error = true;
                }
            }
        }
        self.start_refusal = Some(ShackStartRefusal::OtherShack);
        self.end();
        false
    }

    /// The settings are read: the callsign they hold now is callsignAtStart. To be called once,
    /// before any request reaches them.
    pub fn settings_read(&mut self) {
        self.callsign_at_start = Some(self.seams.settings.callsign());
    }

    /// Takes the changes of what it reads and the passed time; to be called at each of them and at
    /// most 100 ms apart, once the shack holds the PC. It gives the values that changed, for whoever
    /// reads them.
    pub fn run(&mut self) -> Vec<ShackValue> {
        self.run_windows();
        if self.life == ShackLife::Startup {
            self.run_startup();
        }
        if self.life == ShackLife::AwaitingSettings {
            self.await_settings();
        }
        if self.has_stations() {
            self.follow_slices();
        }
        if self.seams.pc.pc_session.ends() {
            self.confirmed_closing();
        }
        if self.life == ShackLife::InService && self.callsign_changed() {
            self.starts_again = true;
            self.close();
        }
        if self.life == ShackLife::Ending && self.seams.own_stations.all_in_shutdown() {
            self.seams.shack_log.shack_ends();
            self.life = ShackLife::Finishing;
        }
        if self.life == ShackLife::Finishing && self.all_finished() {
            if self.in_service {
                self.in_service = false;
                self.changed.push(ShackValue::ShackInService(false));
            }
            self.windows_to_close = !self.starts_again;
            self.end();
        }
        std::mem::take(&mut self.changed)
    }

    /// The dataDirectory `path` cannot be created ('CL-005-09'): the operator is told, and the start
    /// ends.
    pub fn data_directory_not_ready(&mut self, path: &Path) {
        if self.life == ShackLife::Startup {
            let text = format!("Data folder not ready \u{b7} {}", path.display());
            self.seams.pc.start_error.tell(&text);
            self.refuse_start(ShackStartRefusal::DataDirectoryNotReady);
        }
    }

    /// The operator link cannot listen at `web_bind` ('CL-003-07'): the operator is told, and the
    /// start ends.
    pub fn listener_refused(&mut self, code: ListenRefusalCode, web_bind: &str) {
        if self.life == ShackLife::Startup {
            let cause = refusal_cause(code);
            let text = format!("Page not served \u{b7} {cause} \u{b7} {web_bind}");
            self.seams.pc.start_error.tell(&text);
            self.refuse_start(ShackStartRefusal::ListenerRefused);
        }
    }

    /// The operator link listens: every start of the program finds the origin from now on, and the
    /// shack goes by the MainWindows where `program_starts` says so: at the program's start, not at
    /// a new start after a change of the callsign ('CL-103-02').
    pub fn listens(&mut self, origin: &str, program_starts: bool) {
        self.seams.pc.other_shack.give_origin(Some(origin));
        let now = self.seams.passed_time.read();
        self.seams.pc.windows.listens(origin, program_starts, now);
        self.run_windows();
    }

    /// The operator link is about to stop listening.
    pub fn listens_no_longer(&mut self) {
        self.seams.pc.other_shack.give_origin(None);
    }

    /// Once its life has ended and the operator link listens no more: closes the AppWindows as
    /// 'CL-103-02' says, and then lets the PC's session end. True: they are not closed yet, and it is
    /// to be called again, at most 100 ms later, before the program ends.
    pub fn closes_windows(&mut self) -> bool {
        if !self.windows_to_close {
            return false;
        }
        let now = self.seams.passed_time.read();
        self.windows_to_close = self.seams.pc.windows.close_all(now);
        if !self.windows_to_close {
            self.seams.pc.pc_session.released();
        }
        self.windows_to_close
    }

    /// HaltRequestPort::emergencyHaltRequest, from the ShackUI or a StationUI.
    // WSJT-X requestTxStop stops Tune and Auto Tx but keeps the DX call and messages.
    // All OwnStations share this transmitter, so even a QSO waiting for its turn must end.
    pub fn emergency_halt_request(&mut self) {
        if self.has_stations() {
            self.seams.radio_controller.halt_transmitter();
            self.seams
                .own_stations
                .emergency_halt(HaltCause::OperatorAsked);
        }
    }

    // WSJT-X reconciles the reported dial in handle_transceiver_update. Our twins try to
    // restore the requested settings first. A difference they cannot clear must reach every
    // OwnStation so that none sends on a dial or in a mode it did not choose.
    pub fn halt_cause_seen(&mut self, halt_cause: HaltCause) {
        if self.has_stations() {
            self.seams.own_stations.emergency_halt(halt_cause);
        }
    }

    /// ShackLifePort::shackCloseAnswer: the closing is confirmed.
    // WSJT-X closeEvent starts shutdown when the main window closes. A BrowserPage can
    // disappear during another OwnStation's QSO, so only a confirmed UI close comes here.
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

    pub fn life(&self) -> ShackLife {
        self.life
    }

    pub fn start_refusal(&self) -> Option<ShackStartRefusal> {
        self.start_refusal
    }

    /// Whether its OwnStations follow the slices and are halted: until its end begins.
    fn has_stations(&self) -> bool {
        matches!(
            self.life,
            ShackLife::Startup | ShackLife::AwaitingSettings | ShackLife::InService
        )
    }

    /// Whether the program ends with an error because of how its start ended ('CL-005-09',
    /// 'CL-005-22').
    pub fn ends_with_error(&self) -> bool {
        self.ends_with_error
    }

    fn run_windows(&mut self) {
        let now = self.seams.passed_time.read();
        if self.life != ShackLife::Ended && !self.seams.pc.windows.run(now) {
            self.page_not_opened();
        }
    }

    /// Neither Edge nor the default browser can be started: tells the operator the origin.
    fn page_not_opened(&mut self) {
        let origin = self.seams.pc.windows.origin.as_deref().unwrap_or_default();
        let text = format!("Page not opened \u{b7} {origin}");
        self.seams.pc.start_error.tell(&text);
    }

    fn run_startup(&mut self) {
        match self.seams.shack_log.log_file_read() {
            None => {}
            Some(LogFileRead::RecordsRead | LogFileRead::NoLogFile) => {
                self.life = ShackLife::AwaitingSettings;
            }
            Some(LogFileRead::ReadError) => {
                let log_file = self.seams.shack_log.unusable_log_file();
                let log_file = log_file.unwrap_or_default();
                let text = format!("Log file read error \u{b7} {}", log_file.display());
                self.seams.pc.start_error.tell(&text);
                self.refuse_start(ShackStartRefusal::ShackLogUnusable);
            }
        }
    }

    /// Into service once the settings ask nothing; where they never asked, in the call that leaves
    /// startup.
    fn await_settings(&mut self) {
        if self.seams.settings.settings_question() == SettingsQuestion::None {
            self.life = ShackLife::InService;
            self.in_service = true;
            self.changed.push(ShackValue::ShackInService(true));
        }
    }

    /// stationsAsSlices, until the end begins: a start ended at once, before the first run,
    /// starts no OwnStation ('CL-005-09').
    // WSJT-X opens one rig for a program instance. Here one controller serves all the
    // slices. Keep an OwnStation by letter while its slice is missing so that an interruption
    // cannot reset its choices or attach them to another band.
    fn follow_slices(&mut self) {
        let offered = usize::try_from(self.seams.radio_controller.slices_offered())
            .unwrap_or(0)
            .min(STATION_LETTERS.len());
        while self.own_stations < offered {
            self.seams
                .own_stations
                .add_station(STATION_LETTERS[self.own_stations]);
            self.own_stations += 1;
        }
        while self.own_stations > offered {
            self.own_stations -= 1;
            self.seams
                .own_stations
                .end_station(STATION_LETTERS[self.own_stations]);
        }
    }

    fn callsign_changed(&self) -> bool {
        let at_start = self.callsign_at_start.as_ref();
        at_start.is_some_and(|callsign| *callsign != self.seams.settings.callsign())
    }

    /// The shack closes, also while the settings ask; one that closes already starts no more.
    fn confirmed_closing(&mut self) {
        match self.life {
            ShackLife::AwaitingSettings | ShackLife::InService => self.close(),
            ShackLife::Ending | ShackLife::Finishing => self.starts_again = false,
            ShackLife::Startup | ShackLife::Ended => {}
        }
    }

    /// The entry into `ending`.
    fn close(&mut self) {
        self.life = ShackLife::Ending;
        self.changed.push(ShackValue::ShackClosing(true));
        self.seams.own_stations.shut_down_station();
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
        self.ends_with_error = true;
        self.end();
    }

    fn end(&mut self) {
        self.life = ShackLife::Ended;
        if !self.starts_again && !self.windows_to_close {
            self.seams.pc.pc_session.released();
        }
    }
}

/// The AppWindows on the desktop of the user who runs the program: the MainWindow from its asking to
/// its place, and their closing ('CL-103-01', 'CL-103-02').
pub struct ShackWindows {
    seam: Box<dyn AppWindowSeam>,
    /// That of the shack whose windows they are; none until it listens.
    origin: Option<String>,
    start: WindowsAtStart,
    /// The MainWindow this program has asked for and that is still awaited.
    asked: Option<Asked>,
    /// This program, a second start, has asked for a MainWindow, whatever has become of that.
    has_asked: bool,
    /// The passed time at which another program was first seen to ask for one that is still awaited.
    others_ask_since: Option<PassedTimeMs>,
    /// The unloaded AppWindows of the last look at which nobody asked for a MainWindow: none of
    /// them is the one asked for.
    unloaded_before: Vec<AppWindowId>,
    /// The MainWindows of the last look; none before the first of a shack that listens.
    known: Option<Vec<AppWindowId>>,
    followed: Option<Followed>,
    place_file: PlaceFile,
    /// What the file holds, or is about to.
    place: Option<WindowPlace>,
    closing: Option<Closing>,
}

/// How far the shack is with the MainWindows it finds at its start.
enum WindowsAtStart {
    /// From here on it opens none by itself.
    Over,
    /// Those of an earlier run may still connect, or there is none and one is to be opened.
    Awaits { since: PassedTimeMs },
    /// It has asked these to close, since none of them connected.
    Closes {
        since: PassedTimeMs,
        left: Vec<AppWindowId>,
    },
    /// It has opened one: where another one comes beside it, the first connected stays.
    Opened {
        since: PassedTimeMs,
        stays: Option<AppWindowId>,
        /// Those it has asked to close: one that did not stays too.
        closed: Vec<AppWindowId>,
    },
}

struct Asked {
    since: PassedTimeMs,
    /// The MainWindows that stood already.
    beside: Vec<AppWindowId>,
    /// It has come, with its page not loaded yet.
    came: Option<AppWindowId>,
}

/// The MainWindow whose place is kept.
struct Followed {
    id: AppWindowId,
    /// Where the shack has just put it, and until when it may still stand elsewhere.
    put: Option<(WindowPlace, PassedTimeMs)>,
    /// Where it stood at the last look.
    seen: Option<WindowPlace>,
}

struct Closing {
    since: PassedTimeMs,
    /// A MainWindow is asked for that has not come yet.
    awaits: bool,
    /// The windows that stood at the first look of the closing.
    at_first: Option<Vec<AppWindowId>>,
    asked_to_close: Vec<AppWindowId>,
}

/// What became of the MainWindow a second start is to show.
enum Shown {
    NotYet,
    Main,
    NotOpened,
}

enum Opened {
    /// Another program asks for a MainWindow, or one has just come.
    ByAnother,
    Yes,
    No,
}

/// How long a window the shack has put to its place may take to stand there.
const PUT_MS: i64 = 1000;

/// How long a MainWindow is given to show that its page has lost the link before it is asked to close
/// all the same. The page then knows shackClosing too, which came before, and the browser asks nothing
/// about a typed change ('CL-227-01').
const PAGE_SEES_END_MS: i64 = 1000;

impl ShackWindows {
    /// The windows by the seam, in the product OperatingSystemAppWindow, and the place of the MainWindow
    /// in a file of the dataDirectory. Nothing is opened, read or written yet.
    pub fn new(seam: Box<dyn AppWindowSeam>, data_directory: &Path) -> Self {
        Self {
            seam,
            origin: None,
            start: WindowsAtStart::Over,
            asked: None,
            has_asked: false,
            others_ask_since: None,
            unloaded_before: Vec::new(),
            known: None,
            followed: None,
            place_file: PlaceFile::new(data_directory),
            place: None,
            closing: None,
        }
    }

    fn has_asked(&self) -> bool {
        self.has_asked
    }

    /// The operator link listens under the origin.
    fn listens(&mut self, origin: &str, program_starts: bool, now: PassedTimeMs) {
        self.origin = Some(origin.to_owned());
        if program_starts {
            self.start = WindowsAtStart::Awaits { since: now };
            self.place = self.place_file.read();
        } else {
            self.start = WindowsAtStart::Over;
        }
    }

    /// Takes what stands now; false: a page was to be opened, and neither Edge nor the default
    /// browser could be started.
    fn run(&mut self, now: PassedTimeMs) -> bool {
        let Some(there) = self.look(now) else {
            return true;
        };
        self.follow_place(&there, now);
        self.run_start(&there, now)
    }

    /// Looks, and ends the asking for a MainWindow that has come or whose time is over.
    fn look(&mut self, now: PassedTimeMs) -> Option<AppWindowsThere> {
        let there = self.seam.look(self.origin.as_deref()?);
        if !there.asked_for {
            self.others_ask_since = None;
            self.unloaded_before.clone_from(&there.unloaded);
        } else if self.asked.is_none() {
            self.others_ask_since.get_or_insert(now);
        }
        if let Some(asked) = &mut self.asked {
            let mut unloaded = there.unloaded.iter();
            let new = unloaded.find(|window| !self.unloaded_before.contains(window));
            // One that came and is gone has been closed.
            let is_gone = asked.came.is_some() && new.is_none();
            asked.came = new.copied();
            let mut main = there.main.iter();
            let stands = main.any(|window| !asked.beside.contains(&window.id));
            if stands || is_gone || now.0 - asked.since.0 >= app_window_limits::OPENS_MS {
                self.asked = None;
                self.seam.ask_over();
            }
        }
        Some(there)
    }

    /// Whether a MainWindow that does not stand yet counts as standing.
    fn is_awaited(&self, now: PassedTimeMs) -> bool {
        let of_others = self
            .others_ask_since
            .is_some_and(|since| now.0 - since.0 < app_window_limits::OPENS_MS);
        self.asked.is_some() || of_others
    }

    /// Asks for a MainWindow beside those that are there.
    fn open(&mut self, there: &AppWindowsThere, now: PassedTimeMs) -> Opened {
        let Some(origin) = self.origin.clone() else {
            return Opened::ByAnother;
        };
        let is_first = self.seam.ask(&origin);
        if !is_first && (self.others_ask_since.is_none() || self.is_awaited(now)) {
            return Opened::ByAnother;
        }
        let beside: Vec<AppWindowId> = there.main.iter().map(|window| window.id).collect();
        // One that came between the look and the asking.
        let main = self.seam.look(&origin).main;
        if main.iter().any(|window| !beside.contains(&window.id)) {
            self.seam.ask_over();
            return Opened::ByAnother;
        }
        let opened = self.seam.open(&origin);
        if opened == PageOpening::AppWindow {
            self.asked = Some(Asked {
                since: now,
                beside,
                came: None,
            });
        } else {
            self.seam.ask_over();
        }
        match opened {
            PageOpening::AppWindow | PageOpening::DefaultBrowser => Opened::Yes,
            PageOpening::NotOpened => Opened::No,
        }
    }

    /// A second start: brings the MainWindow to the front or opens one ('CL-005-22'). To be called
    /// again at NotYet.
    fn show(&mut self, now: PassedTimeMs) -> Shown {
        let Some(there) = self.look(now) else {
            return Shown::NotYet;
        };
        if self.has_asked {
            return match self.asked {
                Some(_) => Shown::NotYet,
                None => Shown::Main,
            };
        }
        let connected = there.main.iter().find(|window| window.connected);
        if let Some(window) = connected.or(there.main.first()) {
            self.seam.bring_to_front(window.id);
            return Shown::Main;
        }
        if self.is_awaited(now) {
            return Shown::NotYet;
        }
        match self.open(&there, now) {
            Opened::Yes if self.asked.is_none() => Shown::Main,
            Opened::Yes => {
                self.has_asked = true;
                Shown::NotYet
            }
            Opened::ByAnother => Shown::NotYet,
            Opened::No => Shown::NotOpened,
        }
    }

    /// The MainWindows at the shack's start ('CL-103-02'); false: none could be opened.
    fn run_start(&mut self, there: &AppWindowsThere, now: PassedTimeMs) -> bool {
        let connected = there.main.iter().find(|window| window.connected);
        let connected = connected.map(|window| window.id);
        match &mut self.start {
            WindowsAtStart::Over => return true,
            WindowsAtStart::Opened {
                since,
                stays,
                closed,
            } => {
                let of_now = there.main.iter().filter(|one| !closed.contains(&one.id));
                let of_now: Vec<_> = of_now.collect();
                let connected = of_now.iter().find(|one| one.connected);
                *stays = stays
                    .filter(|id| of_now.iter().any(|one| one.id == *id))
                    .or(connected.map(|one| one.id));
                if now.0 - since.0 >= app_window_limits::OPENS_MS {
                    self.start = WindowsAtStart::Over;
                } else if stays.is_some() {
                    for one in of_now.iter().filter(|one| *stays != Some(one.id)) {
                        self.seam.close(one.id);
                        closed.push(one.id);
                    }
                }
                return true;
            }
            WindowsAtStart::Awaits { since } => {
                let is_over = now.0 - since.0 >= app_window_limits::RETURN_MS;
                if let Some(stays) = connected {
                    for window in there.main.iter().filter(|window| window.id != stays) {
                        self.seam.close(window.id);
                    }
                    self.start = WindowsAtStart::Over;
                    return true;
                }
                if !there.main.is_empty() {
                    if is_over {
                        let left = there.main.iter().map(|window| window.id).collect();
                        for window in &there.main {
                            self.seam.close(window.id);
                        }
                        self.start = WindowsAtStart::Closes { since: now, left };
                    }
                    return true;
                }
            }
            WindowsAtStart::Closes { since, left } => {
                let stands = |id: &AppWindowId| there.main.iter().any(|window| window.id == *id);
                if there.main.iter().any(|window| !left.contains(&window.id)) {
                    // A second start has opened one.
                    self.start = WindowsAtStart::Over;
                    return true;
                }
                if left.iter().any(stands) {
                    if now.0 - since.0 < app_window_limits::CLOSES_MS {
                        return true;
                    }
                    if connected.is_some() {
                        self.start = WindowsAtStart::Over;
                        return true;
                    }
                }
            }
        }
        if self.is_awaited(now) {
            return true;
        }
        match self.open(there, now) {
            Opened::ByAnother => true,
            opened => {
                self.start = WindowsAtStart::Opened {
                    since: now,
                    stays: None,
                    closed: there.main.iter().map(|window| window.id).collect(),
                };
                matches!(opened, Opened::Yes)
            }
        }
    }

    /// Puts a MainWindow that has come to the place kept, and keeps the place of the one there is.
    fn follow_place(&mut self, there: &AppWindowsThere, now: PassedTimeMs) {
        let ids: Vec<AppWindowId> = there.main.iter().map(|window| window.id).collect();
        // Those of an earlier run stay where they are.
        let known = self.known.get_or_insert_with(|| ids.clone());
        let new = ids.iter().find(|id| !known.contains(id)).copied();
        known.clone_from(&ids);
        let is_gone = |one: &Followed| !ids.contains(&one.id);
        if self.followed.as_ref().is_some_and(is_gone) {
            self.keep_last_place();
        }
        if let Some(id) = new {
            let put = self
                .place
                .map(|place| (place, PassedTimeMs(now.0 + PUT_MS)));
            if let Some((place, _)) = put {
                self.seam.set_place(id, place);
            }
            let seen = None;
            self.followed = Some(Followed { id, put, seen });
            return;
        }
        let first = ids.first().copied();
        let of_first = |id| Followed {
            id,
            put: None,
            seen: None,
        };
        let Some(mut followed) = self.followed.take().or(first.map(of_first)) else {
            return;
        };
        let seen = self.seam.place(followed.id);
        if followed
            .put
            .is_some_and(|(place, until)| seen == Some(place) || now >= until)
        {
            followed.put = None;
        }
        if followed.put.is_none() && seen.is_some() {
            // Not while it is being moved.
            if seen == followed.seen {
                self.keep_place(seen);
            }
            followed.seen = seen;
        }
        self.followed = Some(followed);
    }

    /// Ends the following of the MainWindow, and keeps where it stood at the last look.
    fn keep_last_place(&mut self) {
        let followed = self.followed.take().filter(|one| one.put.is_none());
        self.keep_place(followed.and_then(|one| one.seen));
    }

    fn keep_place(&mut self, place: Option<WindowPlace>) {
        if let Some(place) = place.filter(|place| self.place != Some(*place)) {
            self.place = Some(place);
            self.place_file.write(place);
        }
    }

    /// Closes every AppWindow and the MainWindow that is asked for; true: one still stands or is
    /// awaited, and there is time left for it.
    fn close_all(&mut self, now: PassedTimeMs) -> bool {
        let looked = self.look(now);
        let is_awaited = self.is_awaited(now);
        let Some(there) = looked else {
            return false;
        };
        let is_first = self.closing.is_none();
        if is_first {
            self.follow_place(&there, now);
            self.keep_last_place();
        }
        let closing = self.closing.get_or_insert(Closing {
            since: now,
            awaits: is_awaited,
            at_first: None,
            asked_to_close: Vec::new(),
        });
        closing.awaits &= is_awaited;
        let page_wait_over = now.0 - closing.since.0 >= PAGE_SEES_END_MS;
        let connected = there.main.iter().filter(|window| window.connected);
        let connected: Vec<AppWindowId> = connected.map(|window| window.id).collect();
        let main = there.main.iter().map(|window| window.id);
        let mut windows: Vec<AppWindowId> = main.chain(there.detached).collect();
        // Of the unloaded ones the one asked for, until it is gone.
        windows.extend(there.unloaded.into_iter().filter(|window| {
            closing.asked_to_close.contains(window)
                || closing.awaits && !self.unloaded_before.contains(window)
        }));
        let at_first = closing.at_first.get_or_insert_with(|| windows.clone());
        // The one awaited has come.
        closing.awaits &= windows.iter().all(|window| at_first.contains(window));
        for &window in &windows {
            let waits_for_page = connected.contains(&window) && !page_wait_over;
            if !waits_for_page && !closing.asked_to_close.contains(&window) {
                self.seam.close(window);
                closing.asked_to_close.push(window);
            }
        }
        let is_waiting = (!windows.is_empty() || closing.awaits)
            && now.0 - closing.since.0 < app_window_limits::CLOSES_MS;
        if !is_waiting {
            self.seam.ask_over();
            self.place_file.settle();
        }
        is_waiting
    }
}

/// The text of a second start that finds neither an origin nor the PC ('CL-005-22').
const NO_ADDRESS: &str = "Page not opened \u{b7} the shack that runs gives no address";

/// The cause shown on the PC when the listener cannot open.
fn refusal_cause(code: ListenRefusalCode) -> &'static str {
    match code {
        ListenRefusalCode::EndpointInUse => "another program uses the address",
        ListenRefusalCode::ResourceUnavailable => "the address or a TLS file cannot be used",
        ListenRefusalCode::InvalidRuntimeConfiguration => {
            "address, origin and TLS files do not fit together"
        }
    }
}
