//! The log thread: the ShackLog.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use wsjt_rust_bandpicture::{ShackLogSeam, StationStatus};
use wsjt_rust_settings::{
    CabrilloHeader, Contest, LoTWStationLocation, OperatingSystemRandom, StationLetter, UDPTarget,
};
use wsjt_rust_shacklog::{
    ADIFFile, CabrilloFile, CabrilloRefused, ImportRefused, ImportResult, LogAgainAnswer,
    LogFileRead, LogFolder, QSOKept, ShackLog, ShackLogSeams, ShackLogValue, TqslSeam, UdpSeam,
    UploadFolder,
};
use wsjt_rust_ui::{ActId, AnswerItem};

use super::shared::{
    letter_named, take_waiting, EndsAllAtPanic, LogValues, Shared, PAUSE, PROGRAM_VERSION,
};
use super::Filler;
use crate::station::letter_name;
use crate::threads::{LogEvent, ShackEvent, ShackThread, StationEvent};

/// What the log thread reaches of the PC.
#[derive(Clone)]
pub(super) struct LogFillers {
    pub udp: Filler<dyn UdpSeam>,
    pub tqsl: Filler<dyn TqslSeam>,
}

/// What the settings held for the shack log at the shack's start.
pub(super) struct LogStart {
    /// Where its files stand.
    pub folder: PathBuf,
    /// Shack::callsignAtStart.
    pub callsign: String,
}

/// The log thread, until the run ends.
pub(super) fn run(
    shared: Arc<Shared>,
    events: &Receiver<LogEvent>,
    at_start: LogStart,
    fillers: LogFillers,
) {
    let _ends_all = EndsAllAtPanic(Arc::clone(&shared));
    // The shack log reads its file as it is made: a hold from the program's first moment comes
    // before it (ThreadPaceSeam).
    shared.thread_pace.before_events(ShackThread::Log);
    let mut log = LogThread::new(Arc::clone(&shared), at_start, fillers);
    log.publish();
    while !shared.ended() {
        shared.thread_pace.before_events(ShackThread::Log);
        for event in take_waiting(events, PAUSE) {
            log.take(event);
            log.publish();
        }
        log.at_log(ShackLog::run);
        log.publish();
    }
}

/// What the shack log gave in a call, and the acts it has not answered yet, in their order: it
/// answers those of one kind in the order they came.
#[derive(Default)]
struct Given {
    changed: Vec<ShackLogValue>,
    to_shack: Vec<ShackEvent>,
    to_stations: Vec<(StationLetter, StationEvent)>,
    kept: Vec<QSOKept>,
    log_again: VecDeque<(ActId, StationLetter)>,
    export_cabrillo: VecDeque<ActId>,
    export_log: VecDeque<ActId>,
    log_import: VecDeque<ActId>,
    selected_contest: Option<Contest>,
    contest_selected_at: Option<String>,
    callsign_at_start: String,
}

impl Given {
    fn answer(&mut self, id: Option<ActId>, item: AnswerItem) {
        if let Some(id) = id {
            self.to_shack.push(ShackEvent::LogAnswer(id, item));
        }
    }
}

struct LogThread {
    shared: Arc<Shared>,
    given: Rc<RefCell<Given>>,
    /// None after a read error: nothing more is handed to it.
    log: Option<ShackLog>,
}

impl LogThread {
    fn new(shared: Arc<Shared>, at_start: LogStart, fillers: LogFillers) -> Self {
        let settings = shared.settings();
        let given = Rc::new(RefCell::new(Given {
            selected_contest: settings.values.selected_contest.clone(),
            contest_selected_at: settings.values.contest_selected_at.clone(),
            callsign_at_start: at_start.callsign,
            ..Given::default()
        }));
        let ends = || LogEnds(Arc::clone(&shared), Rc::clone(&given));
        let log = ShackLog::new(ShackLogSeams {
            settings: Box::new(ends()),
            shack: Box::new(ends()),
            station_reports: Box::new(ends()),
            shack_time: Box::new(shared.clock.clone()),
            passed_time: Box::new(shared.clock.clone()),
            controls: Box::new(ends()),
            shack_ui: Box::new(ends()),
            readers: Box::new(ends()),
            store: Box::new(LogFolder::new(at_start.folder)),
            udp: (fillers.udp)(),
            tqsl: (fillers.tqsl)(),
            upload_file: Box::new(UploadFolder::new(std::env::temp_dir())),
            random: Box::new(OperatingSystemRandom),
            program_version: PROGRAM_VERSION.to_owned(),
        });
        Self {
            shared,
            given,
            log: Some(log),
        }
    }

