//! What the settings keep from one run of the shack to the next, part by part, as
//! StorageSeam reads and keeps it.

use crate::audio::NamedAudioEndpoint;
use crate::contest::{Contest, KeptContestKeys};
use crate::most_wanted::MostWantedList;
use crate::neighbours::{BandLevel, BandPower, SplitOperation};
use crate::strategy::OperatingStrategy;
use crate::values::{
    CabrilloHeader, CatPlace, Continent, DecodeDepth, DisplaySettings, LoTWStationLocation,
    RadioChoice, StationRecord, StationUIPlace, UDPTarget, WantedEntry, WorkingFrequency,
};

/// The identity of one keeping, by which StorageSeam reports its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeepingId(pub u64);

/// A part the settings keep, by its kind: each SavedPart but settingsDirectory, and
/// audioLastNames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeptPartKind {
    /// SavedPart::shackSettings.
    ShackSettings,
    /// SavedPart::operatingStrategies.
    OperatingStrategies,
    /// SavedPart::wantedList.
    WantedList,
    /// SavedPart::mostWantedList.
    MostWantedList,
    /// SavedPart::contestFile.
    ContestFile,
    /// SavedPart::countryFile.
    CountryFile,
    /// ShackSettings::audioLastNames ('CL-044-07').
    AudioLastNames,
}

/// A part the settings keep, with its content.
#[derive(Debug, Clone, PartialEq)]
pub enum KeptPart {
    /// SavedPart::shackSettings.
    ShackSettings(Box<KeptShackSettings>),
    /// SavedPart::operatingStrategies: the saved operating strategies, each by the name it
    /// is saved under, and strategiesRevision.
    OperatingStrategies {
        /// The saved operating strategies.
        strategies: Vec<OperatingStrategy>,
        /// strategiesRevision.
        strategies_revision: i64,
    },
    /// SavedPart::wantedList, with wantedListRevision.
    WantedList {
        /// wantedList.
        entries: Vec<WantedEntry>,
        /// wantedListRevision.
        wanted_list_revision: i64,
    },
    /// SavedPart::mostWantedList.
    MostWantedList(MostWantedList),
    /// SavedPart::contestFile: the contests of the operator's ContestFile in use, in its
    /// order; the shipped file is never kept ('CL-098-02').
    ContestFile(Vec<Contest>),
    /// SavedPart::countryFile: the text of the CountryFile last fetched and kept.
    CountryFile(String),
    /// ShackSettings::audioLastNames.
    AudioLastNames(Vec<NamedAudioEndpoint>),
}

/// The values of ShackSettings the part shackSettings keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct KeptShackSettings {
    /// callsign.
    pub callsign: String,
    /// gridLocator.
    pub grid_locator: String,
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
    /// displaySettings.
    pub display_settings: DisplaySettings,
    /// radio.
    pub radio: Option<RadioChoice>,
    /// sliceCount.
    pub slice_count: i64,
    /// guiClient.
    pub gui_client: Option<String>,
    /// stationUIPlaces.
    pub station_ui_places: Vec<StationUIPlace>,
    /// stationUIShown.
    pub station_ui_shown: Option<String>,
    /// shackId.
    pub shack_id: String,
    /// pskSpotsRead.
    pub psk_spots_read: bool,
    /// pskSpotsUsed.
    pub psk_spots_used: bool,
    /// pskSpotsBroker.
    pub psk_spots_broker: Option<String>,
    /// receptionReportsSent.
    pub reception_reports_sent: bool,
    /// revision.
    pub revision: i64,
    /// contestKeys.
    pub contest_keys: Vec<KeptContestKeys>,
    /// shackContinent.
    pub shack_continent: Option<Continent>,
    /// cqWords.
    pub cq_words: Vec<String>,
    /// cabrilloHeader.
    pub cabrillo_header: CabrilloHeader,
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
    /// inputAudioEndpoint.
    pub input_audio_endpoint: Option<String>,
    /// outputAudioEndpoint.
    pub output_audio_endpoint: Option<String>,
    /// catPlace.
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
    /// The id of selectedContest.
    pub selected_contest: Option<String>,
    /// contestSelectedAt.
    pub contest_selected_at: Option<String>,
}

