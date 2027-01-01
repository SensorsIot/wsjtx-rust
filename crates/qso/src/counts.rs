//! What is counted for a QSO with a station ('CL-010-44'), and when he is given up by it
//! ('CL-010-45').

use std::collections::{BTreeSet, VecDeque};

use wsjt_rust_bandpicture::QSOExchangeKind;
use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DecodedMessage, PayloadFields,
};
use wsjt_rust_ranking::{RankedList, RankedMessage};
use wsjt_rust_settings::{AutoKeys, LeaveMode};

use crate::messages::{Number, Text};
use crate::port::{LeaveCount, LeaveReason, QSOCounts, QSOStage};
use crate::ranked_list::{contest_order, messages_of, plain, sender};
use crate::reading::{Party, Reading};

/// What stands for every unresolved callsign, which is one station of its own ('CL-010-44').
const UNRESOLVED: &str = "...";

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
            Self::Heard => keys.move_every_psk_heard,
            Self::NotHeard => keys.move_every_psk_not_heard,
            Self::NoPskSpots => keys.move_every_no_psk_spots,
        }
    }
}

/// To whom a message of the other station goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Addressee {
    Everybody,
    /// The shack's callsign or another station's, without the angle brackets of a hashed one.
    Station(String),
}

impl Addressee {
    pub fn of_party(party: &Party) -> Self {
        match party {
            Party::Everybody => Self::Everybody,
            Party::Unresolved => Self::Station(UNRESOLVED.to_string()),
            Party::Station { callsign, .. } => Self::Station(callsign.clone()),
        }
    }

    fn of_field(field: &CallsignField) -> Self {
        match field.callsign_kind {
            CallsignFieldKind::IsToken => Self::Everybody,
            _ => Self::Station(plain(field.text.as_deref().unwrap_or(UNRESOLVED))),
        }
    }

    /// Those of a message in a list; a DXpedition message goes to two stations, a free text names
    /// none.
    fn of_message(message: &DecodedMessage) -> Vec<Self> {
        let fields = match &message.fields {
            None | Some(PayloadFields::FreeText(_) | PayloadFields::Telemetry(_)) => vec![],
            Some(PayloadFields::Standard(f)) => vec![&f.to_callsign],
            Some(PayloadFields::RttyRoundup(f)) => vec![&f.to_callsign],
            Some(PayloadFields::FieldDay(f)) => vec![&f.to_callsign],
            Some(PayloadFields::EuVhf(f)) => vec![&f.to_callsign],
            Some(PayloadFields::Dxpedition(f)) => vec![&f.first_callsign, &f.second_callsign],
            Some(PayloadFields::Nonstandard(f)) if f.cq => return vec![Self::Everybody],
            Some(PayloadFields::Nonstandard(f)) if f.hash_second => vec![&f.full_callsign],
            Some(PayloadFields::Nonstandard(f)) => vec![&f.hashed_callsign],
        };
        fields.into_iter().map(Self::of_field).collect()
    }

    /// Those of the messages of a station in a list.
    fn of_list(list: &RankedList, callsign: &str) -> Vec<Self> {
        messages_of(list, callsign)
            .flat_map(Self::of_message)
            .collect()
    }
}

/// The stations the other station works ('CL-010-44').
#[derive(Debug, Clone, Default)]
pub struct StationsWorked(BTreeSet<String>);

