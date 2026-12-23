//! The counts of the QSO in progress: when Auto leaves its other station ('CL-097-04',
//! 'CL-097-06') and when it moves the Tx offset between unanswered calls ('CL-097-05').

use wsjt_rust_ranking::RankedMessage;
use wsjt_rust_settings::{AutoKeys, LeaveMode};

use crate::port::{LeaveCount, LeaveReason};

const MS_PER_MINUTE: i64 = 60_000;

/// What PSK Reporter says of the other station.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PskCase {
    Heard,
    NotHeard,
    NoPskSpots,
}

/// What one list says of the other station, as the counts take it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Heard {
    pub(crate) period_start_ms: i64,
    /// The list is of the other station's parity.
    pub(crate) his_parity: bool,
    /// A transmission of the station started in the period before.
    pub(crate) called: bool,
    /// He is decoded in the list.
    pub(crate) decoded: bool,
    /// The list brings progress.
    pub(crate) progress: bool,
    pub(crate) busy: bool,
    pub(crate) psk_case: PskCase,
    /// A ranking result that can be called stands before his own in the list.
    pub(crate) better_callable: bool,
}

/// What Auto does about the other station at a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    Stay,
    /// Stay, and move the Tx offset as his PSK case says.
    Move,
    Leave(LeaveReason),
}

/// The QSO in progress as Auto works it.
#[derive(Debug)]
pub(crate) struct QsoWork {
    pub(crate) other: String,
    /// The RankedMessage Auto called him on; none for a QSO in progress when Auto started.
    pub(crate) called_on: Option<Box<RankedMessage>>,
    /// His signals Auto knows: those of his newest period in the newest list that has any of his,
    /// first the message he was called on ('CL-039-09').
    pub(crate) signals_hz: Vec<f64>,
    /// The period of his newest decoded message; none until the first list of a QSO Auto found.
    newest_ms: Option<i64>,
    /// He has brought progress before.
    progressed: bool,
    /// The QSO is Auto's call on a message of his to no callsign of the shack's, and he has sent
    /// nothing to the shack's callsign since: a station that calls the station may take its place
    /// ('CL-097-04').
    pub(crate) silent: bool,
    unanswered: i64,
    since_move: i64,
    changes: i64,
    staying: bool,
}

impl QsoWork {
    /// A QSO that was in progress when Auto started.
    pub(crate) fn found(other: String) -> Self {
        Self {
            other,
            called_on: None,
            signals_hz: Vec::new(),
            newest_ms: None,
            progressed: false,
            silent: false,
            unanswered: 0,
            since_move: 0,
            changes: 0,
            staying: false,
        }
    }

    /// The QSO of a station Auto called on a RankedMessage; `on_to_shack`: that message goes to the
    /// shack's callsign.
    pub(crate) fn called(other: String, on: RankedMessage, on_to_shack: bool) -> Self {
        Self {
            signals_hz: vec![on.decoded_message.frequency_hz],
            newest_ms: Some(on.decoded_message.period_start_ms),
            called_on: Some(Box::new(on)),
            silent: !on_to_shack,
            ..Self::found(other)
        }
    }

    /// Puts every count back to 0.
    pub(crate) fn restart_counts(&mut self) {
        self.unanswered = 0;
        self.since_move = 0;
        self.changes = 0;
        self.staying = false;
    }

    /// The move of the PSK case has changed the Tx offset.
    pub(crate) fn moved(&mut self) {
        self.since_move = 0;
    }

    /// Takes what a list says of him.
    pub(crate) fn take(&mut self, heard: &Heard, keys: &AutoKeys) -> Verdict {
        if heard.decoded || self.newest_ms.is_none() {
            self.newest_ms = Some(heard.period_start_ms);
        }
        if heard.progress {
            self.silent = false;
        }
        if !heard.his_parity {
            return Verdict::Stay;
        }
        if heard.progress {
            self.restart_counts();
            self.progressed = true;
        }
        self.staying = keys.leave_mode == LeaveMode::Contest
            && heard.decoded
            && heard.psk_case == PskCase::Heard
            && !heard.better_callable;
        if keys.leave_mode == LeaveMode::UntilLogged
            && !heard.decoded
            && self.minutes_left(heard.period_start_ms, keys) == 0
        {
            return Verdict::Leave(LeaveReason::Gone);
        }
        if !heard.called || heard.progress || heard.busy || self.staying {
            return Verdict::Stay;
        }
        self.unanswered += 1;
        self.since_move += 1;
        let move_every = match heard.psk_case {
            PskCase::Heard => keys.move_every_heard,
            PskCase::NotHeard => keys.move_every_not_heard,
            PskCase::NoPskSpots => keys.move_every_no_reports,
        };
        let mut due = move_every >= 1 && self.since_move >= move_every;
        match keys.leave_mode {
            LeaveMode::Calls if self.unanswered >= leave_calls(keys, heard.psk_case) => {
                return Verdict::Leave(LeaveReason::Repetitions);
            }
            LeaveMode::Contest if due || move_every == 0 => {
                if self.changes >= tx_changes(keys) {
                    return Verdict::Leave(LeaveReason::TxChangesUsed);
                }
                self.changes += 1;
                self.since_move = 0;
            }
            LeaveMode::Contest => due = false,
            LeaveMode::Calls | LeaveMode::UntilLogged => {}
        }
        if due && !self.progressed {
            Verdict::Move
        } else {
            Verdict::Stay
        }
    }

    /// LeaveCount as it stands at the list of a period.
    pub(crate) fn leave_count(
        &self,
        keys: &AutoKeys,
        psk_case: PskCase,
        period_start_ms: i64,
    ) -> LeaveCount {
        let remaining = match keys.leave_mode {
            LeaveMode::Calls => (leave_calls(keys, psk_case) - self.unanswered).max(1),
            LeaveMode::UntilLogged => self.minutes_left(period_start_ms, keys),
            LeaveMode::Contest => (tx_changes(keys) - self.changes).max(0),
        };
        LeaveCount {
            remaining,
            staying: self.staying,
        }
    }

    /// The whole minutes left until he has not been decoded for goneMinutes, a begun one counted.
    fn minutes_left(&self, period_start_ms: i64, keys: &AutoKeys) -> i64 {
        let newest_ms = self.newest_ms.unwrap_or(period_start_ms);
        let end_ms = newest_ms + keys.gone_minutes.unwrap_or(1) * MS_PER_MINUTE;
        let left_ms = (end_ms - period_start_ms).max(0);
        (left_ms + MS_PER_MINUTE - 1) / MS_PER_MINUTE
    }
}

// The settings hold the keys of the leaveMode (AutoKeys). Without one Auto leaves at the first
// occasion, since nothing else would end the calls while Auto is on.

fn leave_calls(keys: &AutoKeys, psk_case: PskCase) -> i64 {
    let calls = if psk_case == PskCase::Heard {
        keys.leave_calls_heard
    } else {
        keys.leave_calls
    };
    calls.unwrap_or(1)
}

fn tx_changes(keys: &AutoKeys) -> i64 {
    keys.tx_changes.unwrap_or(0)
}
