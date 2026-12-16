//! The bits of a message that the a-priori knowledge expects ('CL-007-10'; Protocol.md 3.5.7 and
//! 3.6.5).

use crate::callsign_table::{hash_10, in_brackets};
use crate::code::{Codeword, Likelihoods, CODE_BITS};
use crate::decoder_run::{Knowledge, SharedCallsigns};
use crate::neighbours::{Activity, OperatingMode};
use crate::payload::{
    is_standard_callsign, number_of, Payload, CQ_LETTERS, GRIDS, LETTER_ALPHABET,
};

#[cfg(test)]
mod tests;

/// WSJT-X's napwid: how far from an offset the types of the other station are tried.
const WINDOW_HZ: f64 = 50.0;

/// Above this frequency a Hound expects nothing.
const HOUND_HIGHEST_HZ: f64 = 950.0;

/// The callsign that stands for the other station where none is known.
const STAND_IN_CALLSIGN: &str = "KA1ABC";

/// The a-priori types of a step, in the order in which they are tried.
pub fn types_of_step(mode: OperatingMode, knowledge: &Knowledge) -> &'static [u8] {
    if knowledge.cq_only {
        return &[1];
    }
    match (knowledge.step, mode) {
        (0, _) => &[1, 2],
        (1 | 2, _) => &[2, 3],
        (3 | 4, OperatingMode::Ft8) => &[3, 4, 5, 6],
        (3 | 4, OperatingMode::Ft4) => &[3, 6],
        _ => &[3, 1, 2],
    }
}

/// The message that the knowledge expects, of which the types take their bits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expected {
    /// The message bits "MyCall DxCall" and a last word; none where the packer makes no standard
    /// message of it.
    message: Option<Payload>,
    /// Whether its second callsign is the other station's.
    other_known: bool,
    /// The 10-bit hash of the other station's callsign.
    other_hash: Option<u32>,
}

impl Expected {
    /// What an FT8 decoder run expects (lib/ft8/ft8apset.f90). The table learns the callsigns.
    pub fn ft8(knowledge: &Knowledge, callsigns: &SharedCallsigns) -> Self {
        let Some(own) = knowledge.own() else {
            return Self::default();
        };
        let other = knowledge.other();
        if let Some(other) = other {
            callsigns.learn(other, own);
        }
        let shown_own = if is_standard_callsign(own, 0) {
            own.to_string()
        } else {
            in_brackets(own)
        };
        let text = format!("{shown_own} {} RRR", other.unwrap_or(STAND_IN_CALLSIGN));
        let same_text = knowledge.activity != Activity::Hound;
        Self {
            message: standard_message(&text, same_text, knowledge, callsigns),
            other_known: other.is_some(),
            other_hash: other.map(hash_10),
        }
    }

    /// What an FT4 decoder run expects (lib/ft4_decode.f90). The table learns the callsigns.
    pub fn ft4(knowledge: &Knowledge, callsigns: &SharedCallsigns) -> Self {
        let Some(own) = knowledge.own() else {
            return Self::default();
        };
        let other = knowledge.other();
        let text = format!("{own} {} RR73", other.unwrap_or(own));
        Self {
            message: standard_message(&text, true, knowledge, callsigns),
            other_known: other.is_some(),
            other_hash: None,
        }
    }

    /// The bits a type fixes for a signal at a frequency; None where the type is not tried.
    pub fn fixed(
        &self,
        mode: OperatingMode,
        a_priori: u8,
        knowledge: &Knowledge,
        frequency_hz: f64,
    ) -> Option<FixedBits> {
        let hound = knowledge.activity == Activity::Hound;
        let near = |offset: f64| (frequency_hz - offset).abs() <= WINDOW_HZ;
        let near_offset = near(knowledge.rx_offset_hz)
            || mode == OperatingMode::Ft8 && near(knowledge.tx_offset_hz);
        let tried = if hound {
            frequency_hz <= HOUND_HIGHEST_HZ && (a_priori == 1 || self.other_hash.is_some())
        } else {
            a_priori < 3 || near_offset
        };
        if !tried || a_priori >= 3 && !self.other_known {
            return None;
        }
        let mut fixed = FixedBits::default();
        if a_priori == 1 {
            fixed.fix(1, 29, cq_number(knowledge.activity) << 1);
            fixed.fix_type(mode, 1);
            return Some(fixed);
        }
        let message = self.message?;
        match a_priori {
            2 => self.fix_own(&mut fixed, mode, message, knowledge.activity),
            3 => fix_both(&mut fixed, mode, message, knowledge.activity),
            4 if hound => self.fix_reply_of_fox(&mut fixed, message),
            5 if hound => return None,
            _ => {
                const WORDS: [(u8, u32); 3] = [(4, 2), (5, 4), (6, 3)];
                let (_, word) = WORDS.into_iter().find(|&(of, _)| of == a_priori)?;
                fixed.copy(message, 1, 58, 1);
                fixed.fix(59, 16, GRIDS + word);
                fixed.fix(75, 3, 1);
            }
        }
        Some(fixed)
    }

