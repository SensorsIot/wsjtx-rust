//! The QSOs that ended unlogged and go on when their station calls again ('CL-010-34').

use wsjt_rust_settings::{Activity, OperatingMode};

use crate::active::Active;
use crate::limits::unlogged_qso_limits;

#[cfg(test)]
mod tests;

const MS_PER_MINUTE: i64 = 60_000;

/// What a start must have alike with a kept QSO for it to go on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alike {
    pub other_callsign: String,
    pub band: String,
    pub operating_mode: OperatingMode,
    pub activity: Activity,
    /// The shack's callsign in its messages.
    pub own_callsign: String,
    /// The selected contest's id and the moment of its selection; None: none is selected.
    pub contest: Option<(String, Option<String>)>,
}

#[derive(Debug)]
struct Unlogged {
    alike: Alike,
    qso: Active,
    ended_ms: i64,
}

/// The QSOs kept, at most one of each `Alike`.
#[derive(Debug, Default)]
pub struct UnloggedQSOs(Vec<Unlogged>);

impl UnloggedQSOs {
    /// Keeps a QSO that ends unlogged. It takes the place of the one kept before it, unless only
    /// that one has a message of his.
    pub fn keep(&mut self, alike: Alike, qso: Active, now_ms: i64) {
        self.0.retain(|kept| kept.is_kept_at(now_ms));
        if let Some(place) = self.place_of(&alike) {
            if self.0[place].qso.dialogue.has_received() && !qso.dialogue.has_received() {
                return;
            }
            self.0.remove(place);
        }
        self.0.push(Unlogged {
            alike,
            qso,
            ended_ms: now_ms,
        });
    }

    /// The QSO that can go on.
    pub fn find(&self, alike: &Alike, now_ms: i64) -> Option<&Active> {
        self.0
            .iter()
            .find(|kept| kept.alike == *alike && kept.is_kept_at(now_ms))
            .map(|kept| &kept.qso)
    }

    /// What each QSO still kept must have alike with a start.
    pub fn alikes(&self, now_ms: i64) -> impl Iterator<Item = &Alike> {
        self.0
            .iter()
            .filter(move |kept| kept.is_kept_at(now_ms))
            .map(|kept| &kept.alike)
    }

    /// Gives the QSO that goes on, or drops the one a logged QSO leaves behind.
    pub fn take(&mut self, alike: &Alike, now_ms: i64) -> Option<Active> {
        let kept = self.0.remove(self.place_of(alike)?);
        kept.is_kept_at(now_ms).then_some(kept.qso)
    }

    fn place_of(&self, alike: &Alike) -> Option<usize> {
        self.0.iter().position(|kept| kept.alike == *alike)
    }
}

impl Unlogged {
    fn is_kept_at(&self, now_ms: i64) -> bool {
        now_ms - self.ended_ms <= unlogged_qso_limits::KEPT_MINUTES * MS_PER_MINUTE
    }
}
