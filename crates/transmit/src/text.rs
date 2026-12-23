//! The text of a message packed, and the texts transmit refuses ('CL-009-10').

use wsjt_rust_receive::{pack_text, HashedCallsignTable, PackedMessage};

use crate::limits::message_text_limits;

#[cfg(test)]
mod tests;

/// What marks the messages of a DXpedition, but for the one that leads an RTTY Roundup message.
const DXPEDITION_MARK: char = ';';
const LEADING_THANKS: &str = "TU;";

/// The text as WSJT-X normalizes it: letters in upper case, NUL as a blank, its words one blank
/// apart.
pub fn normalized(text: &str) -> String {
    let blanks = text.replace('\0', " ").to_ascii_uppercase();
    let words: Vec<&str> = blanks.split(' ').filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

/// Packs a normalized text with the table as it is before this message; None where it is refused.
pub fn packed(normalized: &str, table: &HashedCallsignTable) -> Option<PackedMessage> {
    // The packer itself cuts a longer text short, which would transmit what nobody asked for.
    if normalized.chars().count() > message_text_limits::MAX_CHARACTERS {
        return None;
    }
    let after_thanks = normalized
        .strip_prefix(LEADING_THANKS)
        .unwrap_or(normalized);
    if after_thanks.contains(DXPEDITION_MARK) {
        return None;
    }
    pack_text(normalized, table)
}
