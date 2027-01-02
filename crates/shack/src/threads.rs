//! Which thread drives which part, and what goes between them.
//!
//! - The shack's thread: Shack, ShackSettings and the ShackUI. It decides every change of a value
//!   the OwnStations share.
//! - A thread for each OwnStation: its OwnStation, Receive, BandPicture, Ranking, QSO, Auto,
//!   ManualSelector and StationUI. Receive's decoder has a thread of its own already.
//! - The radio thread: RadioController with its twins and the Transmit of every OwnStation, and
//!   nothing else, so that neither the start nor the release of a transmission waits for an
//!   OwnStation's decoding or ranking. What goes between a Transmit and the RadioController is a
//!   call on this thread.
//! - The log thread: the ShackLog.
//! - The links' threads: OperatorLink and AgentLink.
//! - The journal's thread: the file of the journal alone, from the program's start to its end. Every
//!   thread hands it lines and none waits for it. An OwnStation's thread hands over its lines
//!   before its events of the same call, so that they stand before what another thread makes of
//!   these. What two threads do at the same moment, as at an emergency halt, stands in the order in
//!   which they come.
//!
//! A part is made in the thread that drives it and never leaves it, so its CodeSeams need not be
//! Send. Between threads go the events of this module, which no sender waits for, and values as
//! their owner last published them. A thread takes every event that waits before it runs its
//! parts, an emergency halt first. The ShackTime is the one part read by several threads: they
//! share it behind a lock held for one call.
//!
//! An owner publishes its values before it sends an event of the same call: with
//! StationEvent::TransmissionStarted the OwnStation reads a Transmit that is on the air.
//!
//! The contest selected is the shack's, and the settings publish it. An OwnStation's thread tells
//! Auto of another contest only once the OwnStation has its activity in force by it, so that both
//! values Auto reads are the new ones.
//!
//! The strategy Auto reads of the OwnStation has the keys that the settings Auto reads give it at
//! the same moment: an OwnStation's thread gives all its parts the same published settings, and the
//! OwnStation has taken them before Auto is told of them or runs.
//!
//! In each round the radio thread calls `RadioController::run`, then hands on each `audio_ended`
//! that waits to its Transmit, and only then calls `Transmit::run`, which alone ends a transmission
//! at its release deadline: so a transmission whose audio ended in time counts as run to its end,
//! however late the round comes ('CL-009-03').
//!
//! An emergency halt reaches an OwnStation's Transmit over the radio thread, and the OwnStation by
//! the shack; the two cross. So both count the emergency halts, each from 0 at the shack's start:
//! the radio thread each HaltTransmitter it takes and each HaltCauseSeen it sends, the OwnStation
//! each EmergencyHalt it takes. From its startup on until it closes the shack gives the OwnStations
//! exactly one EmergencyHalt for each of these, and a HaltTransmitter before it gives the
//! OwnStations theirs. From the entry into `ending` on it gives none, neither for the
//! HaltTransmitter it gives there nor for a HaltCauseSeen it takes later: the OwnStations have
//! their ShutDownStation, and none of them transmits again.
//!
//! What the counts decide ('CL-008-20'):
//! - The radio thread gives every Transmit `transmit_allowed_changed(false)` at each halt it counts,
//!   also where that was false already, after the RadioController has halted the transmitter. It
//!   hands on no `true`, no SetTune that switches on and no FindLevel of an OwnStation that had
//!   taken fewer halts than it has counted (TransmitEvent).
//! - An OwnStation that takes an EmergencyHalt drops each act that waits before it and starts
//!   something: a StartCQ, a StationChosen, a SetAuto with on true, a SetTune that switches on and
//!   a FindLevel. Each is answered with ActAnswer::Given, as the owner had it. What ends something
//!   is carried out: a HaltQSO, a SetAuto with on false and a SetTune that switches off. An act
//!   that waits behind the EmergencyHalt was given after it: it stays and is carried out.
//! - An OwnStation takes a Transmit's values that know of fewer halts than itself as neither on the
//!   air nor with a Tune on (TransmitValues::halts). Else a Tune the halt ends would take the
//!   OwnStation to transmit again and clear the cause its controls show.
//! - An OwnStation added later starts with the radio thread's count as the shack's thread has
//!   followed it: the HaltTransmitters it has given and the HaltCauseSeen it has taken. One that
//!   still waits for the shack's thread reaches the new OwnStation as an EmergencyHalt, and so is
//!   counted once.

