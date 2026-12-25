//! WsjtRustSettings::SettingsPort: its values, its requests and their answers, and the
//! connections a request comes over.

use crate::audio::{AudioEndpointEntry, AudioEndpointFailure};
use crate::contest::{Contest, ContestKeys};
use crate::country::{CountryFile, CountryFileStatus};
use crate::most_wanted::MostWantedList;
use crate::neighbours::{BandLevel, BandPower, SplitOperation};
use crate::strategy::OperatingStrategy;
use crate::values::{
<<<<<<< HEAD
    CabrilloHeader, CatPlace, Continent, DecodeDepth, DisplaySettings, LoTWStationLocation,
    RadioChoice, RenamedStrategy, RunDirectory, SavedPart, StationLetter, StationRecord,
=======
    CabrilloHeader, CatPlace, Continent, DecodeDepth, DisplaySettings, RadioChoice,
    RenamedStrategy, RunDirectory, SavedPart, SettingsQuestion, StationLetter, StationRecord,
>>>>>>> 4964562c29acc4cb2ec1a14553081bed1205b465
    StationUIPlace, Theme, UDPTarget, WantedEntry, WaterfallRows, WorkingFrequency,
};

/// A connection of WsjtRustShack::Shack to settingsPort, with the station at its other end where
/// it connects several. The connection a request comes over is its sender ('CL-005-07'), and
/// its answer goes back over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsConnection {
    /// settingsUI, of the station's controls.
    SettingsUI(StationLetter),
    /// shackSettingsUI.
    ShackSettingsUI,
    /// radioControllerSettings.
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
    /// shackLogSettings.
    ShackLogSettings,
}

/// The out attributes of SettingsPort, as the settings hold them.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsValues {
    /// callsign.
    pub callsign: String,
    /// gridLocator.
    pub grid_locator: String,
    /// operatingStrategies.
    pub operating_strategies: Vec<OperatingStrategy>,
    /// contests.
    pub contests: Vec<Contest>,
    /// selectedContest, as contests holds it now.
    pub selected_contest: Option<Contest>,
    /// contestSelectedAt.
    pub contest_selected_at: Option<String>,
    /// selectionEnd.
    pub selection_end: Option<SelectionEnd>,
    /// workingFrequencies.
    pub working_frequencies: Vec<WorkingFrequency>,
    /// callFirst.
    pub call_first: bool,
    /// holdTx.
    pub hold_tx: bool,
    /// repetitionLimit.
    pub repetition_limit: i64,
    /// foxVerificationURL.
    pub fox_verification_url: String,
    /// enableAP.
    pub enable_ap: bool,
    /// decodeDepth.
    pub decode_depth: DecodeDepth,
    /// superFoxTolerance.
    pub super_fox_tolerance: i64,
    /// split.
    pub split: SplitOperation,
    /// rememberTuneLevel.
    pub remember_tune_level: bool,
    /// keptTxLevels.
    pub kept_tx_levels: Vec<BandLevel>,
    /// keptTuneLevels.
    pub kept_tune_levels: Vec<BandLevel>,
    /// keptTxPowers.
    pub kept_tx_powers: Vec<BandPower>,
    /// keptCommonTxLevel.
    pub kept_common_tx_level: i64,
    /// mostWantedListInUse.
    pub most_wanted_list_in_use: Option<MostWantedList>,
    /// countryFileInUse.
    pub country_file_in_use: CountryFile,
    /// wantedList.
    pub wanted_list: Vec<WantedEntry>,
    /// shackContinent.
    pub shack_continent: Option<Continent>,
    /// cqWords.
    pub cq_words: Vec<String>,
    /// cabrilloHeader.
    pub cabrillo_header: CabrilloHeader,
    /// operatorCallsign.
    pub operator_callsign: Option<String>,
    /// qsoComment.
    pub qso_comment: Option<String>,
    /// retainQSOComment.
    pub retain_qso_comment: bool,
    /// retainTxPower.
    pub retain_tx_power: bool,
    /// retainPropagationMode.
    pub retain_propagation_mode: bool,
    /// stationRecords.
    pub station_records: Vec<StationRecord>,
    /// radio.
    pub radio: Option<RadioChoice>,
    /// radioList.
    pub radio_list: Vec<RadioChoice>,
    /// sliceCount.
    pub slice_count: i64,
    /// guiClient.
    pub gui_client: Option<String>,
    /// stationUIPlaces.
    pub station_ui_places: Vec<StationUIPlace>,
    /// stationUIShown.
    pub station_ui_shown: Option<String>,
    /// settingsDirectory.
    pub settings_directory: Option<String>,
    /// runDirectory ('CL-005-01'); no request changes it.
    pub run_directory: RunDirectory,
    /// settingsQuestion.
    pub settings_question: SettingsQuestion,
    /// questionDirectory; absent exactly while settingsQuestion is none.
    pub question_directory: Option<String>,
    /// displaySettings.
    pub display_settings: DisplaySettings,
    /// pskSpotsRead.
    pub psk_spots_read: bool,
    /// pskSpotsUsed.
    pub psk_spots_used: bool,
    /// shackId.
    pub shack_id: String,
    /// pskSpotsBroker.
    pub psk_spots_broker: Option<String>,
    /// receptionReportsSent.
    pub reception_reports_sent: bool,
    /// revision.
    pub revision: i64,
    /// strategiesRevision.
    pub strategies_revision: i64,
    /// wantedListRevision.
    pub wanted_list_revision: i64,
    /// unusableSaved.
    pub unusable_saved: Vec<SavedPart>,
    /// renamedStrategies.
    pub renamed_strategies: Vec<RenamedStrategy>,
    /// mostWantedAttribution.
    pub most_wanted_attribution: String,
    /// countryFileStatus.
    pub country_file_status: CountryFileStatus,
    /// inputAudioEndpoint.
    pub input_audio_endpoint: Option<String>,
    /// outputAudioEndpoint.
    pub output_audio_endpoint: Option<String>,
    /// audioEndpoints.
    pub audio_endpoints: Vec<AudioEndpointEntry>,
    /// audioEndpointFailure.
    pub audio_endpoint_failure: Option<AudioEndpointFailure>,
    /// catPlace ('CL-044-15').
    pub cat_place: Option<CatPlace>,
    /// flexRadioAddress.
    pub flex_radio_address: Option<String>,
    /// flexDiscoveryAddress.
    pub flex_discovery_address: Option<String>,
    /// flexRegisterPort.
    pub flex_register_port: Option<i64>,
    /// udpTargets.
    pub udp_targets: Vec<UDPTarget>,
    /// tqslPath.
    pub tqsl_path: Option<String>,
    /// lotwStationLocations.
    pub lotw_station_locations: Vec<LoTWStationLocation>,
    /// webBind.
    pub web_bind: String,
    /// webOrigin.
    pub web_origin: Option<String>,
}

