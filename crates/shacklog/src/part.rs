//! WstxShackLog::ShackLog: the part, its CodeSeams filled, the items it takes and the values it
//! gives.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use wstx_bandpicture::{DecodesCleared, ShackLogSeam, StationDecode};
use wstx_ranking::shack_log::ShackLogRecord;

use crate::adif_read::{self, Checks};
use crate::cabrillo;
use crate::dates;
use crate::external_log::ExternalLog;
use crate::import;
use crate::kept::{
    self, ContestSelection, Kept, KEPT_MARK, KEPT_MARK_TEXT, LOG_FILE, NEW_LOG_FILE,
};
use crate::limits::log_limits::{LOTW_UPLOAD_MAX_SECONDS, RETRY_SECONDS};
use crate::neighbours::CompletedQSO;
use crate::port::{
    ADIFFile, CabrilloFile, CabrilloRefusalReason, CabrilloRefused, CloseNotLogged, DXCallGiven,
    ExportCabrillo, ExportLog, ImportRefusalReason, ImportRefused, ImportResult, LoTWUploadCause,
    LoTWUploadFailure, LogAgain, LogAgainAnswer, LogFailed, LogFileRequest, LogImport, LogQSO,
    QSOKept, ShackLogValue, UDPTargetCondition,
};
use crate::record;
use crate::seams::{
    ControlsSeam, PassedTimeMs, PassedTimeSeam, RandomSeam, ReadersSeam, SettingsSeam, ShackSeam,
    ShackTimeSeam, ShackUISeam, StationReportsSeam, StoreSeam, TqslCommand, TqslProcess,
    TqslProgram, TqslSeam, UdpSeam, UploadFileSeam,
};

/// retrySeconds in ms.
const RETRY_MS: i64 = RETRY_SECONDS * 1000;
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
    /// The folder of the kept records; in the product a LogFolder.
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

/// A record taken and not yet kept.
struct Queued {
    record: ShackLogRecord,
    log_qso: LogQSO,
    /// Its keeping is delayed ('CL-010-04').
    delayed: bool,
}

/// What the kept file is known to be.
#[derive(Default)]
struct KeptFile {
    /// It stands in the folder.
    exists: bool,
    /// It ends with a whole record: a record may be appended.
    clean: bool,
    /// KEPT_MARK stands in the folder.
    marked: bool,
}

/// A change of 'CL-010-23' other than a record added, while its store is tried.
struct Change {
    kind: ChangeKind,
    /// The records as the change leaves them.
    records: Vec<ShackLogRecord>,
    /// The lotwUploadFailure the change keeps.
    failure: Option<LoTWUploadFailure>,
    /// When its tries began; absent before the first.
    since: Option<PassedTimeMs>,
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
    log_ready: bool,
    records_revision: u64,
    file_usable: bool,
    saving: bool,
    blocked_qso: Option<LogQSO>,
    given_up_qsos: Vec<LogQSO>,
    next_contest_serial: i64,
    udp_conditions: Vec<UDPTargetCondition>,
    lotw_upload_done: bool,
    lotw_upload_failure: Option<LoTWUploadFailure>,
}

/// WstxShackLog::ShackLog. The shack has one.
///
/// The entry point calls its operations one after the other, and none of them waits for the
/// network or for TQSL; a call may wait for the store. It calls `run` again and again, at most
/// RUN_INTERVAL_MS apart, from `new` until the ShackLog is dropped. Any operation may come first
/// after a longer time, as after a sleep of the PC, and after a move of the shack time.
///
/// What a call gives goes out through the seams during the call or a later `run`. A request
/// that waits (a log import while the shack log saves, a read or a change its store refuses) is
/// answered in the `run` or the call that ends the wait.
///
/// ShackLog::shackInService is false from `new`; its turns come as
/// `shack_in_service_turns_true` and `shack_in_service_turns_false`, each at most once and in
/// this order. The entry point drops it once the shack has ended (WstxShack::Shack, life,
/// shackEnded); the drop sends nothing. A crash or a loss of power may end it at any moment.
pub struct ShackLog {
    seams: ShackLogSeams,
    /// The runDirectory is missing: the store is called not at all.
    missing: bool,
    /// The read at the start is being tried, since the first refusal.
    reading: Option<Option<PassedTimeMs>>,
    log_ready: bool,
    file_usable: bool,
    records: Vec<ShackLogRecord>,
    records_revision: u64,
    file: KeptFile,
    selections: Vec<ContestSelection>,
    /// The selections made in this run before the read at the start ended.
    selections_this_run: Vec<ContestSelection>,
    /// contestSelections changed and are not kept yet; their tries, since the first refusal.
    selections_unkept: Option<Option<PassedTimeMs>>,
    /// The lotwUploadFailure the kept file holds.
    kept_failure: Option<LoTWUploadFailure>,
    lotw_upload_failure: Option<LoTWUploadFailure>,
    queue: VecDeque<Queued>,
    /// The tries of the queued records run, since their first failed keeping.
    record_tries: Option<PassedTimeMs>,
    given_up_qsos: Vec<LogQSO>,
    next_contest_serial: i64,
    /// The selections at the stations as last told: each contest's id and moment.
    contest_pairs: Vec<(String, String)>,
    /// ShackLog::lastQSOOfStation, with the records.
    last_qsos: Vec<(String, ShackLogRecord)>,
    imports: VecDeque<LogImport>,
    change: Option<Change>,
    exports: Vec<ExportLog>,
    export_tries: Option<PassedTimeMs>,
    shack_ended: bool,
    upload: Upload,
    lotw_upload_done: bool,
    in_service: bool,
    external_log: ExternalLog,
}

