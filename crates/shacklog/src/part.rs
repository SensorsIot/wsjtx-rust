//! WsjtRustShackLog::ShackLog: the part, its CodeSeams filled, the items it takes and the values it
//! gives.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use wsjt_rust_bandpicture::{DecodesCleared, ShackLogSeam, StationDecode};
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::{Contest, DuplicateQSORule, OperatingMode};

use crate::cabrillo;
use crate::callsign_logs::{
    callsign_of, is_sent, station_callsign, CallsignLog, CallsignLogs, FileWait, Start,
};
use crate::dates;
use crate::external_log::ExternalLog;
use crate::import;
use crate::import_read;
use crate::kept::{self, ContestSelection, Kept, UploadFailure};
use crate::limits::log_limits::LOTW_UPLOAD_MAX_SECONDS;
use crate::neighbours::{CompletedQSO, ContestSerialSent};
use crate::port::{
    first_four, ADIFFile, CabrilloFile, CabrilloRefused, CallsignLogCount, DXCallGiven,
    ExportCabrillo, ExportLog, ImportRefusalReason, ImportRefused, ImportResult, LoTWNotSigned,
    LoTWNotSignedQSO, LoTWUploadCause, LoTWUploadFailure, LogAgain, LogAgainAnswer, LogFileRead,
    LogImport, LogQSO, LogWithoutStationLocation, QSOKept, ShackLogValue, StationLoggedLast,
    UDPTargetCondition,
};
use crate::record;
use crate::seams::{
    signed_path, ControlsSeam, PassedTimeMs, PassedTimeSeam, RandomSeam, ReadersSeam, SettingsSeam,
    ShackTimeSeam, ShackUISeam, StationReportsSeam, StoreError, StoreSeam, TqslCommand,
    TqslProcess, TqslProgram, TqslSeam, UdpSeam, UploadFileSeam,
};
use crate::signed_file::SignedFile;

/// LOTW_UPLOAD_MAX_SECONDS in ms.
const LOTW_UPLOAD_MAX_MS: i64 = LOTW_UPLOAD_MAX_SECONDS * 1000;
/// TQSL's exit code for every QSO signed and, where asked, uploaded. The codes are those of
/// apps/tqslapp.h of TQSL 2.8.
const ALL_EXIT_CODE: i32 = 0;
/// TQSL's exit code for no QSO signed.
const NONE_EXIT_CODE: i32 = 8;
/// TQSL's exit code for some QSOs signed.
const SOME_EXIT_CODE: i32 = 9;

/// The ports and the PC's means of WsjtRustShackLog::ShackLog, filled by the entry point.
pub struct ShackLogSeams {
    /// ShackLog::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// ShackLog::stationReportsPort, its attribute.
    pub station_reports: Box<dyn StationReportsSeam>,
    /// ShackLog::shackTimePort.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// The passed time; in the product an OperatingSystemPassedTime.
    pub passed_time: Box<dyn PassedTimeSeam>,
    /// ShackLog::logAgainPort, its out items.
    pub controls: Box<dyn ControlsSeam>,
    /// ShackLog::logFilePort, its out items.
    pub shack_ui: Box<dyn ShackUISeam>,
    /// The readers of the attributes the shack log owns.
    pub readers: Box<dyn ReadersSeam>,
    /// The log files; in the product a LogFolder.
    pub store: Box<dyn StoreSeam>,
    /// The UDP of the externalLogMessages connection; in the product an OperatingSystemUdp.
    pub udp: Box<dyn UdpSeam>,
    /// The running of TQSL; in the product an OperatingSystemTqsl.
    pub tqsl: Box<dyn TqslSeam>,
    /// The ADIF files for TQSL and its signed files; in the product an UploadFolder.
    pub upload_file: Box<dyn UploadFileSeam>,
    /// The PC's random source; in the product wsjt_rust_settings::OperatingSystemRandom.
    pub random: Box<dyn RandomSeam>,
    /// The program's version, as Heartbeat and the ADIF export's programversion name it.
    pub program_version: String,
}

/// What an operation does with the shack log once the read at the start has ended.
type Act = Box<dyn FnOnce(&mut ShackLog)>;

/// A change of the log files ('CL-010-23') that waits for its turn.
enum Change {
    /// The file of the present callsign log, without a record of its own.
    Create,
    Record(Box<ShackLogRecord>, LogQSO),
    Import(LogImport),
    /// A contest selected for the shack, which sets the contest serial to 1.
    Selection(ContestSelection),
    /// nextContestSerial.
    Serial(i64),
    /// The end of a part of an upload to LoTW.
    UploadPart(PartEnd),
}

/// The change whose turn it is, while it is written.
struct Writing {
    /// The callsign logs still to be written, in this order.
    logs: VecDeque<LogWrite>,
    end: End,
}

/// What a change does to one callsign log.
struct LogWrite {
    callsign: String,
    /// What the log keeps as the change leaves it, and its file of it.
    kept: Kept,
    content: Vec<u8>,
}

impl LogWrite {
    fn new(callsign: String, kept: Kept) -> Self {
        let content = kept::render(&kept).into_bytes();
        LogWrite {
            callsign,
            kept,
            content,
        }
    }
}

/// What a written change gives.
enum End {
    /// The QSO, and the callsign of the log it went to.
    Record(LogQSO, String),
    /// With the callsign logs written so far.
    Import(Box<ImportResult>, Vec<String>),
    /// Of a part of an upload to LoTW.
    UploadPart,
    /// Of the present file's creation, a selection or a contest serial: nothing goes out.
    Nothing,
}

/// The uploads to LoTW at the shack's end ('CL-010-33').
enum Uploads {
    NotBegun,
    /// What is left begins once the change of the part before it is carried out.
    Next(UploadsLeft),
    Running(Box<Run>, UploadsLeft),
    Ended,
}

/// What is not yet uploaded, with the settings as they were when the first upload would begin.
struct UploadsLeft {
    program: TqslProgram,
    /// The upload whose parts go now.
    upload: Option<Upload>,
    /// The callsign of each callsign log whose upload has not begun, with its station location's
    /// name.
    logs: VecDeque<(String, String)>,
}

impl UploadsLeft {
    /// The next part, with its upload, which holds the parts after it.
    fn next_part(&mut self, logs: &BTreeMap<String, CallsignLog>) -> Option<(Upload, Vec<usize>)> {
        let mut next = self.upload.take();
        loop {
            if let Some(mut upload) = next {
                if let Some(part) = upload.parts.pop_front() {
                    return Some((upload, part));
                }
            }
            let (callsign, location) = self.logs.pop_front()?;
            let parts = logs.get(&callsign).map(CallsignLog::upload_parts);
            next = Some(Upload {
                callsign,
                location,
                parts: parts.unwrap_or_default(),
                started: None,
            });
        }
    }
}

/// The upload of one callsign log. A record is told by its place there, which it keeps
/// ('CL-010-23').
struct Upload {
    callsign: String,
    /// The name of its station location.
    location: String,
    /// The parts not yet begun.
    parts: VecDeque<Vec<usize>>,
    /// The start of its first run of TQSL.
    started: Option<PassedTimeMs>,
}

