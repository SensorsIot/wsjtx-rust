//! WsjtRustShackLog::ShackLog: the part, its CodeSeams filled, the items it takes and the values it
//! gives.

use std::collections::{HashSet, VecDeque};
use std::ffi::OsString;
use std::path::PathBuf;

use wsjt_rust_bandpicture::{DecodesCleared, ShackLogSeam, StationDecode};
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::Contest;

use crate::cabrillo;
use crate::dates;
use crate::external_log::ExternalLog;
use crate::import;
use crate::import_read;
use crate::kept::{self, ContestSelection, Kept};
use crate::limits::log_limits::{FILE_WAIT_SECONDS, LOTW_UPLOAD_MAX_SECONDS};
use crate::neighbours::{CompletedQSO, ContestSerialSent};
use crate::port::{
    ADIFFile, CabrilloFile, CabrilloRefused, DXCallGiven, ExportCabrillo, ExportLog,
    ImportRefusalReason, ImportRefused, ImportResult, LoTWUploadCause, LoTWUploadFailure, LogAgain,
    LogAgainAnswer, LogFileRead, LogImport, LogQSO, QSOKept, ShackLogValue, UDPTargetCondition,
};
use crate::record;
use crate::seams::{
    ControlsSeam, PassedTimeMs, PassedTimeSeam, RandomSeam, ReadersSeam, SettingsSeam, ShackSeam,
    ShackTimeSeam, ShackUISeam, StationReportsSeam, StoreError, StoreSeam, TqslCommand,
    TqslProcess, TqslProgram, TqslSeam, UdpSeam, UploadFileSeam,
};

/// fileWaitSeconds in ms.
const FILE_WAIT_MS: i64 = FILE_WAIT_SECONDS * 1000;
/// lotwUploadMaxSeconds in ms.
const LOTW_UPLOAD_MAX_MS: i64 = LOTW_UPLOAD_MAX_SECONDS * 1000;
/// TQSL's exit code that takes the upload ('CL-010-33').
const TAKEN_EXIT_CODE: i32 = 0;
/// TQSL's exit codes for some or all QSOs skipped, which mark nothing ('CL-010-33').
const SKIPPED_EXIT_CODES: [i32; 2] = [8, 9];

/// The ports, the bound attributes and the PC's means of WsjtRustShackLog::ShackLog, filled by the
/// entry point.
pub struct ShackLogSeams {
    /// ShackLog::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// The attributes of ShackLog the shack binds.
    pub shack: Box<dyn ShackSeam>,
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
    /// The log file; in the product a LogFolder.
    pub store: Box<dyn StoreSeam>,
    /// The UDP of the externalLogMessages connection; in the product an OperatingSystemUdp.
    pub udp: Box<dyn UdpSeam>,
    /// The running of TQSL; in the product an OperatingSystemTqsl.
    pub tqsl: Box<dyn TqslSeam>,
    /// The upload file for TQSL; in the product an UploadFolder.
    pub upload_file: Box<dyn UploadFileSeam>,
    /// The PC's random source; in the product wsjt_rust_settings::OperatingSystemRandom.
    pub random: Box<dyn RandomSeam>,
    /// The program's version, as Heartbeat and the ADIF export's programversion name it.
    pub program_version: String,
}

/// What an operation does with the shack log once the read at the start has ended.
type Act = Box<dyn FnOnce(&mut ShackLog)>;

/// A change of the log file ('CL-010-23') that waits for its turn.
enum Change {
    Record(Box<ShackLogRecord>, LogQSO),
    Import(LogImport),
    /// A contest selected for the shack, which sets the contest serial to 1.
    Selection(ContestSelection),
    /// nextContestSerial.
    Serial(i64),
    /// TQSL took the upload of the records of these 'app_wsjtrust_contact_id'.
    UploadTaken(HashSet<String>),
    UploadFailed(LoTWUploadCause),
}

