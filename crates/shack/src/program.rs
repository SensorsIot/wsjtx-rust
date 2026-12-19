//! The program: the shack's parts on their threads, the links, and the PC behind the CodeSeams.

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::Sender;
use std::sync::Arc;

use wstx_bandpicture::NameResolutionSeam;
use wstx_qso::FoxVerificationSeam;
use wstx_radiocontroller::{
    AudioInputSeam, AudioOutputSeam, FlexSessionSeam, HamlibSeam, SerialPortsSeam,
};
use wstx_settings::{
    AudioEndpointsReading, CountryFileDownload, CountryFileSeam, KeepOutcome, KeepingId,
    MostWantedDownload, MostWantedListSeam, PcAudioSeam, StorageSeam, TimerId, TimerSeam,
};
use wstx_shacklog::{TqslSeam, UdpSeam};
use wstx_shacktime::PcTimeSeam;

use crate::operator_link::{AppWindowSeam, UisSeam};
use crate::shack::{
    OtherShackSeam, PassedTimeSeam, PcSessionSeam, ReadErrorSeam, ShackLife, ShackStartRefusal,
};
use crate::threads::ThreadPaceSeam;

/// Makes the filler of a seam that stays on one thread, on that thread.
pub type Filler<T> = Box<dyn FnOnce() -> Box<T> + Send>;

/// The same for a filler that answers later: it sends its answers to the `Sender`.
pub type AnsweringFiller<T, A> = Box<dyn FnOnce(Sender<A>) -> Box<T> + Send>;

/// The same for a seam of which each station has one, made on the station's thread.
pub type StationFiller<T> = Arc<dyn Fn() -> Box<T> + Send + Sync>;

/// The OutsideThings and the PC of the assembled program. Everything else in it is the product's.
pub struct ProgramSeams {
    /// The program's directory: the settings with their small file, the shack log while the
    /// settings name no directory, the link byte log, and the base of the relative paths of the TLS
    /// files. In the product `program_directory()`.
    pub program_directory: PathBuf,
    /// WSTX_TLS_CERT; in the product as the environment gives it.
    pub tls_cert: Option<OsString>,
    /// WSTX_TLS_KEY; in the product as the environment gives it.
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
    /// Whether another shack runs on the PC; in the product OperatingSystemOtherShack.
    pub other_shack: Filler<dyn OtherShackSeam>,
    /// The end of the PC's session; in the product OperatingSystemPcSession.
    pub pc_session: Filler<dyn PcSessionSeam>,
    /// Where the read error of the shack log is told.
    pub read_error: Filler<dyn ReadErrorSeam>,
    /// The BrowserPage opened on the PC; in the product OperatingSystemAppWindow.
    pub app_window: Filler<dyn AppWindowSeam>,
    /// The settings' timer; in the product OperatingSystemTimer.
    pub settings_timer: AnsweringFiller<dyn TimerSeam, TimerId>,
    /// The settings' files; in the product FileStorage in `program_directory`.
    pub settings_storage: AnsweringFiller<dyn StorageSeam, (KeepingId, KeepOutcome)>,
    /// The PC's list of AudioEndpoints; in the product OperatingSystemPcAudio.
    pub pc_audio: AnsweringFiller<dyn PcAudioSeam, AudioEndpointsReading>,
    /// Club Log; in the product HttpMostWantedList.
    pub most_wanted_list: AnsweringFiller<dyn MostWantedListSeam, MostWantedDownload>,
    /// country-files.com; in the product HttpCountryFile.
    pub country_file: AnsweringFiller<dyn CountryFileSeam, CountryFileDownload>,
    /// The radio over CAT; in the product wstx_hamlib::LinkedHamlib.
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
    _private: (),
}

impl ShackProgram {
    /// Starts the shack and returns at once, while the shack is still in startup.
    pub fn start(seams: ProgramSeams) -> Self {
        todo!()
    }

    /// The UIs, as both links use them; from the start on and also where no listener runs. An act
    /// given once the shack has ended drops its Answered.
    pub fn uis(&self) -> Arc<dyn UisSeam> {
        todo!()
    }

    /// The shack's origin ('CL-003-07'); none until the operator link listens.
    pub fn origin(&self) -> Option<String> {
        todo!()
    }

    /// Shack::life, as last published.
    pub fn life(&self) -> ShackLife {
        todo!()
    }

    /// Shack::startRefusal, as last published.
    pub fn start_refusal(&self) -> Option<ShackStartRefusal> {
        todo!()
    }

    /// Waits until the shack has ended and every thread of it has, and what they held of the PC is
    /// given back. A call of Hamlib that has not returned is not waited for, nor is what it holds
    /// ('CL-005-09'). A failure where the start was refused.
    pub fn wait(self) -> ExitCode {
        todo!()
    }
}

/// The directory in which the file of the running program stands, whatever the working directory
/// ('CL-005-19').
pub fn program_directory() -> PathBuf {
    todo!()
}

/// Runs the shack until it has ended: ShackProgram with the product's fillers, the environment's
/// WSTX_TLS_CERT and WSTX_TLS_KEY, and the standard output and error of the process. Its list of
/// serial ports names every one of the PC, so no test calls it or starts the program.
pub fn run() -> ExitCode {
    todo!()
}
