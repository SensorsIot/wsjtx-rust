//! What a decoder run is made with, and what it gives.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::callsign_table::{CallsignTable, SHORTEST_CALLSIGN};
use crate::message::{MessageFamily, PayloadFields};
use crate::neighbours::{Activity, DecodeDepth, OperatingMode};
use crate::pack::learn_packed;
use crate::payload::Payload;
use crate::port::FT8DecoderRun;
use crate::unpack::{unpack, KnownCallsigns, Unpacked};

/// The samples of a second of the audio the decoder takes.
pub const SAMPLE_RATE: usize = 12_000;

/// The least root mean square of the audio, full scale 32768, at which WSJT-X decodes.
const LEAST_AUDIO_RMS: f64 = 0.5;

/// The samples over which WSJT-X reckons that root mean square, in both OperatingModes.
const RMS_SAMPLES: f64 = 180_000.0;

/// Match the '?' in WSJT-X's decoder_callbacks.f90 so a doubtful AP message
/// cannot be reported to PSK Reporter as a reliable reception.
const DOUBTFUL_QUALITY: f64 = 0.17;

/// The a-priori knowledge of a decoder run ('CL-010-26').
#[derive(Debug, Clone, PartialEq)]
pub struct Knowledge {
    /// The shack's callsign; empty without one.
    pub own_callsign: String,
    /// The callsign of the QSO's other station; empty without one.
    pub other_callsign: String,
    /// His grid locator; empty without one.
    pub other_grid: String,
    /// The step, 0 to 5.
    pub step: u8,
    /// The Rx offset.
    pub rx_offset_hz: f64,
    /// The Tx offset.
    pub tx_offset_hz: f64,
    /// Enable AP.
    pub enable_ap: bool,
    /// Decode depth.
    pub depth: DecodeDepth,
    /// The activity in force.
    pub activity: Activity,
    pub cq_only: bool,
}

impl Knowledge {
    /// The callsigns the unpacker knows.
    pub fn callsigns(&self) -> KnownCallsigns<'_> {
        KnownCallsigns {
            own: &self.own_callsign,
            other: &self.other_callsign,
        }
    }

    /// The shack's callsign, where it is long enough for the decoder.
    pub fn own(&self) -> Option<&str> {
        usable(&self.own_callsign)
    }

    /// The other station's callsign, where it is long enough for the decoder.
    pub fn other(&self) -> Option<&str> {
        usable(&self.other_callsign)
    }
}

fn usable(callsign: &str) -> Option<&str> {
    (callsign.len() >= SHORTEST_CALLSIGN).then_some(callsign)
}

/// One decoder run ('CL-007-01').
#[derive(Debug, Clone)]
pub struct DecoderRun {
    /// The period start on the shack time.
    pub period_start_ms: i64,
    /// Counts the sources: another one has another audio.
    pub source: u64,
    /// The OperatingMode, and in FT8 which of its decoder runs it is.
    pub kind: RunKind,
    /// The samples from the period start on, full scale 32768; after them there is silence.
    pub samples: Vec<i16>,
    /// The a-priori knowledge.
    pub knowledge: Knowledge,
}

/// The kinds of decoder runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    /// Of FT8.
    Ft8(FT8DecoderRun),
    /// Of FT4.
    Ft4,
}

impl RunKind {
    /// The OperatingMode.
    pub fn operating_mode(self) -> OperatingMode {
        match self {
            Self::Ft8(_) => OperatingMode::Ft8,
            Self::Ft4 => OperatingMode::Ft4,
        }
    }

    /// Which FT8 decoder run it is.
    pub fn ft8_decoder_run(self) -> Option<FT8DecoderRun> {
        match self {
            Self::Ft8(run) => Some(run),
            Self::Ft4 => None,
        }
    }
}

impl DecoderRun {
    /// Whether the audio is loud enough for WSJT-X to decode it.
    pub fn has_audio(&self) -> bool {
        let power: f64 = self.samples.iter().map(|&s| f64::from(s).powi(2)).sum();
        (power / RMS_SAMPLES).sqrt() >= LEAST_AUDIO_RMS
    }
}