/// The change whose turn it is, while it is written.
struct Writing {
    /// What the shack log keeps as the change leaves it, and the log file of it.
    kept: Kept,
    content: Vec<u8>,
    end: End,
}

/// What a written change gives.
enum End {
    Record(LogQSO),
    Import(ImportResult),
    /// Of a selection or a contest serial: nothing goes out.
    Nothing,
    Upload,
}

/// The upload to LoTW at the shack's end ('CL-010-33').
enum Upload {
    NotBegun,
    Running {
        process: Box<dyn TqslProcess>,
        file: PathBuf,
        started: PassedTimeMs,
        contact_ids: HashSet<String>,
    },
    Ended,
}

/// The values the readers read, to tell their changes.
#[derive(Clone, PartialEq)]
struct Values {
    log_file_read: Option<LogFileRead>,
    records_revision: u64,
    not_logged_qsos: usize,
    next_contest_serial: i64,
    udp_conditions: Vec<UDPTargetCondition>,
    lotw_upload_done: bool,
    lotw_upload_failure: Option<LoTWUploadFailure>,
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
/// The read at the start and then the changes of the log file (a CompletedQSO, a LogImport, a
/// contest's selection, a ContestSerialSent, the change after an upload to LoTW) are carried out
/// one after the other, in the order they come. An operation asks the store for each until none is left or
/// StoreError::Locked is the answer, so everything handed over is settled when the operation
/// returns, unless the store answered Locked to its last call.
///
/// Then the read or change it answered waits, with everything handed over after it. Each later
/// operation, `run` among them, asks the store for it again. The wait ends in the first
/// operation the store answers otherwise, or that comes log_limits::FILE_WAIT_SECONDS or more
/// after the first Locked for this read or change (PassedTimeSeam): that one asks once more, and
/// Locked is then a read error or a write error. The next change follows in the same operation,
/// with a wait of its own.
///
/// What a settled one gives has gone out: a CompletedQSO its QSOKept or its entry in
/// notLoggedQSOs, and neither when a record has its 'app_wsjtrust_contact_id'; a LogImport its
/// ImportResult or ImportRefused; a contest's selection and a ContestSerialSent nothing but the
/// content given to the store. `next_contest_serial` has their value once the read at the start
/// has ended, also while their change waits. An ExportLog and an ExportCabrillo change nothing: they are answered in their call,
/// also while a change waits, or, where the read at the start waits, once it has ended. The
/// upload to LoTW goes on over later `run`s; `lotw_upload_done` tells its end.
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
    log_file_read: Option<LogFileRead>,
    /// What came before the read at the start ended, in the order it came.
    early: Vec<Act>,
    /// What the log file holds, with the selections and the contest serial a write error kept out
    /// of it.
    kept: Kept,
    records_revision: u64,
    /// ShackLog::contestSelections, those among them whose change waits.
    selections: Vec<ContestSelection>,
    /// LogFileRead::NoLogFile, and no write has succeeded since.
    to_create: bool,
    /// The form number of the log file read, where it is an earlier one than the present and no
    /// write has succeeded since: the write that does keeps its copy ('CL-010-39').
    earlier_form: Option<i64>,
    changes: VecDeque<Change>,
    writing: Option<Writing>,
    /// The first StoreError::Locked of the read or the change that waits.
    locked_since: Option<PassedTimeMs>,
    not_logged_qsos: Vec<LogQSO>,
    next_contest_serial: i64,
    /// The contest selected for the shack as last told: its id and the moment of its selection.
    selected: Option<(String, String)>,
    /// ShackLog::lastQSOOfStation, with the records.
    last_qsos: Vec<(String, ShackLogRecord)>,
    shack_ended: bool,
    upload: Upload,
    lotw_upload_done: bool,
    in_service: bool,
    external_log: ExternalLog,
}

