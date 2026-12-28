//! What is counted for a QSO with a station ('CL-010-44'), and when he is given up by it
//! ('CL-010-45').

use std::collections::VecDeque;

use wsjt_rust_ranking::{RankedList, RankedMessage};
use wsjt_rust_settings::{AutoKeys, LeaveMode};

use crate::port::{LeaveCount, LeaveReason, QSOCounts};
use crate::ranked_list::{contest_order, messages_of, plain, sender};

const MS_PER_MINUTE: i64 = 60_000;

/// The transmissions of the QSO remembered. The list of a period can come after the next
/// transmission has started.
const REMEMBERED_TRANSMISSIONS: usize = 4;

/// What PSK Reporter says of the other station ('CL-010-45').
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

    /// The moveEvery value of the case.
    pub fn move_every(self, keys: &AutoKeys) -> i64 {
        match self {
            Self::Heard => keys.move_every_heard,
            Self::NotHeard => keys.move_every_not_heard,
            Self::NoPskSpots => keys.move_every_no_reports,
        }
    }
}

/// What the counts read beside the list, when it is taken.
#[derive(Debug, Clone, Copy)]
pub struct AtList<'a> {
    pub other_callsign: &'a str,
    pub keys: &'a AutoKeys,
    pub period_ms: i64,
    /// The list is of the other station's parity.
    pub of_his_parity: bool,
    pub message_to_send: &'a str,
    pub psk_case: PskCase,
    /// A contest is selected for the shack.
    pub in_contest: bool,
}

/// The counts of a QSO with a station.
#[derive(Debug, Clone)]
pub struct Counts {
    /// The RankedMessage he was called on, where a list given to the QSO has it.
    called_on: Option<Box<RankedMessage>>,
    /// messageToSend at the last list, first at the CallStation.
    message_to_send: Option<String>,
    /// The period of his newest decoded message; none until the first list where it is not known.
    newest_ms: Option<i64>,
    /// The period of the last progress, without one that of the message he was called on; none until
    /// the first list where neither is known.
    progress_ms: Option<i64>,
    has_answered: bool,
    has_progressed: bool,
    last_list_progressed: bool,
    unanswered_calls: i64,
    /// The unanswered calls since the call or the last change point.
    since_change_point: i64,
    change_points: i64,
    staying: bool,
    /// The periods in which a transmission of the QSO started.
    transmitted_ms: VecDeque<i64>,
}

impl Counts {
    /// Those of a CallStation that begins. `has_answered`: the message he was called on is to the
    /// shack's callsign.
    pub fn at_call(
        period_start_ms: i64,
        has_answered: bool,
        called_on: Option<RankedMessage>,
        message_to_send: Option<String>,
    ) -> Self {
        Self {
            called_on: called_on.map(Box::new),
            message_to_send,
            newest_ms: Some(period_start_ms),
            progress_ms: Some(period_start_ms),
            has_answered,
            has_progressed: false,
            last_list_progressed: false,
            unanswered_calls: 0,
            since_change_point: 0,
            change_points: 0,
            staying: false,
            // Empty also where an earlier QSO with him goes on: a transmission from before the
            // CallStation is no call of this QSO, and counted he would be given up a call too early.
            transmitted_ms: VecDeque::new(),
        }
    }

    /// Begins the counts and the two times of untilLogged anew; whether he has answered stays, and
    /// so does the message of the last list.
    pub fn begin_anew(&mut self) {
        self.zero();
        self.newest_ms = None;
        self.progress_ms = None;
        self.has_progressed = false;
        self.last_list_progressed = false;
    }

    fn zero(&mut self) {
        self.unanswered_calls = 0;
        self.since_change_point = 0;
        self.change_points = 0;
        self.staying = false;
    }

    /// A transmission of the QSO has started in this period.
    pub fn transmitted(&mut self, period_start_ms: i64) {
        if self.transmitted_ms.len() == REMEMBERED_TRANSMISSIONS {
            self.transmitted_ms.pop_front();
        }
        self.transmitted_ms.push_back(period_start_ms);
    }

    /// A decoded message of his has altered messageToSend. All else waits for the list, which finds
    /// the progress by the text remembered here.
    pub fn answered(&mut self) {
        self.has_answered = true;
    }