    fn at_log(&mut self, call: impl FnOnce(&mut ShackLog)) {
        if let Some(log) = &mut self.log {
            call(log);
        }
    }

    fn take(&mut self, event: LogEvent) {
        match event {
            LogEvent::ContestSerialSent(sent) => self.at_log(|log| log.contest_serial_sent(sent)),
            LogEvent::CompletedQso(letter, completed_qso) => {
                self.at_log(|log| log.completed_qso(letter_name(letter).to_owned(), *completed_qso))
            }
            LogEvent::StationDecode(station_decode) => {
                self.at_log(|log| log.station_decode(*station_decode));
            }
            LogEvent::DecodesCleared(cleared) => self.at_log(|log| log.decodes_cleared(cleared)),
            LogEvent::StationStatusChanged => self.at_log(ShackLog::station_status_changed),
            LogEvent::DxCallGiven(given) => self.at_log(|log| log.dx_call_given(given)),
            LogEvent::LogAgain(id, log_again) => {
                if let Some(letter) = letter_named(&log_again.station_letter) {
                    self.given.borrow_mut().log_again.push_back((id, letter));
                    self.at_log(|log| log.log_again(log_again));
                }
            }
            LogEvent::ExportCabrillo(id, export) => {
                self.given.borrow_mut().export_cabrillo.push_back(id);
                self.at_log(|log| log.export_cabrillo(export));
            }
            LogEvent::ExportLog(id, export) => {
                self.given.borrow_mut().export_log.push_back(id);
                self.at_log(|log| log.export_log(export));
            }
            LogEvent::LogImport(id, import) => {
                self.given.borrow_mut().log_import.push_back(id);
                self.at_log(|log| log.log_import(import));
            }
            LogEvent::UdpTargetsChanged => self.at_log(ShackLog::udp_targets_changed),
            LogEvent::ContestSelectionChanged {
                selected_contest,
                contest_selected_at,
            } => {
                {
                    let mut given = self.given.borrow_mut();
                    given.selected_contest = selected_contest.map(|contest| *contest);
                    given.contest_selected_at = contest_selected_at;
                }
                self.at_log(ShackLog::contest_selection_changed);
            }
            LogEvent::ShackInService(true) => self.at_log(ShackLog::shack_in_service_turns_true),
            LogEvent::ShackInService(false) => self.at_log(ShackLog::shack_in_service_turns_false),
            LogEvent::ShackEnds => self.at_log(ShackLog::shack_ends),
        }
    }

    /// Publishes the values that changed, and then sends the events of the call before.
    fn publish(&mut self) {
        let (changed, to_shack, to_stations, kept) = {
            let mut given = self.given.borrow_mut();
            (
                std::mem::take(&mut given.changed),
                std::mem::take(&mut given.to_shack),
                std::mem::take(&mut given.to_stations),
                std::mem::take(&mut given.kept),
            )
        };
        if let (Some(log), false) = (&self.log, changed.is_empty()) {
            let records_changed = changed
                .iter()
                .any(|value| matches!(value, ShackLogValue::LogFileRead | ShackLogValue::Records));
            let records = if records_changed {
                Arc::new(log.records().to_vec())
            } else {
                Arc::clone(&self.shared.log.read().records)
            };
            let log_file_read = log.log_file_read();
            self.shared.log.publish(LogValues {
                log_file_read,
                records,
                not_logged_qsos: log.not_logged_qsos().to_vec(),
                next_contest_serial: log.next_contest_serial(),
                udp_conditions: log.udp_conditions().to_vec(),
                lotw_upload_done: log.lotw_upload_done(),
                lotw_upload_failures: log.lotw_upload_failures(),
                logs_without_station_location: log.logs_without_station_location(),
                lotw_not_signed: log.lotw_not_signed(),
                lotw_not_signed_qsos: log.lotw_not_signed_qsos(),
                unusable_log_file: log.unusable_log_file().map(Path::to_owned),
                unreadable_callsign_logs: log
                    .unreadable_callsign_logs()
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect(),
            });
            if log_file_read == Some(LogFileRead::ReadError) {
                self.log = None;
            }
        }
        let stations = self.shared.stations.all();
        for value in changed {
            let _ = self.shared.to_shack.send(ShackEvent::LogChanged(value));
            if matches!(
                value,
                ShackLogValue::Records
                    | ShackLogValue::NextContestSerial
                    | ShackLogValue::UdpConditions
            ) {
                for station in &stations {
                    let _ = station.events.send(StationEvent::LogChanged(value));
                }
            }
        }
        for qso_kept in kept {
            for station in &stations {
                let _ = station.events.send(StationEvent::QsoKept(qso_kept.clone()));
            }
        }
        for event in to_shack {
            let _ = self.shared.to_shack.send(event);
        }
        for (letter, event) in to_stations {
            self.shared.stations.send(letter, event);
        }
    }
}