impl Upload {
    /// The start of its first run of TQSL, `now` where that begins now.
    fn started(&mut self, now: PassedTimeMs) -> PassedTimeMs {
        *self.started.get_or_insert(now)
    }
}

/// A run of TQSL that goes on.
struct Run {
    process: Box<dyn TqslProcess>,
    /// The ADIF file it was given.
    file: PathBuf,
    kind: RunKind,
    /// The records in its file.
    records: Vec<usize>,
    upload: Upload,
}

/// Which of the two runs of a part.
enum RunKind {
    /// The first, which signs and uploads nothing.
    Signing,
    /// The second, with the records signed; the first left these out.
    Uploading { left_out: Vec<usize> },
}

/// The records of a part as its first run divided them; none in either where it did not end well.
#[derive(Default)]
struct Signed {
    signed: Vec<usize>,
    left_out: Vec<usize>,
}

/// The end of a part of an upload.
struct PartEnd {
    callsign: String,
    signed: Signed,
    /// Why it failed; absent where LoTW took every record signed.
    failure: Option<LoTWUploadCause>,
    /// No part of its upload comes after it.
    is_last: bool,
}

impl PartEnd {
    /// Makes the change of the part in what its callsign log keeps, on this day, YYYYMMDD.
    fn change(&self, kept: &mut Kept, day: &str) {
        for at in &self.signed.signed {
            let record = &mut kept.records[*at];
            kept.not_signed.remove(&record.app_wsjtrust_contact_id);
            if self.failure.is_none() {
                record.lotw_qsl_sent = "Y".to_owned();
                record.lotw_qslsdate = Some(day.to_owned());
            }
        }
        for at in &self.signed.left_out {
            let id = &kept.records[*at].app_wsjtrust_contact_id;
            kept.not_signed.insert(id.clone());
        }
        if let Some(cause) = self.failure {
            let not_sent = kept.records.iter().filter(|r| !is_sent(r)).count();
            kept.failure = Some(UploadFailure { cause, not_sent });
        } else if self.is_last {
            kept.failure = None;
        }
    }
}

/// The values that a change of the station locations alters too, between two operations.
#[derive(Default)]
struct ByLocations {
    without_location: Vec<LogWithoutStationLocation>,
    not_signed: Vec<LoTWNotSigned>,
    not_signed_qsos: Vec<LoTWNotSignedQSO>,
}

/// The other values the readers read, to tell their changes.
#[derive(Clone, PartialEq)]
struct Values {
    log_file_read: Option<LogFileRead>,
    records_revision: u64,
    not_logged_qsos: usize,
    next_contest_serial: i64,
    station_logged_last: Option<StationLoggedLast>,
    udp_conditions: Vec<UDPTargetCondition>,
    lotw_upload_done: bool,
    lotw_upload_failures: Vec<LoTWUploadFailure>,
}

/// WsjtRustShackLog::ShackLog. The shack has one.
///
/// The entry point calls its operations one after the other, and none of them waits for the
/// network, for TQSL or for a locked file. It calls `run` again and again, at most
/// RUN_INTERVAL_MS apart, from `new` until the ShackLog is dropped. Any operation may come first
/// after a longer time, as after a sleep of the PC, and after a move of the shack time.
///
/// # When what is handed over is settled
///
/// The start comes first: the read of the file of each callsign log, in the order of the
/// callsigns, then, with a callsign in the settings, the read of the log file without a callsign
/// and its taking over. Then follow the changes of the log files: the creation of the present
/// callsign log's file where it has none, a contest's selection that counts at the start, and
/// each CompletedQSO, LogImport, contest's selection, ContestSerialSent and change after a
/// part of an upload to LoTW, one after the other in the order they come. A LogImport writes each
/// callsign log it changes, in the order of the callsigns. An operation asks the store for each until none
/// is left or StoreError::Locked is the answer, so everything handed over is settled when the
/// operation returns, unless the store answered Locked to its last call.
///
/// Then the read or write it answered waits, with everything handed over after it. Each later
/// operation, `run` among them, asks the store for it again. The wait ends in the first
/// operation the store answers otherwise, or that comes log_limits::FILE_WAIT_SECONDS or more
/// after the first Locked for this read or write (PassedTimeSeam): that one asks once more, and
/// Locked is then a read error or a write error. The next read or write follows in the same
/// operation, with a wait of its own.
///
/// What a settled one gives has gone out: a CompletedQSO its QSOKept or its entry in
/// notLoggedQSOs, and neither when a record has its 'app_wsjtrust_contact_id'; a LogImport its
/// ImportResult or ImportRefused; a contest's selection and a ContestSerialSent nothing but the
/// content given to the store. `next_contest_serial` has their value once the start's reads
/// have ended, also while their change waits. An ExportLog and an ExportCabrillo change nothing:
/// they are answered in their call, also while a change waits, or, where the start waits, once it
/// has ended. The uploads to LoTW go on over later `run`s; `lotw_upload_done` tells their end.
/// `logs_without_station_location`, `lotw_not_signed` and `lotw_not_signed_qsos` follow a change of
/// the settings with the next operation.
///
/// # Its life
///
/// ShackLog::shackInService is false from `new`; its turns come as
/// `shack_in_service_turns_true` and `shack_in_service_turns_false`, each at most once and in
/// this order. After LogFileRead::ReadError the shack's start ends: the entry point hands it
/// nothing more and drops it. Else it drops it once the shack has ended (WsjtRustShack::Shack,
/// life, shackEnded). The drop sends nothing.
pub struct ShackLog {
    seams: ShackLogSeams,
    /// The callsign of the present callsign log ('CL-010-37'); absent in a run without one.
    present: Option<String>,
    start: Start,
    log_file_read: Option<LogFileRead>,
    unusable_log_file: Option<PathBuf>,
    /// ShackLog::unreadableCallsignLogs, in the order of the paths as text.
    unreadable_paths: Vec<PathBuf>,
    /// What came before the read at the start ended, in the order it came.
    early: Vec<Act>,
    /// ShackLog::callsignLogs, the present one among them also without a file.
    logs: BTreeMap<String, CallsignLog>,
    /// The callsigns whose file could not be used: a change for one meets a write error.
    unreadable: HashSet<String>,
    records_revision: u64,
    /// The contest selections of the present callsign log, those among them whose change waits.
    selections: Vec<ContestSelection>,
    changes: VecDeque<Change>,
    writing: Option<Writing>,
    /// The wait of the read or the write the store answered Locked.
    wait: FileWait,
    not_logged_qsos: Vec<LogQSO>,
    next_contest_serial: i64,
    station_logged_last: Option<StationLoggedLast>,
    /// The contest selected for the shack as last told, with the moment of its selection.
    selected: Option<(Contest, String)>,
    /// The last record of each station's QSO kept in this run, by the station's letter.
    last_qsos: Vec<(String, ShackLogRecord)>,
    shack_ended: bool,
    uploads: Uploads,
    lotw_upload_done: bool,
    /// As last told.
    told_by_locations: ByLocations,
    in_service: bool,
    external_log: ExternalLog,
}