    /// "MyCall ? ?".
    fn fix_own(
        &self,
        fixed: &mut FixedBits,
        mode: OperatingMode,
        message: Payload,
        activity: Activity,
    ) {
        match activity {
            Activity::EuVhf => {
                fixed.copy(message, 1, 28, 1);
                if mode == OperatingMode::Ft8 {
                    fixed.fix(72, 3, 2);
                }
                fixed.fix_type(mode, 0);
            }
            Activity::FieldDay => {
                fixed.copy(message, 1, 28, 1);
                fixed.fix_type(mode, 0);
            }
            Activity::Rtty => {
                fixed.copy(message, 1, 28, 2);
                fixed.fix_type(mode, 3);
            }
            // "? RR73; MyCall <DxCall> ?".
            Activity::Hound => {
                fixed.copy(message, 1, 28, 29);
                self.fix_fox(fixed);
            }
            _ => {
                fixed.copy(message, 1, 29, 1);
                fixed.fix_type(mode, 1);
            }
        }
    }

    /// "MyCall RR73; ? <DxCall> ?".
    fn fix_reply_of_fox(&self, fixed: &mut FixedBits, message: Payload) {
        fixed.copy(message, 1, 28, 1);
        self.fix_fox(fixed);
    }

    /// The Fox's hashed callsign and the type of a DXpedition message.
    fn fix_fox(&self, fixed: &mut FixedBits) {
        fixed.fix(57, 10, self.other_hash.unwrap_or_default());
        fixed.fix(72, 6, 1 << 3);
    }
}

/// "MyCall DxCall ?".
fn fix_both(fixed: &mut FixedBits, mode: OperatingMode, message: Payload, activity: Activity) {
    match activity {
        Activity::FieldDay => {
            fixed.copy(message, 1, 28, 1);
            fixed.copy(message, 30, 28, 29);
            if mode == OperatingMode::Ft8 {
                fixed.freeze(72, 3);
            }
            fixed.fix_type(mode, 0);
        }
        Activity::Rtty => {
            fixed.copy(message, 1, 28, 2);
            fixed.copy(message, 30, 28, 30);
            fixed.fix_type(mode, 3);
        }
        _ => {
            fixed.copy(message, 1, 58, 1);
            fixed.fix_type(mode, 1);
        }
    }
}

/// The bits of a text, where the packer makes a standard message of it and the unpacker gives it
/// back, with the same text where that is asked.
fn standard_message(
    text: &str,
    same_text: bool,
    knowledge: &Knowledge,
    callsigns: &SharedCallsigns,
) -> Option<Payload> {
    let payload = callsigns.learn_packed(text, &knowledge.own_callsign);
    callsigns.learn_own(knowledge);
    let payload = payload.filter(|payload| payload.i3() == 1)?;
    let unpacked = callsigns.unpack(payload, knowledge)?;
    (!same_text || unpacked.text == text).then_some(payload)
}

/// The number of the callsign field in which the stations of an activity call CQ.
fn cq_number(activity: Activity) -> u32 {
    const PLAIN_CQ: u32 = 2;
    let modifier = match activity {
        Activity::None | Activity::Hound => return PLAIN_CQ,
        Activity::NaVhf | Activity::WwDigi | Activity::ArrlDigi | Activity::EuVhf => "TEST",
        Activity::FieldDay => "FD",
        Activity::Rtty => "RU",
    };
    let letters = number_of(modifier, LETTER_ALPHABET, 4).unwrap_or_default();
    CQ_LETTERS + letters as u32
}

/// The bits of a codeword that the knowledge fixes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedBits {
    /// The fixed bits: the decoder does not turn them.
    pub known: Codeword,
    values: [Option<bool>; CODE_BITS],
}

impl Default for FixedBits {
    fn default() -> Self {
        Self {
            known: [false; CODE_BITS],
            values: [None; CODE_BITS],
        }
    }
}

impl FixedBits {
    /// Fixes the field of `width` bits that begins at bit `first`, counted from 1.
    fn fix(&mut self, first: usize, width: usize, value: u32) {
        self.freeze(first, width);
        for place in 0..width {
            self.values[first - 1 + place] = Some(value >> (width - 1 - place) & 1 == 1);
        }
    }

    /// Fixes bits at the values received.
    fn freeze(&mut self, first: usize, width: usize) {
        self.known[first - 1..first - 1 + width].fill(true);
    }

    /// Fixes `width` bits from bit `to` on as they are in a message from bit `from` on.
    fn copy(&mut self, message: Payload, from: usize, width: usize, to: usize) {
        self.freeze(to, width);
        for place in 0..width {
            self.values[to - 1 + place] = Some(message.bits()[from - 1 + place]);
        }
    }

    /// Fixes i3, which FT4 leaves open in the types of fewer bits.
    fn fix_type(&mut self, mode: OperatingMode, i3: u32) {
        if mode == OperatingMode::Ft8 {
            self.fix(75, 3, i3);
        }
    }

    /// The likelihoods with the fixed bits at a size above all others; `scrambling` turns the
    /// bits of the message before they are sent.
    pub fn applied_to(
        &self,
        likelihoods: &Likelihoods,
        size: f32,
        scrambling: Option<Payload>,
    ) -> Likelihoods {
        let turned = scrambling.map(Payload::bits);
        std::array::from_fn(|bit| match self.values[bit] {
            None => likelihoods[bit],
            Some(value) => {
                let turns = turned.is_some_and(|turned| turned.get(bit) == Some(&true));
                if value != turns {
                    size
                } else {
                    -size
                }
            }
        })
    }
}

/// The size of the fixed bits for likelihoods: a tenth above the largest.
pub fn fixed_size(likelihoods: &Likelihoods) -> f32 {
    1.1 * likelihoods.iter().fold(0f32, |most, l| most.max(l.abs()))
}
