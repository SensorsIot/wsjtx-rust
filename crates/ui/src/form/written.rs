//! How each value, item and answer is written as JSON.

use super::Features;
use crate::neighbours::{OperatingModeRefused, StrategySelectionRefused};
use crate::port::{MostWantedListDate, OffReason, TransmitCondition};
use wsjt_rust_auto::{LeaveCount, LeaveReason, Leaving, RetryPause, WaitReason};
use wsjt_rust_bandpicture::{FeedCondition, HearingCondition, OtherStationHearing};
use wsjt_rust_manualselector::{HeldStartRefused, NotForStation, WaitingStart};
use wsjt_rust_qso::{
    FoxCheckResult, FoxVerificationResult, Message, NoFreeSlot, RepetitionCount, StartRefusal,
    StartRefused, TxChoice,
};
use wsjt_rust_radiocontroller::{
    AudioCondition, BandOffer, BandRefusal, HaltCause, LevelMode, LevelResult, LevelWarning,
    MeterReadings, RadioAbility, RadioNotReady,
};
use wsjt_rust_ranking::{
    band_picture as ranked, ContestRankingResult, ContestTally, DXpeditionAddressee,
    DisplayedDXCCEntity, GridDistance, Highlight, NotWorkedBeforeFlag, OperatorAlertEntry,
    RankedList, RankedMessage, RankingRefusalReason, RankingRefused, RankingResultKind,
    WorkedBeforeResult,
};
use wsjt_rust_receive::{
    DetailedSpectrumRow, FreeSlot, FreeSlotGridOffset, FreeSlotStatus, LevelMark, ReceiveNotReady,
    SpectrumRow,
};
use wsjt_rust_settings::{
    Activity, AudioDirection, AudioEndpointEntry, AudioEndpointFailure, BandLevel, BandPower,
    CabrilloHeader, CatPlace, Contest, Continent, CountryFileSource, CountryFileStatus,
<<<<<<< HEAD
    DecodeDepth, DisplaySettings, Json, LoTWStationLocation, OperatingMode, OperatingStrategy,
    RadioChoice, RenamedStrategy, RunDirectory, SavedPart, SelectionEnd, SettingsFailed,
    SettingsFailure, SettingsRefusal, SettingsRefused, SettingsTaken, SplitOperation,
=======
    DecodeDepth, DisplaySettings, Json, OperatingMode, OperatingStrategy, RadioChoice,
    RenamedStrategy, RunDirectory, SavedPart, SelectionEnd, SettingsFailed, SettingsFailure,
    SettingsQuestion, SettingsRefusal, SettingsRefused, SettingsTaken, SplitOperation,
>>>>>>> 4964562c29acc4cb2ec1a14553081bed1205b465
    StationLetter, StationUIPlace, ToJson, UDPTarget, WantedEntry, WhatRuns, WorkingFrequency,
};
use wsjt_rust_shacklog::{
    ADIFFile, ADIFault, ADIFaultKind, CabrilloFile, CabrilloRefused, CallsignLogCount,
    ImportRefusalReason, ImportRefused, ImportResult, LoTWUploadCause, LoTWUploadFailure,
    LogAgainAnswer, LogFileRead, LogQSO, LogWithoutStationLocation, QSOKept, UDPCondition,
    UDPTargetCondition,
};
use wsjt_rust_shacktime::{CurrentTimeMs, ShackTimeCondition};
use wsjt_rust_transmit::{TransmissionRefusal, TransmitterRefusal};

/// What crosses a link, as JSON. wsjt_rust_settings::ToJson is the same for the values the settings keep;
/// the types of the other crates cannot have it here.
pub(super) trait OnLink {
    /// The value as the member of an object; none for an absent one.
    fn member(&self) -> Option<Json> {
        Some(self.json())
    }

    /// The value as JSON.
    fn json(&self) -> Json;
}

/// The members of an item; none for a value that is no object.
pub(super) fn members_of(json: Json) -> Features {
    match json {
        Json::Object(members) => members,
        _ => Features::new(),
    }
}

/// A name in snake case ('CL-003-08'), also of a path, whose steps stay.
pub(super) fn snake_case(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 8);
    for (at, letter) in letters.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|at| letters.get(at));
        let ends_a_run = letters.get(at + 1).is_some_and(char::is_ascii_lowercase);
        let begins = before.is_some_and(|before| {
            before.is_ascii_lowercase()
                || before.is_ascii_digit()
                || (before.is_ascii_uppercase() && ends_a_run)
        });
        if letter.is_ascii_uppercase() && begins {
            out.push('_');
        }
        out.push(letter.to_ascii_lowercase());
    }
    out
}

