//! The table of hashed callsigns ('CL-024-01'; Protocol.md 1.6.1 and 1.6.3).

use std::collections::{BTreeMap, VecDeque};

use crate::payload::{value_in, CALLSIGN_ALPHABET};
use crate::port::{HashedCallsign, HashedCallsignTable};

#[cfg(test)]
mod tests;

/// The 22-bit entries WSJT-X keeps (MAXHASH of packjt77.f90).
const ENTRIES_22: usize = 1000;

/// The characters of a callsign that count in its hash.
const HASHED_CHARACTERS: usize = 11;

/// The characters of a shown callsign field, its angle brackets included.
const FIELD_CHARACTERS: usize = 13;

/// The shortest callsign the table takes.
pub const SHORTEST_CALLSIGN: usize = 3;

/// What a hash shows whose callsign is not known.
pub const UNKNOWN_CALLSIGN: &str = "<...>";

/// The 22-bit hash of a callsign. Its 12-bit and 10-bit hashes are the upper bits of it.
pub fn hash_22(callsign: &str) -> u32 {
    const FACTOR: u64 = 47_055_833_459;
    let characters = callsign.bytes().chain(std::iter::repeat(b' '));
    let number = characters.take(HASHED_CHARACTERS).fold(0u64, |number, c| {
        // A character outside the alphabet counts as -1.
        let value = value_in(CALLSIGN_ALPHABET, c).map_or(u64::MAX, u64::from);
        number.wrapping_mul(38).wrapping_add(value)
    });
    (FACTOR.wrapping_mul(number) >> (64 - 22)) as u32
}

/// The 12-bit hash of a callsign.
pub fn hash_12(callsign: &str) -> u32 {
    hash_22(callsign) >> 10
}

/// The 10-bit hash of a callsign.
pub fn hash_10(callsign: &str) -> u32 {
    hash_22(callsign) >> 12
}

/// A callsign in angle brackets, as a callsign field shows it.
pub fn in_brackets(callsign: &str) -> String {
    format!("<{callsign}>")
        .chars()
        .take(FIELD_CHARACTERS)
        .collect()
}

/// The callsigns a station has learned, by their hashes.
#[derive(Debug, Clone, Default)]
pub struct CallsignTable {
    by_10: BTreeMap<u32, String>,
    by_12: BTreeMap<u32, String>,
    /// The newest first.
    by_22: VecDeque<(u32, String)>,
}

impl CallsignTable {
    /// The table with these entries, its 22-bit ones the newest first.
    pub fn of(entries: &HashedCallsignTable) -> Self {
        let mut table = Self::default();
        for entry in &entries.hashed_callsigns {
            let (hash, callsign) = (entry.hash_value, entry.callsign.clone());
            match entry.hash_bits {
                10 => drop(table.by_10.insert(hash, callsign)),
                12 => drop(table.by_12.insert(hash, callsign)),
                _ => table.by_22.push_back((hash, callsign)),
            }
        }
        table
    }

    /// Learns the callsign a callsign field shows, with or without its angle brackets. The
    /// shack's own callsign is entered by its 22-bit hash only.
    pub fn learn(&mut self, shown: &str, own_callsign: &str) {
        if shown.starts_with(UNKNOWN_CALLSIGN) {
            return;
        }
        let shown = shown.strip_prefix('<').unwrap_or(shown);
        let callsign = shown.split('>').next().unwrap_or_default();
        if callsign.chars().count() < SHORTEST_CALLSIGN {
            return;
        }
        if callsign != own_callsign {
            self.by_10.insert(hash_10(callsign), callsign.to_string());
            self.by_12.insert(hash_12(callsign), callsign.to_string());
        }
        let hash = hash_22(callsign);
        if let Some((_, known)) = self.by_22.iter_mut().find(|(known, _)| *known == hash) {
            *known = callsign.to_string();
        } else {
            self.by_22.push_front((hash, callsign.to_string()));
            self.by_22.truncate(ENTRIES_22);
        }
    }

    /// What a callsign field shows for a 10-bit hash.
    pub fn shown_10(&self, hash: u32) -> String {
        shown(self.by_10.get(&hash))
    }

    /// What a callsign field shows for a 12-bit hash.
    pub fn shown_12(&self, hash: u32) -> String {
        shown(self.by_12.get(&hash))
    }

    /// What a callsign field shows for a 22-bit hash.
    pub fn shown_22(&self, hash: u32) -> String {
        let entry = self.by_22.iter().find(|(known, _)| *known == hash);
        shown(entry.map(|(_, callsign)| callsign))
    }

    /// HashedCallsignTable.
    pub fn entries(&self) -> HashedCallsignTable {
        let entry = |hash_bits| {
            move |(hash_value, callsign): (&u32, &String)| HashedCallsign {
                hash_bits,
                hash_value: *hash_value,
                callsign: callsign.clone(),
            }
        };
        let by_22 = self.by_22.iter().map(|(hash, callsign)| (hash, callsign));
        HashedCallsignTable {
            hashed_callsigns: (self.by_10.iter().map(entry(10)))
                .chain(self.by_12.iter().map(entry(12)))
                .chain(by_22.map(entry(22)))
                .collect(),
        }
    }
}

fn shown(callsign: Option<&String>) -> String {
    callsign.map_or_else(
        || UNKNOWN_CALLSIGN.to_string(),
        |callsign| in_brackets(callsign),
    )
}