impl ShackLog {
    /// The longest time between two calls of `run`.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// WsjtRustShackLog::ShackLog at the shack's start, for the callsign the settings hold in this
    /// call. It reads the log files in this call, which tells ReadersSeam the values it changes,
    /// logFileRead among them; where a file is locked the read ends in a later operation. It
    /// opens no link.
    pub fn new(seams: ShackLogSeams) -> Self {
        let present = callsign_of(&seams.settings.callsign());
        let selected = selection(seams.settings.as_ref());
        let external_log = ExternalLog::new(seams.program_version.clone());
        let mut log = ShackLog {
            seams,
            present: present.clone(),
            start: Start::new(present),
            log_file_read: None,
            unusable_log_file: None,
            unreadable_paths: Vec::new(),
            early: Vec::new(),
            logs: BTreeMap::new(),
            unreadable: HashSet::new(),
            records_revision: 0,
            selections: Vec::new(),
            changes: VecDeque::new(),
            writing: None,
            wait: FileWait::default(),
            not_logged_qsos: Vec::new(),
            next_contest_serial: 1,
            station_logged_last: None,
            selected,
            last_qsos: Vec::new(),
            shack_ended: false,
            uploads: Uploads::NotBegun,
            told_by_locations: ByLocations::default(),
            lotw_upload_done: false,
            in_service: false,
            external_log,
        };
        // The values from the shack's start are those the readers read before the first change.
        log.operation(|_, _| {});
        log
    }

    /// Does what the passed time, the store, the links and TQSL have brought since the last call.
    pub fn run(&mut self) {
        self.operation(|log, now| log.external_log.run(now));
    }

    /// ShackLog::completedQSOPort.completedQSO, with CompletedQSOPort::stationLetter of the
    /// station whose QSO hands it.
    pub fn completed_qso(&mut self, station_letter: String, completed_qso: CompletedQSO) {
        self.operation(|log, _| {
            log.after_read(move |log| log.take(station_letter, completed_qso));
        });
    }

    /// ShackLog::completedQSOPort.contestSerialSent, of any station's QSO.
    pub fn contest_serial_sent(&mut self, contest_serial_sent: ContestSerialSent) {
        self.operation(|log, _| {
            log.after_read(move |log| log.serial_sent(contest_serial_sent));
        });
    }

    /// ShackLog::logAgainPort.logAgain; its LogAgainAnswer goes out through ControlsSeam. Unlike
    /// WSJT-X's Log QSO it logs nothing: a QSO is logged at its completion only, and an external
    /// log that missed the last one gets it again.
    pub fn log_again(&mut self, log_again: LogAgain) {
        self.operation(|log, _| {
            log.after_read(move |log| {
                let last = log
                    .last_qsos
                    .iter()
                    .find(|(letter, _)| *letter == log_again.station_letter);
                let given = last.is_some();
                if let Some((letter, record)) = last {
                    log.external_log.logged(letter, record);
                }
                log.seams
                    .controls
                    .log_again_answer(LogAgainAnswer { log_again, given });
            });
        });
    }

    /// ShackLog::logFilePort.exportCabrillo; its CabrilloFile or CabrilloRefused goes out
    /// through ShackUISeam.
    pub fn export_cabrillo(&mut self, export_cabrillo: ExportCabrillo) {
        self.operation(|log, _| {
            // The header as it is when the request comes, also where that waits for the start.
            let header = log.seams.settings.cabrillo_header();
            log.after_read(move |log| {
                let callsign = log.present.as_deref().unwrap_or_default();
                let text = log
                    .selections
                    .iter()
                    .find(|s| s.contest_id == export_cabrillo.contest_id)
                    .map(|selection| cabrillo::window(log.records(), selection))
                    .map(|qsos| cabrillo::file_text(&qsos, &header, callsign));
                let shack_ui = &mut log.seams.shack_ui;
                match text {
                    Some(text) => shack_ui.cabrillo_file(CabrilloFile {
                        export_cabrillo,
                        text,
                    }),
                    None => shack_ui.cabrillo_refused(CabrilloRefused { export_cabrillo }),
                }
            });
        });
    }

    /// ShackLog::logFilePort.exportLog; its ADIFFile goes out through ShackUISeam.
    pub fn export_log(&mut self, export_log: ExportLog) {
        self.operation(|log, _| {
            log.after_read(move |log| {
                let text = log.export_text(log.records());
                log.seams.shack_ui.adif_file(ADIFFile { export_log, text });
            });
        });
    }

    /// ShackLog::logFilePort.logImport; its ImportResult or ImportRefused goes out through
    /// ShackUISeam.
    pub fn log_import(&mut self, log_import: LogImport) {
        self.operation(|log, _| {
            log.after_read(move |log| {
                if log.shack_ended {
                    log.import_refused(log_import, ImportRefusalReason::ShackClosing, Vec::new());
                } else {
                    log.changes.push_back(Change::Import(log_import));
                }
            });
        });
    }

    pub fn dx_call_given(&mut self, dx_call_given: DXCallGiven) {
        self.operation(|log, _| {
            let statuses = log.seams.station_reports.station_statuses();
            log.external_log.dx_call_given(
                &dx_call_given.station_letter,
                &dx_call_given.callsign,
                &statuses,
            );
        });
    }

    /// A change of StationReportsPort::stationStatus of a station; the entry point tells it once
    /// StationReportsSeam gives the new value and before the next change or item.
    pub fn station_status_changed(&mut self) {
        self.operation(|log, _| {
            let statuses = log.seams.station_reports.station_statuses();
            log.external_log.status_changed(&statuses);
        });
    }

    /// A change of SettingsPort::udpTargets; the entry point tells it once SettingsSeam gives the
    /// new list and before the next change or item. While shackInService is false it opens no
    /// link.
    pub fn udp_targets_changed(&mut self) {
        self.operation(|log, now| {
            if log.in_service {
                let targets = log.seams.settings.udp_targets();
                let statuses = log.seams.station_reports.station_statuses();
                log.external_log
                    .targets_changed(targets, log.seams.udp.as_mut(), &statuses, now);
            }
        });
    }

    /// A change of SettingsPort::selectedContest or SettingsPort::contestSelectedAt; the entry
    /// point tells it once SettingsSeam gives both new values and before the next change or item.
    pub fn contest_selection_changed(&mut self) {
        self.operation(|log, _| {
            let selected = selection(log.seams.settings.as_ref());
            log.after_read(move |log| log.selection_changed(selected));
        });
    }

    /// WsjtRustShack::ShackEnds, which the shack gives once, after the confirmed closing, as soon
    /// as every station is in shutdown ('CL-005-09'). It changes nothing on the links.
    pub fn shack_ends(&mut self) {
        self.operation(|log, _| log.after_read(|log| log.shack_ended = true));
    }

    /// ShackLog::shackInService turns true: the links open ('CL-040-01').
    pub fn shack_in_service_turns_true(&mut self) {
        self.operation(|log, now| {
            log.in_service = true;
            let targets = log.seams.settings.udp_targets();
            let statuses = log.seams.station_reports.station_statuses();
            log.external_log
                .open_all(targets, log.seams.udp.as_mut(), &statuses, now);
        });
    }

    /// ShackLog::shackInService turns false: Close goes out, every link closes in this call, and
    /// no link opens after it ('CL-040-01').
    pub fn shack_in_service_turns_false(&mut self) {
        self.operation(|log, _| {
            log.in_service = false;
            log.external_log.close_all();
        });
    }

