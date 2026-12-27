//! The counts of the QSO in progress: when its other station is left ('CL-097-04', 'CL-097-06') and
//! when the Tx offset moves between unanswered calls ('CL-097-05'). Auto and, while Auto is off, the
//! manual selector ('CL-010-41') work by them.

use wsjt_rust_qso::PeriodParity;
use wsjt_rust_ranking::{RankedList, RankedMessage};
use wsjt_rust_settings::{AutoKeys, LeaveMode, OperatingMode};

use crate::message::{goes_to, plain, sender};
use crate::periods::parity;
use crate::port::{LeaveCount, LeaveReason};
use crate::ranked::{contest_order, messages_of};

const MS_PER_MINUTE: i64 = 60_000;

/// What PSK Reporter says of the other station.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PskCase {
    Heard,
    NotHeard,
    NoPskSpots,
}

impl PskCase {
    /// That of a callsign, by pskSpotsInUse, heardBy and sendingPSKSpots.
    pub fn of(
        callsign: &str,
        psk_spots_in_use: bool,
        heard_by: &[String],
        sending_psk_spots: &[String],
    ) -> Self {
        let holds = |callsigns: &[String]| callsigns.iter().any(|known| plain(known) == callsign);
        if psk_spots_in_use && holds(heard_by) {
            Self::Heard
        } else if psk_spots_in_use && holds(sending_psk_spots) {
            Self::NotHeard
        } else {
            Self::NoPskSpots
        }
    }
}

/// What the counts read beside the list, when it is taken.
#[derive(Debug, Clone, Copy)]
pub struct AtList<'a> {
    pub keys: &'a AutoKeys,
    pub operating_mode: OperatingMode,
    pub own_parity: PeriodParity,
    /// A transmission of the station started in the period before the list's.
    pub transmitted_before: bool,
    /// StartPort::messageToSend.
    pub message_to_send: &'a str,
    /// StartPort::busyWith is present.
    pub busy: bool,
    pub psk_case: PskCase,
    /// A contest is selected for the shack.
    pub in_contest: bool,
}

/// What is done about the other station at a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Stay,
    /// Stay, and move the Tx offset as his PSK case says.
    Move,
    Leave(LeaveReason),
}

/// The QSO in progress as it is worked.
#[derive(Debug)]
pub struct QsoWork {
    other: String,
    /// The RankedMessage he was called on; none for a QSO that was in progress before.
    called_on: Option<Box<RankedMessage>>,
    /// messageToSend at the last list, first at the CallStation; none until the first list of a QSO
    /// that was in progress before.
    message_to_send: Option<String>,
    /// The period of his newest decoded message; none until the first list where it is not known.
    newest_ms: Option<i64>,
    /// The period of the last progress, without one that of the message he was called on; none until
    /// the first list where neither is known.
    progress_ms: Option<i64>,
    /// The QSO has had progress.
    progressed: bool,
    answered: bool,
    unanswered: i64,
    since_move: i64,
    changes: i64,
    staying: bool,
}

impl QsoWork {
    /// A QSO that was in progress before; `other`: StartPort::otherCallsign.
    pub fn found(other: &str) -> Self {
        Self {
            other: plain(other),
            called_on: None,
            message_to_send: None,
            newest_ms: None,
            progress_ms: None,
            progressed: false,
            answered: true,
            unanswered: 0,
            since_move: 0,
            changes: 0,
            staying: false,
        }
    }

    /// The QSO of a station called on a RankedMessage; `other` and `message_to_send`: as the
    /// CallStation left them at StartPort.
    pub fn called(
        other: &str,
        on: RankedMessage,
        shack_callsign: &str,
        message_to_send: Option<String>,
    ) -> Self {
        let period_start_ms = Some(on.decoded_message.period_start_ms);
        Self {
            answered: goes_to(&on.decoded_message, shack_callsign),
            called_on: Some(Box::new(on)),
            message_to_send,
            newest_ms: period_start_ms,
            progress_ms: period_start_ms,
            ..Self::found(other)
        }
    }

    /// StartPort::otherCallsign, in capitals and without angle brackets.
    pub fn other(&self) -> &str {
        &self.other
    }

    /// Whether it is the QSO with this StartPort::otherCallsign.
    pub fn is_with(&self, other: &str) -> bool {
        self.other == plain(other)
    }

    /// Whether he has answered.
    pub fn answered(&self) -> bool {
        self.answered
    }