impl ShackLog {
    /// The longest time between two calls of `run`.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// WsjtRustShackLog::ShackLog at the shack's start. It reads the log file in this call, which
    /// tells ReadersSeam the values it changes, logFileRead among them; where the file is locked
    /// the read ends in a later operation ('CL-010-23'). It opens no link.
    pub fn new(seams: ShackLogSeams) -> Self {
        let selected = selection(seams.settings.as_ref()).map(|(contest, at)| (contest.id, at));
        let external_log = ExternalLog::new(seams.program_version.clone());
        let mut log = ShackLog {
            seams,
            log_file_read: None,
            early: Vec::new(),
            kept: Kept::default(),
            records_revision: 0,
            selections: Vec::new(),
            to_create: false,
            earlier_form: None,
            changes: VecDeque::new(),
            writing: None,
            locked_since: None,
            not_logged_qsos: Vec::new(),
            next_contest_serial: 1,
            selected,
            last_qsos: Vec::new(),
            shack_ended: false,
            upload: Upload::NotBegun,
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

    /// ShackLog::logAgainPort.logAgain; its LogAgainAnswer goes out through ControlsSeam.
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
            // The file has the settings as they are when the request comes ('CL-010-21').
            let header = log.seams.settings.cabrillo_header();
            let callsign = log.seams.settings.callsign();
            log.after_read(move |log| {
                let text = log
                    .selections
                    .iter()
                    .find(|s| s.contest_id == export_cabrillo.contest_id)
                    .map(|selection| cabrillo::window(&log.kept.records, selection))
                    .map(|qsos| cabrillo::file_text(&qsos, &header, &callsign));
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
                let text = log.export_text(&log.kept.records);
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
                    log.import_refused(log_import, ImportRefusalReason::ShackClosing);
                } else {
                    log.changes.push_back(Change::Import(log_import));
                }
            });
        });
    }

    /// ShackLog::dxCallPort.dxCallGiven.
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

    /// ShackLog::records, in the shack log's order.
    pub fn records(&self) -> &[ShackLogRecord] {
        &self.kept.records
    }

    /// ShackLog::notLoggedQSOs, in the order taken.
    pub fn not_logged_qsos(&self) -> &[LogQSO] {
        &self.not_logged_qsos
    }

    /// ShackLog::nextContestSerial.
    pub fn next_contest_serial(&self) -> i64 {
        self.next_contest_serial
    }

    /// ShackLog::udpConditions.
    pub fn udp_conditions(&self) -> &[UDPTargetCondition] {
        self.external_log.conditions()
    }

    /// ShackLog::lotwUploadDone.
    pub fn lotw_upload_done(&self) -> bool {
        self.lotw_upload_done
    }

    /// ShackLog::lotwUploadFailure.
    pub fn lotw_upload_failure(&self) -> Option<LoTWUploadFailure> {
        self.kept.failure
    }
}

/// ShackLog::stationReportsPort, its items, as each station's BandPicture gives them.
impl ShackLogSeam for ShackLog {
    /// StationReportsPort::stationDecode.
    fn station_decode(&mut self, station_decode: StationDecode) {
        self.operation(|log, now| log.external_log.decode(&station_decode, now));
    }

