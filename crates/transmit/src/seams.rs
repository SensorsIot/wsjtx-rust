//! The CodeSeams of Transmit: the out items of its ports, the shack time and the passed time.
//!
//! Transmit runs on the radio thread and its station on another (the crate's doc). So no seam reads
//! a value of the station: each change comes to Transmit with its value, in the order of the
//! changes. The filler of a seam calls no operation of Transmit while Transmit calls it, and it
//! does not wait: an item is handed on after the call.

use wsjt_rust_qso::{Message, TransmissionCompleted, TransmissionStarted};
use wsjt_rust_receive::{OperatingSystemPassedTime, PackedText, PassedTimeMs};
use wsjt_rust_shacktime::TxBeginValues;

use crate::port::{
    HaltAudio, ReleaseTransmitter, RequestTransmitter, Tone, TransmitEnded, TransmitStarted,
    TransmitterNeed, Waveform,
};

/// Transmit::txBeginPort (~WsjtRustShackTime::TxBeginPort).
pub trait ShackTimeSeam {
    /// The values of TxBeginPort, read now, all of one moment.
    fn read(&self) -> TxBeginValues;
}

/// The passed time of the waits that no change of the PC clock or of the shack time moves
/// ('CL-009-02', 'CL-009-03', 'CL-111-06'). The SysmlModel has no port or part for it.
/// OperatingSystemPassedTime fills it.
pub trait PassedTimeSeam {
    /// The passed time, read now.
    fn read(&self) -> PassedTimeMs;
}

impl PassedTimeSeam for OperatingSystemPassedTime {
    fn read(&self) -> PassedTimeMs {
        wsjt_rust_receive::PassedTimeSeam::read(self)
    }
}

/// Transmit::messageToSendPort (~WsjtRustQSO::MessageToSendPort), its out items.
pub trait QsoSeam {
    fn transmission_started(&mut self, transmission_started: TransmissionStarted);
    /// One for each transmission that has gone out to its end, and none for one that was cut off
    /// ('CL-009-03').
    fn transmission_completed(&mut self, transmission_completed: TransmissionCompleted);
}

/// Transmit::hashedCallsignsPort (~WsjtRustReceive::HashedCallsignsPort), its out item.
pub trait ReceiveSeam {
    fn packed_text(&mut self, packed_text: PackedText);
}

/// Transmit::transmitterSlicePort and transmissionAudioPort, the station's own ends of the
/// connections. The calls come in the order in which the things happen.
pub trait TransmitterTwinSeam {
    /// A change of TransmitterSlicePort::transmitterNeed, with the new value; every change comes,
    /// also one that the next takes back at once ('CL-009-17').
    fn transmitter_need_changed(&mut self, transmitter_need: Option<TransmitterNeed>);
    fn request_transmitter(&mut self, request_transmitter: RequestTransmitter);
    /// TransmitterSlicePort::releaseTransmitter. Every halt gives one, also when transmit holds
    /// nothing ('CL-009-16').
    fn release_transmitter(&mut self, release_transmitter: ReleaseTransmitter);
    fn waveform(&mut self, waveform: Waveform);
    fn tone(&mut self, tone: Tone);
    fn halt_audio(&mut self, halt_audio: HaltAudio);
}

/// Transmit::sentMessagePort (SentMessagePort).
pub trait RxFrequencySeam {
    fn sent_message(&mut self, sent_message: Message);
}

/// Transmit::journalPort (TransmitJournalPort).
pub trait JournalSeam {
    fn transmit_started(&mut self, transmit_started: TransmitStarted);
    fn sent_message(&mut self, sent_message: Message);
    /// Exactly one for each transmission due, each tune switched on and each level finding asked
    /// for ('CL-111-12').
    fn transmit_ended(&mut self, transmit_ended: TransmitEnded);
}
