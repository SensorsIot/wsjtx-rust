//! Which thread drives which part, and what goes between them.
//!
//! - The shack's thread: Shack, ShackSettings and the ShackUI. It decides every change of a value
//!   the stations share.
//! - A thread for each station: its OwnStation, Receive, BandPicture, Ranking, QSO, Auto or
//!   ManualSelector, and its StationUI. Receive's decoder has a thread of its own already.
//! - The radio thread: RadioController with its twins and the Transmit of every station, and
//!   nothing else, so that neither the start nor the release of a transmission waits for a
//!   station's decoding or ranking. What goes between a Transmit and the RadioController is a call
//!   on this thread.
//! - The log thread: the ShackLog.
//! - The links' threads: OperatorLink and AgentLink.
//!
//! A part is made in the thread that drives it and never leaves it, so its CodeSeams need not be
//! Send. Between threads go the events of this module, which no sender waits for, and values as
//! their owner last published them. A thread takes every event that waits before it runs its
//! parts, an emergency halt first. The ShackTime is the one part read by several threads: they
//! share it behind a lock held for one call.
//!
//! An owner publishes its values before it sends an event of the same call: with
//! StationEvent::TransmissionStarted the station reads a Transmit that is on the air.
//!
//! The contest selected is the shack's, and the settings publish it. A station's thread tells Auto
//! of another contest only once the OwnStation has its activity in force by it, so that both values
//! Auto reads are the new ones.
//!
//! The strategy Auto reads of the OwnStation has the keys that the settings Auto reads give it at
//! the same moment: a station's thread gives all its parts the same published settings, and the
//! OwnStation has taken them before Auto is told of them or runs.
//!
//! In each round the radio thread calls `RadioController::run`, then hands on each `audio_ended`
//! that waits to its Transmit, and only then calls `Transmit::run`, which alone ends a transmission
//! at its release deadline: so a transmission whose audio ended in time completes, however late the
//! round comes ('CL-009-03').
//!
//! An emergency halt reaches a station's Transmit over the radio thread, and the station by the
//! shack; the two cross. So both count the emergency halts, each from 0 at the shack's start: the
//! radio thread each HaltTransmitter it takes and each HaltCauseSeen it sends, the station each
//! EmergencyHalt it takes. From its startup on until it closes the shack gives the stations exactly
//! one EmergencyHalt for each of these, and a HaltTransmitter before it gives the stations theirs.
//! From the entry into `ending` on it gives none, neither for the HaltTransmitter it gives there nor
//! for a HaltCauseSeen it takes later: the stations have their ShutDownStation, and none of them
//! transmits again.
//!
//! What the counts decide ('CL-008-20'):
//! - The radio thread gives every Transmit `transmit_allowed_changed(false)` at each halt it counts,
//!   also where that was false already, after the RadioController has halted the transmitter. It
//!   hands on no `true`, no SetTune that switches on and no FindLevel of a station that had taken
//!   fewer halts than it has counted (TransmitEvent).
//! - A station that takes an EmergencyHalt drops each act that waits before it and starts something:
//!   a StartCQ, a StationChosen, a SetAuto with on true, a SetTune that switches on and a FindLevel.
//!   Each is answered with ActAnswer::Given, as the owner had it. What ends something is carried
//!   out: a HaltQSO, a SetAuto with on false and a SetTune that switches off. An act that waits
//!   behind the EmergencyHalt was given after it: it stays and is carried out.
//! - A station takes a Transmit's values that know of fewer halts than itself as neither on the air
//!   nor with a Tune on (TransmitValues::halts). Else a Tune the halt ends would take the station to
//!   transmit again and clear the cause its controls show.
//! - A station added later starts with the radio thread's count as the shack's thread has followed
//!   it: the HaltTransmitters it has given and the HaltCauseSeen it has taken. One that still waits
//!   for the shack's thread reaches the new station as an EmergencyHalt, and so is counted once.

use std::sync::{Arc, PoisonError, RwLock};

