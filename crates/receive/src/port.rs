//! The definitions of WstxReceive that cross the ports of Receive.

use crate::neighbours::{OperatingMode, PeriodParity};

/// WstxReceive::PeriodDecoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PeriodDecoded {
    /// periodStartMs.
    pub period_start_ms: i64,
    /// firstNumber.
    pub first_number: u32,
    /// nextNumber.
    pub next_number: u32,
    /// complete.
    pub complete: bool,
    /// transmitPeriod.
    pub transmit_period: bool,
    /// decodedLate.
    pub decoded_late: bool,
}

/// WstxReceive::NewSource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NewSource;

/// WstxReceive::FT8DecoderRun.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FT8DecoderRun {
    /// first.
    First,
    /// second.
    Second,
    /// final.
    Final,
}

/// WstxReceive::SetRxOffset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetRxOffset {
    /// frequency.
    pub frequency_hz: f64,
}

/// WstxReceive::APrioriContext.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct APrioriContext {
    /// otherCallsign.
    pub other_callsign: Option<String>,
    /// otherGrid.
    pub other_grid: Option<String>,
    /// step: WSJT-X's nQSOProgress, 0 to 5.
    pub step: u8,
    /// qsoActive.
    pub qso_active: bool,
}

/// WstxReceive::ReceiveNotReady.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReceiveNotReady {
    /// noSliceAudio.
    NoSliceAudio,
}

/// WstxReceive::LevelMark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelMark {
    /// low.
    Low,
    /// high.
    High,
}

/// WstxReceive::SpectrumRow.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpectrumRow {
    /// firstSample.
    pub first_sample: u64,
    /// levels, in dB above -120 dBFS, 0 to 120.
    pub levels: [u8; 128],
    /// transmitPeriod.
    pub transmit_period: bool,
}

/// WstxReceive::DetailedSpectrumRow.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DetailedSpectrumRow {
    /// firstSample.
    pub first_sample: u64,
    /// levels, in dB above -120 dBFS, 0 to 120.
    pub levels: [u8; 1024],
    /// transmitPeriod.
    pub transmit_period: bool,
    /// periodStartMs.
    pub period_start_ms: i64,
}

/// WstxReceive::FreeSlotStatus.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FreeSlotStatus {
    /// operatingMode.
    pub operating_mode: OperatingMode,
    /// judgedParity.
    pub judged_parity: PeriodParity,
    /// slots.
    pub slots: Vec<FreeSlot>,
    /// gridOffsets.
    pub grid_offsets: Vec<FreeSlotGridOffset>,
}

/// WstxReceive::FreeSlot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FreeSlot {
    /// loHz.
    pub lo_hz: i64,
    /// hiHz.
    pub hi_hz: i64,
}

/// WstxReceive::FreeSlotGridOffset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FreeSlotGridOffset {
    /// txOffsetHz.
    pub tx_offset_hz: i64,
    /// levelDb.
    pub level_db: Option<i32>,
    /// decoded.
    pub decoded: bool,
}

/// WstxReceive::HashedCallsignTable. It has no `==`, because the order of its entries means
/// nothing.
#[derive(Debug, Clone)]
pub struct HashedCallsignTable {
    /// hashedCallsigns, at most one for each hash_bits and hash_value.
    pub hashed_callsigns: Vec<HashedCallsign>,
}

/// WstxReceive::HashedCallsign: the callsign found by one hash. Its hash_bits and hash_value are
/// those of a CallsignField with that hash.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HashedCallsign {
    /// hashBits: 10, 12 or 22.
    pub hash_bits: u32,
    /// hashValue.
    pub hash_value: u32,
    /// callsign.
    pub callsign: String,
}

/// WstxReceive::PackedText.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PackedText {
    /// text.
    pub text: String,
}
