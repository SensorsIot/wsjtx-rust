//! The values of RadioController and its twins, and those it is given.

use wsjt_rust_settings::{
    Activity, BandLevel, BandPower, CatPlace, OperatingMode, RadioChoice, SplitOperation,
    StationLetter, StationRecord, WorkingFrequency,
};

/// The attributes of SettingsPort the radio controller reads, all of one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct RadioControllerSettings {
    pub radio: Option<RadioChoice>,
    /// catPlace: where the radio through CAT last answered ('CL-044-15').
    pub cat_place: Option<CatPlace>,
    pub slice_count: i64,
    pub split: SplitOperation,
    pub working_frequencies: Vec<WorkingFrequency>,
    pub station_records: Vec<StationRecord>,
    pub input_audio_endpoint: Option<String>,
    pub output_audio_endpoint: Option<String>,
    pub remember_tune_level: bool,
    pub kept_audio_drives: Vec<BandLevel>,
    pub kept_tune_levels: Vec<BandLevel>,
    pub kept_tx_powers: Vec<BandPower>,
    pub kept_common_audio_drive: i64,
    pub gui_client: Option<String>,
    pub flex_radio_address: Option<String>,
    pub flex_discovery_address: Option<String>,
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

/// The out attributes of SlicePort, but the letter, which names the OwnStation in each call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StationValues {
    pub operating_mode: OperatingMode,
    pub activity_in_force: Activity,
    pub auto_on: bool,
    pub qso_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioCondition {
    AudioRunning,
    AudioOpening,
    AudioMissing,
    AudioRefused,
    NoAudioEndpoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelMode {
    Manual,
    Automatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelResult {
    LevelSet,
    AlcBeforeTarget,
    MaxWithoutAlc,
    NoAlc,
    HighSwr,
    Interrupted,
    MetersNotRead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelWarning {
    AlcHigh,
    PoLow,
    PowerNotReached,
    SwrHigh,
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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BandOffer {
    pub band: String,
    /// dialFrequency.
    pub dial_frequency_hz: i64,
    /// desired: the slice twin keeps its slice at this offer.
    pub desired: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BandRefusal {
    AutoOn,
    QsoActive,
    OnAir,
    /// No DialFrequency is named and the band has no UsualFrequency.
    NoWorkingFrequency,
    /// The DialFrequency named is none to be taken on an amateur band, or not on the band named
    /// beside it ('CL-008-11').
    OutsideBand,
    OutsideRadio,
}

/// Why a SetAttenuator was not carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttenuatorRefusal {
    /// There is no link to the radio, or it was lost before the request was carried out.
    NoLink,
    /// The radio refused it, cannot do it, did not answer or did not confirm it by the readback.
    NotTaken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RadioMode {
    pub sideband: Option<Sideband>,
    pub data: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sideband {
    Lsb,
    Usb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RadioNotReady {
    LinkMissing,
    CannotKey,
    AudioInputMissing,
    AudioOutputMissing,
    KeyNotConfirmed,
    ValueNotSetBack,
    LinkError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RadioAbility {
    KeyOverLink,
    SetPower,
    Split,
    DataRadioMode,
    ReadAlc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrequencyRange {
    pub low_hz: i64,
    pub high_hz: i64,
}

/// The attributes of one SliceTwin, all of one moment; SlicePort and BandChoicePort give theirs
/// from them.
#[derive(Debug, Clone, PartialEq)]
pub struct SliceTwinValues {
    pub letter: StationLetter,
    pub attached: bool,
    /// sliceLive: 'CL-008-04' says when it becomes true and false.
    pub slice_live: bool,
    pub band: Option<String>,
    pub band_refusal: Option<BandRefusal>,
    /// bandOffers, in their order.
    pub band_offers: Vec<BandOffer>,
    /// desiredDialFrequency.
    pub desired_dial_frequency_hz: Option<f64>,
    /// actualDialFrequency.
    pub actual_dial_frequency_hz: Option<f64>,
    /// actualAttenuatorDb: 0 while it is off, none where the radio has not told it ('CL-008-22').
    pub actual_attenuator_db: Option<i64>,
    /// attenuatorRefusal: of the last SetAttenuator, cleared by the next one. None also while that
    /// one waits or is in work.
    pub attenuator_refusal: Option<AttenuatorRefusal>,
    /// actualPreamp: its number at the radio, 0 while it is off, none where the radio has not told
    /// it.
    pub actual_preamp: Option<i64>,
    pub desired_radio_mode: RadioMode,
    pub actual_radio_mode: Option<RadioMode>,
    pub actual_split: Option<bool>,
    pub value_not_set_back: bool,
    /// transmitterKeyed: the transmitter belongs to this slice and the radio may be keyed. It is
    /// false once a link has been closed or the next attempt begins, also where the radio has not
    /// taken the release and may still transmit ('CL-008-09').
    pub transmitter_keyed: bool,
    /// transmitterRequested: the transmitter twin has taken a request of this slice's OwnStation
    /// for the transmitter, and the transmitter is neither released nor the request refused or
    /// given back ('CL-008-11').
    pub transmitter_requested: bool,
    pub audio_condition: AudioCondition,
}

/// The attributes of TransmitterTwin, all of one moment; TransmitterStatusPort gives its own from
/// them, with RadioController::retryAfterMs, and leaves out currentSlice, commonAudioDrive,
/// meterReadFailed, transmitting, actualVox and actualPowerPct.
#[derive(Debug, Clone, PartialEq)]
pub struct TransmitterTwinValues {
    /// currentSlice, by its letter.
    pub current_slice: Option<StationLetter>,
    pub audio_drives: Vec<BandLevel>,
    pub common_audio_drive: i64,
    pub tone_level: Option<i64>,
    pub tune_levels: Vec<BandLevel>,
    pub tx_powers: Vec<BandPower>,
    pub level_mode: LevelMode,
    pub finding: bool,
    pub result: Option<LevelResult>,
    pub meters: Option<MeterReadings>,
    pub meter_read_failed: bool,
    pub warnings: Vec<LevelWarning>,
    pub transmitting: Option<bool>,
    pub actual_vox: Option<bool>,
    /// actualPowerPct: Hamlib's level times 100, rounded to the nearest whole number ('CL-008-17').
    pub actual_power_pct: Option<i64>,
    pub radio_not_ready: Vec<RadioNotReady>,
}
