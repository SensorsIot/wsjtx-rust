//! WstxShackLog::ShackLog: the part, its CodeSeams filled, the items it takes and the values it
//! gives.

use std::collections::VecDeque;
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
    CabrilloFile, CabrilloRefused, DXCallGiven, ExportCabrillo, ExportLog, ImportRefusalReason,
    ImportRefused, ImportResult, LoTWUploadCause, LoTWUploadFailure, LogAgain, LogAgainAnswer,
    LogFileRead, LogImport, LogQSO, QSOKept, ShackLogValue, UDPTargetCondition,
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

/// A record taken and not yet written.
struct Queued {
    record: ShackLogRecord,
    log_qso: LogQSO,
}

/// A change of 'CL-010-23' other than a record added, while it is written.
struct Change {
    kind: ChangeKind,
    /// The records as the change leaves them.
    records: Vec<ShackLogRecord>,
    /// The lotwUploadFailure as the change leaves it.
    failure: Option<LoTWUploadFailure>,
}

/// What became of a write.
enum Written {
    /// The log file is locked; the write waits.
    Waits,
    Done,
    WriteError,
}

enum ChangeKind {
    Import {
        request: LogImport,
        added: usize,
        present: usize,
        confirmed: usize,
    },
    /// The change that follows the upload to LoTW.
    Upload,
}

/// The upload to LoTW at the shack's end ('CL-010-33').
enum Upload {
    NotBegun,
    Running {
        process: Box<dyn TqslProcess>,
        file: PathBuf,
        started: PassedTimeMs,
        contact_ids: Vec<String>,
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
    records: Vec<ShackLogRecord>,
    records_revision: u64,
    selections: Vec<ContestSelection>,
    /// The selections made in this run before the read at the start ended.
    selections_this_run: Vec<ContestSelection>,
    /// contestSelections changed and no write of them was made yet.
    selections_unkept: bool,
    lotw_upload_failure: Option<LoTWUploadFailure>,
    queue: VecDeque<Queued>,
    /// The first StoreError::Locked of the read or the change that waits.
    locked_since: Option<PassedTimeMs>,
    not_logged_qsos: Vec<LogQSO>,
    next_contest_serial: i64,
    /// The selections at the stations as last told: each contest's id and moment.
    contest_pairs: Vec<(String, String)>,
    /// ShackLog::lastQSOOfStation, with the records.
    last_qsos: Vec<(String, ShackLogRecord)>,
    imports: VecDeque<LogImport>,
    change: Option<Change>,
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
            records: Vec::new(),
            records_revision: 0,
            selections: Vec::new(),
            selections_this_run: Vec::new(),
            selections_unkept: false,
            lotw_upload_failure: None,
            queue: VecDeque::new(),
            locked_since: None,
            not_logged_qsos: Vec::new(),
            next_contest_serial: 1,
            contest_pairs,
            last_qsos: Vec::new(),
            imports: VecDeque::new(),
            change: None,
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
        self.operation(|log, _| log.take(station_letter, completed_qso));
    }

    /// ShackLog::logAgainPort.logAgain; its LogAgainAnswer goes out through ControlsSeam.
    pub fn log_again(&mut self, log_again: LogAgain) {
        self.operation(|log, _| {
            let last = log
                .last_qsos
                .iter()
                .find(|(letter, _)| *letter == log_again.station_letter)
                .map(|(_, record)| record.clone());
            if let Some(record) = &last {
                log.external_log.logged(&log_again.station_letter, record);
            }
            log.seams.controls.log_again_answer(LogAgainAnswer {
                log_again,
                given: last.is_some(),
            });
        });
    }