    /// Starts the counts and the times of untilLogged anew, as for a QSO that was in progress
    /// before; whether he has answered stays ('CL-010-41').
    pub fn restart(&mut self) {
        self.restart_counts();
        self.message_to_send = None;
        self.newest_ms = None;
        self.progress_ms = None;
    }

    fn restart_counts(&mut self) {
        self.unanswered = 0;
        self.since_move = 0;
        self.changes = 0;
        self.staying = false;
    }

    /// The move of the PSK case has changed the Tx offset.
    pub fn moved(&mut self) {
        self.since_move = 0;
    }

    /// Takes what a list says of him; gives whether it brought progress. `judge` follows at the same
    /// list.
    pub fn follow(&mut self, list: &RankedList, now: &AtList<'_>) -> bool {
        let start_ms = list.period_decoded.period_start_ms;
        let decoded = messages_of(list, &self.other).next().is_some();
        if decoded || self.newest_ms.is_none() {
            self.newest_ms = Some(start_ms);
        }
        let before = self
            .message_to_send
            .replace(now.message_to_send.to_string());
        let progress = before.is_some_and(|before| before != now.message_to_send);
        if progress {
            self.restart_counts();
            self.progressed = true;
            self.answered = true;
        }
        if progress || self.progress_ms.is_none() {
            self.progress_ms = Some(start_ms);
        }
        progress
    }

    /// What is done about him at a list `follow` has taken, which gave `progress`.
    pub fn judge(&mut self, list: &RankedList, now: &AtList<'_>, progress: bool) -> Verdict {
        let start_ms = list.period_decoded.period_start_ms;
        if parity(start_ms, now.operating_mode) == now.own_parity {
            return Verdict::Stay;
        }
        let keys = now.keys;
        self.staying = keys.leave_mode == LeaveMode::Contest
            && !self.answered
            && now.psk_case == PskCase::Heard
            && self.stands_first(list, now.in_contest);
        if keys.leave_mode == LeaveMode::UntilLogged && self.minutes_left(start_ms, keys) == 0 {
            return Verdict::Leave(LeaveReason::Gone);
        }
        if !now.transmitted_before || progress || now.busy || self.staying {
            return Verdict::Stay;
        }
        self.unanswered += 1;
        self.since_move += 1;
        let move_every = match now.psk_case {
            PskCase::Heard => keys.move_every_heard,
            PskCase::NotHeard => keys.move_every_not_heard,
            PskCase::NoPskSpots => keys.move_every_no_reports,
        };
        let mut due = move_every >= 1 && self.since_move >= move_every;
        match keys.leave_mode {
            LeaveMode::Calls if self.unanswered >= leave_calls(keys, now.psk_case) => {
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

    /// Whether he is decoded in a list and no RankedMessage with a rank of another station stands
    /// before his own.
    fn stands_first(&self, list: &RankedList, in_contest: bool) -> bool {
        let is_his = |ranked: &RankedMessage| {
            sender(&ranked.decoded_message).as_deref() == Some(self.other.as_str())
        };
        let Some(his_place) = list.ranked_messages.iter().position(is_his) else {
            return false;
        };
        let stand_in = self
            .called_on
            .as_ref()
            .filter(|_| in_contest && list.ranked_messages[his_place].rank.is_none());
        !list
            .ranked_messages
            .iter()
            .enumerate()
            .filter(|(_, ranked)| ranked.rank.is_some() && !is_his(ranked))
            .any(|(place, ranked)| match stand_in {
                Some(his) => contest_order(ranked, his).is_lt(),
                None => place < his_place,
            })
    }

    /// LeaveCount as it stands at the list of a period.
    pub fn leave_count(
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

    /// The whole minutes left until he has not been decoded, or once he has answered has brought no
    /// progress, for goneMinutes, a begun one counted.
    fn minutes_left(&self, period_start_ms: i64, keys: &AutoKeys) -> i64 {
        let newest_ms = self.newest_ms.unwrap_or(period_start_ms);
        let from_ms = match self.progress_ms {
            Some(progress_ms) if self.answered => newest_ms.min(progress_ms),
            _ => newest_ms,
        };
        let end_ms = from_ms + keys.gone_minutes.unwrap_or(1) * MS_PER_MINUTE;
        let left_ms = (end_ms - period_start_ms).max(0);
        (left_ms + MS_PER_MINUTE - 1) / MS_PER_MINUTE
    }
}

// The settings hold the keys of the leaveMode (AutoKeys). Without one he is left at the first
// occasion, since nothing else would end the calls.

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
