//! The definitions of Transmit, QSO, RadioController, Auto and ManualSelector that cross the ports
//! of the UIs, and those of WstxSettings that cross between a station and its controls.

use crate::port::RankedMessageRef;
use wstx_settings::{Activity, OperatingMode, WhatRuns};

/// WstxBandPicture::Message: a message of the station as it goes on the air.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// content.
    pub content: String,
    /// frequency, in Hz.
    pub frequency_hz: f64,
    /// periodStartMs.
    pub period_start_ms: i64,
    /// snrDb; absent for a message the station sends.
    pub snr_db: Option<i64>,
}

/// WstxSettings::SetOperatingMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetOperatingMode {
    /// operatingMode.
    pub operating_mode: OperatingMode,
}

/// WstxSettings::OperatingModeRefused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OperatingModeRefused {
    /// whatRuns.
    pub what_runs: WhatRuns,
}

/// WstxSettings::SetStrategyOrContest.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetStrategyOrContest {
    /// name.
    pub name: Option<String>,
    /// contestId.
    pub contest_id: Option<String>,
}

/// WstxSettings::SetSpecialActivity.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetSpecialActivity {
    /// specialActivity.
    pub special_activity: Activity,
    /// qsoExchange.
    pub qso_exchange: Option<String>,
}

/// WstxSettings::SetLogFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetLogFields {
    /// txPower.
    pub tx_power: Option<String>,
    /// propagationMode.
    pub propagation_mode: Option<String>,
}

/// WstxSettings::StrategySelectionRefused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StrategySelectionRefused {
    /// whatRuns.
    pub what_runs: WhatRuns,
}

/// WstxSettings::SelectionEnd.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionEnd {
    /// contestLeftOut.
    ContestLeftOut,
}

/// WstxQSO::HaltQSO.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltQSO;

/// WstxQSO::StartCQ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StartCQ;

/// WstxQSO::QSO::FoxCheckResult.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoxCheckResult {
    /// verified.
    Verified,
    /// invalid.
    Invalid,
}

/// WstxQSO::TxChoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TxChoice {
    /// txOffsetHz.
    pub tx_offset_hz: i64,
    /// levelDb.
    pub level_db: Option<i64>,
}

/// WstxManualSelector::StationChosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StationChosen {
    /// rankedMessage.
    pub ranked_message: RankedMessageRef,
    /// cqDirectiveConfirmed.
    pub cq_directive_confirmed: bool,
}

/// WstxManualSelector::NotForStation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NotForStation {
    /// stationChosen: the request answered.
    pub station_chosen: StationChosen,
    /// why.
    pub why: String,
}

/// WstxManualSelector::WaitingStart.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WaitingStart {
    /// cq.
    pub cq: bool,
    /// otherCallsign.
    pub other_callsign: Option<String>,
}

/// WstxTransmit::SetTxOffset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetTxOffset {
    /// frequency, in Hz.
    pub frequency_hz: f64,
}

/// WstxTransmit::SetTune.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetTune {
    /// enabled.
    pub enabled: bool,
    /// txOffset, in Hz.
    pub tx_offset_hz: Option<f64>,
}

/// WstxTransmit::FindLevel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FindLevel;

/// WstxTransmit::TransmissionRefusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmissionRefusal {
    /// autoOn.
    AutoOn,
    /// qsoActive.
    QsoActive,
    /// busy.
    Busy,
    /// shackTimeNotSynchronized.
    ShackTimeNotSynchronized,
    /// packRefused.
    PackRefused,
    /// frequencyOutOfRange.
    FrequencyOutOfRange,
    /// notApproved.
    NotApproved,
}

/// WstxTransmit::TransmitterRefusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitterRefusal {
    /// otherStationTransmits.
    OtherStationTransmits,
    /// radioNotReady.
    RadioNotReady,
    /// swrFaultLasts.
    SwrFaultLasts,
    /// notAutomatic.
    NotAutomatic,
    /// bandUnknown.
    BandUnknown,
    /// findingEnded.
    FindingEnded,
}