/// A frequency or an offset: its number of Hz, which SettingsFiles writes without a fraction.
fn hz(value: f64) -> Json {
    if value.is_finite() {
        // The sum takes the sign off a rounded -0.
        Json::Number(format!("{:.0}", value.round() + 0.0))
    } else {
        Json::Null
    }
}

/// A number with a fraction.
struct Real(f64);

impl OnLink for Real {
    fn json(&self) -> Json {
        if self.0.is_finite() {
            Json::Number(self.0.to_string())
        } else {
            Json::Null
        }
    }
}

/// A number with a fraction in the program that crosses as it is, is a frequency or an offset; any
/// other is a Real.
impl OnLink for f64 {
    fn json(&self) -> Json {
        hz(*self)
    }
}

impl<T: OnLink + ?Sized> OnLink for &T {
    fn member(&self) -> Option<Json> {
        (**self).member()
    }
    fn json(&self) -> Json {
        (**self).json()
    }
}

impl<T: OnLink> OnLink for Box<T> {
    fn member(&self) -> Option<Json> {
        (**self).member()
    }
    fn json(&self) -> Json {
        (**self).json()
    }
}

impl<T: OnLink> OnLink for Option<T> {
    fn member(&self) -> Option<Json> {
        self.as_ref().map(OnLink::json)
    }
    fn json(&self) -> Json {
        self.member().unwrap_or(Json::Null)
    }
}

impl<T: OnLink> OnLink for Vec<T> {
    fn json(&self) -> Json {
        self.as_slice().json()
    }
}

impl<T: OnLink> OnLink for [T] {
    fn json(&self) -> Json {
        Json::Array(self.iter().map(OnLink::json).collect())
    }
}

macro_rules! number {
    ($($type:ty),+) => {
        $(impl OnLink for $type {
            fn json(&self) -> Json {
                Json::Number(self.to_string())
            }
        })+
    };
}
number!(i64, i32, u8, u32, u64, usize);

/// The values the settings keep, in their own form.
macro_rules! kept {
    ($($type:ty),+ $(,)?) => {
        $(impl OnLink for $type {
            fn json(&self) -> Json {
                self.to_json()
            }
        })+
    };
}
kept!(
    String,
    bool,
    Activity,
    AudioDirection,
    BandLevel,
    BandPower,
    CabrilloHeader,
    CatPlace,
    Contest,
    Continent,
    DecodeDepth,
    DisplaySettings,
    LoTWStationLocation,
    OperatingMode,
    OperatingStrategy,
    RadioChoice,
    SplitOperation,
    StationUIPlace,
    UDPTarget,
    WantedEntry,
    WorkingFrequency,
);

/// The object of the features named; each is a field's name, or a name with its value.
macro_rules! object {
    ($($name:ident: $value:expr),* $(,)?) => {{
        let members: Vec<(&str, Option<Json>)> = vec![
            $((stringify!($name), OnLink::member(&$value))),*
        ];
        Json::Object(
            members
                .into_iter()
                .filter_map(|(name, value)| Some((name.to_owned(), value?)))
                .collect(),
        )
    }};
}

/// An item or a value whose features are its fields of the same names.
macro_rules! item {
    ($type:ty { $($field:ident),* $(,)? }) => {
        impl OnLink for $type {
            fn json(&self) -> Json {
                object!($($field: self.$field),*)
            }
        }
    };
}

/// An enumeration: its literal's name in snake case.
macro_rules! choice {
    ($type:ty { $($literal:ident),+ $(,)? }) => {
        impl OnLink for $type {
            fn json(&self) -> Json {
                Json::String(snake_case(match self {
                    $(Self::$literal => stringify!($literal),)+
                }))
            }
        }
    };
}

