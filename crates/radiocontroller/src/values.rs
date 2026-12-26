//! The values of RadioController and its twins, and those it is given.

use wsjt_rust_settings::{
    BandLevel, BandPower, CatPlace, OperatingMode, RadioChoice, SplitOperation, StationLetter,
    StationRecord, WorkingFrequency,
};

/// The attributes of SettingsPort the radio controller reads, all of one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct RadioControllerSettings {
    /// radio.
    pub radio: Option<RadioChoice>,
    /// catPlace: where the radio through CAT last answered ('CL-044-15').
    pub cat_place: Option<CatPlace>,
    /// sliceCount.
    pub slice_count: i64,
    /// split.
    pub split: SplitOperation,
    /// workingFrequencies.
    pub working_frequencies: Vec<WorkingFrequency>,
    /// stationRecords.
    pub station_records: Vec<StationRecord>,
    /// inputAudioEndpoint.
    pub input_audio_endpoint: Option<String>,
    /// outputAudioEndpoint.
    pub output_audio_endpoint: Option<String>,
    /// rememberTuneLevel.
    pub remember_tune_level: bool,
    /// keptAudioDrives.
    pub kept_audio_drives: Vec<BandLevel>,
    /// keptTuneLevels.
    pub kept_tune_levels: Vec<BandLevel>,
    /// keptTxPowers.
    pub kept_tx_powers: Vec<BandPower>,
    /// keptCommonAudioDrive.
    pub kept_common_audio_drive: i64,
    /// guiClient.
    pub gui_client: Option<String>,
    /// flexRadioAddress.
    pub flex_radio_address: Option<String>,
    /// flexDiscoveryAddress.
    pub flex_discovery_address: Option<String>,
    /// flexRegisterPort.
    pub flex_register_port: Option<i64>,
}

/// The AudioEndpoints a change of the settings names, also with the id they have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct NamedAudioEndpoints {
    /// inputAudioEndpoint is named, or set to none.
    pub input: bool,
    /// outputAudioEndpoint is named, or set to none.
    pub output: bool,
}

/// The out attributes of SlicePort, but the letter, which names the station in each call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StationValues {
    /// operatingMode.
    pub operating_mode: OperatingMode,
    /// autoOn.
    pub auto_on: bool,
    /// qsoActive.
    pub qso_active: bool,
}

/// WsjtRustRadioController::AudioCondition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioCondition {
    /// audioRunning.
    AudioRunning,
    /// audioOpening.
    AudioOpening,
    /// audioMissing.
    AudioMissing,
    /// audioRefused.
    AudioRefused,
    /// noAudioEndpoint.
    NoAudioEndpoint,
}

/// WsjtRustRadioController::LevelMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelMode {
    /// manual.
    Manual,
    /// automatic.
    Automatic,
}

/// WsjtRustRadioController::ALCKnown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ALCKnown {
    /// unknown.
    Unknown,
    /// available.
    Available,
    /// unavailable.
    Unavailable,
}

/// WsjtRustRadioController::LevelResult.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelResult {
    /// levelSet.
    LevelSet,
    /// alcBeforeTarget.
    AlcBeforeTarget,
    /// maxWithoutALC.
    MaxWithoutAlc,
    /// noALC.
    NoAlc,
    /// highSWR.
    HighSwr,
    /// interrupted.
    Interrupted,
    /// metersNotRead.
    MetersNotRead,
}

/// WsjtRustRadioController::LevelWarning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelWarning {
    /// alcHigh.
    AlcHigh,
    /// poLow.
    PoLow,
    /// powerNotReached.
    PowerNotReached,
    /// swrHigh.
    SwrHigh,
    /// swrFault.
    SwrFault,
}

/// WsjtRustRadioController::MeterReadings, each rounded to the nearest whole number; none where the
/// radio refuses to give the meter ('CL-008-17').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeterReadings {
    /// alc: Hamlib's level times 100.
    pub alc: Option<i64>,
    /// poPct: Hamlib's level times 100.
    pub po_pct: Option<i64>,
    /// swrTimesTen: Hamlib's SWR times 10.
    pub swr_times_ten: Option<i64>,
}

/// WsjtRustRadioController::BandOffer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BandOffer {
    /// band.
    pub band: String,
    /// dialFrequency.
    pub dial_frequency_hz: i64,
    /// outsideRadio.
    pub outside_radio: bool,
    /// desired: the slice twin keeps its slice at this offer.
    pub desired: bool,
}

/// WsjtRustRadioController::BandRefusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BandRefusal {
    /// autoOn.
    AutoOn,
    /// qsoActive.
    QsoActive,
    /// onAir.
    OnAir,
    /// noWorkingFrequency.
    NoWorkingFrequency,
    /// outsideRadio.
    OutsideRadio,
}

