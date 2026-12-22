//! QSO::dialogue and the count of the message sent ('CL-050-06', 'CL-039-06').

use crate::limits::dialogue_limits;
use crate::port::DialogueEntry;

#[cfg(test)]
mod tests;

/// The dialogue of one QSO.
#[derive(Debug, Default)]
pub struct Dialogue {
    entries: Vec<DialogueEntry>,
    /// A new count has closed the newest own entry.
    own_closed: bool,
}

/// Whether two texts are the same message: the packer alone puts some callsigns in angle brackets.
pub fn is_same_message(a: &str, b: &str) -> bool {
    let without_brackets = |text: &str| text.replace(['<', '>'], "");
    a == b || without_brackets(a) == without_brackets(b)
}

impl Dialogue {
    /// The entries, the oldest first.
    pub fn entries(&self) -> &[DialogueEntry] {
        &self.entries
    }

    /// Whether it holds an entry of the other station and one of an own transmission.
    pub fn is_of_both(&self) -> bool {
        self.entries.iter().any(|entry| entry.transmitted) && self.has_received()
    }

    /// Whether it holds an entry of the other station.
    pub fn has_received(&self) -> bool {
        self.entries.iter().any(|entry| !entry.transmitted)
    }

    /// Puts the entries of an earlier QSO before its own; the count of the message sent stays.
    pub fn follow(&mut self, earlier: Self) {
        let own = std::mem::replace(&mut self.entries, earlier.entries);
        self.entries.extend(own);
        let over = self
            .entries
            .len()
            .saturating_sub(dialogue_limits::MAX_ENTRIES);
        self.entries.drain(..over);
    }

    /// Enters a message of the other station.
    pub fn enter_received(&mut self, text: &str, snr_db: i32, period_start_ms: i64) {
        self.enter(false, text, Some(snr_db), period_start_ms);
    }

    /// Enters an own transmission.
    pub fn enter_transmitted(&mut self, text: &str, period_start_ms: i64) {
        self.enter(true, text, None, period_start_ms);
        self.own_closed = false;
    }

    /// A new count begins.
    pub fn close_own(&mut self) {
        self.own_closed = true;
    }

    /// The count of the message `text`.
    pub fn count_of(&self, text: &str) -> u32 {
        self.entries
            .iter()
            .rfind(|entry| entry.transmitted)
            .filter(|entry| !self.own_closed && is_same_message(&entry.text, text))
            .map_or(0, |entry| entry.count)
    }

    fn enter(&mut self, transmitted: bool, text: &str, snr_db: Option<i32>, period_start_ms: i64) {
        let closed = transmitted && self.own_closed;
        let newest = self
            .entries
            .iter_mut()
            .rfind(|entry| entry.transmitted == transmitted)
            .filter(|entry| !closed && entry.text == text);
        if let Some(newest) = newest {
            newest.count = newest.count.saturating_add(1);
            newest.snr_db = snr_db.or(newest.snr_db);
            return;
        }
        if self.entries.len() == dialogue_limits::MAX_ENTRIES {
            self.entries.remove(0);
        }
        self.entries.push(DialogueEntry {
            transmitted,
            text: text.to_string(),
            snr_db,
            period_start_ms,
            count: 1,
        });
    }
}
