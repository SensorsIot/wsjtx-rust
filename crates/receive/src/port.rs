//! The definitions of WsjtRustReceive that cross the ports of Receive.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PeriodDecoded {
    pub period_start_ms: i64,
    pub first_number: u32,
    pub next_number: u32,
    pub complete: bool,
    pub transmit_period: bool,
    pub decoded_late: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NewSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FT8DecoderRun {
    First,
    Second,
    Final,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetRxOffset {
    /// frequency.
    pub frequency_hz: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct APrioriContext {
    pub other_callsign: Option<String>,
    pub other_grid: Option<String>,
    /// step: WSJT-X's nQSOProgress, 0 to 5.
    pub step: u8,
    pub qso_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReceiveNotReady {
    NoSliceAudio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelMark {
    Low,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpectrumRow {
    pub first_sample: u64,
    /// levels, in dB above -120 dBFS, 0 to 120.
    pub levels: [u8; 128],
    pub transmit_period: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DetailedSpectrumRow {
    pub first_sample: u64,
    /// levels, in dB above -120 dBFS, 0 to 120.
    pub levels: [u8; 1024],
    pub transmit_period: bool,
    pub period_start_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FreeSlotStatus {
    pub slots: Vec<FreeSlot>,
    pub grid_offsets: Vec<FreeSlotGridOffset>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FreeSlot {
    pub lo_hz: i64,
    pub hi_hz: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FreeSlotGridOffset {
    pub tx_offset_hz: i64,
    pub level_db: Option<i32>,
    pub decoded: bool,
}

/// WsjtRustReceive::HashedCallsignTable. It has no `==`, because the order of its entries means
/// nothing.
#[derive(Debug, Clone)]
pub struct HashedCallsignTable {
    /// hashedCallsigns, at most one for each hash_bits and hash_value.
    pub hashed_callsigns: Vec<HashedCallsign>,
}

/// WsjtRustReceive::HashedCallsign: the callsign found by one hash. Its hash_bits and hash_value
/// are those of a CallsignField with that hash.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HashedCallsign {
    /// hashBits: 10, 12 or 22.
    pub hash_bits: u32,
    pub hash_value: u32,
    pub callsign: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PackedText {
    pub text: String,
}