impl ShackLog {
    /// The longest time between two calls of `run`.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// WstxShackLog::ShackLog at the shack's start. It reads its kept records from the store in
    /// this call and, while the store refuses, in later calls; logReady, or fileUsable false,
    /// tells that the read has ended ('CL-010-23'). fileUsable is true until then. Where
    /// SettingsSeam::run_directory is missing it calls the store not at all and is ready when
    /// this call returns. It opens no link.
    pub fn new(seams: ShackLogSeams) -> Self {
        let missing = seams.settings.run_directory().missing;
        let contest_pairs = selection_pairs(seams.shack.as_ref())
            .into_iter()
            .map(|(contest, at)| (contest.id, at))
            .collect();
        let external_log = ExternalLog::new(seams.program_version.clone());
        let mut log = ShackLog {
            seams,
            missing,
            reading: Some(None),
            log_ready: false,
            file_usable: true,
            records: Vec::new(),
            records_revision: 0,
            file: KeptFile::default(),
            selections: Vec::new(),
            selections_this_run: Vec::new(),
            selections_unkept: None,
            kept_failure: None,
            lotw_upload_failure: None,
            queue: VecDeque::new(),
            record_tries: None,
            given_up_qsos: Vec::new(),
            next_contest_serial: 1,
            contest_pairs,
            last_qsos: Vec::new(),
            imports: VecDeque::new(),
            change: None,
            exports: Vec::new(),
            export_tries: None,
            shack_ended: false,
            upload: Upload::NotBegun,
            lotw_upload_done: false,
            in_service: false,
            external_log,
        };
        // The values from the shack's start are those the readers read before the first change.
        log.operation(|log, now| {
            if log.missing {
                log.read_ended(Kept::default());
            } else {
                log.try_read(now);
            }
        });
        log
    }