    /// ShackLog::logFilePort.exportCabrillo; its CabrilloFile or CabrilloRefused goes out
    /// through ShackUISeam.
    pub fn export_cabrillo(&mut self, export_cabrillo: ExportCabrillo) {
        self.operation(|log, _| {
            let selection = log
                .selections
                .iter()
                .find(|s| s.contest_id == export_cabrillo.contest_id)
                .cloned();
            match selection {
                // Before the read has ended, a selection kept from an earlier run is not known.
                _ if log.log_file_read.is_none() => {
                    todo!("#446: answer it once the read at the start has ended")
                }
                None => log
                    .seams
                    .shack_ui
                    .cabrillo_refused(CabrilloRefused { export_cabrillo }),
                Some(selection) => {
                    let qsos = cabrillo::window(&log.records, &selection);
                    let header = log.seams.settings.cabrillo_header();
                    let callsign = log.seams.settings.callsign();
                    let text = cabrillo::file_text(&qsos, &header, &callsign);
                    log.seams.shack_ui.cabrillo_file(CabrilloFile {
                        export_cabrillo,
                        text,
                    });
                }
            }
        });
    }

    /// ShackLog::logFilePort.exportLog; its ADIFFile goes out through ShackUISeam.
    pub fn export_log(&mut self, _export_log: ExportLog) {
        todo!("#446: answer it from the records, without the store")
    }

    /// ShackLog::logFilePort.logImport; its ImportResult or ImportRefused goes out through
    /// ShackUISeam.
    pub fn log_import(&mut self, log_import: LogImport) {
        self.operation(|log, _| {
            if log.shack_ended {
                log.import_refused(log_import, ImportRefusalReason::ShackClosing);
            } else {
                log.imports.push_back(log_import);
            }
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
        self.operation(|log, _| log.selection_changed());
    }

    /// WstxShack::ShackEnds, which the shack gives once, at the confirmed closing. It changes
    /// nothing on the links.
    pub fn shack_ends(&mut self) {
        self.operation(|log, _| log.shack_ended = true);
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
        &self.records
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
        self.lotw_upload_failure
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
            lotw_upload_failure: self.lotw_upload_failure,
        }
    }

    /// What waits on the store, the log imports and the upload, each as far as it can go now.
    fn advance(&mut self, now: PassedTimeMs) {
        if self.log_file_read.is_none() {
            self.read_log_file(now);
        }
        if matches!(self.log_file_read, None | Some(LogFileRead::ReadError)) {
            return;
        }
        self.try_change(now);
        self.keep_queue(now);
        self.carry_out_imports(now);
        self.keep_queue(now);
        self.keep_selections(now);
        self.upload(now);
    }

    // The read at the start ('CL-010-23').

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
        self.records = kept.records;
        self.selections = kept.selections;
        for selection in std::mem::take(&mut self.selections_this_run) {
            upsert(&mut self.selections, selection);
            self.selections_unkept = true;
        }
        self.lotw_upload_failure = kept.failure;
        self.next_contest_serial = self.start_serial();
    }

    /// The contest serial at the shack's start: 1 plus the highest stx among the records in the
    /// windows of the contests the stations have selected then, else 1 ('CL-085-03').
    fn start_serial(&self) -> i64 {
        let highest = selection_pairs(self.seams.shack.as_ref())
            .iter()
            .filter_map(|(contest, _)| self.selections.iter().find(|s| s.contest_id == contest.id))
            .flat_map(|selection| cabrillo::window(&self.records, selection))
            .filter_map(|record| record.stx.as_deref().and_then(serial_digits))
            .max();
        highest.map_or(1, |stx| stx + 1)
    }

    // The records taken, kept and not logged ('CL-010-04').

