//! The program: the shack's parts on their threads, the links, and the PC behind the CodeSeams.

mod log;
mod no_flex_radio;
mod radio;
mod shack;
mod shared;
mod station;
mod uis;

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

use wsjt_rust_bandpicture::{
    AcceptedRootsSeam, BuiltInRoots, NameResolutionSeam, OperatingSystemNameResolution,
};
use wsjt_rust_hamlib::LinkedHamlib;
use wsjt_rust_qso::{FoxVerificationLink, FoxVerificationSeam};
use wsjt_rust_radiocontroller::{
    AudioInputSeam, AudioOutputSeam, FlexSessionSeam, HamlibSeam, SerialPortsSeam, WindowsAudio,
    WindowsSerialPorts,
};
use wsjt_rust_settings::{
    AudioEndpointsReading, CountryFileDownload, CountryFileSeam, FileStorage, HttpCountryFile,
    HttpMostWantedList, KeepOutcome, KeepingId, MostWantedDownload, MostWantedListSeam,
    OperatingSystemPcAudio, OperatingSystemTimer, PcAudioSeam, StorageSeam, TimerId, TimerSeam,
};
use wsjt_rust_shacklog::{OperatingSystemTqsl, OperatingSystemUdp, TqslSeam, UdpSeam};
use wsjt_rust_shacktime::{OperatingSystemPcTime, PcTimeSeam, ShackTime, ShackTimeSeams};

use self::no_flex_radio::NoFlexRadio;
use self::shack::Queued;
use self::shared::{Clock, Queues, Shared, PROGRAM_VERSION};
use self::uis::Uis;
use crate::data_directory::{FileMoveSeam, OperatingSystemFileMove};
use crate::operating_system::{
    self, OperatingSystemAppWindow, OperatingSystemOtherShack, OperatingSystemPassedTime,
    OperatingSystemPcSession, OperatingSystemStartError, OperatingSystemStartProgram,
};
use crate::operator_link::{AppWindowSeam, UisSeam};
use crate::shack::{
    OtherShackSeam, PassedTimeSeam, PcSessionSeam, ShackLife, ShackStartRefusal, StartErrorSeam,
};
use crate::threads::{ShackThread, ThreadPaceSeam};

/// Makes the filler of a seam that stays on one thread, on that thread.
pub type Filler<T> = Box<dyn FnOnce() -> Box<T> + Send>;

/// The same for a filler that answers later: it sends its answers to the `Sender`.
pub type AnsweringFiller<T, A> = Box<dyn FnOnce(Sender<A>) -> Box<T> + Send>;

/// The same for a seam of which each station has one, made on the station's thread.
pub type StationFiller<T> = Arc<dyn Fn() -> Box<T> + Send + Sync>;