    /// ShackLog::logFileRead; absent until the read at the start has ended, the same from then
    /// on.
    pub fn log_file_read(&self) -> Option<LogFileRead> {
        self.log_file_read
    }

    /// ShackLog::unusableLogFile: the path of the log file at which the start ended with
    /// LogFileRead::ReadError; absent otherwise.
    pub fn unusable_log_file(&self) -> Option<&Path> {
        self.unusable_log_file.as_deref()
    }

    /// ShackLog::unreadableCallsignLogs, in the order of the paths as text.
    pub fn unreadable_callsign_logs(&self) -> &[PathBuf] {
        &self.unreadable_paths
    }

    /// ShackLog::records: those of the present callsign log, in its order.
    pub fn records(&self) -> &[ShackLogRecord] {
        self.present_log().map_or(&[], |log| &log.kept().records)
    }

    /// ShackLog::notLoggedQSOs, in the order taken.
    pub fn not_logged_qsos(&self) -> &[LogQSO] {
        &self.not_logged_qsos
    }

    pub fn next_contest_serial(&self) -> i64 {
        self.next_contest_serial
    }

    /// ShackLog::stationLoggedLast ('CL-010-51').
    pub fn station_logged_last(&self) -> Option<&StationLoggedLast> {
        self.station_logged_last.as_ref()
    }

    pub fn udp_conditions(&self) -> &[UDPTargetCondition] {
        self.external_log.conditions()
    }

    pub fn lotw_upload_done(&self) -> bool {
        self.lotw_upload_done
    }

    /// ShackLog::lotwUploadFailures, in the order of the callsigns as text.
    pub fn lotw_upload_failures(&self) -> Vec<LoTWUploadFailure> {
        let failure = |(callsign, log): (&String, &CallsignLog)| {
            let UploadFailure { cause, not_sent } = log.kept().failure?;
            Some(LoTWUploadFailure {
                callsign: callsign.clone(),
                cause,
                not_sent,
            })
        };
        self.logs.iter().filter_map(failure).collect()
    }

    /// ShackLog::logsWithoutStationLocation, in the order of the callsigns as text, by the
    /// settings as they are now.
    pub fn logs_without_station_location(&self) -> Vec<LogWithoutStationLocation> {
        let has_location = self.station_locations();
        self.logs
            .iter()
            .filter(|(callsign, log)| log.not_sent() > 0 && !has_location(callsign))
            .map(|(callsign, log)| LogWithoutStationLocation {
                callsign: callsign.clone(),
                not_sent: log.not_sent(),
            })
            .collect()
    }

    /// ShackLog::lotwNotSigned, in the order of the callsigns as text, by the settings as they are
    /// now.
    pub fn lotw_not_signed(&self) -> Vec<LoTWNotSigned> {
        self.logs_not_signed()
            .map(|(callsign, log)| LoTWNotSigned {
                callsign: callsign.clone(),
                count: log.not_signed(),
            })
            .collect()
    }

    /// ShackLog::lotwNotSignedQSOs, those of each log of `lotw_not_signed` in its order.
    pub fn lotw_not_signed_qsos(&self) -> Vec<LoTWNotSignedQSO> {
        let of_log = |(callsign, log): (&String, &CallsignLog)| -> Vec<LoTWNotSignedQSO> {
            let qso = |r: &ShackLogRecord| LoTWNotSignedQSO {
                callsign: callsign.clone(),
                call: r.call.clone(),
                qso_date: r.qso_date.clone(),
                time_on: r.time_on.clone(),
                band: record::effective_band(r.band.as_deref(), r.freq.as_deref()),
                mode: record::adif_mode(&r.mode, r.submode.as_deref()),
            };
            log.not_signed_shown().map(qso).collect()
        };
        self.logs_not_signed().flat_map(of_log).collect()
    }

    /// The callsign logs of `lotw_not_signed`.
    fn logs_not_signed(&self) -> impl Iterator<Item = (&String, &CallsignLog)> {
        let has_location = self.station_locations();
        let logs = self.logs.iter();
        logs.filter(move |(callsign, log)| log.not_signed() > 0 && has_location(callsign))
    }

    /// Whether a callsign has a LoTWStationLocation in the settings now.
    fn station_locations(&self) -> impl Fn(&str) -> bool {
        let locations = self.seams.settings.lotw_station_locations();
        move |callsign| {
            let mut callsigns = locations.iter().map(|location| &location.callsign);
            callsigns.any(|of| of.eq_ignore_ascii_case(callsign))
        }
    }
}

/// ShackLog::stationReportsPort, its items, as each station's BandPicture gives them.
impl ShackLogSeam for ShackLog {
    fn station_decode(&mut self, station_decode: StationDecode) {
        self.operation(|log, now| log.external_log.decode(&station_decode, now));
    }

    fn decodes_cleared(&mut self, decodes_cleared: DecodesCleared) {
        self.operation(|log, now| {
            log.external_log
                .cleared(&decodes_cleared.station_letter, now);
        });
    }
}

/// The inside of the operations.
impl ShackLog {
    fn now(&self) -> PassedTimeMs {
        self.seams.passed_time.read()
    }

    /// Does `act`, then what follows from it and what waits, and tells the readers what changed.
    fn operation(&mut self, act: impl FnOnce(&mut Self, PassedTimeMs)) {
        let before = self.values();
        let now = self.now();
        act(self, now);
        self.advance(now);
        let after = self.values();
        let by_locations = ByLocations {
            without_location: self.logs_without_station_location(),
            not_signed: self.lotw_not_signed(),
            not_signed_qsos: self.lotw_not_signed_qsos(),
        };
        let told_before = &self.told_by_locations;
        let told = [
            (
                before.log_file_read != after.log_file_read,
                ShackLogValue::LogFileRead,
            ),
            (
                before.records_revision != after.records_revision,
                ShackLogValue::Records,
            ),
            (
                before.not_logged_qsos != after.not_logged_qsos,
                ShackLogValue::NotLoggedQSOs,
            ),
            (
                before.next_contest_serial != after.next_contest_serial,
                ShackLogValue::NextContestSerial,
            ),
            (
                before.station_logged_last != after.station_logged_last,
                ShackLogValue::StationLoggedLast,
            ),
            (
                before.udp_conditions != after.udp_conditions,
                ShackLogValue::UdpConditions,
            ),
            (
                before.lotw_upload_done != after.lotw_upload_done,
                ShackLogValue::LotwUploadDone,
            ),
            (
                before.lotw_upload_failures != after.lotw_upload_failures,
                ShackLogValue::LotwUploadFailures,
            ),
            (
                told_before.without_location != by_locations.without_location,
                ShackLogValue::LogsWithoutStationLocation,
            ),
            (
                told_before.not_signed != by_locations.not_signed,
                ShackLogValue::LotwNotSigned,
            ),
            (
                told_before.not_signed_qsos != by_locations.not_signed_qsos,
                ShackLogValue::LotwNotSignedQSOs,
            ),
        ];
        self.told_by_locations = by_locations;
        for (changed, value) in told {
            if changed {
                self.seams.readers.changed(value);
            }
        }
    }