/// What the small file in the dataDirectory says of settingsDirectory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedDirectory {
    /// There is no small file.
    NoneNamed,
    /// The small file is there and cannot be used.
    Unusable,
    /// The small file names a directory.
    Named {
        /// The directory.
        directory: String,
        /// The directory exists and can be read.
        readable: bool,
    },
}

/// What a read of a kept part finds.
#[derive(Debug, Clone, PartialEq)]
pub enum KeptRead {
    /// The directory does not hold the part: it was never kept.
    Absent,
    /// The part is there, and cannot be read or is not of its form.
    Unreadable,
    /// The part as it is kept; the settings check it against its rules.
    Read(KeptPart),
}

/// One keeping, done whole and in one step, or not at all.
#[derive(Debug, Clone, PartialEq)]
pub enum KeepStep {
    /// Parts kept in a directory of the settings.
    Parts {
        /// The directory; absent: the dataDirectory.
        directory: Option<String>,
        /// The parts kept aside under another name first, never read again and never
        /// deleted ('CL-005-01'). A read of a part kept aside finds it KeptRead::Absent unless
        /// `parts` holds it anew.
        set_aside: Vec<KeptPartKind>,
        /// The parts taken out of the directory in the same step and not kept aside: a later
        /// read finds them KeptRead::Absent. A part that is not there is no failure. A kind
        /// stands in at most one of `set_aside` and `removed`, and never in both `removed` and
        /// `parts`.
        removed: Vec<KeptPartKind>,
        /// The parts kept in the place of those kept before.
        parts: Vec<KeptPart>,
    },
    /// A change of settingsDirectory, kept whole in one step ('CL-005-02'): the parts of the
    /// change in the current directory, the small file in the dataDirectory, and the
    /// settings written in the new directory; the new directory is created in the step where
    /// it does not exist and something is written there. It fails where the new directory
    /// cannot be read, and where it holds settings although `parts` has some, or none although
    /// `parts` is empty.
    ///
    /// With `set_aside` and `current_parts` empty the current directory is left alone, as a
    /// missing directory is ('CL-005-01'): of the files in it only the small file is touched,
    /// and where `directory` names it by its written text the small file alone is kept,
    /// whatever `parts` has.
    SettingsDirectory {
        /// The directory the small file names; absent: no small file.
        directory: Option<String>,
        /// The parts written in that directory in the same step; empty where it holds
        /// settings.
        parts: Vec<KeptPart>,
        /// The directory the settings are kept in now; absent: the dataDirectory.
        current_directory: Option<String>,
        /// The parts kept aside under another name in the current directory first, never
        /// read again and never deleted ('CL-005-01').
        set_aside: Vec<KeptPartKind>,
        /// The parts kept in the current directory in the place of those kept before.
        current_parts: Vec<KeptPart>,
    },
    /// New settings in a directory that holds none ('CL-005-24'). It ends SettingsFound where the
    /// directory holds settings when the step's turn comes.
    NewSettings {
        /// The directory; absent: the dataDirectory.
        directory: Option<String>,
        /// The part shackSettings, the only one written.
        shack_settings: Box<KeptShackSettings>,
    },
    /// The small file alone, while the settings ask ('CL-005-24'): no settings are written and the
    /// directory named is not created. It ends DirectoryNotFound where the directory named does
    /// not exist or cannot be read.
    DirectoryName {
        /// The directory the small file names; absent: the dataDirectory, and no small file.
        directory: Option<String>,
    },
}

/// How a keeping ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeepOutcome {
    /// Kept whole and durably.
    Kept,
    /// Nothing of it kept.
    Failed,
    /// Nothing of a KeepStep::NewSettings kept: the directory holds settings.
    SettingsFound,
    /// Nothing of a KeepStep::DirectoryName kept: the directory is not there or cannot be read.
    DirectoryNotFound,
}
