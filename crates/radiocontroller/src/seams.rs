//! The CodeSeams of RadioController to its neighbours: the out items of its ports and the values
//! its twins bind at theirs, and the time of day.
//!
//! The radio controller runs on the radio's thread, so that a key is released within its
//! deadline whatever else runs. So no seam reads a value of a neighbour on another thread: each
//! change comes to the radio controller with its value, in the order of the changes, and every
//! seam is `Send`. The filler of a seam calls no operation of RadioController while
//! RadioController calls it, and it does not wait: an item is handed on after the call.

use wstx_receive::AudioBlock;
use wstx_settings::{SaveShack, StationLetter};
use wstx_shacktime::TimeOfDayMs;
use wstx_transmit::{AudioEnded, AudioStarted, TransmitterRefused};

use crate::port::{HaltCauseSeen, SliceLostQuestion};

/// The ends of TransmitterTwin::transmitterSlicePort and transmissionAudioPort at the transmit of
/// the station `letter`.
pub trait TransmitSeam: Send {
    /// A change of TransmitterSlicePort::approved or shiftHz, with both values. An approval taken
    /// back comes as `transmitter_refused` alone.
    fn approval_changed(&mut self, letter: StationLetter, approved: bool, shift_hz: i64);
    /// TransmitterSlicePort::transmitterRefused.
    fn transmitter_refused(
        &mut self,
        letter: StationLetter,
        transmitter_refused: TransmitterRefused,
    );
    /// TransmissionAudioPort::audioStarted.
    fn audio_started(&mut self, letter: StationLetter, audio_started: AudioStarted);
    /// TransmissionAudioPort::audioEnded.
    fn audio_ended(&mut self, letter: StationLetter, audio_ended: AudioEnded);
}

/// The out attributes of SliceAudioPort, all of one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliceAudioValues {
    /// sliceLive.
    pub slice_live: bool,
    /// audioReady.
    pub audio_ready: bool,
    /// actualDialFrequency.
    pub actual_dial_frequency_hz: Option<f64>,
}

/// The ends of SliceTwin::sliceAudioPort at the receive of the station `letter`.
pub trait ReceiveSeam: Send {
    /// A change of the attributes of SliceAudioPort. It comes in order with the audio blocks, so
    /// that a block is of the dial frequency given before it.
    fn slice_audio_changed(&mut self, letter: StationLetter, values: SliceAudioValues);
    /// SliceAudioPort::audioBlock.
    fn audio_block(&mut self, letter: StationLetter, audio_block: AudioBlock);
}

/// RadioController::radioHaltPort (RadioHaltPort), its out item.
pub trait ShackSeam: Send {
    /// RadioHaltPort::haltCauseSeen.
    fn halt_cause_seen(&mut self, halt_cause_seen: HaltCauseSeen);
}

/// RadioController::radioControllerPort (RadioControllerPort), its out item.
pub trait ShackUISeam: Send {
    /// RadioControllerPort::sliceLostQuestion.
    fn slice_lost_question(&mut self, slice_lost_question: SliceLostQuestion);
}

/// RadioController::settingsPort (~WstxSettings::SettingsPort), its request. The answer comes
/// through RadioController::settings_answer.
pub trait SettingsSeam: Send {
    /// SettingsPort::saveShack.
    fn save_shack(&mut self, save_shack: SaveShack);
}

/// SliceTwin::sliceTwinTimePort (~WstxShackTime::SliceTwinTimePort).
pub trait SliceTwinTimeSeam: Send {
    /// SliceTwinTimePort::timeOfDayMs, read now.
    fn time_of_day(&self) -> TimeOfDayMs;
}
