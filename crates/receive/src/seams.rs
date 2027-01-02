//! The CodeSeams of Receive: its ports, the attributes the OwnStation binds, the passed time and
//! the pace of its decoder.
//!
//! The filler of a seam calls no operation of Receive while Receive calls it: an item whose
//! reader reads Receive is handed on after the call.

use crate::message::DecodedMessage;
use crate::neighbours::{
    Activity, BandTiming, ClockCorrectionMs, ClockCorrectionRequest, CurrentTimeMs, DecodeDepth,
    OperatingMode, PeriodParity,
};
use crate::port::{
    APrioriContext, DetailedSpectrumRow, FT8DecoderRun, NewSource, PeriodDecoded, SpectrumRow,
};

/// Receive::sliceAudioPort (~WsjtRustRadioController::SliceAudioPort), its attributes.
pub trait SliceAudioSeam {
    fn audio_ready(&self) -> bool;
    /// SliceAudioPort::actualDialFrequency.
    fn actual_dial_frequency_hz(&self) -> Option<f64>;
}

/// The attributes of SliceAudioSeam, whose changes Receive is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SliceAudioAttribute {
    AudioReady,
    ActualDialFrequency,
}

/// Receive::receiveShackTimePort (~WsjtRustShackTime::ReceiveShackTimePort), the OwnStation's own
/// end of the connection.
pub trait ShackTimeSeam {
    /// ReceiveShackTimePort::currentTimeMs and clockCorrection, read now, both of one moment.
    /// Receive has the PC clock's time of day from no other place: it is the first less the
    /// second.
    fn read(&self) -> ShackTimeReading;
    fn band_timing(&mut self, band_timing: BandTiming);
    fn clock_correction_request(&mut self, request: ClockCorrectionRequest);
}

/// The out attributes of WsjtRustShackTime::ReceiveShackTimePort at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShackTimeReading {
    /// currentTimeMs.
    pub current_time: CurrentTimeMs,
    pub clock_correction: ClockCorrectionMs,
}

/// Receive::settingsPort (~WsjtRustSettings::SettingsPort). Receive reads each when it needs it.
pub trait SettingsSeam {
    /// SettingsPort::callsign; empty: the shack has none.
    fn callsign(&self) -> String;
    fn enable_ap(&self) -> bool;
    fn decode_depth(&self) -> DecodeDepth;
    /// SettingsPort::displaySettings, its flatten.
    fn flatten(&self) -> bool;
}

/// The attributes of Receive the OwnStation binds (WsjtRustShack, the OwnStation's binds of
/// receive).
pub trait StationSeam {
    fn operating_mode(&self) -> OperatingMode;
    fn activity_in_force(&self) -> Activity;
    fn transmit_allowed(&self) -> bool;
    fn auto_on(&self) -> bool;
    fn own_parity(&self) -> PeriodParity;
    fn last_transmission_start_ms(&self) -> Option<i64>;
    /// Receive::txOffset.
    fn tx_offset_hz(&self) -> f64;
    fn on_air(&self) -> bool;
    fn latest_start_pct(&self) -> i64;
}

/// The attributes of StationSeam whose changes Receive is told. It reads the others when it
/// needs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationAttribute {
    OperatingMode,
    TransmitAllowed,
    OwnParity,
    LastTransmissionStartMs,
    OnAir,
}

/// Receive::qsoReceivePort (QSOReceivePort), its in attribute.
pub trait QsoSeam {
    fn a_priori_context(&self) -> APrioriContext;
}

/// What the OwnStation's band picture is given: the items and the attribute of
/// Receive::decodingPort (DecodingPort), and Receive::decoderRunInWork, to which the OwnStation
/// binds StationStatus::decoding. The calls come in the order in which the things happen.
pub trait BandPictureSeam {
    /// A change of DecodingPort::receiveReady, with the new value.
    fn receive_ready_changed(&mut self, receive_ready: bool);
    /// A change of Receive::decoderRunInWork, with the new value: true for each DecoderRun
    /// before its first message, and false after its last one and before the true of the next.
    fn decoder_run_in_work_changed(&mut self, decoder_run_in_work: bool);
    fn new_source(&mut self, new_source: NewSource);
    fn decoded_message(&mut self, decoded_message: DecodedMessage);
    fn period_decoded(&mut self, period_decoded: PeriodDecoded);
}

/// Receive::receiveWaterfallPort (ReceiveWaterfallPort), its out items.
pub trait WaterfallSeam {
    fn spectrum_row(&mut self, spectrum_row: SpectrumRow);
    fn detailed_spectrum_row(&mut self, detailed_spectrum_row: DetailedSpectrumRow);
}

/// The TimeThatHasPassed, in ms from an origin of its own. It never goes back, and no change
/// of the PC clock or of the shack time moves it. The time the PC sleeps counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PassedTimeMs(pub i64);

/// A clock adjustment must not change a stall deadline, level measurement,
/// CQ-only interval, observation window or pending dial sample.
pub trait PassedTimeSeam {
    /// The passed time, read now. After the PC has slept it has gone on by the time of the sleep.
    fn read(&self) -> PassedTimeMs;
}

/// The pace at which the PC lets the decoder go on. The SysmlModel has no port or part for it.
/// OperatingSystemDecoderPace fills it, which never holds it.
pub trait DecoderPaceSeam: Send + Sync {
    /// The DecoderRun is at `step` and goes on when the call returns. Ordered comes on the thread
    /// that calls Receive, and the filler returns from it at once. Every other point comes on the
    /// decoder's thread, and Receive waits for it in no operation: while it holds before EndGiven,
    /// the DecoderRun stays in work and gives nothing, until Receive restarts the decoder. A call
    /// of a decoder that was restarted or dropped may still hold; what follows it reaches
    /// nobody.
    fn reached(&self, step: DecoderStep);
}

/// Where the decoder is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DecoderStep {
    /// The DecoderRun's period start on the shack time.
    pub period_start_ms: i64,
    /// Which FT8 DecoderRun it is; none in FT4.
    pub ft8_decoder_run: Option<FT8DecoderRun>,
    /// The point in the DecoderRun.
    pub point: DecoderPoint,
}

/// The points of a DecoderRun: its order by Receive, then those at which the decoder asks for its
/// pace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecoderPoint {
    /// Receive orders the DecoderRun, and the decoder's thread cannot have taken it yet. EndGiven
    /// follows for each, unless the PC gives the decoder no thread.
    Ordered,
    /// The decoder's thread has taken the DecoderRun, and nothing of it is decoded.
    Begun,
    /// A message has been given to Receive, and the halt point of its candidate is not reached.
    MessageGiven,
    /// A halt point of 'CL-007-03'. Only after the call does the decoder see whether a time
    /// limit or a withdrawal ends the DecoderRun there.
    HaltPoint,
    /// The DecoderRun is over, and its end is not given.
    BeforeEnd,
    /// The end of the DecoderRun has been given: the next operation of Receive takes it. While
    /// the call holds, only the next DecoderRun waits. It comes also where Receive has restarted
    /// or dropped the decoder before; the end then reaches nobody.
    EndGiven,
}
