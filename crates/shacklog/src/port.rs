//! What crosses the ports of the shack log beside its records and the neighbours' items.
//!
//! An answer holds the request it answers (the model's `ref item`): the request goes to the shack
//! log with the call that hands it over and comes back inside its answer.

use wsjt_rust_settings::{OperatingMode, OperatingModeProperties};

/// WsjtRustShackLog::LogFileRead: how the read of the log file at the shack's start ended
/// ('CL-010-23').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogFileRead {
    RecordsRead,
    /// noLogFile: the file of the present callsign log or its directory does not exist, or the
    /// settings hold no callsign; the shack log starts empty.
    NoLogFile,
    ReadError,
}

/// WsjtRustShackLog::LogQSO: a CompletedQSO as the controls and the ShackUI name it, logged or not.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogQSO {
    /// contactId: its 'app_wsjtrust_contact_id'.
    pub contact_id: String,
    /// stationLetter: the letter of the OwnStation whose QSO handed it.
    pub station_letter: String,
    pub call: String,
    /// qsoDate: its 'qso_date'.
    pub qso_date: String,
    /// timeOn: its 'time_on'.
    pub time_on: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QSOKept {
    pub qso: LogQSO,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DXCallGiven {
    pub station_letter: String,
    pub callsign: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogAgain {
    /// stationLetter: the OwnStation whose controls asked.
    pub station_letter: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogAgainAnswer {
    /// logAgain: the request answered.
    pub log_again: LogAgain,
    pub given: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UDPTargetCondition {
    /// address: the UDPTarget's address, as the settings give it.
    pub address: String,
    /// port: the UDPTarget's port.
    pub port: i64,
    pub condition: UDPCondition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UDPCondition {
    SocketUnavailable,
    SendFailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoTWUploadFailure {
    /// callsign: that of the callsign log.
    pub callsign: String,
    /// cause, with exitCode inside LoTWUploadCause::TqslFailed, the only cause that has one.
    pub cause: LoTWUploadCause,
    /// notSent: the records left not yet sent.
    pub not_sent: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogWithoutStationLocation {
    pub callsign: String,
    /// notSent: the number of its records not yet sent, one at least.
    pub not_sent: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoTWNotSigned {
    pub callsign: String,
    /// count: the number of its records not yet sent that TQSL could not sign, one at least.
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoTWNotSignedQSO {
    /// callsign: that of the callsign log.
    pub callsign: String,
    pub call: String,
    /// qsoDate: its 'qso_date'.
    pub qso_date: String,
    /// timeOn: its 'time_on'.
    pub time_on: String,
    /// band: its effective band; absent where that is unknown.
    pub band: Option<String>,
    /// mode: its ADIF mode.
    pub mode: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoTWUploadCause {
    FileNotWritten,
    TqslNotFound,
    TqslFailed {
        /// LoTWUploadFailure::exitCode: TQSL's exit code.
        exit_code: i32,
    },
    SignedFileUnreadable,
    TimeLimit,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ExportCabrillo {
    pub contest_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CabrilloFile {
    /// exportCabrillo: the request answered.
    pub export_cabrillo: ExportCabrillo,
    pub text: String,
}

/// WsjtRustShackLog::CabrilloRefused: the contest was never selected in the present callsign log.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CabrilloRefused {
    /// exportCabrillo: the request answered.
    pub export_cabrillo: ExportCabrillo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExportLog;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ADIFFile {
    /// exportLog: the request answered.
    pub export_log: ExportLog,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogImport {
    /// file: WsjtRustShackLog::FileBytes, the bytes of the file, any values, with no text encoding.
    pub file: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportResult {
    /// logImport: the request answered.
    pub log_import: LogImport,
    pub added: usize,
    pub present: usize,
    pub confirmed: usize,
    /// valuesCorrected: the entries of faults with a takenValue.
    pub values_corrected: usize,
    /// valuesLeftOut: the entries of faults without a takenValue.
    pub values_left_out: usize,
    /// faults: what was corrected or left out, in the order of the file.
    pub faults: Vec<ADIFault>,
    /// callsignLogCounts: one for each callsign log that a record of the file went to, in the
    /// order of the callsigns as text.
    pub callsign_log_counts: Vec<CallsignLogCount>,
}

/// WsjtRustShackLog::CallsignLogCount: what a LogImport did in one callsign log.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CallsignLogCount {
    pub callsign: String,
    pub added: usize,
    pub present: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportRefused {
    /// logImport: the request answered.
    pub log_import: LogImport,
    /// reason, with ImportRefused::fault inside ImportRefusalReason::QsoUnreadable, the only
    /// reason that has one.
    pub reason: ImportRefusalReason,
    /// callsignLogCounts: the callsign logs written before the write error, in the order of the
    /// callsigns as text; empty for every reason but ImportRefusalReason::WriteError.
    pub callsign_log_counts: Vec<CallsignLogCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ImportRefusalReason {
    ShackClosing,
    /// notADIF: the file has neither an `<eoh>` nor an `<eor>`.
    NotADIF,
    /// cutOff: the file has a QSO or a tag without its end.
    CutOff,
    /// qsoUnreadable: what defines a QSO of the file cannot be read.
    QsoUnreadable(ADIFault),
    /// noCallsign: the run has no present callsign log, and a record of the file names no callsign
    /// that can be read.
    NoCallsign,
    WriteError,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ADIFault {
    pub code: ADIFaultKind,
    /// recordIndex: the number of the record in the file, counted from 1.
    pub record_index: usize,
    /// field: its name in lower case, as ShackLogRecord names it.
    pub field: String,
    /// call: the record's call as read, else the first value the file gives of it, at most 32
    /// characters.
    pub call: Option<String>,
    /// qsoDate: the record's 'qso_date', chosen and cut as call is.
    pub qso_date: Option<String>,
    /// takenValue: the value taken after the correction; absent when the value was left out and in
    /// a refusal.
    pub taken_value: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ADIFaultKind {
    Malformed,
    LengthMismatch,
    UnsupportedCharacter,
    FieldTooLong,
    MissingRequiredField,
    InvalidValue,
    RepeatedField,
}

/// WsjtRustShackLog::StationLoggedLast: the OtherStation of the last QSO in the present callsign
/// log ('CL-010-51').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StationLoggedLast {
    pub callsign: String,
    /// The effective band of the QSO, in lower case.
    pub band: String,
    pub operating_mode: OperatingMode,
    /// gridLocator: the first four characters of the one he is logged last for; None: he is it for
    /// every one.
    pub grid_locator: Option<String>,
}

impl StationLoggedLast {
    /// Whether it holds for the OtherStation of `callsign` on this band and in this OperatingMode.
    /// `grid_locator`: his in the message or the QSO asked about; without one it holds for any.
    pub fn holds_for(
        &self,
        callsign: &str,
        band: &str,
        operating_mode: &OperatingModeProperties,
        grid_locator: Option<&str>,
    ) -> bool {
        let is_his_grid = match (&self.grid_locator, grid_locator) {
            (Some(logged), Some(asked)) => first_four(asked).eq_ignore_ascii_case(logged),
            _ => true,
        };
        self.callsign.eq_ignore_ascii_case(callsign)
            && self.band.eq_ignore_ascii_case(band)
            && self.operating_mode.properties() == operating_mode
            && is_his_grid
    }
}

/// The square of a grid locator: its first four characters.
pub(crate) fn first_four(grid_locator: &str) -> &str {
    grid_locator.get(..4).unwrap_or(grid_locator)
}

/// The attributes the shack log owns and its readers read: their changes go out through
/// ReadersSeam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackLogValue {
    /// ShackLog::logFileRead, on logFilePort, and which the shack reads: the read at the start
    /// has ended. It tells the records that read gave too, and ShackLog::unusableLogFile and
    /// ShackLog::unreadableCallsignLogs, which stay the same from then on.
    LogFileRead,
    /// ShackLog::records, on workedBeforePort. The read at the start is no such change, so each
    /// one told is a change of the records that Ranking is to be told ('CL-010-13').
    Records,
    /// ShackLog::notLoggedQSOs, on logFilePort.
    NotLoggedQSOs,
    /// ShackLog::nextContestSerial, on completedQSOPort.
    NextContestSerial,
    /// ShackLog::stationLoggedLast, on completedQSOPort.
    StationLoggedLast,
    /// ShackLog::udpConditions, on logAgainPort.
    UdpConditions,
    /// ShackLog::lotwUploadDone, which the shack reads.
    LotwUploadDone,
    /// ShackLog::lotwUploadFailures, on logFilePort.
    LotwUploadFailures,
    /// ShackLog::logsWithoutStationLocation, on logFilePort.
    LogsWithoutStationLocation,
    /// ShackLog::lotwNotSigned, on logFilePort.
    LotwNotSigned,
    /// ShackLog::lotwNotSignedQSOs, on logFilePort.
    LotwNotSignedQSOs,
}