use wsjt_rust_bandpicture::{DecodesCleared, StationDecode};
use wsjt_rust_qso::{Message, SetTxOffset, TransmissionStarted};
use wsjt_rust_radiocontroller::{
    ChooseBand, HaltCause, NamedAudioEndpoints, RadioControllerSettings, SetAudioDrive, SetTxPower,
    SliceAudioValues, SliceLostAnswer, StationValues,
};
use wsjt_rust_receive::{AudioBlock, HashedCallsignTable, PackedText, PeriodParity};
use wsjt_rust_settings::{
    AudioEndpointsReading, Contest, CountryFileDownload, KeepOutcome, KeepingId,
    MostWantedDownload, OperatingMode, SettingsAnswer, SettingsConnection, SettingsRequest,
    StationLetter, TimerId,
};
use wsjt_rust_shacklog::{
    CompletedQSO, ContestSerialSent, DXCallGiven, ExportCabrillo, ExportLog, LogAgain, LogImport,
    QSOKept, ShackLogValue,
};
use wsjt_rust_transmit::{FindLevel, SetTune, TransmissionRefusal, TransmitterRefusal};
use wsjt_rust_ui::{ActId, AnswerItem, ShackAct, StationAct};

use crate::operator_link::Answered;

/// A thread that drives parts of the shack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackThread {
    /// The shack's thread.
    Shack,
    /// The thread of the station.
    Station(StationLetter),
    /// The radio thread.
    Radio,
    /// The log thread.
    Log,
}

/// The pace at which the PC lets the shack's threads go on. The product's filler never holds one.
pub trait ThreadPaceSeam: Send + Sync {
    /// The thread is about to take the events that wait for it, and takes them when the call
    /// returns. It comes on that thread, each time before it looks for events, the first time
    /// before its first event. While it holds, the events sent to the thread wait together and
    /// none of its parts runs; every other thread goes on.
    fn before_events(&self, thread: ShackThread);
}

/// A value its one owner publishes and every other thread reads as it was last published, without
/// waiting for the owner.
#[derive(Debug)]
pub struct Published<T> {
    value: Arc<RwLock<Arc<T>>>,
}

impl<T> Clone for Published<T> {
    fn clone(&self) -> Self {
        Self {
            value: Arc::clone(&self.value),
        }
    }
}

// The lock is held only to copy or replace the Arc, so a poisoned one still holds a whole value.
impl<T> Published<T> {
    /// The value as it is at first.
    pub fn new(value: T) -> Self {
        Self {
            value: Arc::new(RwLock::new(Arc::new(value))),
        }
    }