/// The OutsideThings and the PC of the assembled program. Everything else in it is the product's.
pub struct ProgramSeams {
    /// The dataDirectory, an absolute path ('CL-005-19'): the settings with their small file, the
    /// shack log while the settings name no directory, the link byte log, and the base of the
    /// relative paths of the TLS files. In the product `data_directory()`.
    pub data_directory: PathBuf,
    /// The program's directory, from which the files of an earlier version are taken over
    /// ('CL-005-20') and nothing else. In the product `program_directory()`.
    pub program_directory: PathBuf,
    /// The moves of the files taken over; in the product OperatingSystemFileMove.
    pub file_move: Filler<dyn FileMoveSeam>,
    /// WSJT_RUST_TLS_CERT; in the product as the environment gives it.
    pub tls_cert: Option<OsString>,
    /// WSJT_RUST_TLS_KEY; in the product as the environment gives it.
    pub tls_key: Option<OsString>,
    /// Takes the lines of 'CL-003-07'.
    pub standard_output: Box<dyn Write + Send>,
    /// Takes the code of a refused listener, on a line of its own.
    pub standard_error: Box<dyn Write + Send>,
    /// The clock of the PC; in the product OperatingSystemPcTime.
    pub pc_time: Box<dyn PcTimeSeam>,
    /// The one passed time of every part and of the operator link; in the product
    /// OperatingSystemPassedTime.
    pub passed_time: Arc<dyn PassedTimeSeam>,
    /// The pace of the threads; in the product one that never holds a thread.
    pub thread_pace: Arc<dyn ThreadPaceSeam>,
    /// The one shack that holds the PC; in the product OperatingSystemOtherShack.
    pub other_shack: Filler<dyn OtherShackSeam>,
    /// The end of the PC's session; in the product OperatingSystemPcSession.
    pub pc_session: Filler<dyn PcSessionSeam>,
    /// Where the operator is told what failed at the start.
    pub start_error: Filler<dyn StartErrorSeam>,
    /// The BrowserPage opened on the PC; in the product OperatingSystemAppWindow.
    pub app_window: Filler<dyn AppWindowSeam>,
    /// The settings' timer; in the product OperatingSystemTimer.
    pub settings_timer: AnsweringFiller<dyn TimerSeam, TimerId>,
    /// The settings' files; in the product FileStorage in `data_directory`.
    pub settings_storage: AnsweringFiller<dyn StorageSeam, (KeepingId, KeepOutcome)>,
    /// The PC's list of AudioEndpoints; in the product OperatingSystemPcAudio.
    pub pc_audio: AnsweringFiller<dyn PcAudioSeam, AudioEndpointsReading>,
    /// Club Log; in the product HttpMostWantedList.
    pub most_wanted_list: AnsweringFiller<dyn MostWantedListSeam, MostWantedDownload>,
    /// country-files.com; in the product HttpCountryFile.
    pub country_file: AnsweringFiller<dyn CountryFileSeam, CountryFileDownload>,
    /// The radio over CAT; in the product wsjt_rust_hamlib::LinkedHamlib.
    pub hamlib: Filler<dyn HamlibSeam>,
    /// The serial ports as the PC names them (PcSerialPort); in the product WindowsSerialPorts. The
    /// radio controller opens no serial port that this list does not name: it is what keeps a test
    /// away from the radios of the PC.
    pub serial_ports: Filler<dyn SerialPortsSeam>,
    /// The FlexRadio; in the product FlexSession over OperatingSystemFlexRadio.
    pub flex_session: Filler<dyn FlexSessionSeam>,
    /// The audio from the radio; in the product WindowsAudio.
    pub audio_input: Filler<dyn AudioInputSeam>,
    /// The audio to the radio, written in the format the AudioEndpoint opened with
    /// (AudioOutputStream::write); in the product WindowsAudio.
    pub audio_output: Filler<dyn AudioOutputSeam>,
    /// The addresses of PSK Reporter, of its spots and of its collector; in the product
    /// OperatingSystemNameResolution.
    pub name_resolution: Arc<dyn NameResolutionSeam>,
    /// The Fox verifier; in the product a FoxVerificationLink.
    pub fox_verification: StationFiller<dyn FoxVerificationSeam>,
    /// The UDPTargets; in the product OperatingSystemUdp.
    pub udp: Filler<dyn UdpSeam>,
    /// TQSL; in the product OperatingSystemTqsl.
    pub tqsl: Filler<dyn TqslSeam>,
}

/// The program as it runs. Its parts go on when it is dropped: only the shack's own end ends them.
pub struct ShackProgram {
    shared: Arc<Shared>,
    /// Gives whether the program ends without an error, as far as its start decides it.
    shack: JoinHandle<bool>,
}

impl ShackProgram {
    /// Starts the shack and returns at once, while the shack is still in startup.
    pub fn start(seams: ProgramSeams) -> Self {
        let (to_shack, shack) = channel();
        let (to_radio, radio) = channel();
        let (to_log, log) = channel();
        let shack_time = ShackTime::new(ShackTimeSeams {
            pc_time: seams.pc_time,
        });
        let shared = Arc::new(Shared::new(
            seams.data_directory,
            Clock::new(shack_time, seams.passed_time),
            seams.thread_pace,
            Queues {
                to_shack,
                to_radio,
                to_log,
            },
        ));
        let fillers = shack::Fillers {
            shack: shack::ShackFillers {
                other_shack: seams.other_shack,
                pc_session: seams.pc_session,
                start_error: seams.start_error,
                app_window: seams.app_window,
                program_directory: seams.program_directory,
                file_move: seams.file_move,
            },
            settings: shack::SettingsFillers {
                timer: seams.settings_timer,
                storage: seams.settings_storage,
                pc_audio: seams.pc_audio,
                most_wanted_list: seams.most_wanted_list,
                country_file: seams.country_file,
            },
            station: shack::StationFillers {
                name_resolution: seams.name_resolution,
                fox_verification: seams.fox_verification,
            },
            radio: radio::RadioFillers {
                hamlib: seams.hamlib,
                serial_ports: seams.serial_ports,
                flex_session: seams.flex_session,
                audio_input: seams.audio_input,
                audio_output: seams.audio_output,
            },
            log: log::LogFillers {
                udp: seams.udp,
                tqsl: seams.tqsl,
            },
            tls_cert: seams.tls_cert,
            tls_key: seams.tls_key,
            standard_output: seams.standard_output,
            standard_error: seams.standard_error,
        };
        let shack = shack::spawn("shack", {
            let shared = Arc::clone(&shared);
            move || shack::run(shared, Queued { shack, radio, log }, fillers)
        });
        Self { shared, shack }
    }

