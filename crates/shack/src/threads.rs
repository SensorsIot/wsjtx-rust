//! Which thread drives which part, and what goes between them.
//!
//! - The shack's thread: Shack, ShackSettings and the ShackUI. It decides every change of a value
//!   the stations share.
//! - A thread for each station: its OwnStation, Receive, BandPicture, Ranking, Transmit, QSO, Auto
//!   or ManualSelector, and its StationUI. Receive's decoder has a thread of its own already.
//! - The radio thread: RadioController with its twins, and nothing else, so that a key is released
//!   in time whatever the others do.
//! - The log thread: the ShackLog.
//! - The links' threads: OperatorLink and AgentLink.
//!
//! A part is made in the thread that drives it and never leaves it, so its CodeSeams need not be
//! Send. Between threads go the events of this module, which no sender waits for, and values as
//! their owner last published them. A thread takes every event that waits before it runs its
//! parts, an emergency halt first. The ShackTime is the one part read by several threads: they
//! share it behind a lock held for one call.

use std::sync::{Arc, RwLock};

use wstx_bandpicture::{DecodesCleared, StationDecode};
use wstx_receive::AudioBlock;
use wstx_settings::{
    AudioEndpointsReading, CountryFileDownload, KeepOutcome, KeepingId, MostWantedDownload,
    SettingsAnswer, SettingsConnection, SettingsRequest, StationLetter, TimerId,
};
use wstx_shacklog::{
    CompletedQSO, DXCallGiven, ExportCabrillo, ExportLog, LogAgain, LogImport, QSOKept,
    ShackLogValue,
};
use wstx_ui::{
    ActId, AnswerItem, ChooseBand, HaltCause, ShackAct, SliceLostQuestion, StationAct,
    TransmitterRefusal,
};

use crate::neighbours::{AudioStarted, TransmitterNeed, TransmitterUse, Waveform};
use crate::operator_link::Answered;

/// A value its one owner publishes and every other thread reads as it was last published, without
/// waiting for the owner.
#[derive(Debug)]
pub struct Published<T> {
    _value: Arc<RwLock<Arc<T>>>,
}

impl<T> Clone for Published<T> {
    fn clone(&self) -> Self {
        Self {
            _value: Arc::clone(&self._value),
        }
    }
}

impl<T> Published<T> {
    /// The value as it is at first.
    pub fn new(value: T) -> Self {
        todo!()
    }

    /// The value as last published.
    pub fn read(&self) -> Arc<T> {
        todo!()
    }

    /// Publishes the value. The owner then sends its readers the event of the change.
    pub fn publish(&self, value: T) {
        todo!()
    }
}

/// What the shack's thread takes.
pub enum ShackEvent {
    /// An emergency halt is asked for, in the ShackUI or in a StationUI.
    EmergencyHaltRequest,
    /// The radio controller saw a cause of an emergency halt and has halted the transmitter.
    HaltCauseSeen(HaltCause),
    /// An act in the ShackUI.
    Act(ShackAct, Answered),
    /// The upload of a log file.
    LogImport(LogImport, Answered),
    /// A request to the settings from another thread.
    SettingsRequest(SettingsConnection, SettingsRequest),
    /// The shack log answers an act of the ShackUI.
    LogAnswer(ActId, AnswerItem),
    /// A value of the shack log has been published.
    LogChanged(ShackLogValue),
    /// A value of the radio controller has been published.
    RadioChanged,
    /// The radio controller's question.
    SliceLostQuestion(SliceLostQuestion),
    /// A value of the station has been published.
    StationChanged(StationLetter),
    /// The PC's audio answers the settings.
    AudioEndpointsReading(AudioEndpointsReading),
    /// Club Log's answer to the settings.
    MostWantedDownload(MostWantedDownload),
    /// country-files.com's answer to the settings.
    CountryFileDownload(CountryFileDownload),
    /// A keeping of the settings has ended.
    Kept(KeepingId, KeepOutcome),
    /// A timer of the settings has elapsed.
    TimerElapsed(TimerId),
    /// The PC's session ends.
    PcSessionEnds,
}