// The shack's values.
impl OnLink for StationLetter {
    fn json(&self) -> Json {
        Json::String(format!("{self:?}"))
    }
}
impl OnLink for CurrentTimeMs {
    fn json(&self) -> Json {
        self.0.json()
    }
}
choice!(LevelMode { Manual, Automatic });
choice!(LevelResult {
    LevelSet,
    AlcBeforeTarget,
    MaxWithoutAlc,
    NoAlc,
    HighSwr,
    Interrupted,
    MetersNotRead,
});
choice!(LevelWarning {
    AlcHigh,
    PoLow,
    PowerNotReached,
    SwrHigh,
    SwrFault,
});
choice!(RadioNotReady {
    LinkMissing,
    CannotKey,
    AudioInputMissing,
    KeyNotConfirmed,
    ValueNotSetBack,
    LinkError,
});
item!(MeterReadings {
    alc,
    po_pct,
    swr_times_ten
});
choice!(ShackTimeCondition {
    Synchronized,
    Unsynchronized
});
impl OnLink for LoTWUploadFailure {
    fn json(&self) -> Json {
        let (cause, exit_code) = match self.cause {
            LoTWUploadCause::FileNotWritten => ("file_not_written", None),
            LoTWUploadCause::TqslNotFound => ("tqsl_not_found", None),
            LoTWUploadCause::TqslSkippedQSOs => ("tqsl_skipped_qs_os", None),
            LoTWUploadCause::TqslFailed { exit_code } => ("tqsl_failed", Some(exit_code)),
            LoTWUploadCause::TimeLimit => ("time_limit", None),
        };
        object!(
            callsign: self.callsign,
            cause: cause.to_owned(),
            exit_code: exit_code,
            not_sent: self.not_sent,
        )
    }
}
item!(LogWithoutStationLocation { callsign, not_sent });
choice!(LogFileRead {
    RecordsRead,
    NoLogFile,
    ReadError
});
item!(LogQSO {
    contact_id,
    station_letter,
    call,
    qso_date,
    time_on
});
choice!(SelectionEnd { ContestLeftOut });
item!(MostWantedListDate { date });
item!(RunDirectory { path, missing });
choice!(SettingsQuestion {
    None,
    Open,
    OtherDirectoryNamed
});
choice!(SavedPart {
    ShackSettings,
    OperatingStrategies,
    WantedList,
    MostWantedList,
    ContestFile,
    CountryFile,
    SettingsDirectory,
});
item!(RenamedStrategy {
    saved_name,
    read_name
});
choice!(CountryFileSource { Bundled, Fetched });
item!(CountryFileStatus {
    source,
    version,
    dxcc_entity_count,
    dxcc_entity_names
});
item!(AudioEndpointEntry {
    id,
    name,
    label,
    direction,
    present,
    radio_model
});
choice!(AudioEndpointFailure {
    AudioEndpointLimit,
    AudioUnavailable
});

// A station's values.
choice!(OffReason {
    OffByEmergencyHalt,
    OffByOperator
});
choice!(HaltCause {
    OperatorAsked,
    RadioDiffers,
    RadioError,
    SwrFault
});
choice!(TransmitCondition {
    On,
    OnAuto,
    Off,
    Halted,
    SliceNotLive
});
choice!(FoxCheckResult { Verified, Invalid });
item!(FoxVerificationResult {
    result,
    fox_callsign,
    period_start_ms,
    offset_hz
});
item!(RepetitionCount {
    transmissions,
    limit
});
item!(WaitingStart { other_callsign });
item!(HeldStartRefused {
    other_callsign,
    reason
});
choice!(StartRefusal {
    SliceNotLive,
    CallsignOrGridUnusable,
    HoundCallsNoCq,
    StationNotCallable,
    NoQsoExchange,
    ContestSerialTooHigh,
    CallsignsNotSendable,
});
item!(OperatorAlertEntry {
    id,
    period_start_ms,
    callsign,
    message_text,
    selection_name,
    band,
    operating_mode,
    calls_own_station,
    snr_db,
    dxcc_entity_name,
    sound,
});
item!(OtherStationHearing {
    callsign,
    condition,
    spot_seconds,
    snr_db
});
choice!(HearingCondition {
    Heard,
    No,
    NotReporting,
    Unknown
});
choice!(FeedCondition {
    Off,
    Connecting,
    Connected,
    Error
});
item!(FreeSlotStatus {
    slots,
    grid_offsets
});
item!(FreeSlot { lo_hz, hi_hz });
item!(FreeSlotGridOffset {
    tx_offset_hz,
    level_db,
    decoded
});
choice!(LevelMark { Low, High });
choice!(ReceiveNotReady { NoSliceAudio });
choice!(TransmissionRefusal {
    AutoOn,
    QsoActive,
    Busy,
    ShackTimeNotSynchronized,
    PackRefused,
    FrequencyOutOfRange,
    NotApproved,
});
choice!(TransmitterRefusal {
    OtherStationTransmits,
    RadioNotReady,
    SwrFaultLasts,
    NotAutomatic,
    BandUnknown,
    FindingEnded,
});
choice!(WaitReason {
    NoReceive,
    CallsignOrGridUnusable,
    ActivitySet,
    OffBand,
    NoQsoExchange,
});
item!(Leaving {
    other_callsign,
    leave_reason
});
choice!(LeaveReason {
    Repetitions,
    Gone,
    TxChangesUsed,
    CallingStation
});
item!(RetryPause {
    other_callsign,
    band,
    operating_mode,
    end_ms
});
item!(LeaveCount { remaining, staying });
item!(TxChoice {
    tx_offset_hz,
    level_db
});
item!(UDPTargetCondition {
    address,
    port,
    condition
});
choice!(UDPCondition {
    SocketUnavailable,
    SendFailed
});
choice!(BandRefusal {
    AutoOn,
    QsoActive,
    OnAir,
    NoWorkingFrequency,
    OutsideRadio,
});
impl OnLink for BandOffer {
    fn json(&self) -> Json {
        object!(
            band: self.band,
            dial_frequency: self.dial_frequency_hz,
            outside_radio: self.outside_radio,
            desired: self.desired,
        )
    }
}
choice!(RadioAbility {
    KeyOverLink,
    SetPower,
    Split,
    DataRadioMode,
    ReadAlc,
    ReadPower,
    ReadSwr,
});
choice!(AudioCondition {
    AudioRunning,
    AudioOpening,
    AudioMissing,
    AudioRefused,
    NoAudioEndpoint,
});

