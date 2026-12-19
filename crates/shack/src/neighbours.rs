//! The calls the shack expects of Transmit, QSO, RadioController, Auto and ManualSelector, from
//! their ports in the SysmlModel. Nothing fills these traits: each goes when its crate is there,
//! and the entry point calls the crate's part in its place.
//!
//! Each part has a `run`, called after every call of another part of its station and at most
//! 100 ms apart, and tells its readers of a change through a seam of its own. `changed` stands for
//! the changes of what the part reads of its neighbours; which of them a part wants told is its
//! crate's.

use crate::shack::PassedTimeMs;
use wstx_bandpicture::DecodedMessage;
use wstx_ranking::{RankedList, RankedMessage};
use wstx_receive::{APrioriContext, AudioBlock, PeriodParity, QSOExchange};
use wstx_settings::{HamlibRig, RadioChoice, RadioPlace, StationLetter};
use wstx_ui::{
    ChooseBand, FindLevel, FoxCheckResult, HaltCause, Message, NotForStation, SetTune, SetTxLevel,
    SetTxOffset, SetTxPower, SliceLostAnswer, TransmissionRefusal, TransmitterRefusal,
    WaitingStart,
};

/// WstxTransmit::TransmitterNeed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitterNeed {
    /// forCQ.
    ForCq,
    /// forQSO.
    ForQso,
}

/// WstxTransmit::TransmitterUse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitterUse {
    /// forMessage.
    ForMessage,
    /// forTune.
    ForTune,
    /// forLevelFinding.
    ForLevelFinding,
}

/// WstxTransmit::Waveform.
#[derive(Debug, Clone, PartialEq)]
pub struct Waveform {
    /// samples.
    pub samples: Vec<f32>,
    /// skipSamples.
    pub skip_samples: usize,
}

/// WstxTransmit::AudioStarted, with the passed time at which the audio started, so that the way
/// between two threads adds nothing to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioStarted {
    /// When the audio started.
    pub at: PassedTimeMs,
}

/// WstxQSO::QSOEnded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QSOEnded {
    /// wasLogged.
    pub was_logged: bool,
}

/// WstxRadioController::SliceAudioPort, its attributes, as one station's receive reads them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliceAudioValues {
    /// sliceLive.
    pub slice_live: bool,
    /// audioReady.
    pub audio_ready: bool,
    /// actualDialFrequency, in Hz.
    pub actual_dial_frequency_hz: Option<f64>,
}

/// WstxTransmit::Transmit, on its station's thread.
pub trait TransmitPart {
    /// Takes the time: the start of a transmission, the seconds of a Tune.
    fn run(&mut self);
    /// A value it reads of its station, its QSO, receive or the settings has changed.
    fn changed(&mut self);
    /// TxOffsetPort::setTxOffset of the waterfall; refused without an item while Auto is on.
    fn set_tx_offset_by_waterfall(&mut self, set_tx_offset: SetTxOffset);
    /// TxOffsetPort::setTxOffset of Auto.
    fn set_tx_offset_by_auto(&mut self, set_tx_offset: SetTxOffset);
    /// MessageToSendPort::setTxOffset.
    fn set_tx_offset_by_qso(&mut self, set_tx_offset: SetTxOffset);
    /// TunePort::setTune.
    fn set_tune(&mut self, set_tune: SetTune);
    /// TunePort::findLevel.
    fn find_level(&mut self, find_level: FindLevel);
    /// TransmitterSlicePort::approved and shiftHz.
    fn approved_changed(&mut self, approved: bool, shift_hz: i64);
    /// TransmitterSlicePort::transmitterRefused.
    fn transmitter_refused(&mut self, reason: TransmitterRefusal);
    /// TransmissionAudioPort::audioStarted.
    fn audio_started(&mut self, audio_started: AudioStarted);
    /// TransmissionAudioPort::audioEnded.
    fn audio_ended(&mut self);
    /// txOffset, in Hz.
    fn tx_offset_hz(&self) -> f64;
    /// onAir.
    fn on_air(&self) -> bool;
    /// tuneOn.
    fn tune_on(&self) -> bool;
    /// tuneRemainingSeconds.
    fn tune_remaining_seconds(&self) -> i64;
    /// refusal.
    fn refusal(&self) -> Option<TransmissionRefusal>;
    /// transmitterRefusal.
    fn transmitter_refusal(&self) -> Option<TransmitterRefusal>;
    /// periodGonePct.
    fn period_gone_pct(&self) -> i64;
    /// transmitterNeed.
    fn transmitter_need(&self) -> Option<TransmitterNeed>;
    /// latestStartPct.
    fn latest_start_pct(&self) -> i64;
}