/// What a station's thread takes.
pub enum StationEvent {
    /// The emergency halt.
    EmergencyHalt(HaltCause),
    /// ShutDownStation.
    ShutDownStation,
    /// An act in the StationUI.
    Act(StationAct, Answered),
    /// The settings have been published.
    SettingsChanged,
    /// The settings answer a request of the station.
    SettingsAnswer(SettingsConnection, SettingsAnswer),
    /// The records of the shack log, its next contest serial or its udpConditions have been
    /// published.
    LogChanged(ShackLogValue),
    /// The shack log answers an act of the StationUI.
    LogAnswer(ActId, AnswerItem),
    /// LogAgainPort::qsoKept.
    QsoKept(QSOKept),
    /// SliceAudioPort::audioBlock.
    AudioBlock(AudioBlock),
    /// A value of the station's slice twin has been published.
    SliceChanged,
    /// TransmitterSlicePort::approved and shiftHz.
    Approved {
        /// approved.
        approved: bool,
        /// shiftHz.
        shift_hz: i64,
    },
    /// TransmitterSlicePort::transmitterRefused.
    TransmitterRefused(TransmitterRefusal),
    /// TransmissionAudioPort::audioStarted.
    AudioStarted(AudioStarted),
    /// TransmissionAudioPort::audioEnded.
    AudioEnded,
}

/// What the radio thread takes.
pub enum RadioEvent {
    /// RadioHaltPort::haltTransmitter.
    HaltTransmitter,
    /// ShackEnds.
    ShackEnds,
    /// Shack::stationsRunning.
    StationsRunning(bool),
    /// The settings have been published.
    SettingsChanged,
    /// The values of SlicePort have been published.
    StationChanged(StationLetter),
    /// BandChoicePort::chooseBand.
    ChooseBand(StationLetter, ChooseBand),
    /// SliceLostAnswer, SetTxLevel or SetTxPower in the ShackUI.
    Act(ShackAct),
    /// TransmitterSlicePort::transmitterNeed.
    TransmitterNeed(StationLetter, Option<TransmitterNeed>),
    /// TransmitterSlicePort::requestTransmitter.
    RequestTransmitter {
        /// The station that asks.
        station: StationLetter,
        /// txOffset, in Hz.
        tx_offset_hz: f64,
        /// transmitterUse.
        transmitter_use: TransmitterUse,
    },
    /// TransmitterSlicePort::releaseTransmitter.
    ReleaseTransmitter(StationLetter),
    /// TransmissionAudioPort::waveform.
    Waveform(StationLetter, Waveform),
    /// TransmissionAudioPort::tone, its playedFrequency in Hz.
    Tone(StationLetter, f64),
    /// TransmissionAudioPort::haltAudio.
    HaltAudio(StationLetter),
}

/// What the log thread takes.
pub enum LogEvent {
    /// CompletedQSOPort::completedQSO.
    CompletedQso(StationLetter, Box<CompletedQSO>),
    /// StationReportsPort::stationDecode.
    StationDecode(Box<StationDecode>),
    /// StationReportsPort::decodesCleared.
    DecodesCleared(DecodesCleared),
    /// A StationStatus has been published.
    StationStatusChanged,
    /// DXCallPort::dxCallGiven.
    DxCallGiven(DXCallGiven),
    /// LogAgainPort::logAgain.
    LogAgain(ActId, LogAgain),
    /// LogFilePort::exportCabrillo.
    ExportCabrillo(ActId, ExportCabrillo),
    /// LogFilePort::exportLog.
    ExportLog(ActId, ExportLog),
    /// LogFilePort::logImport.
    LogImport(ActId, LogImport),
    /// SettingsPort::udpTargets has changed.
    UdpTargetsChanged,
    /// The selection of a contest at a station has changed.
    ContestSelectionChanged,
    /// Shack::shackInService.
    ShackInService(bool),
    /// ShackEnds.
    ShackEnds,
}