/// WsjtRustSettings::SettingsRequest.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsRequest {
    /// ListAudioEndpoints.
    ListAudioEndpoints(ListAudioEndpoints),
    /// CreateSettings.
    CreateSettings(CreateSettings),
    /// SaveShack.
    SaveShack(SaveShack),
    /// WantedWorked.
    WantedWorked(WantedWorked),
    /// CreateEntry.
    CreateEntry(Box<CreateEntry>),
    /// UpdateEntry.
    UpdateEntry(Box<UpdateEntry>),
    /// DeleteEntry.
    DeleteEntry(DeleteEntry),
    /// ResetFrequencies.
    ResetFrequencies(ResetFrequencies),
    /// ReplaceContestFile.
    ReplaceContestFile(ReplaceContestFile),
    /// UseShippedContests.
    UseShippedContests(UseShippedContests),
    /// SelectContest.
    SelectContest(SelectContest),
    /// UpdateMostWanted.
    UpdateMostWanted(UpdateMostWanted),
    /// UpdateCountryFile.
    UpdateCountryFile(UpdateCountryFile),
}

/// WsjtRustSettings::ListAudioEndpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListAudioEndpoints;

/// WsjtRustSettings::CreateSettings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CreateSettings;

/// WsjtRustSettings::SaveShack.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveShack {
    /// expectedRevision.
    pub expected_revision: Option<i64>,
    /// changes.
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
    /// KeptTxLevelsChange.
    KeptTxLevels(Vec<BandLevel>),
    /// KeptTuneLevelsChange.
    KeptTuneLevels(Vec<BandLevel>),
    /// KeptTxPowersChange.
    KeptTxPowers(Vec<BandPower>),
    /// KeptCommonTxLevelChange.
    KeptCommonTxLevel(i64),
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