use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use wsjt_rust_bandpicture::{DecodesCleared, StationDecode};
use wsjt_rust_qso::{Message, SetTxOffset, TransmissionStarted};
use wsjt_rust_radiocontroller::{
    ChooseBand, HaltCause, NamedAudioEndpoints, RadioControllerSettings, SetAttenuator,
    SetAudioDrive, SetTxPower, SliceAudioValues, SliceLostAnswer, StationValues,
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
    /// The thread of the OwnStation.
    OwnStation(StationLetter),
    /// The radio thread.
    Radio,
    /// The log thread.
    Log,
}

/// The pace at which the PC lets the shack's threads go on. The SysmlModel has no port or part for
/// it. The product's filler is OperatingSystemThreadPace.
pub trait ThreadPaceSeam: Send + Sync {
    /// The thread is about to be started. It comes on the thread that starts it.
    fn starts(&self, thread: ShackThread);

    /// The thread is about to take the events that wait for it, and takes them when the call
    /// returns. It comes on that thread, each time before it looks for events, the first time
    /// before its first event. While it holds, the events sent to the thread wait together and
    /// none of its parts runs; every other thread goes on.
    fn before_events(&self, thread: ShackThread);

    /// The thread has nothing to do until its next round, and begins it when the call returns. It
    /// comes on that thread.
    fn rest(&self, thread: ShackThread, rest: Rest<'_>);
}

/// The rest of a thread between two rounds.
pub struct Rest<'a> {
    /// How long it is.
    pub length: Duration,
    /// Whether an event that comes ends it before that. Else the thread sleeps for the whole
    /// length, since the PC wakes a wait for an event only at its coarse clock.
    pub ends_at_event: bool,
    /// Waits for an event of the thread, for this long at most; gives whether one is there. The
    /// thread takes that event after the rest.
    pub event_comes: &'a mut dyn FnMut(Duration) -> bool,
}

/// The pace of the product: it never holds a thread, and each rest is as long as it says.
#[derive(Debug, Clone, Copy, Default)]
pub struct OperatingSystemThreadPace;

impl ThreadPaceSeam for OperatingSystemThreadPace {
    fn starts(&self, _thread: ShackThread) {}

    fn before_events(&self, _thread: ShackThread) {}

