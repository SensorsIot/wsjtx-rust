//! WstxShackLog::ShackLog: the part, its CodeSeams filled, the items it takes and the values it
//! gives.

use std::collections::{HashSet, VecDeque};
use std::ffi::OsString;
use std::path::PathBuf;

use wstx_bandpicture::{DecodesCleared, ShackLogSeam, StationDecode};
use wstx_ranking::shack_log::ShackLogRecord;

use crate::adif_read::{self, Checks};
use crate::cabrillo;
use crate::dates;
use crate::external_log::ExternalLog;
use crate::import;
use crate::kept::{self, ContestSelection, Kept};
use crate::limits::log_limits::{FILE_WAIT_SECONDS, LOTW_UPLOAD_MAX_SECONDS};
use crate::neighbours::CompletedQSO;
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
/// TQSL's exit codes that take the upload ('CL-010-33').
const TAKEN_EXIT_CODES: [i32; 3] = [0, 8, 9];

/// The ports, the bound attributes and the PC's means of WstxShackLog::ShackLog, filled by the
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
    /// The PC's random source; in the product wstx_settings::OperatingSystemRandom.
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
    Selections(Vec<ContestSelection>),
    /// TQSL took the upload of the records of these 'app_wstxrust_contact_id'.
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
    Selections,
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

/// WstxShackLog::ShackLog. The shack has one.
///
/// The entry point calls its operations one after the other, and none of them waits for the
/// network, for TQSL or for a locked file. It calls `run` again and again, at most
/// RUN_INTERVAL_MS apart, from `new` until the ShackLog is dropped. Any operation may come first
/// after a longer time, as after a sleep of the PC, and after a move of the shack time.
///
/// # When what is handed over is settled
///
/// The read at the start and then the changes of the log file (a CompletedQSO, a LogImport, a
/// contest's selection, the change after an upload to LoTW) are carried out one after the other,
/// in the order they come. An operation asks the store for each until none is left or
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
/// notLoggedQSOs, and neither when a record has its 'app_wstxrust_contact_id'; a LogImport its
/// ImportResult or ImportRefused; a contest's selection nothing but the content given to the
/// store. An ExportLog and an ExportCabrillo change nothing: they are answered in their call,
/// also while a change waits, or, where the read at the start waits, once it has ended. The
/// upload to LoTW goes on over later `run`s; `lotw_upload_done` tells its end.
///
/// # Its life
///
/// ShackLog::shackInService is false from `new`; its turns come as
/// `shack_in_service_turns_true` and `shack_in_service_turns_false`, each at most once and in
/// this order. After LogFileRead::ReadError the shack's start ends: the entry point hands it
/// nothing more and drops it. Else it drops it once the shack has ended (WstxShack::Shack, life,
/// shackEnded). The drop sends nothing.
pub struct ShackLog {
    seams: ShackLogSeams,
    log_file_read: Option<LogFileRead>,
    /// What came before the read at the start ended, in the order it came.
    early: Vec<Act>,
    /// What the log file holds, with the selections a write error kept out of it.
    kept: Kept,
    records_revision: u64,
    /// ShackLog::contestSelections, those among them whose change waits.
    selections: Vec<ContestSelection>,
    /// LogFileRead::NoLogFile, and no write has succeeded since.
    to_create: bool,
    changes: VecDeque<Change>,
    writing: Option<Writing>,
    /// The first StoreError::Locked of the read or the change that waits.
    locked_since: Option<PassedTimeMs>,
    not_logged_qsos: Vec<LogQSO>,
    next_contest_serial: i64,
    /// The selections at the stations as last told: each contest's id and moment.
    contest_pairs: Vec<(String, String)>,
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