/// WsjtRustRadioController::RadioMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RadioMode {
    /// sideband.
    pub sideband: Option<Sideband>,
    /// data.
    pub data: bool,
}

/// WsjtRustRadioController::Sideband.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sideband {
    /// lsb.
    Lsb,
    /// usb.
    Usb,
}

/// WsjtRustRadioController::RadioNotReady.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RadioNotReady {
    /// linkMissing.
    LinkMissing,
    /// cannotKey.
    CannotKey,
    /// audioInputMissing.
    AudioInputMissing,
    /// keyNotConfirmed.
    KeyNotConfirmed,
    /// valueNotSetBack.
    ValueNotSetBack,
    /// linkError.
    LinkError,
}

/// WsjtRustRadioController::RadioAbility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RadioAbility {
    /// keyOverLink.
    KeyOverLink,
    /// setPower.
    SetPower,
    /// split.
    Split,
    /// dataRadioMode.
    DataRadioMode,
    /// readALC.
    ReadAlc,
    /// readPower.
    ReadPower,
    /// readSWR.
    ReadSwr,
}

/// WsjtRustRadioController::FrequencyRange.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrequencyRange {
    /// lowHz.
    pub low_hz: i64,
    /// highHz.
    pub high_hz: i64,
}

/// The attributes of one SliceTwin, all of one moment; SlicePort and BandChoicePort give theirs
/// from them.
#[derive(Debug, Clone, PartialEq)]
pub struct SliceTwinValues {
    /// letter.
    pub letter: StationLetter,
    /// attached.
    pub attached: bool,
    /// sliceLive: false from when a link that does not close counts as missing until a new link is
    /// there; a link that otherwise goes missing leaves it as it was ('CL-008-04').
    pub slice_live: bool,
    /// band.
    pub band: Option<String>,
    /// bandRefusal.
    pub band_refusal: Option<BandRefusal>,
    /// bandOffers, in their order.
    pub band_offers: Vec<BandOffer>,
    /// desiredDialFrequency.
    pub desired_dial_frequency_hz: Option<f64>,
    /// actualDialFrequency.
    pub actual_dial_frequency_hz: Option<f64>,
    /// desiredRadioMode.
    pub desired_radio_mode: RadioMode,
    /// actualRadioMode.
    pub actual_radio_mode: Option<RadioMode>,
    /// actualSplit.
    pub actual_split: Option<bool>,
    /// valueNotSetBack.
    pub value_not_set_back: bool,
    /// transmitterKeyed: the transmitter belongs to this slice and the radio may be keyed. It is
    /// false once a link has been closed or the next attempt begins, also where the radio has not
    /// taken the release and may still transmit ('CL-008-09').
    pub transmitter_keyed: bool,
    /// transmitterRequested: the transmitter twin has taken a request of this slice's station for
    /// the transmitter, and the transmitter is neither released nor the request refused or given
    /// back ('CL-008-11').
    pub transmitter_requested: bool,
    /// audioCondition.
    pub audio_condition: AudioCondition,
}

/// The attributes of TransmitterTwin, all of one moment; TransmitterStatusPort gives its own from
/// them, with RadioController::retryAfterMs, and leaves out currentSlice, commonAudioDrive,
/// alcKnown, meterReadFailed, transmitting, actualVox and actualPowerPct.
#[derive(Debug, Clone, PartialEq)]
pub struct TransmitterTwinValues {
    /// currentSlice, by its letter.
    pub current_slice: Option<StationLetter>,
    /// audioDrives.
    pub audio_drives: Vec<BandLevel>,
    /// commonAudioDrive.
    pub common_audio_drive: i64,
    /// toneLevel.
    pub tone_level: Option<i64>,
    /// tuneLevels.
    pub tune_levels: Vec<BandLevel>,
    /// txPowers.
    pub tx_powers: Vec<BandPower>,
    /// levelMode.
    pub level_mode: LevelMode,
    /// alcKnown.
    pub alc_known: ALCKnown,
    /// finding.
    pub finding: bool,
    /// result.
    pub result: Option<LevelResult>,
    /// meters.
    pub meters: Option<MeterReadings>,
    /// meterReadFailed.
    pub meter_read_failed: bool,
    /// warnings.
    pub warnings: Vec<LevelWarning>,
    /// transmitting.
    pub transmitting: Option<bool>,
    /// actualVox.
    pub actual_vox: Option<bool>,
    /// actualPowerPct: Hamlib's level times 100, rounded to the nearest whole number ('CL-008-17').
    pub actual_power_pct: Option<i64>,
    /// radioNotReady.
    pub radio_not_ready: Vec<RadioNotReady>,
}
