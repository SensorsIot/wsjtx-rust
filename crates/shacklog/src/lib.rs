//! WsjtRustShackLog::ShackLog.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod adif_read;
mod cabrillo;
mod callsign_logs;
mod dates;
mod external_log;
mod figures;
mod import;
mod import_read;
mod import_text;
mod import_value;
mod kept;
mod limits;
mod neighbours;
mod operating_system;
mod part;
mod port;
mod protocol;
mod record;
mod seams;
mod signed_file;

pub use limits::{log_limits, protocol_values};
pub use neighbours::{CompletedQSO, ContestSerialSent};
pub use operating_system::{
    is_log_file, LogFolder, OperatingSystemPassedTime, OperatingSystemTqsl, OperatingSystemUdp,
    UploadFolder,
};
pub use part::{ShackLog, ShackLogSeams};
pub use port::{
    ADIFFile, ADIFault, ADIFaultKind, CabrilloFile, CabrilloRefused, CallsignLogCount, DXCallGiven,
    ExportCabrillo, ExportLog, ImportRefusalReason, ImportRefused, ImportResult, LoTWNotSigned,
    LoTWNotSignedQSO, LoTWUploadCause, LoTWUploadFailure, LogAgain, LogAgainAnswer, LogFileRead,
    LogImport, LogQSO, LogWithoutStationLocation, QSOKept, ShackLogValue, UDPCondition,
    UDPTargetCondition,
};
pub use seams::{
    ControlsSeam, FileNotWritten, LinkOpening, MulticastInterface, MulticastOptions, PassedTimeMs,
    PassedTimeSeam, RandomSeam, ReadersSeam, SettingsSeam, ShackLogFile, ShackSeam, ShackTimeSeam,
    ShackUISeam, StationReportsSeam, StoreError, StoreSeam, TqslCommand, TqslProcess, TqslProgram,
    TqslSeam, UdpLink, UdpOpening, UdpSeam, UploadFileSeam,
};
