//! WstxTransmit::Transmit: the part, its CodeSeams filled, its values and the items it takes.

use wstx_qso::{PeriodParity, SetTxOffset};
use wstx_receive::HashedCallsignTable;
use wstx_settings::OperatingMode;

use crate::port::{
    AudioEnded, AudioStarted, FindLevel, SetTune, TransmissionRefusal, TransmitterRefusal,
    TransmitterRefused,
};
use crate::seams::{
    PassedTimeSeam, QsoSeam, ReceiveSeam, RxFrequencySeam, ShackTimeSeam, TransmitterTwinSeam,
};

/// The ports of WstxTransmit::Transmit, filled by the entry point.
pub struct TransmitSeams {
    /// Transmit::txBeginPort.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// The passed time; in the product OperatingSystemPassedTime.
    pub passed_time: Box<dyn PassedTimeSeam>,
    /// Transmit::messageToSendPort.
    pub qso: Box<dyn QsoSeam>,
    /// Transmit::hashedCallsignsPort.
    pub receive: Box<dyn ReceiveSeam>,
    /// Transmit::transmitterSlicePort and transmissionAudioPort.
    pub transmitter_twin: Box<dyn TransmitterTwinSeam>,
    /// Transmit::sentMessagePort.
    pub rx_frequency: Box<dyn RxFrequencySeam>,
}

/// WstxTransmit::Transmit of one station.
pub struct Transmit {}

impl Transmit {
    /// The longest time between two calls of `run`, in ms.
    pub const RUN_INTERVAL_MS: u64 = 10;

    /// WstxTransmit::Transmit at the shack's start. `tx_offset_hz` is the one the station's
    /// StationRecord keeps, none at the first start. Until it is told another value,
    /// transmitAllowed, autoOn, qsoActive, sliceLive and approved are false, ownParity is odd,
    /// messageToSend is absent and the table of hashed callsigns is empty.
    pub fn new(
        seams: TransmitSeams,
        operating_mode: OperatingMode,
        tx_offset_hz: Option<i64>,
    ) -> Self {
        let _ = (seams, operating_mode, tx_offset_hz);
        todo!()
    }

    /// Takes transmit on to the present: the period start, the audio start, the release deadline
    /// and the limit of a tone. Only `run` ends a transmission at its release deadline, so the caller
    /// gives an `audio_ended` that waits before it calls `run`: a transmission whose audio ended in
    /// time then completes, however late that is taken ('CL-009-03').
    pub fn run(&mut self) {
        todo!()
    }

    /// A change of Transmit::operatingMode.
    pub fn operating_mode_changed(&mut self, operating_mode: OperatingMode) {
        let _ = operating_mode;
        todo!()
    }

    /// Transmit::transmitAllowed as the station gives it. Each false is a halt ('CL-009-16'), also
    /// when it was false already: the caller gives one at every halt and leaves none out.
    pub fn transmit_allowed_changed(&mut self, transmit_allowed: bool) {
        let _ = transmit_allowed;
        todo!()
    }

    /// A change of Transmit::autoOn.
    pub fn auto_on_changed(&mut self, auto_on: bool) {
        let _ = auto_on;
        todo!()
    }

    /// A change of Transmit::qsoActive.
    pub fn qso_active_changed(&mut self, qso_active: bool) {
        let _ = qso_active;
        todo!()
    }

    /// A change of MessageToSendPort::messageToSend or otherCallsign, with both values.
    pub fn message_to_send_changed(
        &mut self,
        message_to_send: Option<String>,
        other_callsign: Option<String>,
    ) {
        let _ = (message_to_send, other_callsign);
        todo!()
    }

    /// A change of MessageToSendPort::ownParity.
    pub fn own_parity_changed(&mut self, own_parity: PeriodParity) {
        let _ = own_parity;
        todo!()
    }

    /// A change of HashedCallsignsPort::hashedCallsignTable.
    pub fn hashed_callsign_table_changed(&mut self, hashed_callsign_table: HashedCallsignTable) {
        let _ = hashed_callsign_table;
        todo!()
    }

    /// A change of HashedCallsignsPort::sliceLive.
    pub fn slice_live_changed(&mut self, slice_live: bool) {
        let _ = slice_live;
        todo!()
    }

    /// messageToSendPort, MessageToSendPort::setTxOffset.
    pub fn set_tx_offset_by_qso(&mut self, set_tx_offset: SetTxOffset) {
        let _ = set_tx_offset;
        todo!()
    }

    /// waterfallTxOffsetPort, TxOffsetPort::setTxOffset.
    pub fn set_tx_offset_by_waterfall(&mut self, set_tx_offset: SetTxOffset) {
        let _ = set_tx_offset;
        todo!()
    }

    /// autoTxOffsetPort, TxOffsetPort::setTxOffset.
    pub fn set_tx_offset_by_auto(&mut self, set_tx_offset: SetTxOffset) {
        let _ = set_tx_offset;
        todo!()
    }

    /// A change of TransmitterSlicePort::approved or shiftHz, with both values. An approval taken
    /// back comes as `transmitter_refused` alone.
    pub fn approval_changed(&mut self, approved: bool, shift_hz: i64) {
        let _ = (approved, shift_hz);
        todo!()
    }

    /// TransmitterSlicePort::transmitterRefused; approved is false from then on.
    pub fn transmitter_refused(&mut self, transmitter_refused: TransmitterRefused) {
        let _ = transmitter_refused;
        todo!()
    }

    /// TransmissionAudioPort::audioStarted.
    pub fn audio_started(&mut self, audio_started: AudioStarted) {
        let _ = audio_started;
        todo!()
    }

    /// TransmissionAudioPort::audioEnded.
    pub fn audio_ended(&mut self, audio_ended: AudioEnded) {
        let _ = audio_ended;
        todo!()
    }

    /// TunePort::setTune.
    pub fn set_tune(&mut self, set_tune: SetTune) {
        let _ = set_tune;
        todo!()
    }

    /// TunePort::findLevel.
    pub fn find_level(&mut self, find_level: FindLevel) {
        let _ = find_level;
        todo!()
    }

    /// Transmit::txOffset.
    pub fn tx_offset_hz(&self) -> f64 {
        todo!()
    }

    /// Transmit::onAir.
    pub fn on_air(&self) -> bool {
        todo!()
    }

    /// Transmit::refusal.
    pub fn refusal(&self) -> Option<TransmissionRefusal> {
        todo!()
    }

    /// Transmit::transmitterRefusal.
    pub fn transmitter_refusal(&self) -> Option<TransmitterRefusal> {
        todo!()
    }

    /// Transmit::tuneOn.
    pub fn tune_on(&self) -> bool {
        todo!()
    }

    /// Transmit::tuneRemainingSeconds.
    pub fn tune_remaining_seconds(&self) -> i64 {
        todo!()
    }

    /// Transmit::periodGonePct.
    pub fn period_gone_pct(&self) -> i64 {
        todo!()
    }
}
