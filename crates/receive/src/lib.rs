//! WsjtRustReceive::Receive.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod a_priori;
mod callsign_table;
mod code;
mod code_tables;
mod decoder;
mod decoder_run;
mod dial;
mod exchange_tables;
mod fft;
mod free_slots;
mod ft4;
mod ft8;
mod level;
mod limits;
mod math;
mod message;
mod neighbours;
mod operating_system;
mod pack;
mod part;
mod payload;
mod period;
mod port;
mod rhythm;
mod rows;
mod seams;
mod shack_clock;
mod soft_bits;
mod stations;
mod timing;
mod transmission;
mod transmitted;
mod unpack;
mod waveform;

pub use limits::{
    audio_range, coarse_rule, cq_only_rule, decoder_run_schedule, decoder_window, estimate_limits,
    free_slot_limits, free_slot_range, level_marks, operating_mode_figures, receive_level_scale,
    reception_report_limits, rx_offset_range, transmit_periods,
};
pub use message::{
    CallsignField, CallsignFieldKind, DXpeditionFields, DecodedMessage, EuVHFFields,
    FieldDayFields, FreeTextFields, MessageFamily, NonstandardFields, PayloadFields,
    RTTYRoundupFields, StandardFields, TelemetryFields,
};
pub use neighbours::{
    Activity, AudioBlock, BandTiming, ClockCorrectionMs, ClockCorrectionRequest, CurrentTimeMs,
    DecodeDepth, OperatingMode, PeriodParity, QSOExchange, QSOExchangeKind, TimingEvidence,
};
pub use operating_system::{OperatingSystemDecoderPace, OperatingSystemPassedTime};
pub use part::{Receive, ReceiveSeams};
pub use port::{
    APrioriContext, DetailedSpectrumRow, FT8DecoderRun, FreeSlot, FreeSlotGridOffset,
    FreeSlotStatus, HashedCallsign, HashedCallsignTable, LevelMark, NewSource, PackedText,
    PeriodDecoded, ReceiveNotReady, SetRxOffset, SpectrumRow,
};
pub use seams::{
    BandPictureSeam, DecoderPaceSeam, DecoderPoint, DecoderStep, PassedTimeMs, PassedTimeSeam,
    QsoSeam, SettingsSeam, ShackTimeReading, ShackTimeSeam, SliceAudioAttribute, SliceAudioSeam,
    StationAttribute, StationSeam, WaterfallSeam,
};
pub use transmission::{pack_text, tones, waveform, PackedMessage, MESSAGE_BITS};
