//! The CodeSeams of Transmit: the out items of its ports, the shack time and the passed time.
//!
//! Transmit runs on the radio's thread and its station on another. So no seam reads a value of
//! the station: each change comes to Transmit with its value, in the order of the changes, and
//! every seam is `Send`. The filler of a seam calls no operation of Transmit while Transmit calls
//! it, and it does not wait: an item is handed on after the call.

use wstx_qso::{Message, TransmissionRefused, TransmissionStarted};
use wstx_receive::{OperatingSystemPassedTime, PackedText, PassedTimeMs};
use wstx_shacktime::TxBeginValues;

use crate::port::{
    HaltAudio, ReleaseTransmitter, RequestTransmitter, Tone, TransmitterNeed, Waveform,
};

/// Transmit::txBeginPort (~WstxShackTime::TxBeginPort).
pub trait ShackTimeSeam: Send {
    /// The values of TxBeginPort, read now, all of one moment.
    fn read(&self) -> TxBeginValues;
}

/// The passed time of the waits that no change of the PC clock or of the shack time moves
/// ('CL-009-02', 'CL-009-03', 'CL-111-06'). OperatingSystemPassedTime fills it.
pub trait PassedTimeSeam: Send {
    /// The passed time, read now.
    fn read(&self) -> PassedTimeMs;
}

impl PassedTimeSeam for OperatingSystemPassedTime {
    fn read(&self) -> PassedTimeMs {
        todo!()
    }
}

/// Transmit::messageToSendPort (~WstxQSO::MessageToSendPort), its out items.
pub trait QsoSeam: Send {
    /// MessageToSendPort::transmissionStarted.
    fn transmission_started(&mut self, transmission_started: TransmissionStarted);
    /// MessageToSendPort::transmissionRefused.
    fn transmission_refused(&mut self, transmission_refused: TransmissionRefused);
}

/// Transmit::hashedCallsignsPort (~WstxReceive::HashedCallsignsPort), its out item.
pub trait ReceiveSeam: Send {
    /// HashedCallsignsPort::packedText.
    fn packed_text(&mut self, packed_text: PackedText);
}

/// Transmit::transmitterSlicePort and transmissionAudioPort, the station's own ends of the
/// connections. The calls come in the order in which the things happen.
pub trait TransmitterTwinSeam: Send {
    /// A change of TransmitterSlicePort::transmitterNeed, with the new value; every change comes,
    /// also one that the next takes back at once ('CL-009-17').
    fn transmitter_need_changed(&mut self, transmitter_need: Option<TransmitterNeed>);
    /// TransmitterSlicePort::requestTransmitter.
    fn request_transmitter(&mut self, request_transmitter: RequestTransmitter);
    /// TransmitterSlicePort::releaseTransmitter.
    fn release_transmitter(&mut self, release_transmitter: ReleaseTransmitter);
    /// TransmissionAudioPort::waveform.
    fn waveform(&mut self, waveform: Waveform);
    /// TransmissionAudioPort::tone.
    fn tone(&mut self, tone: Tone);
    /// TransmissionAudioPort::haltAudio.
    fn halt_audio(&mut self, halt_audio: HaltAudio);
}

/// Transmit::sentMessagePort (SentMessagePort).
pub trait RxFrequencySeam: Send {
    /// SentMessagePort::sentMessage.
    fn sent_message(&mut self, sent_message: Message);
}
