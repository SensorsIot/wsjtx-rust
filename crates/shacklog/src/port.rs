//! What crosses the ports of the shack log beside its records and the neighbours' items.
//!
//! An answer holds the request it answers (the model's `ref item`): the request goes to the shack
//! log with the call that hands it over and comes back inside its answer.

/// WstxShackLog::LogFileRead: how the read of the log file at the shack's start ended
/// ('CL-010-23').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogFileRead {
    /// recordsRead.
    RecordsRead,
    /// noLogFile: the file or its directory does not exist; the shack log starts empty.
    NoLogFile,
    /// readError.
    ReadError,
}

/// WstxShackLog::LogQSO: a CompletedQSO as the controls and the ShackUI name it, logged or not.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogQSO {
    /// contactId: its 'app_wstxrust_contact_id'.
    pub contact_id: String,
    /// stationLetter: the letter of the station whose QSO handed it.
    pub station_letter: String,
    /// call.
    pub call: String,
    /// qsoDate: its 'qso_date'.
    pub qso_date: String,
    /// timeOn: its 'time_on'.
    pub time_on: String,
}

/// WstxShackLog::QSOKept.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QSOKept {
    /// qso.
    pub qso: LogQSO,
}

/// WstxShackLog::DXCallGiven.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DXCallGiven {
    /// stationLetter.
    pub station_letter: String,
    /// callsign.
    pub callsign: String,
}

/// WstxShackLog::LogAgain.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogAgain {
    /// stationLetter: the station whose controls asked.
    pub station_letter: String,
}

/// WstxShackLog::LogAgainAnswer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogAgainAnswer {
    /// logAgain: the request answered.
    pub log_again: LogAgain,
    /// given.
    pub given: bool,
}

/// WstxShackLog::UDPTargetCondition.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UDPTargetCondition {
    /// address: the UDPTarget's address, as the settings give it.
    pub address: String,
    /// port: the UDPTarget's port.
    pub port: i64,
    /// condition.
    pub condition: UDPCondition,
}

/// WstxShackLog::UDPCondition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UDPCondition {
    /// socketUnavailable.
    SocketUnavailable,
    /// sendFailed.
    SendFailed,
}

/// WstxShackLog::LoTWUploadFailure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LoTWUploadFailure {
    /// cause, with exitCode inside LoTWUploadCause::TqslFailed, the only cause that has one.
    pub cause: LoTWUploadCause,
    /// notSent: the records left not yet sent.
    pub not_sent: usize,
}

/// WstxShackLog::LoTWUploadCause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoTWUploadCause {
    /// fileNotWritten.
    FileNotWritten,
    /// tqslNotFound.
    TqslNotFound,
    /// tqslFailed.
    TqslFailed {
        /// LoTWUploadFailure::exitCode: TQSL's exit code.
        exit_code: i32,
    },
    /// timeLimit.
    TimeLimit,
}

/// WstxShackLog::ExportCabrillo.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ExportCabrillo {
    /// contestId.
    pub contest_id: String,
}

/// WstxShackLog::CabrilloFile.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CabrilloFile {
    /// exportCabrillo: the request answered.
    pub export_cabrillo: ExportCabrillo,
    /// text.
    pub text: String,
}

/// WstxShackLog::CabrilloRefused: the contest was never selected at a station.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CabrilloRefused {
    /// exportCabrillo: the request answered.
    pub export_cabrillo: ExportCabrillo,
}

/// WstxShackLog::ExportLog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExportLog;

/// WstxShackLog::ADIFFile.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ADIFFile {
    /// exportLog: the request answered.
    pub export_log: ExportLog,
    /// text.
    pub text: String,
}

/// WstxShackLog::LogImport.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogImport {
    /// file: WstxShackLog::FileBytes, the bytes of the file, any values, with no text encoding.
    pub file: Vec<u8>,
}

/// WstxShackLog::ImportResult.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportResult {
    /// logImport: the request answered.
    pub log_import: LogImport,
    /// added.
    pub added: usize,
    /// present.
    pub present: usize,
    /// confirmed.
    pub confirmed: usize,
}

/// WstxShackLog::ImportRefused.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportRefused {
    /// logImport: the request answered.
    pub log_import: LogImport,
    /// reason, with ImportRefused::fault inside ImportRefusalReason::FileFault, the only reason
    /// that has one.
    pub reason: ImportRefusalReason,
}

/// WstxShackLog::ImportRefusalReason.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ImportRefusalReason {
    /// shackClosing.
    ShackClosing,
    /// autoOn.
    AutoOn,
    /// fileFault.
    FileFault(ADIFault),
    /// writeError.
    WriteError,
}

/// WstxShackLog::ADIFault.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ADIFault {
    /// code.
    pub code: ADIFaultKind,
    /// recordIndex: 0 for the header, a missing `<eoh>` among them; the records from 1 in the
    /// order of the file, a missing `<eor>` at the record that lacks it; a fault after an
    /// `<eoh>` or an `<eor>`, before the next tag, at the number the next record would have;
    /// absent for bytes that are not UTF-8.
    pub record_index: Option<usize>,
    /// field: in lower case; absent when none is meant.
    pub field: Option<String>,
}

/// WstxShackLog::ADIFaultKind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ADIFaultKind {
    /// malformed.
    Malformed,
    /// lengthMismatch.
    LengthMismatch,
    /// unsupportedCharacter.
    UnsupportedCharacter,
    /// fieldTooLong.
    FieldTooLong,
    /// missingRequiredField.
    MissingRequiredField,
    /// invalidValue.
    InvalidValue,
}

/// The attributes the shack log owns and its readers read: their changes go out through
/// ReadersSeam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackLogValue {
    /// ShackLog::logFileRead, on logFilePort, and which the shack reads: the read at the start
    /// has ended. It tells the records that read gave too.
    LogFileRead,
    /// ShackLog::records, on workedBeforePort. The read at the start is no such change, so each
    /// one told is a change of the records that Ranking is to be told ('CL-124-03').
    Records,
    /// ShackLog::notLoggedQSOs, on logFilePort.
    NotLoggedQSOs,
    /// ShackLog::nextContestSerial, on completedQSOPort.
    NextContestSerial,
    /// ShackLog::udpConditions, on logAgainPort.
    UdpConditions,
    /// ShackLog::lotwUploadDone, which the shack reads.
    LotwUploadDone,
    /// ShackLog::lotwUploadFailure, on logFilePort.
    LotwUploadFailure,
}