    /// Does what the shack time, the store, the links and TQSL have brought since the last call.
    pub fn run(&mut self) {
        self.operation(|log, now| {
            if log.reading.is_some() {
                log.try_read(now);
            }
            log.external_log.run(now);
        });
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

    /// ShackLog::logAgainPort.closeNotLogged or ShackLog::logFilePort.closeNotLogged: the two
    /// ports take it alike.
    pub fn close_not_logged(&mut self, close_not_logged: CloseNotLogged) {
        self.operation(|log, _| {
            log.given_up_qsos
                .retain(|q| q.contact_id != close_not_logged.contact_id);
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
            let refusal = |refusal_reason| CabrilloRefused {
                export_cabrillo: export_cabrillo.clone(),
                refusal_reason,
            };
            match selection {
                // Before the read has ended, a selection kept from an earlier run is not known.
                _ if !log.log_ready => log
                    .seams
                    .shack_ui
                    .cabrillo_refused(refusal(CabrilloRefusalReason::LogNotReady)),
                None => log
                    .seams
                    .shack_ui
                    .cabrillo_refused(refusal(CabrilloRefusalReason::ContestNeverSelected)),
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

    /// ShackLog::logFilePort.exportLog; its ADIFFile or LogFailed goes out through ShackUISeam.
    pub fn export_log(&mut self, export_log: ExportLog) {
        self.operation(|log, _| {
            if log.missing || !log.file_usable {
                log.log_failed(LogFileRequest::ExportLog(export_log));
            } else {
                log.exports.push(export_log);
            }
        });
    }

    /// ShackLog::logFilePort.logImport; its ImportResult, ImportRefused or LogFailed goes out
    /// through ShackUISeam.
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
    /// no link opens after it ('CL-040-01'). An ExportLog not yet answered gets LogFailed in this
    /// call, without waiting for the store ('CL-010-23').
    pub fn shack_in_service_turns_false(&mut self) {
        self.operation(|log, _| {
            log.in_service = false;
            log.external_log.close_all();
            for export_log in std::mem::take(&mut log.exports) {
                log.log_failed(LogFileRequest::ExportLog(export_log));
            }
            log.export_tries = None;
        });
    }

    /// ShackLog::logReady.
    pub fn log_ready(&self) -> bool {
        self.log_ready
    }

    /// ShackLog::records, in the shack log's order.
    pub fn records(&self) -> &[ShackLogRecord] {
        &self.records
    }

    /// ShackLog::fileUsable.
    pub fn file_usable(&self) -> bool {
        self.file_usable
    }

    /// ShackLog::saving.
    pub fn saving(&self) -> bool {
        !self.queue.is_empty()
    }

    /// ShackLog::blockedQSO.
    pub fn blocked_qso(&self) -> Option<&LogQSO> {
        self.queue.iter().find(|q| q.delayed).map(|q| &q.log_qso)
    }

    /// ShackLog::givenUpQSOs, in their order.
    pub fn given_up_qsos(&self) -> &[LogQSO] {
        &self.given_up_qsos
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
            (before.log_ready != after.log_ready, ShackLogValue::LogReady),
            (
                before.records_revision != after.records_revision,
                ShackLogValue::Records,
            ),
            (
                before.file_usable != after.file_usable,
                ShackLogValue::FileUsable,
            ),
            (before.saving != after.saving, ShackLogValue::Saving),
            (
                before.blocked_qso != after.blocked_qso,
                ShackLogValue::BlockedQSO,
            ),
            (
                before.given_up_qsos != after.given_up_qsos,
                ShackLogValue::GivenUpQSOs,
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
            log_ready: self.log_ready,
            records_revision: self.records_revision,
            file_usable: self.file_usable,
            saving: self.saving(),
            blocked_qso: self.blocked_qso().cloned(),
            given_up_qsos: self.given_up_qsos.clone(),
            next_contest_serial: self.next_contest_serial,
            udp_conditions: self.udp_conditions().to_vec(),
            lotw_upload_done: self.lotw_upload_done,
            lotw_upload_failure: self.lotw_upload_failure,
        }
    }

    /// What waits on the store, the log imports and the upload, each as far as it can go now.
    fn advance(&mut self, now: PassedTimeMs) {
        if self.reading.is_some() {
            // An export waits for the records the read gives.
            return;
        }
        self.try_change(now);
        self.keep_queue(now);
        self.carry_out_imports(now);
        self.keep_queue(now);
        self.keep_selections(now);
        self.answer_exports(now);
        self.upload(now);
    }

    // The read at the start ('CL-010-23').

    fn try_read(&mut self, now: PassedTimeMs) {
        match self.seams.store.read(LOG_FILE) {
            Ok(Some(bytes)) => match kept::parse(&bytes) {
                Some(read) => {
                    self.file = KeptFile {
                        exists: true,
                        clean: !read.torn,
                        marked: matches!(self.seams.store.read(KEPT_MARK), Ok(Some(_))),
                    };
                    self.read_ended(read.kept);
                }
                None => self.read_unusable(),
            },
            Ok(None) => match self.seams.store.read(KEPT_MARK) {
                // Kept here before and not found: it cannot be used.
                Ok(Some(_)) => self.read_unusable(),
                Ok(None) => self.read_ended(Kept::default()),
                Err(_) => self.read_refused(now),
            },
            Err(_) => self.read_refused(now),
        }
    }

    fn read_refused(&mut self, now: PassedTimeMs) {
        match self.reading {
            Some(Some(since)) if spent(since, now, RETRY_MS) => self.read_unusable(),
            Some(None) => self.reading = Some(Some(now)),
            _ => {}
        }
    }

    fn read_unusable(&mut self) {
        self.reading = None;
        self.file_usable = false;
        // What is kept is left as it is: nothing taken can be kept in it.
        let queued: Vec<Queued> = self.queue.drain(..).collect();
        self.given_up_qsos
            .extend(queued.into_iter().map(|q| q.log_qso));
        self.record_tries = None;
    }

    fn read_ended(&mut self, kept: Kept) {
        self.reading = None;
        self.records = kept.records;
        self.records_revision += 1;
        self.selections = kept.selections;
        for selection in std::mem::take(&mut self.selections_this_run) {
            upsert(&mut self.selections, selection);
            self.selections_unkept = Some(None);
        }
        self.kept_failure = kept.failure;
        self.lotw_upload_failure = kept.failure;
        self.log_ready = true;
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

    // The records taken, kept and given up ('CL-010-04').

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
        if self.missing || !self.file_usable {
            self.given_up_qsos.push(log_qso);
            return;
        }
        self.queue.push_back(Queued {
            record,
            log_qso,
            delayed: self.record_tries.is_some(),
        });
    }

    /// Keeps the queued records, the oldest first, while no other change is made.
    fn keep_queue(&mut self, now: PassedTimeMs) {
        if self.reading.is_some() || self.change.is_some() {
            return;
        }
        while let Some(front) = self.queue.front() {
            let record = front.record.clone();
            if self.keep_record(&record) {
                let queued = self.queue.pop_front().expect("the front was just read");
                self.records.push(queued.record);
                self.records_revision += 1;
                self.record_tries = None;
                self.kept(queued.log_qso);
                continue;
            }
            match self.record_tries {
                None => {
                    self.record_tries = Some(now);
                    for queued in &mut self.queue {
                        queued.delayed = true;
                    }
                }
                Some(since) if spent(since, now, RETRY_MS) => {
                    let queued: Vec<Queued> = self.queue.drain(..).collect();
                    self.given_up_qsos
                        .extend(queued.into_iter().map(|q| q.log_qso));
                    self.record_tries = None;
                }
                Some(_) => {}
            }
            break;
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

    /// Adds `record` at the end of the kept file; whether it is kept.
    fn keep_record(&mut self, record: &ShackLogRecord) -> bool {
        if self.file.exists && self.file.clean && self.selections_unkept.is_none() {
            match self
                .seams
                .store
                .append(LOG_FILE, record::record_line(record).as_bytes())
            {
                Ok(()) => {
                    self.mark_kept();
                    return true;
                }
                // The file is gone; the whole rewrite judges whether it may be written anew.
                Err(error) if error.kind() == io::ErrorKind::NotFound => self.records_gone(),
                Err(_) => {
                    // The file may now end with the beginning of the line.
                    self.file.clean = false;
                    return false;
                }
            }
        }
        let mut records = self.records.clone();
        records.push(record.clone());
        let failure = self.kept_failure;
        self.rewrite(&records, failure)
    }

    /// Writes the whole kept file as `records` and puts it in the place of the one before;
    /// whether it is kept. It first reads the kept file: one not found while the shack log holds
    /// a record is a refusal ('CL-010-23').
    fn rewrite(&mut self, records: &[ShackLogRecord], failure: Option<LoTWUploadFailure>) -> bool {
        match self.seams.store.read(LOG_FILE) {
            Ok(Some(_)) => {}
            Ok(None) => {
                self.records_gone();
                if !self.records.is_empty() {
                    return false;
                }
            }
            Err(_) => return false,
        }
        let text = kept::render(records, &self.selections, failure.as_ref());
        let store = &mut self.seams.store;
        let written = store
            .write(NEW_LOG_FILE, text.as_bytes())
            .and_then(|()| store.replace(NEW_LOG_FILE, LOG_FILE));
        if written.is_err() {
            return false;
        }
        self.file.exists = true;
        self.file.clean = true;
        self.selections_unkept = None;
        self.kept_failure = failure;
        self.mark_kept();
        true
    }

    /// The kept file was not found: KEPT_MARK may be gone with it, so the next keeping writes it.
    fn records_gone(&mut self) {
        self.file.marked = false;
    }

    /// Marks the folder as one the shack log is kept in, where it is not marked yet.
    fn mark_kept(&mut self) {
        if !self.file.marked {
            self.file.marked = self.seams.store.write(KEPT_MARK, KEPT_MARK_TEXT).is_ok();
        }
    }

    /// Tries the change being made again; on its end, its answer.
    fn try_change(&mut self, now: PassedTimeMs) {
        let Some(mut change) = self.change.take() else {
            return;
        };
        if self.rewrite(&change.records, change.failure) {
            self.records = change.records;
            self.records_revision += 1;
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
            return;
        }
        match change.since {
            None => change.since = Some(now),
            Some(since) if spent(since, now, RETRY_MS) => {
                match change.kind {
                    ChangeKind::Import { request, .. } => {
                        self.log_failed(LogFileRequest::LogImport(request));
                    }
                    ChangeKind::Upload => self.lotw_upload_done = true,
                }
                return;
            }
            Some(_) => {}
        }
        self.change = Some(change);
    }

    // The log imports ('CL-010-18').

    /// Judges and carries out each log import that waits, once the shack log is not saving.
    fn carry_out_imports(&mut self, now: PassedTimeMs) {
        while self.change.is_none() && !self.saving() {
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
        if self.missing || !self.file_usable {
            self.log_failed(LogFileRequest::LogImport(request));
            return;
        }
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
            failure: self.kept_failure,
            since: None,
        });
        self.try_change(now);
    }

    fn import_refused(&mut self, log_import: LogImport, reason: ImportRefusalReason) {
        self.seams
            .shack_ui
            .import_refused(ImportRefused { log_import, reason });
    }

    fn log_failed(&mut self, request: LogFileRequest) {
        self.seams.shack_ui.log_failed(LogFailed { request });
    }

    // The exports of the whole log ('CL-010-23').

    fn answer_exports(&mut self, now: PassedTimeMs) {
        if self.exports.is_empty() {
            return;
        }
        if self.missing || !self.file_usable {
            self.exports_failed();
            return;
        }
        let read = match self.seams.store.read(LOG_FILE) {
            Ok(Some(bytes)) => Ok(kept::parse(&bytes).map(|read| read.kept.records)),
            // Kept without a record; records kept and not found are a refusal ('CL-010-23').
            Ok(None) => {
                self.records_gone();
                if self.records.is_empty() {
                    Ok(Some(Vec::new()))
                } else {
                    Err(())
                }
            }
            Err(_) => Err(()),
        };
        match read {
            Ok(Some(records)) => {
                let text = record::export_text(
                    &records,
                    &self.created_timestamp(),
                    &self.seams.program_version,
                );
                for export_log in std::mem::take(&mut self.exports) {
                    self.seams.shack_ui.adif_file(ADIFFile {
                        export_log,
                        text: text.clone(),
                    });
                }
                self.export_tries = None;
            }
            Ok(None) => self.exports_failed(),
            Err(_) => match self.export_tries {
                None => self.export_tries = Some(now),
                Some(since) if spent(since, now, RETRY_MS) => self.exports_failed(),
                Some(_) => {}
            },
        }
    }

    fn exports_failed(&mut self) {
        for export_log in std::mem::take(&mut self.exports) {
            self.log_failed(LogFileRequest::ExportLog(export_log));
        }
        self.export_tries = None;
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
                    if self.reading.is_some() {
                        upsert(&mut self.selections_this_run, selection.clone());
                    }
                    upsert(&mut self.selections, selection);
                    self.selections_unkept = Some(None);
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

    /// Keeps changed contestSelections while no record waits and no other change is made.
    fn keep_selections(&mut self, now: PassedTimeMs) {
        let Some(tries) = self.selections_unkept else {
            return;
        };
        if self.missing || !self.file_usable || self.change.is_some() || !self.queue.is_empty() {
            return;
        }
        if tries.is_some_and(|since| spent(since, now, RETRY_MS)) {
            // Given up; the next change of the file keeps them.
            return;
        }
        let records = self.records.clone();
        let failure = self.kept_failure;
        let kept = self.rewrite(&records, failure);
        if !kept && tries.is_none() {
            self.selections_unkept = Some(Some(now));
        }
    }

    // The upload to LoTW at the shack's end ('CL-010-33').

    fn upload(&mut self, now: PassedTimeMs) {
        match std::mem::replace(&mut self.upload, Upload::Ended) {
            Upload::NotBegun => {
                let ready = self.shack_ended
                    && !self.saving()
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
        let uploads = !not_sent.is_empty() && !self.missing && self.file_usable;
        let Some(location) = location.filter(|_| uploads) else {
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
        self.lotw_upload_failure = None;
        self.change = Some(Change {
            kind: ChangeKind::Upload,
            records,
            failure: None,
            since: None,
        });
        self.try_change(now);
    }

    /// A failed upload: lotwUploadFailure names the cause and the records not yet sent.
    fn upload_failed(&mut self, cause: LoTWUploadCause, now: PassedTimeMs) {
        let failure = LoTWUploadFailure {
            cause,
            not_sent: self.records.iter().filter(|r| !is_sent(r)).count(),
        };
        self.lotw_upload_failure = Some(failure);
        self.change = Some(Change {
            kind: ChangeKind::Upload,
            records: self.records.clone(),
            failure: Some(failure),
            since: None,
        });
        self.try_change(now);
    }
}

/// Whether tries that began at `since` are spent at `now`, after `limit_ms`.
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

#[cfg(test)]
mod tests;