    fn values(&self) -> Values {
        Values {
            log_file_read: self.log_file_read,
            records_revision: self.records_revision,
            not_logged_qsos: self.not_logged_qsos.len(),
            next_contest_serial: self.next_contest_serial,
            station_logged_last: self.station_logged_last.clone(),
            udp_conditions: self.udp_conditions().to_vec(),
            lotw_upload_done: self.lotw_upload_done,
            lotw_upload_failures: self.lotw_upload_failures(),
        }
    }

    fn present_log(&self) -> Option<&CallsignLog> {
        self.logs.get(self.present.as_ref()?)
    }

    /// Does `act`, or has it done once the read at the start has ended: what comes meanwhile is
    /// taken after the read ('CL-010-23').
    fn after_read(&mut self, act: impl FnOnce(&mut Self) + 'static) {
        if self.log_file_read.is_some() {
            act(self);
        } else {
            self.early.push(Box::new(act));
        }
    }

    /// The start, the changes and the uploads, each as far as it can go now.
    fn advance(&mut self, now: PassedTimeMs) {
        if self.log_file_read.is_none() {
            let store = self.seams.store.as_mut();
            match self.start.go_on(store, &mut self.wait, now) {
                None => {}
                Some(Ok(logs)) => self.start_ended(logs),
                Some(Err(file)) => {
                    self.log_file_read = Some(LogFileRead::ReadError);
                    self.unusable_log_file = Some(self.seams.store.path(&file));
                }
            }
        }
        if matches!(self.log_file_read, None | Some(LogFileRead::ReadError)) {
            return;
        }
        self.carry_out_changes(now);
        self.upload(now);
    }

    // The start and the changes of the log files ('CL-010-23').

    fn start_ended(&mut self, CallsignLogs { logs, unreadable }: CallsignLogs) {
        self.logs = logs;
        self.unreadable_paths = unreadable.values().cloned().collect();
        self.unreadable_paths
            .sort_by_key(|path| path.to_string_lossy().into_owned());
        self.unreadable = unreadable.into_keys().collect();
        let has_file = self.present_log().is_some_and(CallsignLog::has_file);
        self.log_file_read = Some(if has_file {
            LogFileRead::RecordsRead
        } else {
            LogFileRead::NoLogFile
        });
        if let Some(log) = self.present_log() {
            let mut kept = log.kept().clone();
            // Without a contest the one kept is of a selection that has ended ('CL-085-03').
            let kept_serial = kept.next_contest_serial.filter(|_| self.selected.is_some());
            self.next_contest_serial = kept_serial.unwrap_or(1);
            kept.next_contest_serial = Some(self.next_contest_serial);
            self.selections = kept.selections.clone();
            self.keep_in_present(kept);
            if !has_file {
                self.changes.push_back(Change::Create);
            }
            self.selected_at_start();
        }
        self.judge_logged_last();
        for act in std::mem::take(&mut self.early) {
            act(self);
        }
    }

    fn keep_in_present(&mut self, kept: Kept) {
        let log = self.present.as_ref().and_then(|p| self.logs.get_mut(p));
        if let Some(log) = log {
            log.keep(kept);
        }
    }

    /// Writes the changes, the oldest first, until none is left or one waits.
    fn carry_out_changes(&mut self, now: PassedTimeMs) {
        loop {
            let mut writing = match self.writing.take() {
                Some(writing) => writing,
                None => {
                    let Some(change) = self.changes.pop_front() else {
                        return;
                    };
                    let Some(writing) = self.begin(change) else {
                        continue;
                    };
                    writing
                }
            };
            let mut written = true;
            while let Some(next) = writing.logs.pop_front() {
                let answer = self.write(&next);
                match self.wait.end(answer, now) {
                    None => {
                        writing.logs.push_front(next);
                        self.writing = Some(writing);
                        return;
                    }
                    Some(Ok(())) => {
                        if let End::Import(_, logs) = &mut writing.end {
                            logs.push(next.callsign.clone());
                        }
                        self.written(next);
                    }
                    Some(Err(_)) => {
                        written = false;
                        break;
                    }
                }
            }
            self.settle(writing.end, written);
        }
    }

    /// Gives the store the file of one callsign log.
    fn write(&mut self, next: &LogWrite) -> Result<(), StoreError> {
        if self.unreadable.contains(&next.callsign) {
            return Err(StoreError::Failed(io::ErrorKind::InvalidData.into()));
        }
        let store = self.seams.store.as_mut();
        match self.logs.get_mut(&next.callsign) {
            Some(log) => log.write(store, &next.callsign, &next.content),
            None => {
                let mut log = CallsignLog::without_file();
                log.write(store, &next.callsign, &next.content)?;
                self.logs.insert(next.callsign.clone(), log);
                Ok(())
            }
        }
    }

    /// A callsign log keeps what its file holds now.
    fn written(&mut self, LogWrite { callsign, kept, .. }: LogWrite) {
        let is_present = self.present.as_ref() == Some(&callsign);
        let Some(log) = self.logs.get_mut(&callsign) else {
            return;
        };
        let records_changed = is_present && kept.records != log.kept().records;
        log.keep(kept);
        if records_changed {
            self.records_revision += 1;
            self.judge_logged_last();
        }
    }

    /// Judges stationLoggedLast anew, after a change of the present records or of the selection.
    fn judge_logged_last(&mut self) {
        self.station_logged_last = logged_last(self.records(), self.selected.as_ref());
    }

    /// What the log of `callsign` keeps; nothing where it has no file or cannot be read.
    fn kept_of(&self, callsign: &str) -> Kept {
        let log = self.logs.get(callsign);
        log.map(|log| log.kept().clone()).unwrap_or_default()
    }

    /// What `change` writes, now that its turn has come; absent where it writes nothing.
    fn begin(&mut self, change: Change) -> Option<Writing> {
        let (callsign, kept, end) = match change {
            Change::Import(request) => return self.begin_import(request),
            Change::Record(record, qso) => {
                // The log of the callsign it was worked under ('CL-010-37').
                let Some(callsign) = station_callsign(&record).and_then(callsign_of) else {
                    self.not_logged_qsos.push(qso);
                    return None;
                };
                let mut kept = self.kept_of(&callsign);
                if has_id(&kept.records, &record.app_wsjtrust_contact_id) {
                    return None;
                }
                kept.records.push(*record);
                let end = End::Record(qso, callsign.clone());
                (callsign, kept, end)
            }
            Change::Create => {
                let present = self.present.clone()?;
                let kept = self.kept_of(&present);
                (present, kept, End::Nothing)
            }
            // After a write error the next write that succeeds keeps these two.
            Change::Selection(selection) => {
                let present = self.present.clone()?;
                let mut kept = self.kept_of(&present);
                upsert(&mut kept.selections, selection);
                kept.next_contest_serial = Some(1);
                self.keep_in_present(kept.clone());
                (present, kept, End::Nothing)
            }
            Change::Serial(serial) => {
                let present = self.present.clone()?;
                let mut kept = self.kept_of(&present);
                kept.next_contest_serial = Some(serial);
                self.keep_in_present(kept.clone());
                (present, kept, End::Nothing)
            }
            Change::UploadPart(part) => {
                let mut kept = self.kept_of(&part.callsign);
                let day = dates::date_of_ms(self.seams.shack_time.current_time().0);
                part.change(&mut kept, &day);
                (part.callsign, kept, End::UploadPart)
            }
        };
        Some(Writing {
            logs: VecDeque::from([LogWrite::new(callsign, kept)]),
            end,
        })
    }

