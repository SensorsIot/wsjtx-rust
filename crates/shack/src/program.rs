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
use wsjt_rust_receive::{DecoderPaceSeam, OperatingSystemDecoderPace};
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
use crate::threads::{Published, ShackThread, ThreadPaceSeam};

/// Makes the filler of a seam on the thread that uses it: at each start of the shack, since a change
/// of its callsign starts it again in the same process ('CL-005-09').
pub type Filler<T> = Arc<dyn Fn() -> Box<T> + Send + Sync>;

/// The same for a filler that answers later: it sends its answers to the `Sender`.
pub type AnsweringFiller<T, A> = Arc<dyn Fn(Sender<A>) -> Box<T> + Send + Sync>;

/// The OutsideThings and the PC of the assembled program. Everything else in it is the product's.
pub struct ProgramSeams {
    /// The dataDirectory, an absolute path ('CL-005-19'): the settings with their small file, the
    /// shack log while the settings name no directory, the link byte log, the radio link log, and
    /// the base of the relative paths of the TLS files. In the product `data_directory()`.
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
    /// Takes the lines of 'CL-003-07', at each start of the shack.
    pub standard_output: Box<dyn Write + Send>,
    /// Takes the code of a refused listener, on a line of its own.
    pub standard_error: Box<dyn Write + Send>,
    /// The clock of the PC; in the product OperatingSystemPcTime.
    pub pc_time: Filler<dyn PcTimeSeam>,
    /// The one passed time of every part and of the operator link; in the product
    /// OperatingSystemPassedTime.
    pub passed_time: Arc<dyn PassedTimeSeam>,
    /// The pace of the threads; in the product one that never holds a thread.
    pub thread_pace: Arc<dyn ThreadPaceSeam>,
    /// The pace of the decoder of every station; in the product OperatingSystemDecoderPace.
    pub decoder_pace: Arc<dyn DecoderPaceSeam>,
    /// The one shack that holds the PC; in the product OperatingSystemOtherShack. Made once, as are
    /// the next three: every run of the shack has the same (PcSeams).
    pub other_shack: Filler<dyn OtherShackSeam>,
    /// The end of the PC's session; in the product OperatingSystemPcSession.
    pub pc_session: Filler<dyn PcSessionSeam>,
    /// Where the operator is told what failed at the start.
    pub start_error: Filler<dyn StartErrorSeam>,
    /// The app windows on the PC; in the product OperatingSystemAppWindow.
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
    /// The Fox verifier, one for each station; in the product a FoxVerificationLink.
    pub fox_verification: Filler<dyn FoxVerificationSeam>,
    /// The UDPTargets; in the product OperatingSystemUdp.
    pub udp: Filler<dyn UdpSeam>,
    /// TQSL; in the product OperatingSystemTqsl.
    pub tqsl: Filler<dyn TqslSeam>,
}

/// The program as it runs. Its parts go on when it is dropped: only the shack's own end ends them.
///
/// After a change of the callsign the shack starts again in it. What it gives is that of the run
/// that goes on now, of the last one once the program has ended.
pub struct ShackProgram {
    /// The run that goes on now.
    run: Published<Arc<Shared>>,
    /// Gives whether the program ends with an error, as far as the start of the last run decides it.
    shack: JoinHandle<bool>,
}

/// What each run is made from, whoever takes its fillers.
struct RunSeams {
    data_directory: PathBuf,
    pc_time: Filler<dyn PcTimeSeam>,
    passed_time: Arc<dyn PassedTimeSeam>,
    thread_pace: Arc<dyn ThreadPaceSeam>,
}

impl RunSeams {
    /// What the threads of a new run share, with the ends of their queues.
    fn begin(&self) -> (Arc<Shared>, Queued) {
        let (to_shack, shack) = channel();
        let (to_radio, radio) = channel();
        let (to_log, log) = channel();
        let shack_time = ShackTime::new(ShackTimeSeams {
            pc_time: (self.pc_time)(),
        });
        let shared = Arc::new(Shared::new(
            self.data_directory.clone(),
            Clock::new(shack_time, Arc::clone(&self.passed_time)),
            Arc::clone(&self.thread_pace),
            Queues {
                to_shack,
                to_radio,
                to_log,
            },
        ));
        (shared, Queued { shack, radio, log })
    }
}