// The items of a station.
/// The decoded message and its fields, of which the band picture and ranking each have their own
/// types.
macro_rules! decoded_message {
    ($message:ident, $exchange:ident, $kind:ident) => {
        impl OnLink for $message::DecodedMessage {
            fn json(&self) -> Json {
                object!(
                    content: self.content,
                    frequency: self.frequency_hz,
                    period_start_ms: self.period_start_ms,
                    snr_db: self.snr_db,
                    dt: Real(self.dt_s),
                    a_priori: self.a_priori,
                    low_confidence: self.low_confidence,
                    family: self.family,
                    fields: self.fields,
                    message_number: self.message_number,
                    for_rx_frequency: self.for_rx_frequency,
                )
            }
        }
        choice!($message::MessageFamily {
            FreeText,
            Dxpedition,
            FieldDay,
            Telemetry,
            Wspr,
            Standard,
            Portable,
            RttyRoundup,
            Nonstandard,
            EuVhf,
        });
        impl OnLink for $message::PayloadFields {
            fn json(&self) -> Json {
                match self {
                    Self::FreeText(fields) => object!(value: fields.value),
                    Self::Telemetry(fields) => object!(value: fields.value),
                    Self::Standard(fields) => object!(
                        to_callsign: fields.to_callsign,
                        from_callsign: fields.from_callsign,
                        ack: fields.ack,
                        exchange: fields.exchange,
                    ),
                    Self::RttyRoundup(fields) => object!(
                        tu: fields.tu,
                        to_callsign: fields.to_callsign,
                        from_callsign: fields.from_callsign,
                        ack: fields.ack,
                        rst: fields.rst,
                        exchange: fields.exchange,
                    ),
                    Self::Dxpedition(fields) => object!(
                        first_callsign: fields.first_callsign,
                        second_callsign: fields.second_callsign,
                        hashed_callsign: fields.hashed_callsign,
                        report_db: fields.report_db,
                    ),
                    Self::FieldDay(fields) => object!(
                        to_callsign: fields.to_callsign,
                        from_callsign: fields.from_callsign,
                        ack: fields.ack,
                        transmitters: fields.transmitters,
                        class: fields.class,
                        section: fields.section,
                    ),
                    Self::Nonstandard(fields) => object!(
                        full_callsign: fields.full_callsign,
                        hashed_callsign: fields.hashed_callsign,
                        hash_second: fields.hash_second,
                        cq: fields.cq,
                        roger_word: fields.roger_word,
                    ),
                    Self::EuVhf(fields) => object!(
                        to_callsign: fields.to_callsign,
                        from_callsign: fields.from_callsign,
                        ack: fields.ack,
                        rs: fields.rs,
                        contest_serial: fields.contest_serial,
                        locator: fields.locator,
                    ),
                }
            }
        }
        item!($message::CallsignField {
            callsign_kind,
            text,
            hash_bits,
            hash_value
        });
        choice!($message::CallsignFieldKind {
            IsCallsign,
            IsToken,
            IsHash
        });
        item!($exchange {
            exchange_kind,
            text_value,
            numeric_value
        });
        choice!($kind {
            Blank,
            Grid,
            Report,
            RogerOr73,
            StateOrProvince,
            Serial
        });
    };
}
use wsjt_rust_bandpicture as decoded;
use wsjt_rust_bandpicture::{QSOExchange, QSOExchangeKind};
use wsjt_rust_ranking::qso::{
    QSOExchange as RankedExchange, QSOExchangeKind as RankedExchangeKind,
};
decoded_message!(decoded, QSOExchange, QSOExchangeKind);
decoded_message!(ranked, RankedExchange, RankedExchangeKind);