    /// The UIs, as both links use them; from the start on and also where no listener runs. An act
    /// given once the shack has ended drops its Answered.
    pub fn uis(&self) -> Arc<dyn UisSeam> {
        Arc::new(Uis(Arc::clone(&self.shared)))
    }

    /// The shack's origin ('CL-003-07'); none until the operator link listens.
    pub fn origin(&self) -> Option<String> {
        self.shared.origin.read().as_ref().clone()
    }

    /// Shack::life, as last published.
    pub fn life(&self) -> ShackLife {
        self.shared.life.read().0
    }

    /// Shack::startRefusal, as last published.
    pub fn start_refusal(&self) -> Option<ShackStartRefusal> {
        self.shared.life.read().1
    }

    /// Waits until the shack has ended and every thread of it has, and what they held of the PC is
    /// given back. A call of Hamlib that has not returned is not waited for, nor is what it holds
    /// ('CL-005-09'). A failure where the start was refused, but not where it opened the page of the
    /// shack that holds the PC ('CL-005-22').
    pub fn wait(self) -> ExitCode {
        let without_error = self.shack.join().unwrap_or(false);
        if without_error && !self.shared.failed() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

/// The dataDirectory: the folder wsjt-rust in the folder Windows names as the local application data
/// of the user who runs the program ('CL-005-19'). It is only named, not created.
pub fn data_directory() -> PathBuf {
    operating_system::data_directory().expect("Windows names the folder of the local app data")
}

/// The directory in which the file of the running program stands, whatever the working directory
/// ('CL-005-19').
pub fn program_directory() -> PathBuf {
    let mut program =
        std::env::current_exe().expect("the PC names the file of the running program");
    program.pop();
    program
}

/// Runs the shack until it has ended: ShackProgram with the product's fillers, the environment's
/// WSJT_RUST_TLS_CERT and WSJT_RUST_TLS_KEY, and the standard output and error of the process. Its
/// list of serial ports names every one of the PC, so no test calls it or starts the program.
pub fn run() -> ExitCode {
    ShackProgram::start(product()).wait()
}

/// Every filler of the product.
fn product() -> ProgramSeams {
    let directory = data_directory();
    let settings_directory = directory.clone();
    ProgramSeams {
        data_directory: directory,
        program_directory: program_directory(),
        file_move: Box::new(|| Box::new(OperatingSystemFileMove)),
        tls_cert: std::env::var_os("WSJT_RUST_TLS_CERT"),
        tls_key: std::env::var_os("WSJT_RUST_TLS_KEY"),
        standard_output: Box::new(std::io::stdout()),
        standard_error: Box::new(std::io::stderr()),
        pc_time: Box::new(OperatingSystemPcTime),
        passed_time: Arc::new(OperatingSystemPassedTime::new()),
        thread_pace: Arc::new(NeverHolds),
        other_shack: Box::new(|| Box::new(OperatingSystemOtherShack::new())),
        pc_session: Box::new(|| Box::new(OperatingSystemPcSession::new())),
        start_error: Box::new(|| Box::new(OperatingSystemStartError)),
        app_window: Box::new(|| {
            Box::new(OperatingSystemAppWindow::new(Box::new(
                OperatingSystemStartProgram,
            )))
        }),
        settings_timer: Box::new(|answers| Box::new(OperatingSystemTimer::new(answers))),
        settings_storage: Box::new(move |answers| {
            Box::new(FileStorage::new(settings_directory, answers))
        }),
        pc_audio: Box::new(|answers| Box::new(OperatingSystemPcAudio::new(answers))),
        most_wanted_list: Box::new(|answers| Box::new(HttpMostWantedList::new(answers))),
        country_file: Box::new(|answers| Box::new(HttpCountryFile::new(answers))),
        hamlib: Box::new(|| Box::new(LinkedHamlib::new())),
        serial_ports: Box::new(|| Box::new(WindowsSerialPorts::new())),
        flex_session: Box::new(|| Box::new(NoFlexRadio::default())),
        audio_input: Box::new(|| Box::new(WindowsAudio)),
        audio_output: Box::new(|| Box::new(WindowsAudio)),
        name_resolution: Arc::new(OperatingSystemNameResolution),
        fox_verification: Arc::new(|| {
            Box::new(FoxVerificationLink::new(
                PROGRAM_VERSION,
                BuiltInRoots.accepted_roots(),
            ))
        }),
        udp: Box::new(|| Box::new(OperatingSystemUdp::new())),
        tqsl: Box::new(|| Box::new(OperatingSystemTqsl::new())),
    }
}

/// The product's pace.
struct NeverHolds;

impl ThreadPaceSeam for NeverHolds {
    fn before_events(&self, _thread: ShackThread) {}
}

#[cfg(test)]
mod tests;
