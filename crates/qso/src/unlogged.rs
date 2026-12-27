//! The QSOs that ended and that a start on a message of their station still belongs to: an unlogged
//! one goes on ('CL-010-34'), a logged one gets an answer to his repeat ('CL-010-42').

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

impl Alike {
    /// Whether the four are the same by which a logged QSO is remembered.
    fn is_same_as_logged(&self, logged: &Self) -> bool {
        self.other_callsign == logged.other_callsign
            && self.band == logged.band
            && self.operating_mode == logged.operating_mode
            && self.own_callsign == logged.own_callsign
    }
}

fn is_kept_at(ended_ms: i64, now_ms: i64) -> bool {
    now_ms - ended_ms <= unlogged_qso_limits::KEPT_MINUTES * MS_PER_MINUTE
}

#[derive(Debug, Clone)]
struct Unlogged {
    alike: Alike,
    qso: Active,
    ended_ms: i64,
}

/// The QSOs kept, at most one of each `Alike`.
#[derive(Debug, Clone, Default)]
pub struct UnloggedQSOs(Vec<Unlogged>);

impl UnloggedQSOs {
    /// Keeps a QSO that ends unlogged. It takes the place of the one kept before it, unless only
    /// that one has a message of his.
    pub fn keep(&mut self, alike: Alike, qso: Active, now_ms: i64) {
        self.0.retain(|kept| is_kept_at(kept.ended_ms, now_ms));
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

    /// The QSO that can go on, with its end.
    pub fn find(&self, alike: &Alike, now_ms: i64) -> Option<(&Active, i64)> {
        self.0
            .iter()
            .find(|kept| kept.alike == *alike && is_kept_at(kept.ended_ms, now_ms))
            .map(|kept| (&kept.qso, kept.ended_ms))
    }

    /// The other station of each QSO, also of one that can go on no more.
    pub fn other_callsigns(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|kept| kept.alike.other_callsign.as_str())
    }

    /// Gives the QSO that goes on, or drops the one a logged QSO leaves behind.
    pub fn take(&mut self, alike: &Alike, now_ms: i64) -> Option<Active> {
        let kept = self.0.remove(self.place_of(alike)?);
        is_kept_at(kept.ended_ms, now_ms).then_some(kept.qso)
    }

    fn place_of(&self, alike: &Alike) -> Option<usize> {
        self.0.iter().position(|kept| kept.alike == *alike)
    }
}

/// A logged QSO that is remembered.
#[derive(Debug)]
pub struct Logged {
    alike: Alike,
    pub ended_ms: i64,
    /// The number of answers sent for it.
    pub answers: u32,
}

/// The logged QSOs remembered, the latest one of the same four.
#[derive(Debug, Default)]
pub struct LoggedQSOs(Vec<Logged>);

impl LoggedQSOs {
    pub fn remember(&mut self, alike: Alike, now_ms: i64) {
        self.0.retain(|logged| {
            is_kept_at(logged.ended_ms, now_ms) && !alike.is_same_as_logged(&logged.alike)
        });
        self.0.push(Logged {
            alike,
            ended_ms: now_ms,
            answers: 0,
        });
    }

    pub fn find(&self, alike: &Alike, now_ms: i64) -> Option<&Logged> {
        self.0.iter().find(|logged| {
            alike.is_same_as_logged(&logged.alike) && is_kept_at(logged.ended_ms, now_ms)
        })
    }

    /// The other station of each QSO, also of one remembered no more.
    pub fn other_callsigns(&self) -> impl Iterator<Item = &str> {
        self.0
            .iter()
            .map(|logged| logged.alike.other_callsign.as_str())
    }

    /// An answer for the QSO has gone on the air.
    pub fn count_answer(&mut self, alike: &Alike) {
        let logged = self
            .0
            .iter_mut()
            .find(|logged| alike.is_same_as_logged(&logged.alike));
        if let Some(logged) = logged {
            logged.answers += 1;
        }
    }
}