impl StationsWorked {
    /// Those he works when he is called on a message: by the newest period that says it, among
    /// the lists given and the message itself, which may be older than these.
    pub fn at_call<'a>(
        other_callsign: &str,
        own_callsign: &str,
        called_on: (i64, &Reading),
        lists: impl Iterator<Item = &'a RankedList>,
    ) -> Self {
        let (period_start_ms, reading) = called_on;
        let to = reading.to.iter();
        let message: Vec<_> = to.map(|(to, _)| Addressee::of_party(to)).collect();
        let lists = lists.map(|list| {
            let start_ms = list.period_decoded.period_start_ms;
            (start_ms, Addressee::of_list(list, other_callsign))
        });
        // Of one period the list is taken, which comes last: it has his other messages too.
        std::iter::once((period_start_ms, message))
            .chain(lists)
            .filter_map(|(start_ms, to)| Some((start_ms, Self::said_by(&to, own_callsign)?)))
            .max_by_key(|(start_ms, _)| *start_ms)
            .map(|(_, stations)| stations)
            .unwrap_or_default()
    }

    /// Those the messages of one period say; None where they do not alter which he works: he sent
    /// to no station but the shack and called no CQ.
    fn said_by(to: &[Addressee], own_callsign: &str) -> Option<Self> {
        let mut to = to
            .iter()
            .filter(|to| !matches!(to, Addressee::Station(callsign) if callsign == own_callsign))
            .peekable();
        to.peek()?;
        let stations = to.filter_map(|to| match to {
            Addressee::Everybody => None,
            Addressee::Station(callsign) => Some(callsign.clone()),
        });
        Some(Self(stations.collect()))
    }

    /// Whether he sends to a station that is neither the shack nor one of these.
    fn lack_one_of(&self, to: &[Addressee], own_callsign: &str) -> bool {
        to.iter().any(|to| {
            matches!(to, Addressee::Station(callsign)
                if callsign != own_callsign && !self.0.contains(callsign))
        })
    }

    /// Whether he is heard and sends to these stations alone.
    fn are_all_of(&self, to: &[Addressee]) -> bool {
        !to.is_empty()
            && to
                .iter()
                .all(|to| matches!(to, Addressee::Station(callsign) if self.0.contains(callsign)))
    }
}

/// messageToSend as the counts compare it ('CL-010-44').
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToSend {
    text: String,
    number: Number,
    /// It gives a signal report, whose value alone brings no progress.
    is_report: bool,
}

impl ToSend {
    pub fn of(text: &Text) -> Self {
        let exchange = text.exchange.as_ref();
        Self {
            text: text.to_send.clone(),
            number: text.number,
            is_report: exchange
                .is_some_and(|exchange| exchange.exchange_kind == QSOExchangeKind::Report),
        }
    }

    /// Whether it is progress after `before`.
    fn is_progress_from(&self, before: &Self) -> bool {
        let is_same_step = self.number == before.number && self.is_report && before.is_report;
        self.text != before.text && !is_same_step
    }
}

/// What the messages of the other station in a list say of the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InList {
    /// He could have answered in its period and did not ('CL-010-44').
    unanswered: bool,
    /// He sends to a station he was not working before.
    begins_with_another: bool,
}

/// What the counts read beside the list, when it is taken.
#[derive(Debug, Clone, Copy)]
pub struct AtList<'a> {
    pub other_callsign: &'a str,
    pub own_callsign: &'a str,
    pub keys: &'a AutoKeys,
    pub period_ms: i64,
    /// The list is of the other station's parity.
    pub of_his_parity: bool,
    pub message_to_send: &'a ToSend,
    pub qso_stage: QSOStage,
    pub psk_case: PskCase,
    /// A contest is selected for the shack.
    pub in_contest: bool,
}