/// A message a decoder run gives.
#[derive(Debug, Clone, PartialEq)]
pub struct RunMessage {
    /// The text.
    pub text: String,
    /// The family.
    pub family: MessageFamily,
    /// The fields.
    pub fields: Option<PayloadFields>,
    /// The signal-to-noise ratio.
    pub snr_db: i32,
    /// The start of the signal less its nominal start.
    pub dt_s: f64,
    /// The frequency of its lowest tone.
    pub frequency_hz: f64,
    /// The a-priori type; none without the knowledge.
    pub a_priori: Option<u8>,
    /// Whether the message is in doubt.
    pub low_confidence: bool,
}

/// What the decoder found out about a signal besides its message bits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalValues {
    /// The signal-to-noise ratio, rounded.
    pub snr_db: i32,
    /// The start of the signal less its nominal start.
    pub dt_s: f64,
    /// The frequency of its lowest tone.
    pub frequency_hz: f64,
    /// The a-priori type.
    pub a_priori: Option<u8>,
    /// WSJT-X's quality, 1 at best.
    pub quality: f64,
}

impl RunMessage {
    /// The message of a signal.
    pub fn new(unpacked: Unpacked, values: SignalValues) -> Self {
        Self {
            text: unpacked.text,
            family: unpacked.family,
            fields: unpacked.fields,
            snr_db: values.snr_db,
            dt_s: values.dt_s,
            frequency_hz: values.frequency_hz,
            a_priori: values.a_priori,
            low_confidence: values.a_priori.is_some() && values.quality < DOUBTFUL_QUALITY,
        }
    }
}

/// WSJT-X's quality of a codeword found.
pub fn quality(hard_errors: u32, distance: f32) -> f64 {
    1.0 - (f64::from(hard_errors) + f64::from(distance)) / 60.0
}

/// Whom a decoder run gives its messages, and who ends it before its end.
pub trait RunHost {
    /// Takes a message.
    fn give(&mut self, message: RunMessage);
    /// The decoder run is at a halt point; true ends it there.
    fn halts(&mut self) -> bool;
}

/// The callsigns of the station, shared by its decoder and by what it transmits.
#[derive(Debug, Clone, Default)]
pub struct SharedCallsigns(Arc<Mutex<Callsigns>>);

#[derive(Debug, Clone, Default)]
struct Callsigns {
    table: CallsignTable,
    /// A decoder run has learned the shack's callsign by itself ('CL-024-01').
    own_learned: bool,
}

impl SharedCallsigns {
    fn lock(&self) -> MutexGuard<'_, Callsigns> {
        // No operation leaves the table half changed.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The table as it stands.
    pub fn table(&self) -> CallsignTable {
        self.lock().table.clone()
    }

    /// A copy of the callsigns that this one does not share.
    pub fn parted(&self) -> Self {
        Self(Arc::new(Mutex::new(self.lock().clone())))
    }

    /// Learns a callsign.
    pub fn learn(&self, callsign: &str, own_callsign: &str) {
        self.lock().table.learn(callsign, own_callsign);
    }

    /// Learns the shack's callsign by itself, the first time only.
    pub fn learn_own(&self, knowledge: &Knowledge) {
        self.lock().learn_own(knowledge);
    }

    /// Packs a text and learns its callsigns.
    pub fn learn_packed(&self, text: &str, own_callsign: &str) -> Option<Payload> {
        learn_packed(text, &mut self.lock().table, own_callsign)
    }

    /// The message of 77 bits a decoder run has received; learns its callsigns.
    pub fn unpack(&self, payload: Payload, knowledge: &Knowledge) -> Option<Unpacked> {
        let mut callsigns = self.lock();
        callsigns.learn_own(knowledge);
        let unpacked = unpack(payload, &callsigns.table, knowledge.callsigns())?;
        if let Some(callsign) = &unpacked.learned {
            callsigns.table.learn(callsign, &knowledge.own_callsign);
        }
        Some(unpacked)
    }
}

impl Callsigns {
    fn learn_own(&mut self, knowledge: &Knowledge) {
        if self.own_learned {
            return;
        }
        if let Some(own) = knowledge.own() {
            self.own_learned = true;
            self.table.learn(own, own);
        }
    }
}