    /// The end of a change: written, or met by a write error.
    fn settle(&mut self, end: End, written: bool) {
        match (end, written) {
            (End::Record(qso, callsign), true) => self.qso_kept(qso, &callsign),
            (End::Record(qso, _), false) => self.not_logged_qsos.push(qso),
            (End::Import(result, _), true) => self.seams.shack_ui.import_result(*result),
            (End::Import(result, logs), false) => {
                let mut counts = result.callsign_log_counts;
                counts.retain(|count| logs.contains(&count.callsign));
                let reason = ImportRefusalReason::WriteError;
                self.import_refused(result.log_import, reason, counts);
            }
            (End::UploadPart, false) => {
                // No further part of this callsign log begins.
                if let Uploads::Next(left) = &mut self.uploads {
                    left.upload = None;
                }
            }
            (End::UploadPart, true) | (End::Nothing, _) => {}
        }
    }

    // The QSOs taken ('CL-010-04').

    fn take(&mut self, station_letter: String, qso: CompletedQSO) {
        let record = record_of(qso);
        let log_qso = LogQSO {
            contact_id: record.app_wsjtrust_contact_id.clone(),
            station_letter,
            call: record.call.clone(),
            qso_date: record.qso_date.clone(),
            time_on: record.time_on.clone(),
        };
        self.changes
            .push_back(Change::Record(Box::new(record), log_qso));
    }

    /// A record of a CompletedQSO kept: QSOKept, the station's last QSO, and the external logs.
    /// These get only a QSO that is kept, where WSJT-X (acceptQSO) sends one also when its write
    /// failed: an external log shall not hold a QSO that the shack log lacks.
    fn qso_kept(&mut self, qso: LogQSO, callsign: &str) {
        let log = self.logs.get(callsign);
        let record = log.and_then(|log| log.kept().records.last());
        let record = record.expect("the record was just added");
        self.external_log.logged(&qso.station_letter, record);
        self.last_qsos
            .retain(|(letter, _)| *letter != qso.station_letter);
        self.last_qsos
            .push((qso.station_letter.clone(), record.clone()));
        self.seams.controls.qso_kept(QSOKept { qso });
    }

    // The log imports ('CL-010-18').

    /// What a log import writes of each callsign log its records go to; absent where it is refused.
    fn begin_import(&mut self, request: LogImport) -> Option<Writing> {
        let of_logs = import_read::read(&request.file).and_then(|file| {
            let by_log = self.by_callsign_log(file.records);
            Ok((by_log?, file.faults))
        });
        let (by_log, faults) = match of_logs {
            Ok(of_logs) => of_logs,
            Err(reason) => {
                self.import_refused(request, reason, Vec::new());
                return None;
            }
        };
        let values_corrected = faults.iter().filter(|f| f.taken_value.is_some()).count();
        let mut result = ImportResult {
            log_import: request,
            added: 0,
            present: 0,
            confirmed: 0,
            values_corrected,
            values_left_out: faults.len() - values_corrected,
            faults,
            callsign_log_counts: Vec::new(),
        };
        let mut logs = VecDeque::new();
        for (callsign, records) in by_log {
            let mut kept = self.kept_of(&callsign);
            let random = &mut self.seams.random;
            let merged = import::merge(&mut kept.records, records, || {
                import::uuid_v4([
                    random.random_u32(),
                    random.random_u32(),
                    random.random_u32(),
                    random.random_u32(),
                ])
            });
            result.added += merged.added;
            result.present += merged.present;
            result.confirmed += merged.confirmed;
            result.callsign_log_counts.push(CallsignLogCount {
                callsign: callsign.clone(),
                added: merged.added,
                present: merged.present,
            });
            if merged.changes_anything() {
                // A confirmation counts a record as sent ('CL-010-33').
                kept.drop_failure_of_all_sent();
                logs.push_back(LogWrite::new(callsign, kept));
            }
        }
        Some(Writing {
            logs,
            end: End::Import(Box::new(result), Vec::new()),
        })
    }

    /// The records of a log import by the callsign log each goes to, one that names no callsign
    /// that can be read with that of the present one: its QSO is taken all the same.
    fn by_callsign_log(
        &self,
        records: Vec<ShackLogRecord>,
    ) -> Result<BTreeMap<String, Vec<ShackLogRecord>>, ImportRefusalReason> {
        let mut by_log: BTreeMap<String, Vec<ShackLogRecord>> = BTreeMap::new();
        for mut record in records {
            let callsign = match station_callsign(&record).and_then(callsign_of) {
                Some(named) => named,
                None => {
                    let present = self.present.clone();
                    let present = present.ok_or(ImportRefusalReason::NoCallsign)?;
                    record.station_callsign = Some(present.clone());
                    present
                }
            };
            by_log.entry(callsign).or_default().push(record);
        }
        Ok(by_log)
    }

    fn import_refused(
        &mut self,
        log_import: LogImport,
        reason: ImportRefusalReason,
        callsign_log_counts: Vec<CallsignLogCount>,
    ) {
        self.seams.shack_ui.import_refused(ImportRefused {
            log_import,
            reason,
            callsign_log_counts,
        });
    }

