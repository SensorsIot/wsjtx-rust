//! WstxReceive::Receive: the part, its CodeSeams filled, the items it takes and the values it
//! gives.

use std::sync::Arc;

use crate::neighbours::AudioBlock;
use crate::port::{
    FreeSlotStatus, HashedCallsignTable, LevelMark, PackedText, ReceiveNotReady, SetRxOffset,
};
use crate::seams::{
    BandPictureSeam, DecoderPaceSeam, PassedTimeSeam, QsoSeam, SettingsSeam, ShackTimeSeam,
    SliceAudioAttribute, SliceAudioSeam, StationAttribute, StationSeam, WaterfallSeam,
};

/// The ports, the bound attributes and the PC's means of WstxReceive::Receive, filled by the
/// entry point.
pub struct ReceiveSeams {
    /// Receive::sliceAudioPort, its attributes.
    pub slice_audio: Box<dyn SliceAudioSeam>,
    /// Receive::receiveShackTimePort.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// Receive::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// The attributes of Receive the station binds.
    pub station: Box<dyn StationSeam>,
    /// Receive::qsoReceivePort, its in attribute.
    pub qso: Box<dyn QsoSeam>,
    /// Receive::decodingPort, and Receive::decoderRunInWork as the band picture reads it.
    pub band_picture: Box<dyn BandPictureSeam>,
    /// Receive::receiveWaterfallPort, its out items.
    pub waterfall: Box<dyn WaterfallSeam>,
    /// The passed time; in the product an OperatingSystemPassedTime.
    pub passed_time: Box<dyn PassedTimeSeam>,
    /// The pace of the decoder; in the product OperatingSystemDecoderPace.
    pub decoder_pace: Arc<dyn DecoderPaceSeam>,
}

/// WstxReceive::Receive. Each station has one of its own.
///
/// The entry point calls its operations one after the other, and none of them waits for the
/// decoder, which works on a thread of its own. It calls `run` again and again, at most
/// RUN_INTERVAL_MS apart, also while the station is not active. Any operation may come first
/// after a longer time, as after a sleep of the PC, and after a move of the PC clock.
///
/// Receive takes up what its decoder has given, messages and ends, in `run` and in `audio_block`
/// only, before anything else the call brings. A decoder run is in work until its end is taken
/// up, and a message comes at the moment it is taken up.
///
/// The entry point tells Receive each change of an attribute that SliceAudioAttribute,
/// StationAttribute or `a_priori_context_changed` names, once the seam gives the new value and
/// before the next change or item. Receive takes the values the seams give at `new` without
/// being told.
///
/// What a call gives its readers goes out through the seams during the call. The shack's end
/// comes to it as its drop, which does not wait for the decoder either.
pub struct Receive {
    _seams: ReceiveSeams,
}

impl Receive {
    /// The longest time between two calls of `run`.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// WstxReceive::Receive at the shack's start. `stored_rx_offset_hz` is the rxOffset of the
    /// station's StationRecord, none without one ('CL-006-10', 'CL-045-01').
    pub fn new(seams: ReceiveSeams, stored_rx_offset_hz: Option<i64>) -> Self {
        let _ = (seams, stored_rx_offset_hz);
        todo!()
    }

    /// Does what the decoder and then what the clocks have brought since the last call.
    pub fn run(&mut self) {
        todo!()
    }

    /// Receive::sliceAudioPort.audioBlock. Receive takes the block in the call.
    pub fn audio_block(&mut self, audio_block: AudioBlock) {
        let _ = audio_block;
        todo!()
    }

    /// A change of an attribute of Receive::sliceAudioPort.
    pub fn slice_audio_changed(&mut self, changed: SliceAudioAttribute) {
        let _ = changed;
        todo!()
    }

    /// A change of an attribute of Receive the station binds.
    pub fn station_changed(&mut self, changed: StationAttribute) {
        let _ = changed;
        todo!()
    }

    /// A change of Receive::qsoReceivePort.aPrioriContext.
    pub fn a_priori_context_changed(&mut self) {
        todo!()
    }

    /// Receive::qsoReceivePort.setRxOffset.
    pub fn set_rx_offset_by_qso(&mut self, set_rx_offset: SetRxOffset) {
        let _ = set_rx_offset;
        todo!()
    }

    /// Receive::receiveWaterfallPort.setRxOffset.
    pub fn set_rx_offset_by_waterfall(&mut self, set_rx_offset: SetRxOffset) {
        let _ = set_rx_offset;
        todo!()
    }

    /// Receive::hashedCallsignsPort.packedText.
    pub fn packed_text(&mut self, packed_text: PackedText) {
        let _ = packed_text;
        todo!()
    }

    /// Receive::receiveReady.
    pub fn receive_ready(&self) -> bool {
        todo!()
    }

    /// Receive::notReadyReason.
    pub fn not_ready_reason(&self) -> Option<ReceiveNotReady> {
        todo!()
    }

    /// Receive::decoderRunInWork.
    pub fn decoder_run_in_work(&self) -> bool {
        todo!()
    }

    /// Receive::rxOffset, in whole Hz.
    pub fn rx_offset_hz(&self) -> i64 {
        todo!()
    }

    /// Receive::qsoReceivePort.actualDialFrequency.
    pub fn actual_dial_frequency_hz(&self) -> Option<f64> {
        todo!()
    }

    /// Receive::receiveLevelDb.
    pub fn receive_level_db(&self) -> Option<i32> {
        todo!()
    }

    /// Receive::levelMark.
    pub fn level_mark(&self) -> Option<LevelMark> {
        todo!()
    }

    /// Receive::freeSlotStatus, of the latest build.
    pub fn free_slot_status(&self) -> Option<&FreeSlotStatus> {
        todo!()
    }

    /// Receive::hashedCallsignTable.
    pub fn hashed_callsign_table(&self) -> HashedCallsignTable {
        todo!()
    }
}
