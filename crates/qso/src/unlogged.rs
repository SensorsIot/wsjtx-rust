//! What stays of the QSOs that ended: the unlogged ones, which a start on a message of their station
//! lets go on ('CL-010-34'), and the numbers of answers to repeats ('CL-010-42').

use wsjt_rust_settings::{Activity, OperatingModeProperties};

use crate::active::Active;
use crate::limits::unlogged_qso_limits;

const MS_PER_MINUTE: i64 = 60_000;

/// What a start must have alike with a kept QSO for it to go on.
#[derive(Debug, Clone, PartialEq)]
pub struct Alike {
    pub other_callsign: String,
    pub band: String,
    pub operating_mode: &'static OperatingModeProperties,
    pub activity: Activity,
    /// The selected contest's id and the moment of its selection; None: none is selected.
    pub contest: Option<(String, Option<String>)>,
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

/// WSJT-X keeps reports for one DX call and resets the start on Tx1. Keep several
/// full callsigns briefly so going back to one station cannot borrow another's reports.
/// His CQ alone may be a fresh exchange. Resume on a message to us or, after we call
/// his CQ, on a first reply acknowledging a report or signing off.
#[derive(Debug, Clone, Default)]
pub struct UnloggedQSOs(Vec<Unlogged>);

impl UnloggedQSOs {
    /// Keeps a QSO that ends unlogged. It takes the place of the one kept before it, unless only
    /// that one has a message of his.
    pub fn keep(&mut self, alike: Alike, qso: Active, now_ms: i64) {
        self.0.retain(|kept| is_kept_at(kept.ended_ms, now_ms));
        if let Some(place) = self.place_of(&alike) {
            // An unanswered retry must not displace his report or extend its lifetime.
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

    /// Whether a QSO can go on.
    pub fn has(&self, alike: &Alike, now_ms: i64) -> bool {
        self.0
            .iter()
            .any(|kept| kept.alike == *alike && is_kept_at(kept.ended_ms, now_ms))
    }

    /// The other station of each QSO, also of one that can go on no more.
    pub fn other_callsigns(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|kept| kept.alike.other_callsign.as_str())
    }

    /// Gives the QSO that goes on, or drops the one a completed QSO leaves behind.
    pub fn take(&mut self, alike: &Alike, now_ms: i64) -> Option<Active> {
        let kept = self.0.remove(self.place_of(alike)?);
        is_kept_at(kept.ended_ms, now_ms).then_some(kept.qso)
    }

    fn place_of(&self, alike: &Alike) -> Option<usize> {
        self.0.iter().position(|kept| kept.alike == *alike)
    }
}

/// Whose repeats are counted together.
#[derive(Debug, Clone, PartialEq)]
pub struct Repeating {
    pub other_callsign: String,
    pub band: String,
    pub operating_mode: &'static OperatingModeProperties,
}

/// The numbers of answers to the repeats of the stations worked since the shack's start.
#[derive(Debug, Default)]
pub struct Answers(Vec<(Repeating, u32)>);

impl Answers {
    /// A QSO with him has completed: the number begins anew.
    pub fn begin(&mut self, repeating: Repeating) {
        *self.number_of(repeating) = 0;
    }

    /// An answer has gone on the air.
    pub fn count(&mut self, repeating: Repeating) {
        *self.number_of(repeating) += 1;
    }

    pub fn of(&self, repeating: &Repeating) -> u32 {
        self.0
            .iter()
            .find(|(counted, _)| counted == repeating)
            .map_or(0, |(_, number)| *number)
    }

    fn number_of(&mut self, repeating: Repeating) -> &mut u32 {
        let place = self.0.iter().position(|(counted, _)| *counted == repeating);
        let place = place.unwrap_or_else(|| {
            self.0.push((repeating, 0));
            self.0.len() - 1
        });
        &mut self.0[place].1
    }
}