/// WstxQSO::QSO, on its station's thread. One part for the whole life of the station: between two
/// contacts it is idle, and every read has an answer.
pub trait QSOPart {
    /// Takes the time: the Hound's limits, the TU window, the Fox verifier's answer.
    fn run(&mut self);
    /// A value it reads of its station, receive, the settings or the shack log has changed.
    fn changed(&mut self);
    /// StartPort::callStation.
    fn call_station(&mut self, received_message: DecodedMessage);
    /// StartPort::startCQ.
    fn start_cq(&mut self);
    /// HaltQSO, from the controls, Auto or the station.
    fn halt_qso(&mut self);
    /// DecodedMessagePort::decodedMessage.
    fn decoded_message(&mut self, decoded_message: DecodedMessage);
    /// MessageToSendPort::transmissionStarted.
    fn transmission_started(&mut self, sent_message: Message);
    /// MessageToSendPort::transmissionRefused.
    fn transmission_refused(&mut self);
    /// aPrioriContext.
    fn a_priori_context(&self) -> APrioriContext;
    /// started.
    fn started(&self) -> bool;
    /// messageToSend.
    fn message_to_send(&self) -> Option<String>;
    /// ownParity of MessageToSendPort.
    fn own_parity(&self) -> PeriodParity;
    /// busyWith.
    fn busy_with(&self) -> Option<String>;
    /// qsoExchangeSent.
    fn qso_exchange_sent(&self) -> Option<QSOExchange>;
    /// qsoExchangeRcvd.
    fn qso_exchange_rcvd(&self) -> Option<QSOExchange>;
    /// houndVerified.
    fn hound_verified(&self) -> bool;
    /// foxVerificationResult.
    fn fox_verification_result(&self) -> Option<FoxCheckResult>;
}

/// WstxAuto::Auto, on its station's thread, made when Auto is switched on and dropped when it goes
/// off.
pub trait AutoPart {
    /// Takes the time: the retry pauses.
    fn run(&mut self);
    /// A value it reads of its station, receive, the band picture, the QSO, transmit or the
    /// settings has changed.
    fn changed(&mut self);
    /// RankedListPort::rankedList.
    fn ranked_list(&mut self, ranked_list: RankedList);
    /// StartPort::qsoEnded.
    fn qso_ended(&mut self, qso_ended: QSOEnded);
}

/// WstxManualSelector::ManualSelector, on its station's thread, there while Auto is off.
pub trait ManualSelectorPart {
    /// ManualChoicePort::stationChosen, of Band Activity or of Rx Frequency; `ranked_message` is
    /// the one the act names.
    fn station_chosen(
        &mut self,
        ranked_message: RankedMessage,
        cq_directive_confirmed: bool,
    ) -> Result<(), NotForStation>;
    /// ManualCQPort::startCQ.
    fn start_cq(&mut self);
    /// StartPort::qsoEnded.
    fn qso_ended(&mut self, qso_ended: QSOEnded);
    /// emergencyHaltCause or StartPort::qsoActive has changed.
    fn changed(&mut self);
    /// waitingStart.
    fn waiting_start(&self) -> Option<WaitingStart>;
}

/// WstxRadioController::RadioController, on the radio thread, with all its twins. What comes for a
/// slice twin or for the transmitter twin from a station names the station.
pub trait RadioControllerPart {
    /// Takes the time and what the radio reported; at most KeyingLimits allows between two calls.
    fn run(&mut self);
    /// RadioHaltPort::haltTransmitter. It waits for nothing the radio has been asked before.
    fn halt_transmitter(&mut self);
    /// stationsRunning.
    fn stations_running_changed(&mut self, stations_running: bool);
    /// ShackEnds.
    fn shack_ends(&mut self);
    /// The settings have changed.
    fn settings_changed(&mut self);
    /// SlicePort: a value the slice twin of the station reads has changed.
    fn station_changed(&mut self, station: StationLetter);
    /// BandChoicePort::chooseBand.
    fn choose_band(&mut self, station: StationLetter, choose_band: ChooseBand);
    /// RadioControllerPort::sliceLostAnswer.
    fn slice_lost_answer(&mut self, slice_lost_answer: SliceLostAnswer);
    /// TransmitterStatusPort::setTxLevel.
    fn set_tx_level(&mut self, set_tx_level: SetTxLevel);
    /// TransmitterStatusPort::setTxPower.
    fn set_tx_power(&mut self, set_tx_power: SetTxPower);
    /// TransmitterSlicePort::transmitterNeed.
    fn transmitter_need_changed(&mut self, station: StationLetter, need: Option<TransmitterNeed>);
    /// TransmitterSlicePort::requestTransmitter.
    fn request_transmitter(
        &mut self,
        station: StationLetter,
        tx_offset_hz: f64,
        transmitter_use: TransmitterUse,
    );
    /// TransmitterSlicePort::releaseTransmitter.
    fn release_transmitter(&mut self, station: StationLetter);
    /// TransmissionAudioPort::waveform.
    fn waveform(&mut self, station: StationLetter, waveform: Waveform);
    /// TransmissionAudioPort::tone.
    fn tone(&mut self, station: StationLetter, played_frequency_hz: f64);
    /// TransmissionAudioPort::haltAudio.
    fn halt_audio(&mut self, station: StationLetter);
    /// What each slice twin gives its station's receive since the last call:
    /// SliceAudioPort::audioBlock.
    fn audio_blocks(&mut self, station: StationLetter) -> Vec<AudioBlock>;
    /// The other features of SliceAudioPort.
    fn slice_audio(&self, station: StationLetter) -> SliceAudioValues;
    /// SlicePort::band.
    fn band(&self, station: StationLetter) -> Option<String>;
    /// RadioHaltPort::haltCauseSeen, each cause once, after the transmitter was halted.
    fn halt_causes_seen(&mut self) -> Vec<HaltCause>;
    /// radioFound.
    fn radio_found(&self) -> Option<RadioChoice>;
    /// noRadio.
    fn no_radio(&self) -> bool;
    /// slicesOffered.
    fn slices_offered(&self) -> i64;
    /// hamlibRigs.
    fn hamlib_rigs(&self) -> Vec<HamlibRig>;
    /// radioPlace.
    fn radio_place(&self) -> Option<RadioPlace>;
    /// linkClosed.
    fn link_closed(&self) -> bool;
}
