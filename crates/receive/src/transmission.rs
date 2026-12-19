//! The transmission of a text (Protocol.md 1.8 and part 2), made with the decoder's own code: the
//! text packed into its message bits, their tones and the waveform.

use crate::callsign_table::CallsignTable;
use crate::code::encode;
use crate::ft4::SCRAMBLING;
use crate::message::MessageFamily;
use crate::neighbours::OperatingMode;
use crate::pack::pack;
use crate::payload::Payload;
use crate::port::HashedCallsignTable;
use crate::unpack::{unpack, KnownCallsigns};
use crate::waveform::{ft4_tones, ft8_tones, Keying};

#[cfg(test)]
mod tests;

/// The bits of a message.
pub const MESSAGE_BITS: usize = 77;

/// A text as WSJT-X's packer packs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedMessage {
    /// The text that goes on the air, each hashed callsign in angle brackets.
    pub text: String,
    /// The family the text is packed as.
    pub family: MessageFamily,
    /// The message bits, bit 1 first, for FT4 before the scrambling.
    pub bits: [bool; MESSAGE_BITS],
}

/// Packs a text with the table of hashed callsigns as it is before this message; None where the
/// text cannot be encoded. Only the first 37 characters count, and a text that fits no other
/// family goes out as the first 13 characters of it.
pub fn pack_text(text: &str, table: &HashedCallsignTable) -> Option<PackedMessage> {
    let mut table = CallsignTable::of(table);
    let packed = pack(text, &table)?;
    for callsign in &packed.learned {
        table.learn(callsign, "");
    }
    let unpacked = unpack(packed.payload, &table, KnownCallsigns::default())?;
    Some(PackedMessage {
        text: unpacked.text,
        family: unpacked.family,
        bits: packed.payload.bits(),
    })
}

/// The tones of message bits from the first sync symbol to the last: 79 from 0 to 7 in FT8, 103
/// from 0 to 3 in FT4, whose two ramp symbols only the waveform has.
pub fn tones(operating_mode: OperatingMode, bits: &[bool; MESSAGE_BITS]) -> Vec<u8> {
    let payload = Payload::from_bits(bits);
    let tones = match operating_mode {
        OperatingMode::Ft8 => ft8_tones(&encode(payload)).to_vec(),
        OperatingMode::Ft4 => ft4_tones(&encode(Payload(payload.0 ^ SCRAMBLING.0))).to_vec(),
    };
    tones.into_iter().map(|tone| tone as u8).collect()
}

/// The samples WSJT-X's transmitter makes of tones, from the first sample of the transmission to
/// its last, with tone 0 at a frequency. The amplitude is 1, with the ramp at each end; the first
/// sample is 0. No tones give no samples.
///
/// # Panics
///
/// Where a symbol or its ramp is not a whole number of samples, which it is at every multiple of
/// 1000 samples a second.
pub fn waveform(
    operating_mode: OperatingMode,
    tones: &[u8],
    tone_zero_hz: f64,
    samples_per_second: u32,
) -> Vec<f32> {
    if tones.is_empty() {
        return Vec::new();
    }
    let tones: Vec<usize> = tones.iter().copied().map(usize::from).collect();
    Keying::transmitter(operating_mode, samples_per_second)
        .waveform(&tones, tone_zero_hz)
        .into_iter()
        .map(|value| value.im)
        .collect()
}
