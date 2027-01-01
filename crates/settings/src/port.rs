//! WsjtRustSettings::SettingsPort: its values, its requests and their answers, and the
//! connections a request comes over.

use crate::audio::{AudioEndpointEntry, AudioEndpointFailure};
use crate::contest::{Contest, ContestKeys};
use crate::country::{CountryFile, CountryFileStatus};
use crate::most_wanted::MostWantedList;
use crate::neighbours::{BandLevel, BandPower, SplitOperation};
use crate::strategy::OperatingStrategy;
use crate::values::{
    AnswerCallers, CabrilloHeader, CatPlace, Continent, DecodeDepth, DisplaySettings,
    LoTWStationLocation, RadioChoice, RunDirectory, SavedPart, SettingsQuestion, StationLetter,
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
<<<<<<< HEAD
=======
    pub hold_tx: bool,
    pub answer_callers: AnswerCallers,
>>>>>>> 054f4c937df71ec89a59fee492a90585ea5e50ad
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
    pub shack_id: String,
    pub psk_spots_broker: Option<String>,
    pub reception_reports_sent: bool,
    pub revision: i64,
    pub strategies_revision: i64,
    pub wanted_list_revision: i64,
    pub unusable_saved: Vec<SavedPart>,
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
    Callsign(String),
    GridLocator(String),
    OperatorCallsign(Option<String>),
    QsoComment(Option<String>),
    RetainQsoComment(bool),
    RetainTxPower(bool),
    RetainPropagationMode(bool),
    DisplaySetting(DisplaySettingChange),
    Radio(Option<RadioChoice>),
    SliceCount(i64),
    GuiClient(Option<String>),
    StationUIPlaces(Vec<StationUIPlace>),
    StationUIShown(Option<String>),
    SettingsDirectory(Option<String>),
    PskSpotsRead(bool),
    PskSpotsBroker(Option<String>),
    ReceptionReportsSent(bool),
    ShackContinent(Option<Continent>),
    CqWords(Vec<String>),
    CabrilloHeader(Box<CabrilloHeader>),
<<<<<<< HEAD
=======
    HoldTx(bool),
    AnswerCallers(AnswerCallers),
>>>>>>> 054f4c937df71ec89a59fee492a90585ea5e50ad
    FoxVerificationUrl(String),
    EnableAp(bool),
    DecodeDepth(DecodeDepth),
    SuperFoxTolerance(i64),
    Split(SplitOperation),
    RememberTuneLevel(bool),
    KeptAudioDrives(Vec<BandLevel>),
    KeptTuneLevels(Vec<BandLevel>),
    KeptTxPowers(Vec<BandPower>),
    KeptCommonAudioDrive(i64),
    InputAudioEndpoint(Option<String>),
    OutputAudioEndpoint(Option<String>),
    /// Only the radio controller may save the CAT location ('CL-005-07').
    CatPlace(Option<CatPlace>),
    FlexRadioAddress(Option<String>),
    FlexDiscoveryAddress(Option<String>),
    FlexRegisterPort(Option<i64>),
    UdpTargets(Vec<UDPTarget>),
    TqslPath(Option<String>),
    LotwStationLocations(Vec<LoTWStationLocation>),
}

/// One displaySettings path in a SettingChange.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DisplaySettingChange {
    Theme(Theme),
    WaterfallRows(WaterfallRows),
    ZeroDb(i64),
    GainDb(i64),
    Speed(f64),
    Flatten(bool),
    SpectrumLine(bool),
    SignalHeightPx(Option<i64>),
    DistanceInMiles(bool),
    AlertSound(bool),
    AlertNotification(bool),
    TxMessagesToRxFrequency(bool),
    ShowFoxCodes(bool),
    WaterfallCallsigns(bool),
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