/// The ends of the shack log.
struct LogEnds(Arc<Shared>, Rc<RefCell<Given>>);

impl wsjt_rust_shacklog::SettingsSeam for LogEnds {
    /// callsignAtStart: one that has changed since is that of the next run.
    fn callsign(&self) -> String {
        self.1.borrow().callsign_at_start.clone()
    }

    fn cabrillo_header(&self) -> CabrilloHeader {
        self.0.settings().values.cabrillo_header.clone()
    }

    fn udp_targets(&self) -> Vec<UDPTarget> {
        self.0.settings().values.udp_targets.clone()
    }

    fn tqsl_path(&self) -> Option<String> {
        self.0.settings().values.tqsl_path.clone()
    }

    fn lotw_station_locations(&self) -> Vec<LoTWStationLocation> {
        self.0.settings().values.lotw_station_locations.clone()
    }

    fn selected_contest(&self) -> Option<Contest> {
        self.1.borrow().selected_contest.clone()
    }

    fn contest_selected_at(&self) -> Option<String> {
        self.1.borrow().contest_selected_at.clone()
    }
}

impl wsjt_rust_shacklog::ShackSeam for LogEnds {
    fn auto_on_at_stations(&self) -> Vec<bool> {
        self.0.stations.read(|station| station.auto_on)
    }
}

impl wsjt_rust_shacklog::StationReportsSeam for LogEnds {
    fn station_statuses(&self) -> Vec<StationStatus> {
        self.0.stations.read(|station| station.status.clone())
    }
}

impl wsjt_rust_shacklog::ControlsSeam for LogEnds {
    fn log_again_answer(&mut self, log_again_answer: LogAgainAnswer) {
        let mut given = self.1.borrow_mut();
        if let Some((id, letter)) = given.log_again.pop_front() {
            let item = AnswerItem::LogAgainAnswer(log_again_answer);
            let answer = StationEvent::LogAnswer(id, item);
            given.to_stations.push((letter, answer));
        }
    }

    fn qso_kept(&mut self, qso_kept: QSOKept) {
        self.1.borrow_mut().kept.push(qso_kept);
    }
}

impl wsjt_rust_shacklog::ShackUISeam for LogEnds {
    fn cabrillo_file(&mut self, cabrillo_file: CabrilloFile) {
        let mut given = self.1.borrow_mut();
        let id = given.export_cabrillo.pop_front();
        given.answer(id, AnswerItem::CabrilloFile(cabrillo_file));
    }

    fn cabrillo_refused(&mut self, cabrillo_refused: CabrilloRefused) {
        let mut given = self.1.borrow_mut();
        let id = given.export_cabrillo.pop_front();
        given.answer(id, AnswerItem::CabrilloRefused(cabrillo_refused));
    }

    fn adif_file(&mut self, adif_file: ADIFFile) {
        let mut given = self.1.borrow_mut();
        let id = given.export_log.pop_front();
        given.answer(id, AnswerItem::AdifFile(adif_file));
    }

    fn import_result(&mut self, import_result: ImportResult) {
        let mut given = self.1.borrow_mut();
        let id = given.log_import.pop_front();
        given.answer(id, AnswerItem::ImportResult(import_result));
    }

    fn import_refused(&mut self, import_refused: ImportRefused) {
        let mut given = self.1.borrow_mut();
        let id = given.log_import.pop_front();
        given.answer(id, AnswerItem::ImportRefused(import_refused));
    }
}

impl wsjt_rust_shacklog::ReadersSeam for LogEnds {
    fn changed(&mut self, value: ShackLogValue) {
        self.1.borrow_mut().changed.push(value);
    }
}

#[cfg(test)]
mod tests;
