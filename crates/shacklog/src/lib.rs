//! WstxShackLog::ShackLog.

#![forbid(unsafe_code)]

mod adif_read;
mod cabrillo;
mod dates;
mod external_log;
mod figures;
mod import;
mod kept;
mod limits;
mod neighbours;
mod operating_system;
mod part;
mod port;
mod protocol;
mod record;
mod seams;

pub use limits::{log_limits, protocol_values};
pub use neighbours::CompletedQSO;
pub use operating_system::{
    LogFolder, OperatingSystemPassedTime, OperatingSystemTqsl, OperatingSystemUdp, UploadFolder,
};
pub use part::{ShackLog, ShackLogSeams};
pub use port::{
    ADIFFile, ADIFault, ADIFaultKind, CabrilloFile, CabrilloRefusalReason, CabrilloRefused,
    CloseNotLogged, DXCallGiven, ExportCabrillo, ExportLog, ImportRefusalReason, ImportRefused,
    ImportResult, LoTWUploadCause, LoTWUploadFailure, LogAgain, LogAgainAnswer, LogFailed,
    LogFileRequest, LogImport, LogQSO, QSOKept, ShackLogValue, UDPCondition, UDPTargetCondition,
};
pub use seams::{
    ControlsSeam, FileNotWritten, LinkOpening, MulticastInterface, MulticastOptions, PassedTimeMs,
    PassedTimeSeam, RandomSeam, ReadersSeam, SettingsSeam, ShackSeam, ShackTimeSeam, ShackUISeam,
    StationReportsSeam, StoreSeam, TqslCommand, TqslProcess, TqslProgram, TqslSeam, UdpLink,
    UdpOpening, UdpSeam, UploadFileSeam,
};