    /// The value as last published.
    pub fn read(&self) -> Arc<T> {
        Arc::clone(&self.value.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Publishes the value. The owner then sends its readers the event of the change.
    pub fn publish(&self, value: T) {
        let value = Arc::new(value);
        let mut held = self.value.write().unwrap_or_else(PoisonError::into_inner);
        let before = std::mem::replace(&mut *held, value);
        drop(held);
        drop(before);
    }
}

/// The values of a station's Transmit, all of one moment, as the radio thread publishes them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransmitValues {
    /// The emergency halts the radio thread had counted at that moment.
    pub halts: u64,
    /// txOffset.
    pub tx_offset_hz: f64,
    /// onAir.
    pub on_air: bool,
    /// refusal.
    pub refusal: Option<TransmissionRefusal>,
    /// transmitterRefusal.
    pub transmitter_refusal: Option<TransmitterRefusal>,
    /// tuneOn.
    pub tune_on: bool,
    /// tuneRemainingSeconds.
    pub tune_remaining_seconds: i64,
    /// periodGonePct.
    pub period_gone_pct: i64,
}

/// What the shack's thread takes.
pub enum ShackEvent {
    /// An emergency halt is asked for, in the ShackUI or in a StationUI.
    EmergencyHaltRequest,
    /// The radio controller saw a cause of an emergency halt and has halted the transmitter.
    HaltCauseSeen(HaltCause),
    /// An act in the ShackUI.
    Act(ShackAct, Answered),
    /// A request to the settings from another thread, also the radio controller's SaveShack.
    SettingsRequest(SettingsConnection, SettingsRequest),
    /// The shack log answers an act of the ShackUI.
    LogAnswer(ActId, AnswerItem),
    /// A value of the shack log has been published.
    LogChanged(ShackLogValue),
    /// A value of the radio controller has been published.
    RadioChanged,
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
    /// The emergency halt. The station counts it and drops the starting acts that wait before it.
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
    /// A change of the attributes of SliceAudioPort, in order with the audio blocks: a block is of
    /// the dial frequency given before it.
    SliceAudioChanged(SliceAudioValues),
    /// SliceAudioPort::audioBlock.
    AudioBlock(AudioBlock),
    /// A value of the station's slice twin has been published.
    SliceChanged,
    /// The TransmitValues of the station have been published.
    TransmitChanged,
    /// MessageToSendPort::transmissionStarted.
    TransmissionStarted(TransmissionStarted),
    /// HashedCallsignsPort::packedText.
    PackedText(PackedText),
    /// SentMessagePort::sentMessage.
    SentMessage(Message),
}

/// What the radio thread takes.
pub enum RadioEvent {
    /// RadioHaltPort::haltTransmitter.
    HaltTransmitter,
    /// ShackEnds.
    ShackEnds,
    /// Shack::shackInService.
    ShackInService(bool),
    /// The settings have changed, or a SaveShack taken names an AudioEndpoint again with the same
    /// id. The AudioEndpoint named is opened again where it was refused; an open one with the same
    /// id stays open. Equal settings without either name change nothing.
    SettingsChanged {
        /// The settings as they now are.
        settings: Box<RadioControllerSettings>,
        /// The AudioEndpoints the SaveShack taken names, each also with the same id.
        named: NamedAudioEndpoints,
    },
    /// A change of the out attributes of SlicePort.
    StationChanged(StationLetter, StationValues),
    /// BandChoicePort::chooseBand.
    ChooseBand(StationLetter, ChooseBand),
    /// RadioControllerPort::sliceLostAnswer.
    SliceLostAnswer(SliceLostAnswer),
    /// TransmitterStatusPort::setAudioDrive.
    SetAudioDrive(SetAudioDrive),
    /// TransmitterStatusPort::setTxPower.
    SetTxPower(SetTxPower),
    /// What the station gives its Transmit.
    Transmit(StationLetter, TransmitEvent),
}

/// What a station gives its Transmit, each change with its value, in the order in which the station
/// made them: so Transmit sees the end of one QSO before the next one that starts at once.
pub enum TransmitEvent {
    /// Transmit::operatingMode.
    OperatingMode(OperatingMode),
    /// Transmit::transmitAllowed, each as StationReadersSeam::transmit_allowed gives it, also a
    /// false after a false.
    TransmitAllowed {
        /// The value. Each false is a halt ('CL-009-16') and is always handed on.
        allowed: bool,
        /// The emergency halts the station had taken then. The radio thread hands on a `true` only
        /// where it has counted no more.
        halts: u64,
    },
    /// Transmit::autoOn.
    AutoOn(bool),
    /// Transmit::qsoActive.
    QsoActive(bool),
    /// MessageToSendPort::messageToSend and otherCallsign.
    MessageToSend {
        /// messageToSend.
        message_to_send: Option<String>,
        /// otherCallsign.
        other_callsign: Option<String>,
    },
    /// MessageToSendPort::ownParity.
    OwnParity(PeriodParity),
    /// HashedCallsignsPort::hashedCallsignTable.
    HashedCallsignTable(HashedCallsignTable),
    /// HashedCallsignsPort::sliceLive.
    SliceLive(bool),
    /// MessageToSendPort::setTxOffset.
    SetTxOffsetByQso(SetTxOffset),
    /// waterfallTxOffsetPort, TxOffsetPort::setTxOffset.
    SetTxOffsetByWaterfall(SetTxOffset),
    /// autoTxOffsetPort, TxOffsetPort::setTxOffset.
    SetTxOffsetByAuto(SetTxOffset),
    /// TunePort::setTune.
    SetTune {
        /// The item.
        set_tune: SetTune,
        /// The emergency halts the station had taken then. The radio thread drops one that switches
        /// on where it has counted more; one that switches off it always hands on.
        halts: u64,
    },
    /// TunePort::findLevel.
    FindLevel {
        /// The item.
        find_level: FindLevel,
        /// The emergency halts the station had taken then. The radio thread drops the item where it
        /// has counted more.
        halts: u64,
    },
}

/// What the log thread takes.
pub enum LogEvent {
    /// CompletedQSOPort::contestSerialSent. It comes before the CompletedQSO of its QSO.
    ContestSerialSent(ContestSerialSent),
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
    /// Another contest is selected for the shack, or none. The shack log reads these values from the
    /// moment it takes the event: so it sees every selection, each before the serials sent in it.
    ContestSelectionChanged {
        /// SettingsPort::selectedContest.
        selected_contest: Option<Box<Contest>>,
        /// SettingsPort::contestSelectedAt.
        contest_selected_at: Option<String>,
    },
    /// Shack::shackInService.
    ShackInService(bool),
    /// ShackEnds.
    ShackEnds,
}