    /// The text of an ADIF file of `records`, created now ('CL-010-23').
    fn export_text<'a>(&self, records: impl IntoIterator<Item = &'a ShackLogRecord>) -> String {
        record::export_text(
            records,
            &self.created_timestamp(),
            &self.seams.program_version,
        )
    }

    /// The 'created_timestamp' of a file created now.
    fn created_timestamp(&self) -> String {
        let now = self.seams.shack_time.current_time().0;
        format!("{} {}", dates::date_of_ms(now), dates::time_of_ms(now))
    }

    // The contest selections and the contest serial ('CL-010-21', 'CL-085-03').

    /// The contest selected when the shack starts counts as a selection where the present callsign
    /// log does not know its moment ('CL-010-37').
    fn selected_at_start(&mut self) {
        let Some((contest, at)) = self.selected.clone() else {
            return;
        };
        let is_known = |s: &ContestSelection| s.contest_id == contest.id && s.selected_at == at;
        if !self.selections.iter().any(is_known) {
            self.select(contest, at);
        }
    }

    fn selection_changed(&mut self, selected: Option<(Contest, String)>) {
        let told = |of: &Option<(Contest, String)>| {
            let of = of.as_ref();
            of.map(|(contest, at)| (contest.id.clone(), at.clone()))
        };
        if told(&selected) == told(&self.selected) {
            return;
        }
        self.selected.clone_from(&selected);
        // The end of a selection changes nothing: its Cabrillo file can still be asked for.
        if let Some((contest, selected_at)) = selected {
            self.select(contest, selected_at);
        }
        self.judge_logged_last();
    }

    /// A selection of a contest in the present callsign log.
    fn select(&mut self, contest: Contest, selected_at: String) {
        if self.present.is_none() {
            return;
        }
        let selection = ContestSelection {
            logged_contest_id: logged_contest_id(&contest).to_owned(),
            contest_id: contest.id,
            selected_at,
        };
        upsert(&mut self.selections, selection.clone());
        self.next_contest_serial = 1;
        self.changes.push_back(Change::Selection(selection));
    }

    /// The serial is used once it is on the air ('CL-085-03').
    fn serial_sent(&mut self, sent: ContestSerialSent) {
        let next = sent.serial.saturating_add(1);
        if self.present.is_some() && next > self.next_contest_serial {
            self.next_contest_serial = next;
            self.changes.push_back(Change::Serial(next));
        }
    }

    // The uploads to LoTW at the shack's end ('CL-010-33').

    fn upload(&mut self, now: PassedTimeMs) {
        loop {
            let is_settled = self.changes.is_empty() && self.writing.is_none();
            match std::mem::replace(&mut self.uploads, Uploads::Ended) {
                Uploads::NotBegun if self.shack_ended && is_settled => {
                    self.uploads = Uploads::Next(self.uploads_left());
                }
                Uploads::Next(mut left) if is_settled => match left.next_part(&self.logs) {
                    Some((upload, part)) => {
                        self.begin_run(RunKind::Signing, part, upload, left, now);
                    }
                    None => {
                        self.lotw_upload_done = true;
                        return;
                    }
                },
                Uploads::Running(mut run, left) => match run.process.exit_code() {
                    Some(exit_code) => self.run_ended(*run, Ok(exit_code), left, now),
                    None if spent(run.upload.started(now), now, LOTW_UPLOAD_MAX_MS) => {
                        run.process.end();
                        self.run_ended(*run, Err(LoTWUploadCause::TimeLimit), left, now);
                    }
                    None => {
                        self.uploads = Uploads::Running(run, left);
                        return;
                    }
                },
                as_it_was => {
                    self.uploads = as_it_was;
                    return;
                }
            }
            if matches!(self.uploads, Uploads::Running(..)) {
                return;
            }
        }
    }

    /// Each callsign log with records not yet sent whose callsign has a station location.
    fn uploads_left(&self) -> UploadsLeft {
        let locations = self.seams.settings.lotw_station_locations();
        let logs = self.logs.iter().filter(|(_, log)| log.not_sent() > 0);
        let to_upload = logs.filter_map(|(callsign, _)| {
            let mut locations = locations.iter();
            let location = locations.find(|l| l.callsign.eq_ignore_ascii_case(callsign))?;
            Some((callsign.clone(), location.name.clone()))
        });
        UploadsLeft {
            upload: None,
            logs: to_upload.collect(),
            program: match self.seams.settings.tqsl_path() {
                Some(path) if !path.is_empty() => TqslProgram::Path(PathBuf::from(path)),
                _ => TqslProgram::SearchPath,
            },
        }
    }

    /// Begins a run of TQSL with these records, or ends the part where it cannot.
    fn begin_run(
        &mut self,
        kind: RunKind,
        records: Vec<usize>,
        mut upload: Upload,
        left: UploadsLeft,
        now: PassedTimeMs,
    ) {
        let begun = if spent(upload.started(now), now, LOTW_UPLOAD_MAX_MS) {
            Err(LoTWUploadCause::TimeLimit)
        } else {
            self.start_tqsl(&kind, &records, &upload, &left.program)
        };
        match begun {
            Ok((process, file)) => {
                let run = Run {
                    process,
                    file,
                    kind,
                    records,
                    upload,
                };
                self.uploads = Uploads::Running(Box::new(run), left);
            }
            Err(cause) => match kind {
                RunKind::Signing => {
                    self.part_ended(Signed::default(), Some(cause), upload, left, now);
                }
                RunKind::Uploading { left_out } => {
                    let signed = Signed {
                        signed: records,
                        left_out,
                    };
                    self.part_ended(signed, Some(cause), upload, left, now);
                }
            },
        }
    }

    /// Writes the ADIF file of a run and starts TQSL with it. Its command line is described at
    /// lotw.arrl.org/lotw-help/cmdline.
    fn start_tqsl(
        &mut self,
        kind: &RunKind,
        records: &[usize],
        upload: &Upload,
        program: &TqslProgram,
    ) -> Result<(Box<dyn TqslProcess>, PathBuf), LoTWUploadCause> {
        let created = self.created_timestamp();
        let of_log = self.records_of(&upload.callsign);
        let records = records.iter().map(|at| &of_log[*at]);
        let text = record::upload_text(records, &created, &self.seams.program_version);
        let file = self.seams.upload_file.write(&text).map_err(|error| {
            if let Some(path) = &error.path {
                let _ = self.seams.upload_file.remove(path);
            }
            LoTWUploadCause::FileNotWritten
        })?;
        // -d and -x: TQSL opens no dialog, neither for a range of dates nor for its result. Nobody
        // would answer it at the shack's end.
        let mut arguments: Vec<OsString> = vec!["-d".into()];
        if matches!(kind, RunKind::Uploading { .. }) {
            arguments.push("-u".into());
        }
        // -a all: with any other choice TQSL leaves out a QSO it signed before, though LoTW may
        // never have received it.
        arguments.extend(["-a", "all", "-x", "-l", &upload.location].map(OsString::from));
        arguments.extend(["-c", &upload.callsign].map(OsString::from));
        if matches!(kind, RunKind::Signing) {
            arguments.extend(["-o".into(), signed_path(&file).into_os_string()]);
        }
        arguments.push(file.clone().into_os_string());
        let command = TqslCommand {
            program: program.clone(),
            arguments,
        };
        match self.seams.tqsl.start(&command) {
            Ok(process) => Ok((process, file)),
            Err(_) => {
                self.remove_files(&file);
                Err(LoTWUploadCause::TqslNotFound)
            }
        }
    }

    /// What follows from the end of a run of TQSL, its exit code or why it was ended.
    fn run_ended(
        &mut self,
        run: Run,
        ended: Result<i32, LoTWUploadCause>,
        left: UploadsLeft,
        now: PassedTimeMs,
    ) {
        let Run {
            process,
            file,
            kind,
            records,
            upload,
        } = run;
        // Nothing of TQSL holds a file when it is taken out.
        drop(process);
        match kind {
            RunKind::Signing => {
                let divided =
                    ended.and_then(|exit_code| self.signed_of(records, &upload, &file, exit_code));
                self.remove_files(&file);
                match divided {
                    Ok(Signed { signed, left_out }) if !signed.is_empty() => {
                        let kind = RunKind::Uploading { left_out };
                        self.begin_run(kind, signed, upload, left, now);
                    }
                    Ok(none_signed) => self.part_ended(none_signed, None, upload, left, now),
                    Err(cause) => {
                        self.part_ended(Signed::default(), Some(cause), upload, left, now);
                    }
                }
            }
            RunKind::Uploading { left_out } => {
                self.remove_files(&file);
                // 8 and 9 fail here: TQSL left out records it had just signed, and does not say
                // which. What LoTW may have taken unmarked, also at a time limit or a broken
                // connection, goes again at the next end: better twice at LoTW than never.
                let failure = match ended {
                    Ok(ALL_EXIT_CODE) => None,
                    Ok(exit_code) => Some(LoTWUploadCause::TqslFailed { exit_code }),
                    Err(cause) => Some(cause),
                };
                let signed = Signed {
                    signed: records,
                    left_out,
                };
                self.part_ended(signed, failure, upload, left, now);
            }
        }
    }

    /// Which of `records` the run that was to sign them has signed.
    fn signed_of(
        &mut self,
        records: Vec<usize>,
        upload: &Upload,
        file: &Path,
        exit_code: i32,
    ) -> Result<Signed, LoTWUploadCause> {
        match exit_code {
            NONE_EXIT_CODE => Ok(Signed {
                signed: Vec::new(),
                left_out: records,
            }),
            ALL_EXIT_CODE | SOME_EXIT_CODE => {
                let bytes = self.seams.upload_file.read_signed(&signed_path(file)).ok();
                let signed_file = bytes.and_then(|bytes| SignedFile::read(&bytes));
                let signed_file = signed_file.ok_or(LoTWUploadCause::SignedFileUnreadable)?;
                let of_log = self.records_of(&upload.callsign);
                let is_signed = |at: &usize| signed_file.has(&of_log[*at]);
                let (signed, left_out) = records.into_iter().partition(is_signed);
                Ok(Signed { signed, left_out })
            }
            _ => Err(LoTWUploadCause::TqslFailed { exit_code }),
        }
    }

    /// The change that follows a part; what is left waits for its end.
    fn part_ended(
        &mut self,
        signed: Signed,
        failure: Option<LoTWUploadCause>,
        upload: Upload,
        mut left: UploadsLeft,
        now: PassedTimeMs,
    ) {
        let part = PartEnd {
            callsign: upload.callsign.clone(),
            signed,
            failure,
            is_last: upload.parts.is_empty(),
        };
        // A failure ends the upload.
        left.upload = failure.is_none().then_some(upload);
        self.uploads = Uploads::Next(left);
        self.changes.push_back(Change::UploadPart(part));
        self.carry_out_changes(now);
    }

    /// Takes out the ADIF file of a run and the signed file TQSL may have left beside it.
    fn remove_files(&mut self, file: &Path) {
        for path in [file, &signed_path(file)] {
            let _ = self.seams.upload_file.remove(path);
        }
    }

    /// The records of the log of `callsign`, in its order.
    fn records_of(&self, callsign: &str) -> &[ShackLogRecord] {
        let log = self.logs.get(callsign);
        log.map_or(&[], |log| &log.kept().records)
    }
}