    /// Takes what a list says of him; gives whether it brought progress. `count` follows at the
    /// same list, unless the Hound runs.
    pub fn follow(&mut self, list: &RankedList, now: &AtList<'_>) -> bool {
        let start_ms = list.period_decoded.period_start_ms;
        let is_decoded = messages_of(list, now.other_callsign).next().is_some();
        if is_decoded || self.newest_ms.is_none() {
            self.newest_ms = Some(start_ms);
        }
        let before = self
            .message_to_send
            .replace(now.message_to_send.to_string());
        let progress = before.is_some_and(|before| before != now.message_to_send);
        if progress {
            self.zero();
            self.has_progressed = true;
            self.has_answered = true;
        }
        if progress || self.progress_ms.is_none() {
            self.progress_ms = Some(start_ms);
        }
        if now.of_his_parity {
            self.last_list_progressed = progress;
        }
        progress
    }

    /// Counts at a list `follow` has taken, which gave `progress`; gives why he is given up at it.
    pub fn count(
        &mut self,
        list: &RankedList,
        now: &AtList<'_>,
        progress: bool,
    ) -> Option<LeaveReason> {
        if !now.of_his_parity {
            return None;
        }
        let start_ms = list.period_decoded.period_start_ms;
        let keys = now.keys;
        self.staying = keys.leave_mode == LeaveMode::Contest
            && !self.has_answered
            && now.psk_case == PskCase::Heard
            && self.stands_first(list, now);
        if keys.leave_mode == LeaveMode::UntilLogged && self.minutes_left(start_ms, keys) == 0 {
            return Some(LeaveReason::Gone);
        }
        let transmitted_before = self.transmitted_ms.contains(&(start_ms - now.period_ms));
        if !transmitted_before || progress || self.staying {
            return None;
        }
        self.unanswered_calls += 1;
        match keys.leave_mode {
            LeaveMode::Calls => {
                (self.unanswered_calls >= leave_calls(keys)).then_some(LeaveReason::Repetitions)
            }
            LeaveMode::UntilLogged => None,
            LeaveMode::Contest => {
                self.since_change_point += 1;
                // A value of 0 makes every unanswered call a change point.
                if self.since_change_point < now.psk_case.move_every(keys) {
                    return None;
                }
                if self.change_points >= tx_changes(keys) {
                    return Some(LeaveReason::TxChangesUsed);
                }
                self.change_points += 1;
                self.since_change_point = 0;
                None
            }
        }
    }

    /// Whether he is decoded in a list and no RankedMessage with a rank of another station stands
    /// before his own.
    fn stands_first(&self, list: &RankedList, now: &AtList<'_>) -> bool {
        let is_his = |ranked: &RankedMessage| {
            sender(&ranked.decoded_message).as_deref() == Some(now.other_callsign)
        };
        let Some(his_place) = list.ranked_messages.iter().position(is_his) else {
            return false;
        };
        let stand_in = self
            .called_on
            .as_ref()
            .filter(|_| now.in_contest && list.ranked_messages[his_place].rank.is_none());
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

    /// QSO::qsoCounts.
    pub fn qso_counts(&self) -> QSOCounts {
        QSOCounts {
            has_progressed: self.has_progressed,
            last_list_progressed: self.last_list_progressed,
            has_answered: self.has_answered,
            unanswered_calls: self.unanswered_calls,
            change_points: self.change_points,
        }
    }

    /// QSO::leaveCount as it stands at the list of a period.
    pub fn leave_count(&self, keys: &AutoKeys, period_start_ms: i64) -> LeaveCount {
        let remaining = match keys.leave_mode {
            LeaveMode::Calls => (leave_calls(keys) - self.unanswered_calls).max(1),
            LeaveMode::UntilLogged => self.minutes_left(period_start_ms, keys),
            LeaveMode::Contest => (tx_changes(keys) - self.change_points).max(0),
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
            Some(progress_ms) if self.has_answered => newest_ms.min(progress_ms),
            _ => newest_ms,
        };
        let end_ms = from_ms + keys.gone_minutes.unwrap_or(1) * MS_PER_MINUTE;
        let left_ms = (end_ms - period_start_ms).max(0);
        (left_ms + MS_PER_MINUTE - 1) / MS_PER_MINUTE
    }
}

// The settings hold the keys of the leaveMode (AutoKeys). Without one he is given up at the first
// occasion, since nothing else would end the calls.

fn leave_calls(keys: &AutoKeys) -> i64 {
    keys.leave_calls.unwrap_or(1)
}

fn tx_changes(keys: &AutoKeys) -> i64 {
    keys.tx_changes.unwrap_or(0)
}
