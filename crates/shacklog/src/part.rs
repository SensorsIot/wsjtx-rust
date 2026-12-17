//! WstxShackLog::ShackLog: the part, its CodeSeams filled, the items it takes and the values it
//! gives.

use wstx_bandpicture::{DecodesCleared, ShackLogSeam, StationDecode};
use wstx_ranking::shack_log::ShackLogRecord;

use crate::neighbours::CompletedQSO;
use crate::port::{
    CloseNotLogged, DXCallGiven, ExportCabrillo, ExportLog, LoTWUploadFailure, LogAgain, LogImport,
    LogQSO, UDPTargetCondition,
};
use crate::seams::{
    ControlsSeam, PassedTimeSeam, RandomSeam, ReadersSeam, SettingsSeam, ShackSeam, ShackTimeSeam,
    ShackUISeam, StationReportsSeam, StoreSeam, TqslSeam, UdpSeam, UploadFileSeam,
};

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
    _inside: (),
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
        let _ = seams;
        todo!()
    }

    /// Does what the shack time, the store, the links and TQSL have brought since the last call.
    pub fn run(&mut self) {
        todo!()
    }

    /// ShackLog::completedQSOPort.completedQSO, with CompletedQSOPort::stationLetter of the
    /// station whose QSO hands it.
    pub fn completed_qso(&mut self, station_letter: String, completed_qso: CompletedQSO) {
        let _ = (station_letter, completed_qso);
        todo!()
    }

    /// ShackLog::logAgainPort.logAgain; its LogAgainAnswer goes out through ControlsSeam.
    pub fn log_again(&mut self, log_again: LogAgain) {
        let _ = log_again;
        todo!()
    }

    /// ShackLog::logAgainPort.closeNotLogged or ShackLog::logFilePort.closeNotLogged: the two
    /// ports take it alike.
    pub fn close_not_logged(&mut self, close_not_logged: CloseNotLogged) {
        let _ = close_not_logged;
        todo!()
    }

    /// ShackLog::logFilePort.exportCabrillo; its CabrilloFile or CabrilloRefused goes out
    /// through ShackUISeam.
    pub fn export_cabrillo(&mut self, export_cabrillo: ExportCabrillo) {
        let _ = export_cabrillo;
        todo!()
    }

    /// ShackLog::logFilePort.exportLog; its ADIFFile or LogFailed goes out through ShackUISeam.
    pub fn export_log(&mut self, export_log: ExportLog) {
        let _ = export_log;
        todo!()
    }

    /// ShackLog::logFilePort.logImport; its ImportResult, ImportRefused or LogFailed goes out
    /// through ShackUISeam.
    pub fn log_import(&mut self, log_import: LogImport) {
        let _ = log_import;
        todo!()
    }

    /// ShackLog::dxCallPort.dxCallGiven.
    pub fn dx_call_given(&mut self, dx_call_given: DXCallGiven) {
        let _ = dx_call_given;
        todo!()
    }

    /// A change of StationReportsPort::stationStatus of a station; the entry point tells it once
    /// StationReportsSeam gives the new value and before the next change or item.
    pub fn station_status_changed(&mut self) {
        todo!()
    }

    /// A change of SettingsPort::udpTargets; the entry point tells it once SettingsSeam gives the
    /// new list and before the next change or item. While shackInService is false it opens no
    /// link.
    pub fn udp_targets_changed(&mut self) {
        todo!()
    }

    /// A change of ShackLog::selectedContests or ShackLog::contestSelectedAt; the entry point
    /// tells it once ShackSeam gives both new values and before the next change or item.
    pub fn contest_selection_changed(&mut self) {
        todo!()
    }

    /// WstxShack::ShackEnds, which the shack gives once, at the confirmed closing. It changes
    /// nothing on the links.
    pub fn shack_ends(&mut self) {
        todo!()
    }

    /// ShackLog::shackInService turns true: the links open ('CL-040-01').
    pub fn shack_in_service_turns_true(&mut self) {
        todo!()
    }

    /// ShackLog::shackInService turns false: Close goes out, every link closes in this call, and
    /// no link opens after it ('CL-040-01'). An ExportLog not yet answered gets LogFailed in this
    /// call, without waiting for the store ('CL-010-23').
    pub fn shack_in_service_turns_false(&mut self) {
        todo!()
    }

    /// ShackLog::logReady.
    pub fn log_ready(&self) -> bool {
        todo!()
    }

    /// ShackLog::records, in the shack log's order.
    pub fn records(&self) -> &[ShackLogRecord] {
        todo!()
    }

    /// ShackLog::fileUsable.
    pub fn file_usable(&self) -> bool {
        todo!()
    }

    /// ShackLog::saving.
    pub fn saving(&self) -> bool {
        todo!()
    }

    /// ShackLog::blockedQSO.
    pub fn blocked_qso(&self) -> Option<&LogQSO> {
        todo!()
    }

    /// ShackLog::givenUpQSOs, in their order.
    pub fn given_up_qsos(&self) -> &[LogQSO] {
        todo!()
    }

    /// ShackLog::nextContestSerial.
    pub fn next_contest_serial(&self) -> i64 {
        todo!()
    }

    /// ShackLog::udpConditions.
    pub fn udp_conditions(&self) -> &[UDPTargetCondition] {
        todo!()
    }

    /// ShackLog::lotwUploadDone.
    pub fn lotw_upload_done(&self) -> bool {
        todo!()
    }

    /// ShackLog::lotwUploadFailure.
    pub fn lotw_upload_failure(&self) -> Option<LoTWUploadFailure> {
        todo!()
    }
}

/// ShackLog::stationReportsPort, its items, as each station's BandPicture gives them.
impl ShackLogSeam for ShackLog {
    /// StationReportsPort::stationDecode.
    fn station_decode(&mut self, station_decode: StationDecode) {
        let _ = station_decode;
        todo!()
    }

    /// StationReportsPort::decodesCleared.
    fn decodes_cleared(&mut self, decodes_cleared: DecodesCleared) {
        let _ = decodes_cleared;
        todo!()
    }
}
