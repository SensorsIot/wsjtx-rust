//! WsjtRustSettings::SettingsPort: its values, its requests and their answers, and the
//! connections a request comes over.

use crate::audio::{AudioEndpointEntry, AudioEndpointFailure};
use crate::contest::{Contest, ContestKeys};
use crate::country::{CountryFile, CountryFileStatus};
use crate::most_wanted::MostWantedList;
use crate::neighbours::{BandLevel, BandPower, SplitOperation};
use crate::strategy::OperatingStrategy;
use crate::values::{
    CabrilloHeader, CatPlace, Continent, DecodeDepth, DisplaySettings, LoTWStationLocation,
    RadioChoice, RenamedStrategy, RunDirectory, SavedPart, SettingsQuestion, StationLetter,
    StationRecord, StationUIPlace, Theme, UDPTarget, WantedEntry, WaterfallRows, WorkingFrequency,
};

/// A connection of WsjtRustShack::Shack to settingsPort, with the station at its other end where
/// it connects several. The connection a request comes over is its sender ('CL-005-07'), and
/// its answer goes back over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsConnection {
    /// settingsUI, of the station's controls.
    SettingsUI(StationLetter),
    ShackSettingsUI,
    RadioControllerSettings,
    /// stationSettings, of the station.
    StationSettings(StationLetter),
    /// rankingSettings, of the station's ranking.
    RankingSettings(StationLetter),
    /// qsoSettings, of the station's QSO.
    QsoSettings(StationLetter),
    /// autoSettings, of the station's Auto.
    AutoSettings(StationLetter),
    /// receiveSettings, of the station's receive.
    ReceiveSettings(StationLetter),
    /// bandPictureSettings, of the station's band picture.
    BandPictureSettings(StationLetter),
    ShackLogSettings,
}