impl ShackProgram {
    /// Starts the shack and returns at once, while the shack is still in startup.
    pub fn start(seams: ProgramSeams) -> Self {
        let run_seams = RunSeams {
            data_directory: seams.data_directory,
            pc_time: seams.pc_time,
            passed_time: seams.passed_time,
            thread_pace: seams.thread_pace,
        };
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
                decoder_pace: seams.decoder_pace,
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
        let (shared, mut queued) = run_seams.begin();
        let run = Published::new(Arc::clone(&shared));
        let shack = shack::spawn("shack", {
            let run = run.clone();
            let mut shared = shared;
            move || {
                let mut runs = shack::Runs::new(fillers, &shared.data_directory);
                while runs.run(shared, queued) {
                    (shared, queued) = run_seams.begin();
                    run.publish(Arc::clone(&shared));
                }
                runs.ends_with_error()
            }
        });
        Self { run, shack }
    }

    fn shared(&self) -> Arc<Shared> {
        Arc::clone(&self.run.read())
    }

    /// The UIs of this run, as both links use them; from the start on and also where no listener
    /// runs. An act given once the run has ended drops its Answered, and who follows them is told
    /// no change more: those of the next run are given anew.
    pub fn uis(&self) -> Arc<dyn UisSeam> {
        Arc::new(Uis(self.shared()))
    }

    /// The shack's origin ('CL-003-07'); none until the operator link listens.
    pub fn origin(&self) -> Option<String> {
        self.shared().origin.read().as_ref().clone()
    }

    /// Shack::life, as last published.
    pub fn life(&self) -> ShackLife {
        self.shared().life.read().0
    }

    /// Shack::startRefusal, as last published.
    pub fn start_refusal(&self) -> Option<ShackStartRefusal> {
        self.shared().life.read().1
    }

    /// Waits until the shack has ended and starts no more, every thread of it has ended, and what
    /// they held of the PC is given back. A call of Hamlib that has not returned is not waited for,
    /// nor is what it holds ('CL-005-09'). A failure where the last start was refused, but not where
    /// it showed the main window of the shack that holds the PC ('CL-005-22').
    pub fn wait(self) -> ExitCode {
        let ends_with_error = self.shack.join().unwrap_or(true);
        if ends_with_error || self.run.read().failed() {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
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
        file_move: Arc::new(|| Box::new(OperatingSystemFileMove)),
        tls_cert: std::env::var_os("WSJT_RUST_TLS_CERT"),
        tls_key: std::env::var_os("WSJT_RUST_TLS_KEY"),
        standard_output: Box::new(std::io::stdout()),
        standard_error: Box::new(std::io::stderr()),
        pc_time: Arc::new(|| Box::new(OperatingSystemPcTime)),
        passed_time: Arc::new(OperatingSystemPassedTime::new()),
        thread_pace: Arc::new(NeverHolds),
        decoder_pace: Arc::new(OperatingSystemDecoderPace),
        other_shack: Arc::new(|| Box::new(OperatingSystemOtherShack::new())),
        pc_session: Arc::new(|| Box::new(OperatingSystemPcSession::new())),
        start_error: Arc::new(|| Box::new(OperatingSystemStartError)),
        app_window: Arc::new(|| {
            Box::new(OperatingSystemAppWindow::new(Box::new(
                OperatingSystemStartProgram,
            )))
        }),
        settings_timer: Arc::new(|answers| Box::new(OperatingSystemTimer::new(answers))),
        settings_storage: Arc::new(move |answers| {
            Box::new(FileStorage::new(settings_directory.clone(), answers))
        }),
        pc_audio: Arc::new(|answers| Box::new(OperatingSystemPcAudio::new(answers))),
        most_wanted_list: Arc::new(|answers| Box::new(HttpMostWantedList::new(answers))),
        country_file: Arc::new(|answers| Box::new(HttpCountryFile::new(answers))),
        hamlib: Arc::new(|| Box::new(LinkedHamlib::new())),
        serial_ports: Arc::new(|| Box::new(WindowsSerialPorts::new())),
        flex_session: Arc::new(|| Box::new(NoFlexRadio::default())),
        audio_input: Arc::new(|| Box::new(WindowsAudio)),
        audio_output: Arc::new(|| Box::new(WindowsAudio)),
        name_resolution: Arc::new(OperatingSystemNameResolution),
        fox_verification: Arc::new(|| {
            Box::new(FoxVerificationLink::new(
                PROGRAM_VERSION,
                BuiltInRoots.accepted_roots(),
            ))
        }),
        udp: Arc::new(|| Box::new(OperatingSystemUdp::new())),
        tqsl: Arc::new(|| Box::new(OperatingSystemTqsl::new())),
    }
}

/// The product's pace.
struct NeverHolds;

impl ThreadPaceSeam for NeverHolds {
    fn before_events(&self, _thread: ShackThread) {}
}

#[cfg(test)]
mod tests;