item!(RankedMessage {
    decoded_message,
    dxpedition_addressee,
    rank,
    result_kind,
    grey,
    why,
    contest_result,
    dxcc_entity,
    grid_distance,
    flags,
    callsign_standing,
    highlight,
});
choice!(DXpeditionAddressee {
    FirstCallsign,
    SecondCallsign
});
choice!(RankingResultKind {
    Wanted,
    CallsOwnCallsign,
    Candidate
});
item!(ContestRankingResult {
    duplicate_qso,
    new_multiplier,
    points
});
item!(ContestTally {
    qsos,
    multipliers,
    points,
    score
});
choice!(NotWorkedBeforeFlag {
    NotWorkedBeforeCallsign,
    NotWorkedBeforeCallsignBand,
    NotWorkedBeforeGrid,
    NotWorkedBeforeGridBand,
    NotWorkedBeforeDXCCEntity,
    NotWorkedBeforeDXCCEntityBand,
    NotWorkedBeforeContinent,
    NotWorkedBeforeContinentBand,
    NotWorkedBeforeCQZone,
    NotWorkedBeforeCQZoneBand,
    NotWorkedBeforeItuZone,
    NotWorkedBeforeItuZoneBand,
});
choice!(Highlight {
    MyCall,
    Tx,
    Continent,
    ContinentBand,
    CqZone,
    CqZoneBand,
    Dxcc,
    DxccBand,
    Cq,
});
item!(DisplayedDXCCEntity {
    shown_name,
    continent,
    cq_zone,
    itu_zone,
    km,
    miles
});
item!(GridDistance {
    km,
    azimuth_deg,
    miles
});
choice!(WorkedBeforeResult {
    NotWorked,
    WorkedOtherBandOrOperatingMode,
    WorkedThisBandAndOperatingMode,
});
choice!(wsjt_rust_ranking::settings::Continent {
    Af,
    An,
    As,
    Eu,
    Na,
    Oc,
    Sa
});
choice!(wsjt_rust_ranking::settings::OperatingMode { Ft8, Ft4 });
choice!(wsjt_rust_ranking::settings::OperatorAlertSound {
    OldPhone,
    Bell,
    Chime,
    Beep
});
item!(wsjt_rust_ranking::receive::PeriodDecoded {
    period_start_ms,
    first_number,
    next_number,
    complete,
    transmit_period,
    decoded_late,
});

impl OnLink for RankedList {
    fn json(&self) -> Json {
        ranked_list(self)
    }
}

/// A RankedList, its RankedMessages shortened to what the RankedMessages given by themselves lack.
fn ranked_list(list: &RankedList) -> Json {
    let messages = list.ranked_messages.iter().map(|ranked| {
        let message = &ranked.decoded_message;
        object!(
            message_number: message.message_number,
            dxpedition_addressee: ranked.dxpedition_addressee,
            rank: ranked.rank,
            result_kind: ranked.result_kind,
            grey: ranked.grey,
            why: ranked.why,
            contest_result: ranked.contest_result,
            decoded_message: (!names_other_station(message)).then_some(message),
        )
    });
    let mut features = members_of(object!(period_decoded: list.period_decoded));
    features.push((
        "ranked_messages".to_owned(),
        Json::Array(messages.collect()),
    ));
    features.extend(members_of(
        object!(off_band: list.off_band, tally: list.tally),
    ));
    Json::Object(features)
}