/// The out attributes of SettingsPort, as the settings hold them.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsValues {
    pub callsign: String,
    pub grid_locator: String,
    pub operating_strategies: Vec<OperatingStrategy>,
    pub contests: Vec<Contest>,
    /// selectedContest, as contests holds it now.
    pub selected_contest: Option<Contest>,
    pub contest_selected_at: Option<String>,
    pub selection_end: Option<SelectionEnd>,
    pub working_frequencies: Vec<WorkingFrequency>,
    pub call_first: bool,
    pub hold_tx: bool,
    pub repetition_limit: i64,
    pub fox_verification_url: String,
    pub enable_ap: bool,
    pub decode_depth: DecodeDepth,
    pub super_fox_tolerance: i64,
    pub split: SplitOperation,
    pub remember_tune_level: bool,
    pub kept_audio_drives: Vec<BandLevel>,
    pub kept_tune_levels: Vec<BandLevel>,
    pub kept_tx_powers: Vec<BandPower>,
    pub kept_common_audio_drive: i64,
    pub most_wanted_list_in_use: Option<MostWantedList>,
    pub country_file_in_use: CountryFile,
    pub wanted_list: Vec<WantedEntry>,
    pub shack_continent: Option<Continent>,
    pub cq_words: Vec<String>,
    pub cabrillo_header: CabrilloHeader,
    pub operator_callsign: Option<String>,
    pub qso_comment: Option<String>,
    pub retain_qso_comment: bool,
    pub retain_tx_power: bool,
    pub retain_propagation_mode: bool,
    pub station_records: Vec<StationRecord>,
    pub radio: Option<RadioChoice>,
    pub radio_list: Vec<RadioChoice>,
    pub slice_count: i64,
    pub gui_client: Option<String>,
    pub station_ui_places: Vec<StationUIPlace>,
    pub station_ui_shown: Option<String>,
    pub settings_directory: Option<String>,
    /// runDirectory ('CL-005-01'); no request changes it.
    pub run_directory: RunDirectory,
    pub settings_question: SettingsQuestion,
    /// questionDirectory; absent exactly while settingsQuestion is none.
    pub question_directory: Option<String>,
    pub display_settings: DisplaySettings,
    pub psk_spots_read: bool,
    pub psk_spots_used: bool,
    pub shack_id: String,
    pub psk_spots_broker: Option<String>,
    pub reception_reports_sent: bool,
    pub revision: i64,
    pub strategies_revision: i64,
    pub wanted_list_revision: i64,
    pub unusable_saved: Vec<SavedPart>,
    pub renamed_strategies: Vec<RenamedStrategy>,
    pub most_wanted_attribution: String,
    pub country_file_status: CountryFileStatus,
    pub input_audio_endpoint: Option<String>,
    pub output_audio_endpoint: Option<String>,
    pub audio_endpoints: Vec<AudioEndpointEntry>,
    pub audio_endpoint_failure: Option<AudioEndpointFailure>,
    /// catPlace ('CL-044-15').
    pub cat_place: Option<CatPlace>,
    pub flex_radio_address: Option<String>,
    pub flex_discovery_address: Option<String>,
    pub flex_register_port: Option<i64>,
    pub udp_targets: Vec<UDPTarget>,
    pub tqsl_path: Option<String>,
    pub lotw_station_locations: Vec<LoTWStationLocation>,
    pub web_bind: String,
    pub web_origin: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SettingsRequest {
    ListAudioEndpoints(ListAudioEndpoints),
    CreateSettings(CreateSettings),
    SaveShack(SaveShack),
    WantedWorked(WantedWorked),
    CreateEntry(Box<CreateEntry>),
    UpdateEntry(Box<UpdateEntry>),
    DeleteEntry(DeleteEntry),
    ResetFrequencies(ResetFrequencies),
    ReplaceContestFile(ReplaceContestFile),
    UseShippedContests(UseShippedContests),
    SelectContest(SelectContest),
    UpdateMostWanted(UpdateMostWanted),
    UpdateCountryFile(UpdateCountryFile),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListAudioEndpoints;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CreateSettings;

#[derive(Debug, Clone, PartialEq)]
pub struct SaveShack {
    pub expected_revision: Option<i64>,
    pub changes: Vec<SettingChange>,
}

/// WsjtRustSettings::SettingChange: one value a SaveShack names, by its kind with its new value.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingChange {
    /// A name no kind of SettingChange carries: displaySettings as a whole, shackId, webBind,
    /// webOrigin, a derived or bound value, a collection with its own requests,
    /// mostWantedAttribution, a path of displaySettings no DisplaySettingChange carries, or an
    /// unknown name, as the request writes it; its value is not read ('CL-005-02').
    OtherName(String),
    /// CallsignChange.
    Callsign(String),
    /// GridLocatorChange.
    GridLocator(String),
    /// OperatorCallsignChange.
    OperatorCallsign(Option<String>),
    /// QSOCommentChange.
    QsoComment(Option<String>),
    /// RetainQSOCommentChange.
    RetainQsoComment(bool),
    /// RetainTxPowerChange.
    RetainTxPower(bool),
    /// RetainPropagationModeChange.
    RetainPropagationMode(bool),
    /// DisplaySettingChange.
    DisplaySetting(DisplaySettingChange),
    /// RadioChange.
    Radio(Option<RadioChoice>),
    /// SliceCountChange.
    SliceCount(i64),
    /// GUIClientChange.
    GuiClient(Option<String>),
    /// StationUIPlacesChange.
    StationUIPlaces(Vec<StationUIPlace>),
    /// StationUIShownChange.
    StationUIShown(Option<String>),
    /// SettingsDirectoryChange.
    SettingsDirectory(Option<String>),
    /// PSKSpotsReadChange.
    PskSpotsRead(bool),
    /// PSKSpotsUsedChange.
    PskSpotsUsed(bool),
    /// PSKSpotsBrokerChange.
    PskSpotsBroker(Option<String>),
    /// ReceptionReportsSentChange.
    ReceptionReportsSent(bool),
    /// ShackContinentChange.
    ShackContinent(Option<Continent>),
    /// CQWordsChange.
    CqWords(Vec<String>),
    /// CabrilloHeaderChange.
    CabrilloHeader(Box<CabrilloHeader>),
    /// CallFirstChange.
    CallFirst(bool),
    /// HoldTxChange.
    HoldTx(bool),
    /// RepetitionLimitChange.
    RepetitionLimit(i64),
    /// FoxVerificationURLChange.
    FoxVerificationUrl(String),
    /// EnableAPChange.
    EnableAp(bool),
    /// DecodeDepthChange.
    DecodeDepth(DecodeDepth),
    /// SuperFoxToleranceChange.
    SuperFoxTolerance(i64),
    /// SplitChange.
    Split(SplitOperation),
    /// RememberTuneLevelChange.
    RememberTuneLevel(bool),
    /// KeptAudioDrivesChange.
    KeptAudioDrives(Vec<BandLevel>),
    /// KeptTuneLevelsChange.
    KeptTuneLevels(Vec<BandLevel>),
    /// KeptTxPowersChange.
    KeptTxPowers(Vec<BandPower>),
    /// KeptCommonAudioDriveChange.
    KeptCommonAudioDrive(i64),
    /// InputAudioEndpointChange.
    InputAudioEndpoint(Option<String>),
    /// OutputAudioEndpointChange.
    OutputAudioEndpoint(Option<String>),
    /// CatPlaceChange; only the radio controller's ('CL-005-07').
    CatPlace(Option<CatPlace>),
    /// FlexRadioAddressChange.
    FlexRadioAddress(Option<String>),
    /// FlexDiscoveryAddressChange.
    FlexDiscoveryAddress(Option<String>),
    /// FlexRegisterPortChange.
    FlexRegisterPort(Option<i64>),
    /// UDPTargetsChange.
    UdpTargets(Vec<UDPTarget>),
    /// TQSLPathChange.
    TqslPath(Option<String>),
    /// LoTWStationLocationsChange.
    LotwStationLocations(Vec<LoTWStationLocation>),
}

