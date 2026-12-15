//! WstxSettings::ShackSettings: the part, its CodeSeams filled, and the items it takes.

use crate::audio::AudioEndpointsReading;
use crate::country::CountryFileDownload;
use crate::most_wanted::MostWantedDownload;
use crate::neighbours::SplitOperation;
use crate::port::{SettingsConnection, SettingsRequest, SettingsValues};
use crate::seams::{
    CountryFileSeam, MostWantedListSeam, PcAudioSeam, RandomSeam, SettingsPortSeam, ShackAttribute,
    ShackSeam, ShackTimeSeam, StorageSeam, TimerId, TimerSeam,
};
use crate::storage::{KeepOutcome, KeepingId};
use crate::values::DecodeDepth;

/// The ports, the bound attributes and the PC's means of WstxSettings::ShackSettings, filled
/// by the entry point.
pub struct SettingsSeams {
    /// ShackSettings::settingsPort, its answers.
    pub settings_port: Box<dyn SettingsPortSeam>,
    /// The attributes of ShackSettings the shack binds.
    pub shack: Box<dyn ShackSeam>,
    /// ShackSettings::shackTimePort.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// ShackSettings::pcAudioPort, its read.
    pub pc_audio: Box<dyn PcAudioSeam>,
    /// ShackSettings::mostWantedListPort, its query.
    pub most_wanted_list: Box<dyn MostWantedListSeam>,
    /// ShackSettings::countryFilePort, its query.
    pub country_file: Box<dyn CountryFileSeam>,
    /// The files of the settings.
    pub storage: Box<dyn StorageSeam>,
    /// The timers of the settings.
    pub timer: Box<dyn TimerSeam>,
    /// The PC's random source.
    pub random: Box<dyn RandomSeam>,
}

/// WstxSettings::ShackSettings.
///
/// Every request, reading, download, end of a keeping and elapsed timer is given to it by the
/// entry point one after the other; what it sends goes out through its CodeSeams during the
/// call. SettingsPort's values are read from `values` after each call.
pub struct ShackSettings {
    _seams: SettingsSeams,
}

/// The values of ShackSettings at the first start, and its fixed values.
impl ShackSettings {
    /// callsign.
    pub const CALLSIGN: &str = "";
    /// gridLocator.
    pub const GRID_LOCATOR: &str = "";
    /// retainQSOComment.
    pub const RETAIN_QSO_COMMENT: bool = false;
    /// retainTxPower.
    pub const RETAIN_TX_POWER: bool = false;
    /// retainPropagationMode.
    pub const RETAIN_PROPAGATION_MODE: bool = false;
    /// sliceCount.
    pub const SLICE_COUNT: i64 = 1;
    /// stationsPausedAtEnd.
    pub const STATIONS_PAUSED_AT_END: bool = false;
    /// pskSpotsRead.
    pub const PSK_SPOTS_READ: bool = true;
    /// pskSpotsUsed.
    pub const PSK_SPOTS_USED: bool = true;
    /// receptionReportsSent.
    pub const RECEPTION_REPORTS_SENT: bool = false;
    /// revision.
    pub const REVISION: i64 = 0;
    /// strategiesRevision.
    pub const STRATEGIES_REVISION: i64 = 0;
    /// wantedListRevision.
    pub const WANTED_LIST_REVISION: i64 = 0;
    /// mostWantedAttribution.
    pub const MOST_WANTED_ATTRIBUTION: &str =
        "Club Log Most Wanted list, Club Log (c) Michael Wells G7VJR, clublog.org";
    /// callFirst.
    pub const CALL_FIRST: bool = true;
    /// holdTx.
    pub const HOLD_TX: bool = false;
    /// repetitionLimit.
    pub const REPETITION_LIMIT: i64 = 6;
    /// foxVerificationURL.
    pub const FOX_VERIFICATION_URL: &str = "https://www.9dx.cc";
    /// enableAP.
    pub const ENABLE_AP: bool = false;
    /// decodeDepth.
    pub const DECODE_DEPTH: DecodeDepth = DecodeDepth::Deep;
    /// superFoxTolerance.
    pub const SUPER_FOX_TOLERANCE: i64 = 50;
    /// split.
    pub const SPLIT: SplitOperation = SplitOperation::NoSplit;
    /// rememberTxLevel.
    pub const REMEMBER_TX_LEVEL: bool = false;
    /// rememberTuneLevel.
    pub const REMEMBER_TUNE_LEVEL: bool = false;
    /// keptCommonTxLevel.
    pub const KEPT_COMMON_TX_LEVEL: i64 = 0;
    /// webBind.
    pub const WEB_BIND: &str = "127.0.0.1:8080";
}

impl ShackSettings {
    /// WstxSettings::ShackSettings at the shack's start: takes what it kept at the end of the
    /// last run, and sends the read of the AudioEndpoints of the list at the shack's start.
    pub fn new(seams: SettingsSeams) -> Self {
        let _ = seams;
        todo!()
    }

    /// The out attributes of ShackSettings::settingsPort.
    pub fn values(&self) -> &SettingsValues {
        todo!()
    }

    /// ShackSettings::saving.
    pub fn saving(&self) -> bool {
        todo!()
    }

    /// An in item of ShackSettings::settingsPort, over the connection it came over; its answer
    /// goes to SettingsPortSeam::answer, in this call or a later one.
    pub fn request(&mut self, connection: SettingsConnection, request: SettingsRequest) {
        let _ = (connection, request);
        todo!()
    }

    /// ShackSettings::pcAudioPort.audioEndpointsReading.
    pub fn audio_endpoints_reading(&mut self, reading: AudioEndpointsReading) {
        let _ = reading;
        todo!()
    }

    /// ShackSettings::mostWantedListPort.mostWantedDownload.
    pub fn most_wanted_download(&mut self, download: MostWantedDownload) {
        let _ = download;
        todo!()
    }

    /// ShackSettings::countryFilePort.countryFileDownload.
    pub fn country_file_download(&mut self, download: CountryFileDownload) {
        let _ = download;
        todo!()
    }

    /// The end of a keeping StorageSeam::keep began.
    pub fn kept(&mut self, keeping: KeepingId, outcome: KeepOutcome) {
        let _ = (keeping, outcome);
        todo!()
    }

    /// A timer TimerSeam::start_timer started has elapsed.
    pub fn timer_elapsed(&mut self, timer: TimerId) {
        let _ = timer;
        todo!()
    }

    /// A change of an attribute of ShackSettings the shack binds.
    pub fn shack_changed(&mut self, changed: ShackAttribute) {
        let _ = changed;
        todo!()
    }
}