/// WsjtRustSettings::SettingsCollection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsCollection {
    /// operatingStrategies.
    OperatingStrategies,
    /// wantedList.
    WantedList,
    /// workingFrequencies.
    WorkingFrequencies,
    /// stationRecords.
    StationRecords,
    /// contestKeys.
    ContestKeys,
}

/// WsjtRustSettings::CreateEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CreateEntry {
    /// collection.
    pub collection: SettingsCollection,
    /// expectedRevision.
    pub expected_revision: Option<i64>,
    /// operatingStrategy.
    pub operating_strategy: Option<OperatingStrategy>,
    /// wanted.
    pub wanted: Option<WantedEntry>,
    /// frequency.
    pub frequency: Option<WorkingFrequency>,
}

/// WsjtRustSettings::UpdateEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UpdateEntry {
    /// collection.
    pub collection: SettingsCollection,
    /// expectedRevision.
    pub expected_revision: Option<i64>,
    /// key.
    pub key: String,
    /// operatingStrategy.
    pub operating_strategy: Option<OperatingStrategy>,
    /// frequency.
    pub frequency: Option<WorkingFrequency>,
    /// stationRecord.
    pub station_record: Option<StationRecord>,
    /// contestKeys.
    pub contest_keys: Option<ContestKeys>,
}

/// WsjtRustSettings::DeleteEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeleteEntry {
    /// collection.
    pub collection: SettingsCollection,
    /// expectedRevision.
    pub expected_revision: Option<i64>,
    /// key.
    pub key: String,
}

/// WsjtRustSettings::ResetFrequencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResetFrequencies {
    /// expectedRevision.
    pub expected_revision: Option<i64>,
}

/// WsjtRustSettings::ReplaceContestFile.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReplaceContestFile {
    /// contests.
    pub contests: Vec<Contest>,
}

/// WsjtRustSettings::UseShippedContests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UseShippedContests;

/// WsjtRustSettings::SelectContest.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SelectContest {
    /// contestId; absent: the selection ends.
    pub contest_id: Option<String>,
}

/// WsjtRustSettings::SelectionEnd.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionEnd {
    /// contestLeftOut.
    ContestLeftOut,
}

/// WsjtRustSettings::UpdateMostWanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UpdateMostWanted;

/// WsjtRustSettings::UpdateCountryFile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UpdateCountryFile;

/// WsjtRustSettings::WantedWorked.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WantedWorked {
    /// pattern.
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

/// WsjtRustSettings::SettingsTaken.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsTaken {
    /// request.
    pub request: SettingsRequest,
}

/// WsjtRustSettings::SettingsRefused.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRefused {
    /// request.
    pub request: SettingsRequest,
    /// reason.
    pub reason: SettingsRefusal,
    /// field.
    pub field: Option<String>,
    /// whatRuns.
    pub what_runs: Option<WhatRuns>,
}

/// WsjtRustSettings::SettingsRefusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsRefusal {
    /// invalidSettings.
    InvalidSettings,
    /// revisionConflict.
    RevisionConflict,
    /// entryExists.
    EntryExists,
    /// entryUnknown.
    EntryUnknown,
    /// collectionFull.
    CollectionFull,
    /// contestInForce.
    ContestInForce,
    /// inUse.
    InUse,
}

/// WsjtRustSettings::WhatRuns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WhatRuns {
    /// auto.
    Auto,
    /// qso.
    Qso,
    /// transmission.
    Transmission,
    /// tune.
    Tune,
    /// selection.
    Selection,
}

/// WsjtRustSettings::SettingsFailed.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsFailed {
    /// request.
    pub request: SettingsRequest,
    /// reason.
    pub reason: SettingsFailure,
    /// detail.
    pub detail: Option<String>,
}

/// WsjtRustSettings::SettingsFailure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsFailure {
    /// storageUnavailable.
    StorageUnavailable,
    /// downloadFailed.
    DownloadFailed,
    /// invalidCountryFile.
    InvalidCountryFile,
    /// settingsNotCreated.
    SettingsNotCreated,
    /// settingsFound.
    SettingsFound,
    /// directoryNotFound.
    DirectoryNotFound,
}