    fn rest(&self, _thread: ShackThread, rest: Rest<'_>) {
        if rest.ends_at_event {
            (rest.event_comes)(rest.length);
        } else {
            std::thread::sleep(rest.length);
        }
    }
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

/// The values of an OwnStation's Transmit, all of one moment, as the radio thread publishes them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransmitValues {
    /// The emergency halts the radio thread had counted at that moment.
    pub halts: u64,
    /// txOffset.
    pub tx_offset_hz: f64,
    pub on_air: bool,
    pub refusal: Option<TransmissionRefusal>,
    pub transmitter_refusal: Option<TransmitterRefusal>,
    pub tune_on: bool,
    pub tune_remaining_seconds: i64,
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
    /// A value of the OwnStation has been published.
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

/// What an OwnStation's thread takes.
pub enum StationEvent {
    /// The emergency halt. The OwnStation counts it and drops the starting acts that wait before
    /// it.
    EmergencyHalt(HaltCause),
    ShutDownStation,
    /// An act in the StationUI.
    Act(StationAct, Answered),
    /// The settings have been published.
    SettingsChanged,
    /// The settings answer a request of the OwnStation.
    SettingsAnswer(SettingsConnection, SettingsAnswer),
    /// The records of the shack log, its next ContestSerial or its udpConditions have been
    /// published.
    LogChanged(ShackLogValue),
    /// The shack log answers an act of the StationUI.
    LogAnswer(ActId, AnswerItem),
    QsoKept(QSOKept),
    /// A change of the attributes of SliceAudioPort, in order with the audio blocks: a block is of
    /// the DialFrequency given before it.
    SliceAudioChanged(SliceAudioValues),
    AudioBlock(AudioBlock),
    /// A value of the OwnStation's slice twin has been published.
    SliceChanged,
    /// The TransmitValues of the OwnStation have been published.
    TransmitChanged,
    TransmissionStarted(TransmissionStarted),
    PackedText(PackedText),
    SentMessage(Message),
}

/// What the radio thread takes.
pub enum RadioEvent {
    HaltTransmitter,
    ShackEnds,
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
    ChooseBand(StationLetter, ChooseBand),
    SetAttenuator(StationLetter, SetAttenuator),
    SliceLostAnswer(SliceLostAnswer),
    SetAudioDrive(SetAudioDrive),
    SetTxPower(SetTxPower),
    /// What the OwnStation gives its Transmit.
    Transmit(StationLetter, TransmitEvent),
}

/// What an OwnStation gives its Transmit, each change with its value, in the order in which the
/// OwnStation made them: so Transmit sees the end of one QSO before the next one that starts at
/// once.
pub enum TransmitEvent {
    OperatingMode(OperatingMode),
    /// Transmit::transmitAllowed, each as StationReadersSeam::transmit_allowed gives it, also a
    /// false after a false.
    TransmitAllowed {
        /// The value. Each false is a halt ('CL-009-16') and is always handed on.
        allowed: bool,
        /// The emergency halts the OwnStation had taken then. The radio thread hands on a `true`
        /// only where it has counted no more.
        halts: u64,
    },
    AutoOn(bool),
    QsoActive(bool),
    /// MessageToSendPort::messageToSend, endPending and otherCallsign.
    MessageToSend {
        message_to_send: Option<String>,
        end_pending: bool,
        other_callsign: Option<String>,
    },
    OwnParity(PeriodParity),
    HashedCallsignTable(HashedCallsignTable),
    SliceLive(bool),
    /// MessageToSendPort::setTxOffset.
    SetTxOffsetByQso(SetTxOffset),
    /// waterfallTxOffsetPort, TxOffsetPort::setTxOffset.
    SetTxOffsetByWaterfall(SetTxOffset),
    /// autoTxOffsetPort, TxOffsetPort::setTxOffset.
    SetTxOffsetByAuto(SetTxOffset),
    SetTune {
        /// The item.
        set_tune: SetTune,
        /// The emergency halts the OwnStation had taken then. The radio thread drops one that
        /// switches on where it has counted more; one that switches off it always hands on.
        halts: u64,
    },
    FindLevel {
        /// The item.
        find_level: FindLevel,
        /// The emergency halts the OwnStation had taken then. The radio thread drops the item where
        /// it has counted more.
        halts: u64,
    },
}

/// What the log thread takes.
pub enum LogEvent {
    /// CompletedQSOPort::contestSerialSent. It comes before the CompletedQSO of its QSO.
    ContestSerialSent(ContestSerialSent),
    CompletedQso(StationLetter, Box<CompletedQSO>),
    StationDecode(Box<StationDecode>),
    DecodesCleared(DecodesCleared),
    /// A StationStatus has been published.
    StationStatusChanged,
    DxCallGiven(DXCallGiven),
    LogAgain(ActId, LogAgain),
    ExportCabrillo(ActId, ExportCabrillo),
    ExportLog(ActId, ExportLog),
    LogImport(ActId, LogImport),
    /// SettingsPort::udpTargets has changed.
    UdpTargetsChanged,
    /// Another contest is selected for the shack, or none. The shack log reads these values from the
    /// moment it takes the event: so it sees every selection, each before the serials sent in it.
    ContestSelectionChanged {
        selected_contest: Option<Box<Contest>>,
        contest_selected_at: Option<String>,
    },
    ShackInService(bool),
    ShackEnds,
}