/// Whether `limit_ms` have passed from `since` to `now`.
fn spent(since: PassedTimeMs, now: PassedTimeMs, limit_ms: i64) -> bool {
    now.0.saturating_sub(since.0) >= limit_ms
}

/// The contest selected for the shack with the moment of its selection.
fn selection(settings: &dyn SettingsSeam) -> Option<(Contest, String)> {
    settings
        .selected_contest()
        .zip(settings.contest_selected_at())
}

/// The 'contest_id' a QSO under the contest is logged with.
fn logged_contest_id(contest: &Contest) -> &str {
    let adif_id = contest.adif_contest_id.as_deref();
    adif_id.filter(|id| !id.is_empty()).unwrap_or(&contest.id)
}

/// The station logged last by these records, under the contest selected ('CL-010-51').
fn logged_last(
    records: &[ShackLogRecord],
    selected: Option<&(Contest, String)>,
) -> Option<StationLoggedLast> {
    // Of several with the same end max_by_key gives the last.
    let last = records.iter().max_by_key(|record| end_ms(record))?;
    let mut grid_locator = None;
    if let Some((contest, selected_at)) = selected {
        let contest_id = last.contest_id.as_deref()?.trim();
        let start_ms = dates::moment_ms(&last.qso_date, &last.time_on)?;
        if !contest_id.eq_ignore_ascii_case(logged_contest_id(contest).trim())
            || start_ms < dates::parse_selected_at(selected_at)?
        {
            return None;
        }
        if contest.duplicate_qso_rule == DuplicateQSORule::PerBandGrid {
            let grid = last.gridsquare.as_deref().filter(|grid| !grid.is_empty());
            grid_locator = grid.map(|grid| first_four(grid).to_owned());
        }
    }
    Some(StationLoggedLast {
        callsign: last.call.clone(),
        band: record::effective_band(last.band.as_deref(), last.freq.as_deref())?,
        operating_mode: match record::adif_mode(&last.mode, last.submode.as_deref()).as_str() {
            "FT8" => OperatingMode::Ft8,
            "FT4" => OperatingMode::Ft4,
            _ => return None,
        },
        grid_locator,
    })
}

/// The end of a record's QSO, its start where a field of the end is missing.
fn end_ms(record: &ShackLogRecord) -> Option<i64> {
    let end = record
        .qso_date_off
        .as_deref()
        .zip(record.time_off.as_deref());
    end.and_then(|(date, time)| dates::moment_ms(date, time))
        .or_else(|| dates::moment_ms(&record.qso_date, &record.time_on))
}

fn has_id(records: &[ShackLogRecord], contact_id: &str) -> bool {
    records
        .iter()
        .any(|r| r.app_wsjtrust_contact_id.eq_ignore_ascii_case(contact_id))
}

fn upsert(selections: &mut Vec<ContestSelection>, selection: ContestSelection) {
    match selections
        .iter_mut()
        .find(|s| s.contest_id == selection.contest_id)
    {
        Some(entry) => *entry = selection,
        None => selections.push(selection),
    }
}

/// The record of a CompletedQSO: its fields as the QSO gives them, and 'lotw_qsl_sent' N
/// ('CL-010-04').
fn record_of(qso: CompletedQSO) -> ShackLogRecord {
    ShackLogRecord {
        call: qso.call,
        gridsquare: qso.gridsquare,
        mode: qso.mode,
        submode: qso.submode,
        rst_sent: qso.rst_sent,
        rst_rcvd: qso.rst_rcvd,
        qso_date: qso.qso_date,
        time_on: qso.time_on,
        qso_date_off: Some(qso.qso_date_off),
        time_off: Some(qso.time_off),
        band: qso.band,
        freq: qso.freq,
        station_callsign: Some(qso.station_callsign),
        my_gridsquare: qso.my_gridsquare,
        tx_pwr: qso.tx_pwr,
        comment: qso.comment,
        name: None,
        operator: qso.operator,
        prop_mode: qso.prop_mode,
        sat_name: None,
        sat_mode: None,
        freq_rx: None,
        stx: qso.stx,
        stx_string: qso.stx_string,
        srx: qso.srx,
        contest_id: qso.contest_id,
        srx_string: qso.srx_string,
        class: qso.class,
        arrl_sect: qso.arrl_sect,
        state: qso.state,
        lotw_qsl_sent: "N".to_owned(),
        lotw_qslsdate: None,
        lotw_qsl_rcvd: None,
        lotw_qslrdate: None,
        qsl_rcvd: None,
        qslrdate: None,
        qsl_rcvd_via: None,
        eqsl_qsl_rcvd: None,
        eqsl_qslrdate: None,
        app_wsjtrust_contact_id: qso.app_wsjtrust_contact_id,
    }
}