    /// WstxShackLog::ShackLog at the shack's start. It reads the log file in this call, which
    /// tells ReadersSeam the values it changes, logFileRead among them; where the file is locked
    /// the read ends in a later operation ('CL-010-23'). It opens no link.
    pub fn new(seams: ShackLogSeams) -> Self {
        let contest_pairs = selection_pairs(seams.shack.as_ref())
            .into_iter()
            .map(|(contest, at)| (contest.id, at))
            .collect();
        let external_log = ExternalLog::new(seams.program_version.clone());
        let mut log = ShackLog {
            seams,
            log_file_read: None,
            early: Vec::new(),
            kept: Kept::default(),
            records_revision: 0,
            selections: Vec::new(),
            to_create: false,
            changes: VecDeque::new(),
            writing: None,
            locked_since: None,
            not_logged_qsos: Vec::new(),
            next_contest_serial: 1,
            contest_pairs,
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

    /// A change of ShackLog::selectedContests or ShackLog::contestSelectedAt; the entry point
    /// tells it once ShackSeam gives both new values and before the next change or item.
    pub fn contest_selection_changed(&mut self) {
        self.operation(|log, _| {
            let pairs = selection_pairs(log.seams.shack.as_ref());
            log.after_read(move |log| log.selection_changed(pairs));
        });
    }

    /// WstxShack::ShackEnds, which the shack gives once, at the confirmed closing. It changes
    /// nothing on the links.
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
                Some(kept) => self.read_ended(LogFileRead::RecordsRead, kept),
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
        self.next_contest_serial = self.start_serial();
        for act in std::mem::take(&mut self.early) {
            act(self);
        }
    }

    /// The contest serial at the shack's start: 1 plus the highest stx among the records in the
    /// windows of the contests the stations have selected then, else 1 ('CL-085-03').
    fn start_serial(&self) -> i64 {
        let highest = self
            .contest_pairs
            .iter()
            .filter_map(|(id, _)| self.selections.iter().find(|s| s.contest_id == *id))
            .flat_map(|selection| cabrillo::window(&self.kept.records, selection))
            .filter_map(|record| record.stx.as_deref().and_then(serial_digits))
            .max();
        highest.map_or(1, |stx| stx + 1)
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
                if has_id(&kept.records, &record.app_wstxrust_contact_id) {
                    return None;
                }
                kept.records.push(*record);
                End::Record(qso)
            }
            Change::Import(request) => {
                let (records, result) = self.judge_import(request)?;
                kept.records = records;
                End::Import(result)
            }
            Change::Selections(changed) => {
                for selection in changed {
                    upsert(&mut kept.selections, selection);
                }
                // After a write error the next write that succeeds keeps them.
                self.kept.selections.clone_from(&kept.selections);
                End::Selections
            }
            Change::UploadTaken(contact_ids) => {
                let day = dates::date_of_ms(self.seams.shack_time.current_time().0);
                for record in &mut kept.records {
                    if contact_ids.contains(&record.app_wstxrust_contact_id) {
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
            (End::Selections, _) => {}
            (End::Upload, _) => self.lotw_upload_done = true,
        }
    }

    // The QSOs taken ('CL-010-04').

    fn take(&mut self, station_letter: String, qso: CompletedQSO) {
        let id = &qso.app_wstxrust_contact_id;
        if has_id(&self.kept.records, id) {
            return;
        }
        // One handed again while its first waits counts once ('CL-085-03'); whether a record has
        // it is judged at its turn.
        let waits = self
            .changes
            .iter()
            .any(|c| matches!(c, Change::Record(r, _) if same_id(r, id)))
            || matches!(&self.writing, Some(w) if has_id(&w.kept.records, id));
        if !waits && qso.stx_string.as_deref().is_some_and(|s| !s.is_empty()) {
            self.next_contest_serial += 1;
        }
        let record = record_of(qso);
        let log_qso = LogQSO {
            contact_id: record.app_wstxrust_contact_id.clone(),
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

    /// The records a log import leaves and its result; absent where it is answered already,
    /// refused or without a change to write. Auto is judged here, when the import's turn comes.
    fn judge_import(&mut self, request: LogImport) -> Option<(Vec<ShackLogRecord>, ImportResult)> {
        if self.seams.shack.auto_on_at_stations().contains(&true) {
            self.import_refused(request, ImportRefusalReason::AutoOn);
            return None;
        }
        let file = match adif_read::read(&request.file, Checks::Import) {
            Ok(file) => file,
            Err(fault) => {
                self.import_refused(request, ImportRefusalReason::FileFault(fault));
                return None;
            }
        };
        let random = &mut self.seams.random;
        let merged = import::merge(&self.kept.records, &file, || {
            import::uuid_v4([
                random.random_u32(),
                random.random_u32(),
                random.random_u32(),
                random.random_u32(),
            ])
        });
        let changes_anything = merged.changes_anything();
        let result = ImportResult {
            log_import: request,
            added: merged.added,
            present: merged.present,
            confirmed: merged.confirmed,
        };
        if !changes_anything {
            self.seams.shack_ui.import_result(result);
            return None;
        }
        Some((merged.records, result))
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

    fn selection_changed(&mut self, pairs: Vec<(wstx_settings::Contest, String)>) {
        let mut made = Vec::new();
        let mut before = std::mem::take(&mut self.contest_pairs);
        let mut holding: Vec<String> = Vec::new();
        let mut fresh = Vec::new();
        for (contest, at) in &pairs {
            match before
                .iter()
                .position(|(id, a)| *id == contest.id && a == at)
            {
                Some(index) => {
                    before.remove(index);
                    holding.push(contest.id.clone());
                }
                None => fresh.push((contest, at)),
            }
        }
        for (contest, at) in fresh {
            let taken_up = self
                .selections
                .iter()
                .any(|s| s.contest_id == contest.id && s.selected_at == *at);
            if !taken_up {
                if !holding.contains(&contest.id) {
                    let selection = ContestSelection {
                        contest_id: contest.id.clone(),
                        logged_contest_id: contest
                            .adif_contest_id
                            .clone()
                            .filter(|id| !id.is_empty())
                            .unwrap_or_else(|| contest.id.clone()),
                        selected_at: at.clone(),
                    };
                    upsert(&mut self.selections, selection.clone());
                    made.push(selection);
                }
                if holding.is_empty() {
                    self.next_contest_serial = 1;
                }
            }
            holding.push(contest.id.clone());
        }
        if !made.is_empty() {
            self.changes.push_back(Change::Selections(made));
        }
        self.contest_pairs = pairs
            .into_iter()
            .map(|(contest, at)| (contest.id, at))
            .collect();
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
                    if TAKEN_EXIT_CODES.contains(&exit_code) {
                        self.upload_ended(Change::UploadTaken(contact_ids), now);
                    } else {
                        let cause = LoTWUploadCause::TqslFailed { exit_code };
                        self.upload_ended(Change::UploadFailed(cause), now);
                    }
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
            .map(|r| r.app_wstxrust_contact_id.clone())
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

/// The contests selected at the stations with the moment of each selection, in their order.
fn selection_pairs(shack: &dyn ShackSeam) -> Vec<(wstx_settings::Contest, String)> {
    shack
        .selected_contests()
        .into_iter()
        .zip(shack.contest_selected_at())
        .collect()
}

fn same_id(record: &ShackLogRecord, contact_id: &str) -> bool {
    record
        .app_wstxrust_contact_id
        .eq_ignore_ascii_case(contact_id)
}

fn has_id(records: &[ShackLogRecord], contact_id: &str) -> bool {
    records.iter().any(|r| same_id(r, contact_id))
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

/// The serial of an stx of 1 to 4 digits; any other counts as none ('CL-085-03').
fn serial_digits(stx: &str) -> Option<i64> {
    ((1..=4).contains(&stx.len()) && stx.bytes().all(|b| b.is_ascii_digit()))
        .then(|| stx.parse().ok())
        .flatten()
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
        app_wstxrust_contact_id: qso.app_wstxrust_contact_id,
    }
}

#[cfg(test)]
mod tests;