/// Whether a decoded message names another station, so that ranking gives a RankedMessage of it
/// by itself ('CL-055-02').
fn names_other_station(message: &ranked::DecodedMessage) -> bool {
    use ranked::{CallsignFieldKind, PayloadFields};
    let sender = match &message.fields {
        None | Some(PayloadFields::FreeText(_) | PayloadFields::Telemetry(_)) => return false,
        Some(PayloadFields::Standard(fields)) => &fields.from_callsign,
        Some(PayloadFields::RttyRoundup(fields)) => &fields.from_callsign,
        Some(PayloadFields::FieldDay(fields)) => &fields.from_callsign,
        Some(PayloadFields::EuVhf(fields)) => &fields.from_callsign,
        Some(PayloadFields::Dxpedition(fields)) => &fields.hashed_callsign,
        Some(PayloadFields::Nonstandard(fields)) if fields.hash_second && !fields.cq => {
            &fields.hashed_callsign
        }
        Some(PayloadFields::Nonstandard(fields)) => &fields.full_callsign,
    };
    // A hash receive has not resolved has no text, or "<...>".
    let text = sender.text.as_deref().unwrap_or_default();
    let name = text.trim().trim_start_matches('<').trim_end_matches('>');
    sender.callsign_kind != CallsignFieldKind::IsToken && !name.is_empty() && !name.contains("...")
}

impl OnLink for Message {
    fn json(&self) -> Json {
        object!(
            content: self.content,
            frequency: self.frequency_hz,
            period_start_ms: self.period_start_ms,
            snr_db: self.snr_db,
        )
    }
}
item!(QSOKept { qso });
impl OnLink for SpectrumRow {
    fn json(&self) -> Json {
        object!(
            first_sample: self.first_sample,
            levels: self.levels.as_slice(),
            transmit_period: self.transmit_period,
        )
    }
}
impl OnLink for DetailedSpectrumRow {
    fn json(&self) -> Json {
        object!(
            first_sample: self.first_sample,
            levels: self.levels.as_slice(),
            transmit_period: self.transmit_period,
            period_start_ms: self.period_start_ms,
        )
    }
}

// The answers; what an answer names as its request stays out.
item!(SettingsTaken {});
impl OnLink for SettingsRefused {
    fn json(&self) -> Json {
        object!(
            reason: self.reason,
            // The settings name the SysmlModel's features; a name on the link is in snake case.
            field: self.field.as_deref().map(snake_case),
            what_runs: self.what_runs,
        )
    }
}
choice!(SettingsRefusal {
    InvalidSettings,
    RevisionConflict,
    EntryExists,
    EntryUnknown,
    CollectionFull,
    ContestInForce,
    InUse,
});
choice!(WhatRuns {
    Auto,
    Qso,
    Transmission,
    Tune,
    Selection
});
item!(SettingsFailed { reason, detail });
choice!(SettingsFailure {
    StorageUnavailable,
    DownloadFailed,
    InvalidCountryFile,
    SettingsNotCreated,
    SettingsFound,
    DirectoryNotFound
});
item!(CabrilloFile { text });
item!(CabrilloRefused {});
item!(ADIFFile { text });
item!(ImportResult {
    added,
    present,
    confirmed,
    values_corrected,
    values_left_out,
    faults,
    callsign_log_counts
});
item!(CallsignLogCount {
    callsign,
    added,
    present
});
impl OnLink for ImportRefused {
    fn json(&self) -> Json {
        let (reason, fault) = match &self.reason {
            ImportRefusalReason::ShackClosing => ("shack_closing", None),
            ImportRefusalReason::AutoOn => ("auto_on", None),
            ImportRefusalReason::NotADIF => ("not_adif", None),
            ImportRefusalReason::CutOff => ("cut_off", None),
            ImportRefusalReason::QsoUnreadable(fault) => ("qso_unreadable", Some(fault)),
            ImportRefusalReason::NoCallsign => ("no_callsign", None),
            ImportRefusalReason::WriteError => ("write_error", None),
        };
        object!(
            reason: reason.to_owned(),
            fault: fault,
            callsign_log_counts: self.callsign_log_counts,
        )
    }
}
item!(ADIFault {
    code,
    record_index,
    field,
    call,
    qso_date,
    taken_value
});
choice!(ADIFaultKind {
    Malformed,
    LengthMismatch,
    UnsupportedCharacter,
    FieldTooLong,
    MissingRequiredField,
    InvalidValue,
    RepeatedField,
});
item!(RankingRefused { refusal_reason });
choice!(RankingRefusalReason {
    AutoIsOn,
    InvalidEntry,
    IgnoreListFull
});
item!(NotForStation {});
item!(NoFreeSlot {});
item!(StartRefused { reason });
item!(OperatingModeRefused { what_runs });
item!(StrategySelectionRefused { what_runs });
item!(LogAgainAnswer { given });