    fn take(&mut self, station_letter: String, qso: CompletedQSO) {
        let id = &qso.app_wstxrust_contact_id;
        let held = self
            .records
            .iter()
            .map(|r| &r.app_wstxrust_contact_id)
            .chain(self.queue.iter().map(|q| &q.record.app_wstxrust_contact_id))
            .any(|held| held.eq_ignore_ascii_case(id));
        if held {
            return;
        }
        if qso.stx_string.as_deref().is_some_and(|s| !s.is_empty()) {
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
        self.queue.push_back(Queued { record, log_qso });
    }

    /// Writes the queued records, the oldest first, while no other change is made.
    fn keep_queue(&mut self, now: PassedTimeMs) {
        if self.change.is_some() {
            return;
        }
        while let Some(queued) = self.queue.pop_front() {
            let mut records = self.records.clone();
            records.push(queued.record.clone());
            match self.write(&records, self.lotw_upload_failure, now) {
                Written::Waits => {
                    self.queue.push_front(queued);
                    return;
                }
                Written::Done => {
                    self.records = records;
                    self.records_revision += 1;
                    self.kept(queued.log_qso);
                }
                Written::WriteError => self.not_logged_qsos.push(queued.log_qso),
            }
        }
    }

    /// A record of a CompletedQSO kept: QSOKept, the station's last QSO, and the external logs.
    fn kept(&mut self, qso: LogQSO) {
        let record = self
            .records
            .last()
            .expect("the record was just added")
            .clone();
        match self
            .last_qsos
            .iter_mut()
            .find(|(letter, _)| *letter == qso.station_letter)
        {
            Some(last) => last.1 = record.clone(),
            None => self
                .last_qsos
                .push((qso.station_letter.clone(), record.clone())),
        }
        self.external_log.logged(&qso.station_letter, &record);
        self.seams.controls.qso_kept(QSOKept { qso });
    }

    /// Writes the whole log file as `records`, the contestSelections and `failure`.
    fn write(
        &mut self,
        records: &[ShackLogRecord],
        failure: Option<LoTWUploadFailure>,
        now: PassedTimeMs,
    ) -> Written {
        let content = kept::render(records, &self.selections, failure.as_ref()).into_bytes();
        todo!(
            "#446: create or replace the log file with {} bytes at {now:?}",
            content.len()
        )
    }

    /// Writes the change being made; on its end, its answer.
    fn try_change(&mut self, now: PassedTimeMs) {
        let Some(change) = self.change.take() else {
            return;
        };
        match self.write(&change.records, change.failure, now) {
            Written::Waits => self.change = Some(change),
            Written::Done => {
                self.records = change.records;
                self.records_revision += 1;
                self.lotw_upload_failure = change.failure;
                match change.kind {
                    ChangeKind::Import {
                        request,
                        added,
                        present,
                        confirmed,
                    } => self.seams.shack_ui.import_result(ImportResult {
                        log_import: request,
                        added,
                        present,
                        confirmed,
                    }),
                    ChangeKind::Upload => self.lotw_upload_done = true,
                }
            }
            Written::WriteError => match change.kind {
                ChangeKind::Import { request, .. } => {
                    self.import_refused(request, ImportRefusalReason::WriteError);
                }
                ChangeKind::Upload => self.lotw_upload_done = true,
            },
        }
    }

    // The log imports ('CL-010-18').

    /// Judges and carries out each log import, once no record waits.
    fn carry_out_imports(&mut self, now: PassedTimeMs) {
        while self.change.is_none() && self.queue.is_empty() {
            let Some(request) = self.imports.pop_front() else {
                return;
            };
            self.carry_out_import(request, now);
        }
    }

    fn carry_out_import(&mut self, request: LogImport, now: PassedTimeMs) {
        if self.seams.shack.auto_on_at_stations().contains(&true) {
            self.import_refused(request, ImportRefusalReason::AutoOn);
            return;
        }
        let file = match adif_read::read(&request.file, Checks::Import) {
            Ok(file) => file,
            Err(fault) => {
                self.import_refused(request, ImportRefusalReason::FileFault(fault));
                return;
            }
        };
        let random = &mut self.seams.random;
        let merged = import::merge(&self.records, &file, || {
            import::uuid_v4([
                random.random_u32(),
                random.random_u32(),
                random.random_u32(),
                random.random_u32(),
            ])
        });
        if !merged.changes_anything() {
            self.seams.shack_ui.import_result(ImportResult {
                log_import: request,
                added: merged.added,
                present: merged.present,
                confirmed: merged.confirmed,
            });
            return;
        }
        self.change = Some(Change {
            kind: ChangeKind::Import {
                request,
                added: merged.added,
                present: merged.present,
                confirmed: merged.confirmed,
            },
            records: merged.records,
            failure: self.lotw_upload_failure,
        });
        self.try_change(now);
    }

    fn import_refused(&mut self, log_import: LogImport, reason: ImportRefusalReason) {
        self.seams
            .shack_ui
            .import_refused(ImportRefused { log_import, reason });
    }

    /// The UTC of the shack time now, YYYYMMDD HHMMSS.
    fn created_timestamp(&self) -> String {
        let now = self.seams.shack_time.current_time().0;
        format!("{} {}", dates::date_of_ms(now), dates::time_of_ms(now))
    }

    // contestSelections and the contest serial ('CL-010-21', 'CL-085-03').

    fn selection_changed(&mut self) {
        let pairs = selection_pairs(self.seams.shack.as_ref());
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
                    if self.log_file_read.is_none() {
                        upsert(&mut self.selections_this_run, selection.clone());
                    }
                    upsert(&mut self.selections, selection);
                    self.selections_unkept = true;
                }
                if holding.is_empty() {
                    self.next_contest_serial = 1;
                }
            }
            holding.push(contest.id.clone());
        }
        self.contest_pairs = pairs
            .into_iter()
            .map(|(contest, at)| (contest.id, at))
            .collect();
    }

    /// Writes changed contestSelections while no record waits and no other change is made.
    fn keep_selections(&mut self, now: PassedTimeMs) {
        if !self.selections_unkept || self.change.is_some() || !self.queue.is_empty() {
            return;
        }
        let records = self.records.clone();
        // After a write error the next write that succeeds keeps them, as every write does.
        self.selections_unkept = matches!(
            self.write(&records, self.lotw_upload_failure, now),
            Written::Waits
        );
    }

    // The upload to LoTW at the shack's end ('CL-010-33').

    fn upload(&mut self, now: PassedTimeMs) {
        match std::mem::replace(&mut self.upload, Upload::Ended) {
            Upload::NotBegun => {
                let ready = self.shack_ended
                    && self.queue.is_empty()
                    && !self.selections_unkept
                    && self.imports.is_empty()
                    && self.change.is_none();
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
                        self.upload_taken(&contact_ids, now);
                    } else {
                        self.upload_failed(LoTWUploadCause::TqslFailed { exit_code }, now);
                    }
                }
                None if spent(started, now, LOTW_UPLOAD_MAX_MS) => {
                    process.end();
                    drop(process);
                    let _ = self.seams.upload_file.remove(&file);
                    self.upload_failed(LoTWUploadCause::TimeLimit, now);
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
        let not_sent: Vec<&ShackLogRecord> = self.records.iter().filter(|r| !is_sent(r)).collect();
        let Some(location) = location.filter(|_| !not_sent.is_empty()) else {
            self.lotw_upload_done = true;
            return;
        };
        let contact_ids: Vec<String> = not_sent
            .iter()
            .map(|r| r.app_wstxrust_contact_id.clone())
            .collect();
        let text = record::export_text(
            not_sent,
            &self.created_timestamp(),
            &self.seams.program_version,
        );
        let file = match self.seams.upload_file.write(&text) {
            Ok(file) => file,
            Err(not_written) => {
                if let Some(path) = &not_written.path {
                    let _ = self.seams.upload_file.remove(path);
                }
                self.upload_failed(LoTWUploadCause::FileNotWritten, now);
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
                self.upload_failed(LoTWUploadCause::TqslNotFound, now);
            }
        }
    }

    /// The records of the upload marked sent, lotwUploadFailure gone, in one change.
    fn upload_taken(&mut self, contact_ids: &[String], now: PassedTimeMs) {
        let day = dates::date_of_ms(self.seams.shack_time.current_time().0);
        let mut records = self.records.clone();
        for record in &mut records {
            if contact_ids.contains(&record.app_wstxrust_contact_id) {
                record.lotw_qsl_sent = "Y".to_owned();
                record.lotw_qslsdate = Some(day.clone());
            }
        }
        self.change = Some(Change {
            kind: ChangeKind::Upload,
            records,
            failure: None,
        });
        self.try_change(now);
    }

    /// A failed upload: lotwUploadFailure names the cause and the records not yet sent.
    fn upload_failed(&mut self, cause: LoTWUploadCause, now: PassedTimeMs) {
        let failure = LoTWUploadFailure {
            cause,
            not_sent: self.records.iter().filter(|r| !is_sent(r)).count(),
        };
        self.change = Some(Change {
            kind: ChangeKind::Upload,
            records: self.records.clone(),
            failure: Some(failure),
        });
        self.try_change(now);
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