/// WsjtRustSettings::DisplaySettingChange: one value of displaySettings, by its kind with its new
/// value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DisplaySettingChange {
    /// ThemeChange.
    Theme(Theme),
    /// WaterfallRowsChange.
    WaterfallRows(WaterfallRows),
    /// ZeroDbChange.
    ZeroDb(i64),
    /// GainDbChange.
    GainDb(i64),
    /// SpeedChange.
    Speed(f64),
    /// FlattenChange.
    Flatten(bool),
    /// SpectrumLineChange.
    SpectrumLine(bool),
    /// SignalHeightPxChange.
    SignalHeightPx(Option<i64>),
    /// DistanceInMilesChange.
    DistanceInMiles(bool),
    /// AlertSoundChange.
    AlertSound(bool),
    /// AlertNotificationChange.
    AlertNotification(bool),
    /// TxMessagesToRxFrequencyChange.
    TxMessagesToRxFrequency(bool),
    /// ShowFoxCodesChange.
    ShowFoxCodes(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsCollection {
    OperatingStrategies,
    WantedList,
    WorkingFrequencies,
    StationRecords,
    ContestKeys,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CreateEntry {
    pub collection: SettingsCollection,
    pub expected_revision: Option<i64>,
    pub operating_strategy: Option<OperatingStrategy>,
    pub wanted: Option<WantedEntry>,
    pub frequency: Option<WorkingFrequency>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UpdateEntry {
    pub collection: SettingsCollection,
    pub expected_revision: Option<i64>,
    pub key: String,
    pub operating_strategy: Option<OperatingStrategy>,
    pub frequency: Option<WorkingFrequency>,
    pub station_record: Option<StationRecord>,
    pub contest_keys: Option<ContestKeys>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeleteEntry {
    pub collection: SettingsCollection,
    pub expected_revision: Option<i64>,
    pub key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResetFrequencies {
    pub expected_revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReplaceContestFile {
    pub contests: Vec<Contest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UseShippedContests;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SelectContest {
    /// contestId; absent: the selection ends.
    pub contest_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionEnd {
    ContestLeftOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UpdateMostWanted;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UpdateCountryFile;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WantedWorked {
    pub pattern: String,
}

/// The one answer of a request: SettingsTaken, SettingsRefused or SettingsFailed.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsAnswer {
    /// SettingsTaken.
    Taken(SettingsTaken),
    /// SettingsRefused.
    Refused(SettingsRefused),
    /// SettingsFailed.
    Failed(SettingsFailed),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsTaken {
    pub request: SettingsRequest,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRefused {
    pub request: SettingsRequest,
    pub reason: SettingsRefusal,
    pub field: Option<String>,
    pub what_runs: Option<WhatRuns>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsRefusal {
    InvalidSettings,
    RevisionConflict,
    EntryExists,
    EntryUnknown,
    CollectionFull,
    ContestInForce,
    InUse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WhatRuns {
    Auto,
    Qso,
    Transmission,
    Tune,
    Selection,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsFailed {
    pub request: SettingsRequest,
    pub reason: SettingsFailure,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsFailure {
    StorageUnavailable,
    DownloadFailed,
    InvalidCountryFile,
    SettingsNotCreated,
    SettingsFound,
    DirectoryNotFound,
}