    /// StationReportsPort::decodesCleared.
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
        for (changed, value) in [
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
                before.udp_conditions != after.udp_conditions,
                ShackLogValue::UdpConditions,
            ),
            (
                before.lotw_upload_done != after.lotw_upload_done,
                ShackLogValue::LotwUploadDone,
            ),
            (
                before.lotw_upload_failure != after.lotw_upload_failure,
                ShackLogValue::LotwUploadFailure,
            ),
        ] {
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
            udp_conditions: self.udp_conditions().to_vec(),
            lotw_upload_done: self.lotw_upload_done,
            lotw_upload_failure: self.kept.failure,
        }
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

    /// The read at the start, the changes and the upload, each as far as it can go now.
    fn advance(&mut self, now: PassedTimeMs) {
        if self.log_file_read.is_none() {
            self.read_log_file(now);
        }
        if matches!(self.log_file_read, None | Some(LogFileRead::ReadError)) {
            return;
        }
        self.carry_out_changes(now);
        self.upload(now);
    }

    // The read at the start and the changes of the log file ('CL-010-23').

    fn read_log_file(&mut self, now: PassedTimeMs) {
        match self.seams.store.read() {
            Ok(Some(bytes)) => match kept::parse(&bytes) {
                Some(read) => {
                    self.earlier_form = read.earlier_form;
                    self.read_ended(LogFileRead::RecordsRead, read.kept);
                }
                None => self.log_file_read = Some(LogFileRead::ReadError),
            },
            Ok(None) => self.read_ended(LogFileRead::NoLogFile, Kept::default()),
            Err(StoreError::Locked) if !self.waited(now) => {}
            Err(_) => self.log_file_read = Some(LogFileRead::ReadError),
        }
    }

    /// Whether the read or the change the store just answered Locked has waited fileWaitSeconds.
    fn waited(&mut self, now: PassedTimeMs) -> bool {
        spent(*self.locked_since.get_or_insert(now), now, FILE_WAIT_MS)
    }

    fn read_ended(&mut self, log_file_read: LogFileRead, kept: Kept) {
        self.log_file_read = Some(log_file_read);
        self.locked_since = None;
        self.to_create = log_file_read == LogFileRead::NoLogFile;
        self.selections = kept.selections.clone();
        self.kept = kept;
        // Without a contest the one kept is of a selection that has ended ('CL-085-03').
        let kept_serial = self.kept.next_contest_serial;
        self.next_contest_serial = kept_serial.filter(|_| self.selected.is_some()).unwrap_or(1);
        self.kept.next_contest_serial = Some(self.next_contest_serial);
        for act in std::mem::take(&mut self.early) {
            act(self);
        }
    }

    /// Writes the changes, the oldest first, until none is left or one waits.
    fn carry_out_changes(&mut self, now: PassedTimeMs) {
        loop {
            let writing = match self.writing.take() {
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
            let store = &mut self.seams.store;
            let written = if self.to_create {
                store.create(&writing.content)
            } else if let Some(form) = self.earlier_form {
                store.replace_with_copy(&writing.content, form)
            } else {
                store.replace(&writing.content)
            };
            if matches!(written, Err(StoreError::Locked)) && !self.waited(now) {
                self.writing = Some(writing);
                return;
            }
            self.locked_since = None;
            self.settle(writing, written.is_ok());
        }
    }

    /// What `change` writes, now that its turn has come; absent where it writes nothing.
    fn begin(&mut self, change: Change) -> Option<Writing> {
        let mut kept = self.kept.clone();
        let end = match change {
            Change::Record(record, qso) => {
                if has_id(&kept.records, &record.app_wsjtrust_contact_id) {
                    return None;
                }
                kept.records.push(*record);
                End::Record(qso)
            }
            Change::Import(request) => End::Import(self.judge_import(request, &mut kept.records)?),
            // After a write error the next write that succeeds keeps these two.
            Change::Selection(selection) => {
                upsert(&mut kept.selections, selection);
                kept.next_contest_serial = Some(1);
                self.kept.clone_from(&kept);
                End::Nothing
            }
            Change::Serial(serial) => {
                kept.next_contest_serial = Some(serial);
                self.kept.next_contest_serial = kept.next_contest_serial;
                End::Nothing
            }
            Change::UploadTaken(contact_ids) => {
                let day = dates::date_of_ms(self.seams.shack_time.current_time().0);
                for record in &mut kept.records {
                    if contact_ids.contains(&record.app_wsjtrust_contact_id) {
                        record.lotw_qsl_sent = "Y".to_owned();
                        record.lotw_qslsdate = Some(day.clone());
                    }
                }
                kept.failure = None;
                End::Upload
            }
            Change::UploadFailed(cause) => {
                let not_sent = kept.records.iter().filter(|r| !is_sent(r)).count();
                kept.failure = Some(LoTWUploadFailure { cause, not_sent });
                End::Upload
            }
        };
        let content = kept::render(&kept).into_bytes();
        Some(Writing { kept, content, end })
    }

    /// The end of a change: written, or met by a write error.
    fn settle(&mut self, writing: Writing, written: bool) {
        if written {
            self.to_create = false;
            self.earlier_form = None;
            if writing.kept.records != self.kept.records {
                self.records_revision += 1;
            }
            self.kept = writing.kept;
        }
        match (writing.end, written) {
            (End::Record(qso), true) => self.qso_kept(qso),
            (End::Record(qso), false) => self.not_logged_qsos.push(qso),
            (End::Import(result), true) => self.seams.shack_ui.import_result(result),
            (End::Import(result), false) => {
                self.import_refused(result.log_import, ImportRefusalReason::WriteError);
            }
            (End::Nothing, _) => {}
            (End::Upload, _) => self.lotw_upload_done = true,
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
    fn qso_kept(&mut self, qso: LogQSO) {
        let record = self.kept.records.last().expect("the record was just added");
        self.external_log.logged(&qso.station_letter, record);
        self.last_qsos
            .retain(|(letter, _)| *letter != qso.station_letter);
        self.last_qsos
            .push((qso.station_letter.clone(), record.clone()));
        self.seams.controls.qso_kept(QSOKept { qso });
    }

    // The log imports ('CL-010-18').

    /// Takes a log import into `records` and gives its result; absent where it is answered already,
    /// refused or without a change to write. Auto is judged here, when the import's turn comes.
    fn judge_import(
        &mut self,
        request: LogImport,
        records: &mut Vec<ShackLogRecord>,
    ) -> Option<ImportResult> {
        if self.seams.shack.auto_on_at_stations().contains(&true) {
            self.import_refused(request, ImportRefusalReason::AutoOn);
            return None;
        }
        let file = match import_read::read(&request.file) {
            Ok(file) => file,
            Err(reason) => {
                self.import_refused(request, reason);
                return None;
            }
        };
        let random = &mut self.seams.random;
        let merged = import::merge(records, file.records, || {
            import::uuid_v4([
                random.random_u32(),
                random.random_u32(),
                random.random_u32(),
                random.random_u32(),
            ])
        });
        let faults = file.faults;
        let values_corrected = faults.iter().filter(|f| f.taken_value.is_some()).count();
        let result = ImportResult {
            log_import: request,
            added: merged.added,
            present: merged.present,
            confirmed: merged.confirmed,
            values_corrected,
            values_left_out: faults.len() - values_corrected,
            faults,
        };
        if !merged.changes_anything() {
            self.seams.shack_ui.import_result(result);
            return None;
        }
        Some(result)
    }

    fn import_refused(&mut self, log_import: LogImport, reason: ImportRefusalReason) {
        self.seams
            .shack_ui
            .import_refused(ImportRefused { log_import, reason });
    }

    /// The text of an ADIF file of `records`, created now ('CL-010-23').
    fn export_text<'a>(&self, records: impl IntoIterator<Item = &'a ShackLogRecord>) -> String {
        let now = self.seams.shack_time.current_time().0;
        let created = format!("{} {}", dates::date_of_ms(now), dates::time_of_ms(now));
        record::export_text(records, &created, &self.seams.program_version)
    }

    // contestSelections and the contest serial ('CL-010-21', 'CL-085-03').

    fn selection_changed(&mut self, selected: Option<(Contest, String)>) {
        let told = selected
            .as_ref()
            .map(|(contest, at)| (contest.id.clone(), at.clone()));
        if told == self.selected {
            return;
        }
        self.selected = told;
        // The end of a selection changes neither contestSelections nor the contest serial.
        let Some((contest, selected_at)) = selected else {
            return;
        };
        let selection = ContestSelection {
            logged_contest_id: contest
                .adif_contest_id
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| contest.id.clone()),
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
        if next > self.next_contest_serial {
            self.next_contest_serial = next;
            self.changes.push_back(Change::Serial(next));
        }
    }

    // The upload to LoTW at the shack's end ('CL-010-33').

    fn upload(&mut self, now: PassedTimeMs) {
        match std::mem::replace(&mut self.upload, Upload::Ended) {
            Upload::NotBegun => {
                let ready = self.shack_ended && self.changes.is_empty() && self.writing.is_none();
                if ready {
                    self.begin_upload(now);
                } else {
                    self.upload = Upload::NotBegun;
                }
            }
            Upload::Running {
                mut process,
                file,
                started,
                contact_ids,
            } => match process.exit_code() {
                Some(exit_code) => {
                    let _ = self.seams.upload_file.remove(&file);
                    let change = if exit_code == TAKEN_EXIT_CODE {
                        Change::UploadTaken(contact_ids)
                    } else if SKIPPED_EXIT_CODES.contains(&exit_code) {
                        Change::UploadFailed(LoTWUploadCause::TqslSkippedQSOs)
                    } else {
                        Change::UploadFailed(LoTWUploadCause::TqslFailed { exit_code })
                    };
                    self.upload_ended(change, now);
                }
                None if spent(started, now, LOTW_UPLOAD_MAX_MS) => {
                    process.end();
                    drop(process);
                    let _ = self.seams.upload_file.remove(&file);
                    self.upload_ended(Change::UploadFailed(LoTWUploadCause::TimeLimit), now);
                }
                None => {
                    self.upload = Upload::Running {
                        process,
                        file,
                        started,
                        contact_ids,
                    };
                }
            },
            Upload::Ended => {}
        }
    }

    fn begin_upload(&mut self, now: PassedTimeMs) {
        let location = self
            .seams
            .settings
            .lotw_station_location()
            .filter(|l| !l.is_empty());
        let records = &self.kept.records;
        let not_sent: Vec<&ShackLogRecord> = records.iter().filter(|r| !is_sent(r)).collect();
        let Some(location) = location.filter(|_| !not_sent.is_empty()) else {
            self.lotw_upload_done = true;
            return;
        };
        let contact_ids: HashSet<String> = not_sent
            .iter()
            .map(|r| r.app_wsjtrust_contact_id.clone())
            .collect();
        let text = self.export_text(not_sent);
        let file = match self.seams.upload_file.write(&text) {
            Ok(file) => file,
            Err(not_written) => {
                if let Some(path) = &not_written.path {
                    let _ = self.seams.upload_file.remove(path);
                }
                self.upload_ended(Change::UploadFailed(LoTWUploadCause::FileNotWritten), now);
                return;
            }
        };
        let program = match self.seams.settings.tqsl_path() {
            Some(path) if !path.is_empty() => TqslProgram::Path(PathBuf::from(path)),
            _ => TqslProgram::SearchPath,
        };
        let mut arguments: Vec<OsString> = ["-d", "-u", "-a", "compliant", "-x", "-l"]
            .iter()
            .map(OsString::from)
            .collect();
        arguments.push(OsString::from(location));
        arguments.push(file.clone().into_os_string());
        match self.seams.tqsl.start(&TqslCommand { program, arguments }) {
            Ok(process) => {
                self.upload = Upload::Running {
                    process,
                    file,
                    started: now,
                    contact_ids,
                };
            }
            Err(_) => {
                let _ = self.seams.upload_file.remove(&file);
                self.upload_ended(Change::UploadFailed(LoTWUploadCause::TqslNotFound), now);
            }
        }
    }

    /// The change that follows the upload.
    fn upload_ended(&mut self, change: Change, now: PassedTimeMs) {
        self.changes.push_back(change);
        self.carry_out_changes(now);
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

/// Whether a record is sent to LoTW: 'lotw_qsl_sent' Y in either case ('CL-010-33').
fn is_sent(record: &ShackLogRecord) -> bool {
    record.lotw_qsl_sent.eq_ignore_ascii_case("Y")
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

#[cfg(test)]
mod tests;
