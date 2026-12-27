//! QSO::dialogue ('CL-050-06').

use crate::limits::dialogue_limits;
use crate::port::DialogueEntry;

#[cfg(test)]
mod tests;

/// The dialogue of one QSO.
#[derive(Debug, Clone, Default)]
pub struct Dialogue {
    entries: Vec<DialogueEntry>,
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

    /// Puts the entries of an earlier QSO before its own.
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
    }

    fn enter(&mut self, transmitted: bool, text: &str, snr_db: Option<i32>, period_start_ms: i64) {
        let newest = self
            .entries
            .iter_mut()
            .rfind(|entry| entry.transmitted == transmitted)
            .filter(|entry| entry.text == text);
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