/// The counts of a QSO with a station.
#[derive(Debug, Clone)]
pub struct Counts {
    /// The period of the message he was called on.
    called_on_ms: i64,
    /// The RankedMessage he was called on, where a list given to the QSO has it.
    called_on: Option<Box<RankedMessage>>,
    /// messageToSend at the last list, first at the CallStation.
    message_to_send: Option<ToSend>,
    stations_worked: StationsWorked,
    /// For the stay in a contest alone ('CL-010-45'): true already at a call on a message to the
    /// shack, unlike `QSOStage::RunningQSO`.
    has_answered: bool,
    has_progressed: bool,
    last_list_progressed: bool,
    /// The newest transmission to him since the call: its period and its message.
    newest_sent: Option<(i64, Number)>,
    nothing_new: bool,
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
        called_on_ms: i64,
        stations_worked: StationsWorked,
        has_answered: bool,
        called_on: Option<RankedMessage>,
        message_to_send: Option<ToSend>,
    ) -> Self {
        Self {
            called_on_ms,
            called_on: called_on.map(Box::new),
            message_to_send,
            stations_worked,
            has_answered,
            has_progressed: false,
            last_list_progressed: false,
            newest_sent: None,
            nothing_new: false,
            unanswered_calls: 0,
            since_change_point: 0,
            change_points: 0,
            staying: false,
            // Empty also where an earlier QSO with him goes on: a transmission from before the
            // CallStation is no call of this QSO, and counted he would be given up a call too early.
            transmitted_ms: VecDeque::new(),
        }
    }

    /// Goes on with the counts of his QSO that was interrupted or completed.
    pub fn go_on_from(&mut self, earlier: &Self) {
        self.unanswered_calls = earlier.unanswered_calls;
        self.since_change_point = earlier.since_change_point;
        self.change_points = earlier.change_points;
        self.has_answered |= earlier.has_answered;
        self.has_progressed = earlier.has_progressed;
    }

    /// The message of the newest transmission to him.
    pub fn newest_sent(&self) -> Option<Number> {
        self.newest_sent.map(|(_, number)| number)
    }

    /// Whether a transmission to him started in this period.
    pub fn has_transmitted_in(&self, period_start_ms: i64) -> bool {
        self.transmitted_ms.contains(&period_start_ms)
    }

    /// QSOCounts::nothingNew.
    pub fn nothing_new(&self) -> bool {
        self.nothing_new
    }

    /// Begins the counts anew; whether he has answered stays, and so do the message of the last list
    /// and the stations he works.
    pub fn begin_anew(&mut self) {
        self.zero();
        self.has_progressed = false;
        self.last_list_progressed = false;
    }

    fn zero(&mut self) {
        self.unanswered_calls = 0;
        self.since_change_point = 0;
        self.change_points = 0;
        self.staying = false;
    }

    /// A transmission of this message of the QSO has started in this period.
    pub fn transmitted(&mut self, period_start_ms: i64, number: Number) {
        self.newest_sent = Some((period_start_ms, number));
        self.nothing_new = false;
        if self.transmitted_ms.len() == REMEMBERED_TRANSMISSIONS {
            self.transmitted_ms.pop_front();
        }
        self.transmitted_ms.push_back(period_start_ms);
    }

    /// A decoded message of his has altered messageToSend. All else waits for the list, which finds
    /// the progress by the text remembered here.
    pub fn answered(&mut self) {
        self.has_answered = true;
        self.nothing_new = false;
    }

    /// Takes what a list says of him. `count` follows at the same list, unless the Hound runs.
    pub fn follow(&mut self, list: &RankedList, now: &AtList<'_>) -> InList {
        let to = Addressee::of_list(list, now.other_callsign);
        let goes_on_with_others = self.stations_worked.are_all_of(&to);
        let begins_with_another = self.stations_worked.lack_one_of(&to, now.own_callsign);
        if let Some(stations) = StationsWorked::said_by(&to, now.own_callsign) {
            self.stations_worked = stations;
        }
        let before = self.message_to_send.replace(now.message_to_send.clone());
        let progress = before.is_some_and(|before| now.message_to_send.is_progress_from(&before));
        if progress {
            self.zero();
            self.has_progressed = true;
            self.has_answered = true;
        }
        if now.of_his_parity {
            self.last_list_progressed = progress;
            // By the step alone: another text of the same answer is nothing he has asked for.
            let start_ms = list.period_decoded.period_start_ms;
            self.nothing_new |= self.newest_sent.is_some_and(|(sent_ms, number)| {
                start_ms > sent_ms && number == now.message_to_send.number
            });
        }
        InList {
            unanswered: !progress && !goes_on_with_others,
            begins_with_another,
        }
    }

    /// Counts at a list `follow` has taken, which gave `in_list`; gives why he is given up at it.
    pub fn count(
        &mut self,
        list: &RankedList,
        now: &AtList<'_>,
        in_list: InList,
    ) -> Option<LeaveReason> {
        if !now.of_his_parity {
            return None;
        }
        let start_ms = list.period_decoded.period_start_ms;
        let keys = now.keys;
        // Before the transmission of the shack is asked for: he is also left when none has gone out
        // to him yet, and neither the stay nor a limit reached at this list comes first.
        if keys.leave_when_working_another
            && now.qso_stage == QSOStage::BeforeRunningQSO
            && start_ms > self.called_on_ms
            && in_list.begins_with_another
        {
            return Some(LeaveReason::WorksAnother);
        }
        self.staying = keys.leave_mode == LeaveMode::Contest
            && !self.has_answered
            && now.psk_case == PskCase::Heard
            && self.stands_first(list, now);
        let transmitted_before = self.transmitted_ms.contains(&(start_ms - now.period_ms));
        if !transmitted_before {
            return None;
        }
        if in_list.unanswered {
            self.count_unanswered(keys, now.psk_case);
        }
        // Also where this period counts nothing: the limit may have been reached during the stay.
        match keys.leave_mode {
            LeaveMode::Calls => self
                .is_limit_reached(keys)
                .then_some(LeaveReason::Repetitions),
            LeaveMode::Contest => {
                (!self.staying && self.is_limit_reached(keys)).then_some(LeaveReason::TxChangesUsed)
            }
        }
    }

    /// Counts his period after a transmission to him while no QSO with him is in progress. `to`:
    /// whom his messages of it go to; `brings_new`: one of them asks for another answer than the
    /// last one sent.
    pub fn count_left(
        &mut self,
        to: &[Addressee],
        brings_new: bool,
        own_callsign: &str,
        keys: &AutoKeys,
        psk_case: PskCase,
    ) {
        let goes_on_with_others = self.stations_worked.are_all_of(to);
        if let Some(stations) = StationsWorked::said_by(to, own_callsign) {
            self.stations_worked = stations;
        }
        if brings_new {
            self.begin_anew();
        } else if !goes_on_with_others {
            self.count_unanswered(keys, psk_case);
        }
    }

    fn count_unanswered(&mut self, keys: &AutoKeys, psk_case: PskCase) {
        self.unanswered_calls += 1;
        if keys.leave_mode == LeaveMode::Contest {
            self.since_change_point += 1;
            // A value of 0 makes every unanswered call a change point.
            if self.since_change_point >= psk_case.move_every(keys) {
                self.change_points += 1;
                self.since_change_point = 0;
            }
        }
    }

    /// Whether the limit of the LeaveMode is reached or passed, whatever the stay says.
    pub fn is_limit_reached(&self, keys: &AutoKeys) -> bool {
        match keys.leave_mode {
            LeaveMode::Calls => self.unanswered_calls >= leave_calls(keys),
            LeaveMode::Contest => self.change_points > tx_changes(keys),
        }
    }

    /// Whether the list of the period after a transmission that has started can give him up, as the
    /// counts stand ('CL-010-03'). `message_to_send`: the message of the QSO now.
    pub fn next_list_can_give_up(
        &self,
        keys: &AutoKeys,
        psk_case: PskCase,
        message_to_send: &ToSend,
        qso_stage: QSOStage,
    ) -> bool {
        if keys.leave_when_working_another && qso_stage == QSOStage::BeforeRunningQSO {
            return true;
        }
        let known = self.message_to_send.as_ref();
        if known.is_some_and(|known| message_to_send.is_progress_from(known)) {
            // He has brought progress that no list has shown yet: the next one begins the counts anew.
            return false;
        }
        match keys.leave_mode {
            LeaveMode::Calls => self.unanswered_calls + 1 >= leave_calls(keys),
            LeaveMode::Contest => {
                let is_change_point = self.since_change_point + 1 >= psk_case.move_every(keys);
                self.change_points + i64::from(is_change_point) > tx_changes(keys)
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
    pub fn qso_counts(&self, qso_stage: QSOStage) -> QSOCounts {
        QSOCounts {
            has_progressed: self.has_progressed,
            last_list_progressed: self.last_list_progressed,
            nothing_new: self.nothing_new,
            qso_stage,
            unanswered_calls: self.unanswered_calls,
            change_points: self.change_points,
        }
    }

    /// QSO::leaveCount.
    pub fn leave_count(&self, keys: &AutoKeys) -> LeaveCount {
        let remaining = match keys.leave_mode {
            LeaveMode::Calls => (leave_calls(keys) - self.unanswered_calls).max(1),
            LeaveMode::Contest => (tx_changes(keys) - self.change_points).max(0),
        };
        LeaveCount {
            remaining,
            staying: self.staying,
        }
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