/// WstxRadioController::HaltCause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HaltCause {
    /// operatorAsked.
    OperatorAsked,
    /// radioDiffers.
    RadioDiffers,
    /// radioError.
    RadioError,
    /// swrFault.
    SwrFault,
}

/// WstxRadioController::SetTxLevel.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetTxLevel {
    /// band.
    pub band: String,
    /// driveDb.
    pub drive_db: i64,
}

/// WstxRadioController::SetTxPower.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetTxPower {
    /// band.
    pub band: String,
    /// powerPct.
    pub power_pct: i64,
}

/// WstxRadioController::LevelMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelMode {
    /// manual.
    Manual,
    /// automatic.
    Automatic,
}

/// WstxRadioController::ALCKnown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ALCKnown {
    /// unknown.
    Unknown,
    /// available.
    Available,
    /// unavailable.
    Unavailable,
}

/// WstxRadioController::LevelResult.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelResult {
    /// levelSet.
    LevelSet,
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

/// WstxRadioController::LevelWarning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelWarning {
    /// alcHigh.
    AlcHigh,
    /// poLow.
    PoLow,
    /// swrHigh.
    SwrHigh,
    /// swrFault.
    SwrFault,
}

/// WstxRadioController::MeterReadings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeterReadings {
    /// alc.
    pub alc: Option<i64>,
    /// poPct.
    pub po_pct: Option<i64>,
    /// swrTimesTen.
    pub swr_times_ten: Option<i64>,
}

/// WstxRadioController::RadioNotReady.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RadioNotReady {
    /// linkMissing.
    LinkMissing,
    /// cannotKey.
    CannotKey,
    /// keyNotConfirmed.
    KeyNotConfirmed,
    /// valueNotSetBack.
    ValueNotSetBack,
    /// linkError.
    LinkError,
    /// linkUnclosed.
    LinkUnclosed,
}

/// WstxRadioController::RadioAbility.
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

/// WstxRadioController::SliceLostQuestion.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SliceLostQuestion {
    /// letter.
    pub letter: String,
}

/// WstxRadioController::SliceLostAnswer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SliceLostAnswer {
    /// letter.
    pub letter: String,
    /// openNew.
    pub open_new: bool,
}

/// WstxRadioController::ChooseBand.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChooseBand {
    /// band.
    pub band: String,
}

/// WstxRadioController::BandOffer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BandOffer {
    /// band.
    pub band: String,
    /// outsideRadio.
    pub outside_radio: bool,
}

/// WstxRadioController::BandRefusal.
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

/// WstxRadioController::AudioCondition.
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

/// WstxRadioController::AudioWarning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioWarning {
    /// driftHigh.
    DriftHigh,
}

/// WstxAuto::WaitReason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaitReason {
    /// noReceive.
    NoReceive,
    /// callsignOrGridUnusable.
    CallsignOrGridUnusable,
    /// activitySet.
    ActivitySet,
    /// offBand.
    OffBand,
    /// noQSOExchange.
    NoQsoExchange,
}

/// WstxAuto::Leaving.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Leaving {
    /// otherCallsign.
    pub other_callsign: String,
    /// leaveReason.
    pub leave_reason: LeaveReason,
}

/// WstxAuto::LeaveReason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeaveReason {
    /// repetitions.
    Repetitions,
    /// gone.
    Gone,
    /// txChangesUsed.
    TxChangesUsed,
}

/// WstxAuto::RetryPause.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RetryPause {
    /// otherCallsign.
    pub other_callsign: String,
    /// band.
    pub band: Option<String>,
    /// operatingMode.
    pub operating_mode: OperatingMode,
    /// endMs.
    pub end_ms: i64,
}

/// WstxAuto::LeaveCount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LeaveCount {
    /// remaining.
    pub remaining: i64,
    /// staying.
    pub staying: bool,
}
