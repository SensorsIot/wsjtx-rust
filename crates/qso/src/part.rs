//! WsjtRustQSO::QSO: the part, its CodeSeams filled, its values and the items it takes.

use std::collections::{BTreeSet, HashMap, VecDeque};

use wsjt_rust_bandpicture::{DecodedMessage, PayloadFields, PeriodDecoded, QSOExchange};
use wsjt_rust_ranking::{RankedList, RankedMessage, RankingResultKind};
use wsjt_rust_receive::{APrioriContext, PeriodParity, SetRxOffset};
use wsjt_rust_settings::{Activity, AutoKeys, ShackSettings};
use wsjt_rust_shacklog::{ContestSerialSent, StationLoggedLast};

use crate::active::{Active, OtherStation, Step};
use crate::counts::{AtList, Counts, PskCase, StationsWorked};
use crate::fox_code::FoxChecks;
use crate::limits::tu_window;
use crate::messages::{self, Basis, Number, Own, Text};
use crate::port::{
    CQAnswered, CallStation, DialogueEntry, FoxVerificationResult, HaltQSO, KeptCallsign,
    LeaveCount, LeaveReason, Leaving, LogHandover, MoveToFreeSlot, MoveToRxOffset, NoFreeSlot,
    QSOCounts, QSOEnd, QSOEndCause, QSOEnded, QSOFinished, QSOInLogAlready, SetTxOffset, StartCQ,
    StartRefusal, StartRefused, TransmissionStarted,
};
use crate::ranked_list::sender;
use crate::reading::{free_text_says_73, within_report_range, Class, Reading, Said};
use crate::record::{allows_callsign, band, completed_qso, Completion};
use crate::seams::{
    ControlsSeam, FoxVerificationSeam, JournalSeam, RandomSeam, ReceiveSeam, SelectorSeam,
    SettingsSeam, ShackLogSeam, ShackTimeSeam, StationAttribute, StationSeam, TransmitSeam,
};
use crate::tx_offset_choice::{tx_offset_choice, ChoicePurpose};
use crate::unlogged::{Alike, Answers, Repeating, UnloggedQSOs};

/// The ports of WsjtRustQSO::QSO, filled by the entry point.
pub struct QSOSeams {
    /// QSO::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// The attributes the station binds.
    pub station: Box<dyn StationSeam>,
    /// QSO::startPort.
    pub selector: Box<dyn SelectorSeam>,
    /// QSO::messageToSendPort.
    pub transmit: Box<dyn TransmitSeam>,
    /// QSO::qsoReceivePort.
    pub receive: Box<dyn ReceiveSeam>,
    /// QSO::completedQSOPort.
    pub shack_log: Box<dyn ShackLogSeam>,
    /// QSO::haltQSOPort, its item to the controls.
    pub controls: Box<dyn ControlsSeam>,
    /// QSO::shackTimePort.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// QSO::foxVerificationPort; in the product a FoxVerificationLink.
    pub fox_verification: Box<dyn FoxVerificationSeam>,
    /// The PC's random source; in the product OperatingSystemRandom.
    pub random: Box<dyn RandomSeam>,
    /// QSO::journalPort.
    pub journal: Box<dyn JournalSeam>,
}

const MINUTE_MS: i64 = 60_000;

/// The shortest grid locator a QSO starts with.
const GRID_CHARACTERS: usize = 4;

/// The Tx offsets of a Hound that calls: one below the first is drawn anew from the others.
const HOUND_LOWEST_HZ: f64 = 999.0;
const HOUND_DRAWN_FROM_HZ: u64 = 1000;
const HOUND_DRAWN_OFFSETS: u64 = 1999;

/// How far from the Rx or the Tx offset a free text with 73 is still the other station's, the limit
/// included: startTolerance of WSJT-X, `auto_sequence (decodedtext, 25, 50)` in
/// widgets/mainwindow.cpp.
const FREE_TEXT_73_TOLERANCE_HZ: i64 = 25;

/// WsjtRustQSO::QSO of one station.
///
/// The station keeps this object between starts so a late reply can resume an unlogged
/// exchange or get a single answer for the station logged last.
pub struct QSO {
    seams: QSOSeams,
    /// activityInForce as the QSO has last taken it.
    activity: Activity,
    /// The selection as the QSO has last taken it.
    selection: Selection,
    /// None in starting.
    active: Option<Active>,
    /// It waits only in starting.
    answer: Option<Answer>,
    unlogged: UnloggedQSOs,
    answers: Answers,
    left: Option<Leaving>,
    leave_count: Option<LeaveCount>,
    /// The period of the last list taken. Ranking gives its list again when what it ranks by
    /// changes.
    last_list_ms: Option<i64>,
    /// The newest lists given, the newest last: a CallStation finds in them the RankedMessage it was
    /// given for, and whom its station works.
    ranked: VecDeque<RankedList>,
    fox: FoxChecks,
    /// messageToSend, endPending and otherCallsign as transmit has them.
    given_to_transmit: (Option<String>, bool, Option<String>),
    /// aPrioriContext as receive has been told of it.
    given_to_receive: APrioriContext,
    /// The start of the period right after the last call of a CQ: up to its list the station that
    /// answers is still called ('CL-010-54').
    answers_until_ms: Option<i64>,
    /// The newest decoded messages, also while no QSO is active. A start takes the signals of its
    /// station from them ('CL-010-11').
    recent: VecDeque<Recent>,
    /// The signals of each callsign heard, also while no QSO is active: Free keeps clear of those
    /// of the other station, however long ago he was heard ('CL-010-35'). It grows only with the
    /// callsigns, not with the messages.
    newest_signals: HashMap<String, NewestSignals>,
    /// Where Tx=Rx put the Tx offset, while the QSO keeps it there ('CL-010-53').
    kept_offset: Option<KeptOffset>,
}

/// The Tx offset of a MoveToRxOffset.
#[derive(Debug, Clone, Copy)]
struct KeptOffset {
    frequency_hz: f64,
    /// Transmit has published it. Before that another offset is one it had until now; after
    /// that it is one the operator has chosen since.
    is_published: bool,
}

/// The contest or the operating strategy that counts ('CL-010-41'), by its id or its name.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Selection {
    Contest(String),
    Strategy(String),
}

/// The one message that answers a repeat of the station logged last, until it goes on the air.
struct Answer {
    text: Text,
    /// Whose repeat it answers.
    repeating: Repeating,
}

/// A decoded message that names its sender, with his callsign.
struct Recent {
    callsign: String,
    message: DecodedMessage,
}

/// The decoded messages `recent` keeps: more than one period brings.
const RECENT_MESSAGES: usize = 256;

/// The lists `ranked` keeps: those whose stations the operator still calls.
const RANKED_LISTS: usize = 8;

/// The signals of one station in the newest period with a message of his.
struct NewestSignals {
    period_start_ms: i64,
    signals_hz: Vec<i64>,
}

impl QSO {
    /// The longest time between two calls of `run`, in ms.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// WsjtRustQSO::QSO in starting.
    pub fn new(seams: QSOSeams) -> Self {
        let activity = seams.station.activity_in_force();
        let selection = selection_of(&seams);
        Self {
            seams,
            activity,
            selection,
            active: None,
            answer: None,
            unlogged: UnloggedQSOs::default(),
            answers: Answers::default(),
            left: None,
            leave_count: None,
            last_list_ms: None,
            ranked: VecDeque::new(),
            fox: FoxChecks::default(),
            given_to_transmit: (None, false, None),
            given_to_receive: context_of(None, false),
            answers_until_ms: None,
            recent: VecDeque::new(),
            newest_signals: HashMap::new(),
            kept_offset: None,
        }
    }

    /// Takes the QSO on to the present: the Hound's limits, the Fox verifier's answers,
    /// houndVerified, and a changed contest serial in a message not yet sent ('CL-010-12').
    pub fn run(&mut self) {
        self.follow_station();
        let period_ms = self.period_ms();
        for answer in self.seams.fox_verification.answers() {
            if self.fox.take(&answer, period_ms) {
                let minute_ms = self.now_ms().div_euclid(MINUTE_MS) * MINUTE_MS;
                self.seams
                    .station
                    .set_fox_verified_minute_ms(Some(minute_ms));
            }
        }
        self.make_messages();
        let now_ms = self.now_ms();
        if let Some(active) = &mut self.active {
            if self.activity == Activity::Hound && active.is_past_hound_limit(now_ms, period_ms) {
                active.hound_limit_reached = true;
                active.end_wait();
            }
        }
        self.publish();
    }

    /// StartPort::callStation; gives its startRefused where it begins nothing.
    pub fn call_station(&mut self, call_station: CallStation) -> Option<StartRefused> {
        self.follow_station();
        self.call(&call_station.received_message, QSOEndCause::NewStart)
    }

    /// StartPort::startCQ; gives its startRefused where it begins nothing, and none while the QSO
    /// calls CQ already.
    pub fn start_cq(&mut self, _start_cq: StartCQ) -> Option<StartRefused> {
        self.follow_station();
        if self.calls_cq() {
            return None;
        }
        self.start_in_place(Self::begin_cq)
    }

    /// HaltQSOPort::haltQSO and the station's own HaltQSO.
    pub fn halt_qso(&mut self, _halt_qso: HaltQSO) {
        self.answers_until_ms = None;
        if self.active.is_some() {
            self.end(QSOEndCause::HaltQsoGiven, None, None);
        } else if self.answer.take().is_some() {
            self.publish();
        }
    }

    /// FreeSlotMovePort::moveToFreeSlot. Ok: transmit is asked.
    pub fn move_to_free_slot(
        &mut self,
        move_to_free_slot: MoveToFreeSlot,
    ) -> Result<(), NoFreeSlot> {
        self.follow_station();
        let other = self
            .active
            .as_ref()
            .and_then(|active| active.other.as_ref());
        let his_signals_hz = other
            .and_then(|other| self.newest_signals.get(&other.callsign))
            .map_or(&[][..], |newest| &newest.signals_hz);
        let choice = tx_offset_choice(
            self.seams.receive.free_slot_status().as_ref(),
            self.seams.station.operating_mode(),
            self.seams.transmit.tx_offset_hz(),
            his_signals_hz,
            ChoicePurpose::ForFreeSlot,
        )
        .ok_or(NoFreeSlot { move_to_free_slot })?;
        let offset_hz = choice.tx_offset_hz as f64;
        self.kept_offset = None;
        if let Some(active) = &mut self.active {
            // Free takes precedence over a pending Hound offset until transmit reports it.
            active.hound_offset_asked = offset_hz >= HOUND_LOWEST_HZ;
        }
        self.ask_tx_offset(offset_hz);
        Ok(())
    }

    /// HaltQSOPort::moveToRxOffset. An Rx offset that transmit does not take changes nothing.
    pub fn move_to_rx_offset(&mut self, _move_to_rx_offset: MoveToRxOffset) {
        self.follow_station();
        let frequency_hz = self.seams.receive.rx_offset_hz() as f64;
        let range_hz = self.seams.transmit.tx_offset_range_hz();
        if !range_hz.contains(&frequency_hz) {
            return;
        }
        self.kept_offset = Some(KeptOffset {
            frequency_hz,
            is_published: false,
        });
        if let Some(active) = &mut self.active {
            active.hound_offset_asked = false;
        }
        self.ask_tx_offset(frequency_hz);
    }

    /// DecodedMessagePort::decodedMessage, in the band picture's order.
    pub fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        self.follow_station();
        let message = &decoded_message;
        self.remember(message);
        if self.activity == Activity::Hound {
            self.check_fox_code(message);
        }
        // WSJT-X's Call 1st picks an answer to a CQ as it is decoded. Here the period's list
        // selects it, once the strongest of all who answered is known ('CL-010-54').
        let is_with_station = self
            .active
            .as_ref()
            .is_some_and(|active| active.other.is_some());
        if !is_with_station {
            return;
        }
        let step_before = self.active.as_ref().map(|active| active.step);
        let from_other_parity =
            self.parity_of(message.period_start_ms) != self.seams.station.own_parity();
        let reading = Reading::of(message);
        if let Some(reading) = reading.filter(|reading| self.is_of_other(reading)) {
            if let Some(active) = &mut self.active {
                // WSJT-X can stop a call when he answers someone else within 50 Hz of Tx
                // (planAutoSequence). Show whom he is working and leave the offset alone.
                // He may still answer us before the operator's calling limit.
                active.follow_busy(message, &reading);
            }
            let own_callsign = self.active.as_ref().map(|active| &active.own.callsign);
            if let Some(said) = own_callsign.and_then(|callsign| reading.said_to(callsign)) {
                // WSJT-X moves Rx only where it reacts to a message. Here a repeat moves it too, so
                // that Tx=Rx never sends where the station no longer is.
                if self.activity != Activity::Hound {
                    self.ask_rx_offset_of(message);
                }
                if from_other_parity {
                    self.count(message, said);
                }
            }
        } else if let (true, Some(PayloadFields::FreeText(free_text))) =
            (from_other_parity, &message.fields)
        {
            if let Some(active) = &mut self.active {
                active.follow_free_text(message);
            }
            if free_text_says_73(&free_text.value) && self.takes_free_text_73(message) {
                self.count(message, &Said::SeventyThree);
            }
        }
        if let Some(active) = &mut self.active {
            // By the state, not by the text: a changed contest serial alters the text without an
            // answer.
            if Some(active.step) != step_before {
                if let Some(counts) = &mut active.counts {
                    counts.answered();
                }
                active.step_changed_at(message.period_start_ms);
            }
        }
        self.make_messages();
        self.publish();
    }

    /// DecodedMessagePort::periodDecoded: the period's messages of the other station settle
    /// busyWith, which stays absent under the Hound ('CL-010-28').
    pub fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        self.follow_station();
        let Some(active) = &mut self.active else {
            return;
        };
        active.settle_busy(period_decoded.period_start_ms);
        if self.activity == Activity::Hound {
            active.busy_with = None;
        }
        self.publish();
    }

    /// RankedListPort::rankedList. Update the counts and decide whether to end calling, or call
    /// who answers a CQ.
    pub fn ranked_list(&mut self, ranked_list: &RankedList) {
        self.follow_station();
        self.remember_ranked(ranked_list);
        let period = ranked_list.period_decoded;
        let start_ms = period.period_start_ms;
        if let Some(active) = &mut self.active {
            active.end_wait_at(start_ms);
        }
        if !period.complete || self.last_list_ms == Some(start_ms) {
            // An incomplete list judges nobody, so the calls go on.
            self.publish();
            return;
        }
        self.last_list_ms = Some(start_ms);
        if self.takes_answers(start_ms) {
            self.call_who_answers(ranked_list);
            return;
        }
        let is_hound = self.activity == Activity::Hound;
        let (keys, period_ms) = (self.keys(), self.period_ms());
        let of_his_parity = self.parity_of(start_ms) != self.seams.station.own_parity();
        let in_contest = matches!(self.selection, Selection::Contest(_));
        let Some(other_callsign) = self.other_callsign().map(str::to_string) else {
            return;
        };
        let psk_case = self.psk_case(&other_callsign);
        let Some(active) = &mut self.active else {
            return;
        };
        let Some(message_to_send) = active.message_or_withheld().map(str::to_string) else {
            if !is_hound {
                self.end(QSOEndCause::HoundLimit, None, Some(start_ms));
            }
            return;
        };
        let now = AtList {
            other_callsign: &other_callsign,
            own_callsign: &active.own.callsign,
            keys: &keys,
            period_ms,
            of_his_parity,
            message_to_send: &message_to_send,
            psk_case,
            in_contest,
        };
        let Some(counts) = &mut active.counts else {
            return;
        };
        let in_list = counts.follow(ranked_list, &now);
        if is_hound {
            self.publish();
            return;
        }
        match counts.count(ranked_list, &now, in_list) {
            Some(leave_reason) => self.give_up(leave_reason, start_ms),
            None => {
                self.leave_count = Some(counts.leave_count(&keys));
                if active.is_before_unjudged(start_ms) {
                    self.decide_end_pending();
                }
                self.publish();
            }
        }
    }

    /// Whether the station that answers in the list of a period is called without a start
    /// ('CL-010-54').
    fn takes_answers(&mut self, start_ms: i64) -> bool {
        // A list of a period that began before the CQ counts too: its caller calls the operator, who
        // has just asked for calls, and a further CQ would pass over him.
        let is_awaited = self.calls_cq()
            || self
                .answers_until_ms
                .is_some_and(|until_ms| start_ms <= until_ms);
        self.answers_until_ms = self
            .answers_until_ms
            .filter(|until_ms| start_ms < *until_ms);
        is_awaited && !self.seams.station.auto_on()
    }

    /// Calls the station on top of a list where he calls the shack.
    fn call_who_answers(&mut self, list: &RankedList) {
        // Only the first: where he is refused, a lower row would call another than the station the
        // operator sees on top in Band Activity.
        let first = list
            .ranked_messages
            .first()
            .filter(|first| first.result_kind == Some(RankingResultKind::CallsOwnCallsign));
        let Some((first, other_callsign)) =
            first.and_then(|first| Some((first, sender(&first.decoded_message)?)))
        else {
            return;
        };
        let Some(message) = self.decoded_message_of(first) else {
            return;
        };
        let refused = self.call(&message, QSOEndCause::CqAnswered);
        self.seams.journal.cq_answered(CQAnswered {
            other_callsign,
            start_refusal: refused.map(|refused| refused.reason),
            answers_repeat: refused.is_none() && self.answer.is_some(),
        });
    }

    /// Whether the message waits until the period after the newest transmission says that the QSO
    /// goes on ('CL-010-03'): a message that stays ready keys the transmitter before the last
    /// messages of that period are decoded and its list is there.
    fn decide_end_pending(&mut self) {
        let is_hound = self.activity == Activity::Hound;
        let Some(other_callsign) = self.other_callsign().map(str::to_string) else {
            return;
        };
        let (keys, psk_case) = (self.keys(), self.psk_case(&other_callsign));
        let Some(active) = &mut self.active else {
            return;
        };
        if let (Some(counts), Some(message)) = (&active.counts, active.message_or_withheld()) {
            active.end_pending = active.can_be_completed()
                || !is_hound && counts.next_list_can_give_up(&keys, psk_case, message);
        }
    }

    pub fn transmission_started(&mut self, transmission_started: TransmissionStarted) {
        let now_ms = self.now_ms();
        self.seams.station.set_last_transmission_start_ms(now_ms);
        self.follow_station();
        let sent = transmission_started.sent_message;
        if let Some(answer) = self
            .answer
            .take_if(|answer| answer.text.is_sent_as(&sent.content))
        {
            self.answers.count(answer.repeating);
            self.publish();
            return;
        }
        let Some(active) = &mut self.active else {
            return;
        };
        // A transmission of the QSO before this one enters nothing here.
        let Some(text) = active.sent_text(&sent.content).cloned() else {
            return;
        };
        let completes = active.take_transmission(&text, &sent.content, sent.period_start_ms);
        let serial = text
            .exchange
            .as_ref()
            .filter(|_| text.carries_contest_serial)
            .and_then(|exchange| exchange.numeric_value)
            .map(i64::from);
        if let (Some(serial), None) = (serial, active.serial_sent) {
            active.serial_sent = Some(serial);
            self.seams
                .shack_log
                .contest_serial_sent(ContestSerialSent { serial });
        }
        if let Some(counts) = &mut active.counts {
            counts.transmitted(sent.period_start_ms);
        } else {
            active.cq_calls_made += 1;
            if active.cq_calls_made >= self.keys().cq_calls {
                self.answers_until_ms = Some(sent.period_start_ms + self.period_ms());
                self.end(QSOEndCause::CqCallsMade, None, Some(sent.period_start_ms));
                return;
            }
        }
        if completes {
            self.complete(sent.period_start_ms);
            return;
        }
        self.make_messages();
        if self.other_callsign().is_some() {
            if let Some(active) = &mut self.active {
                active.await_his_period(text.number, sent.period_start_ms, self.activity);
            }
            self.decide_end_pending();
        }
        self.publish();
    }

    /// An attribute of StationSeam has changed, by another than the QSO.
    pub fn station_changed(&mut self, attribute: StationAttribute) {
        match attribute {
            StationAttribute::ActivityInForce => self.follow_station(),
            StationAttribute::QsoExchange => {
                self.make_messages();
                self.publish();
            }
            StationAttribute::ReceiveReady => {
                self.follow_station();
                if !self.seams.station.receive_ready() && self.other_callsign().is_some() {
                    self.end(QSOEndCause::ReceiveNotReady, None, None);
                }
            }
        }
    }

    /// QSO::aPrioriContext; its otherCallsign is that of StartPort too. Its qsoActive is true also
    /// while an answer waits, by which the station may transmit ('CL-010-42').
    pub fn a_priori_context(&self) -> APrioriContext {
        context_of(self.active.as_ref(), self.answer_waiting())
    }

    /// QSO::qsoInProgress, StartPort::qsoActive.
    pub fn qso_in_progress(&self) -> bool {
        self.active.is_some()
    }

    /// QSO::answerWaiting, StartPort::answerWaiting ('CL-010-42').
    pub fn answer_waiting(&self) -> bool {
        self.answer.is_some()
    }

    /// QSO::txOffsetKept, StartPort::txOffsetKept ('CL-010-53'), judged by the Tx offset transmit
    /// has published by now.
    pub fn tx_offset_kept(&self) -> bool {
        let published_hz = self.seams.transmit.tx_offset_hz();
        self.kept_offset
            .is_some_and(|kept| !kept.is_published || kept.frequency_hz == published_hz)
    }

    /// QSO::messageToSend, for transmit: absent while endPending is true.
    pub fn message_to_send(&self) -> Option<&str> {
        self.next_message().filter(|_| !self.end_pending())
    }

    /// QSO::nextMessage: the message the QSO sends next unless it ends, for the operator and the
    /// external log.
    pub fn next_message(&self) -> Option<&str> {
        match &self.active {
            Some(active) => active.message_or_withheld(),
            None => self
                .answer
                .as_ref()
                .map(|answer| answer.text.to_send.as_str()),
        }
    }

    /// QSO::callsCQ ('CL-011-04'); false from the start of the last call on, while that is still on the
    /// air.
    pub fn calls_cq(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.other.is_none())
    }

    /// QSO::endPending: the other station's period can end the QSO without another transmission,
    /// and the message waits for it ('CL-010-03').
    pub fn end_pending(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.end_pending)
    }

    pub fn hound_limit_reached(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.hound_limit_reached)
    }

    pub fn busy_with(&self) -> Option<&str> {
        self.active.as_ref()?.busy_with.as_deref()
    }

    /// QSO::keptCallsigns, judged now: it changes with the time too ('CL-010-34', 'CL-010-42').
    pub fn kept_callsigns(&self) -> Vec<KeptCallsign> {
        if self.own().is_none() {
            return Vec::new();
        }
        let now_ms = self.now_ms();
        let logged_last = self.station_logged_last_now();
        let is_logged_last = |callsign: &str| {
            logged_last
                .as_ref()
                .is_some_and(|last| last.callsign.eq_ignore_ascii_case(callsign))
        };
        let others: BTreeSet<&str> = self.unlogged.other_callsigns().collect();
        let mut kept: Vec<KeptCallsign> = others
            .into_iter()
            .filter(|other| !is_logged_last(other))
            .filter(|other| {
                self.alike_now(other)
                    .is_some_and(|alike| self.unlogged.has(&alike, now_ms))
            })
            .map(|other| KeptCallsign {
                callsign: other.to_string(),
                was_logged: false,
                answers: None,
                grid_locator: None,
            })
            .collect();
        if let Some(last) = logged_last {
            let callsign = last.callsign.to_ascii_uppercase();
            let repeating = self.repeating_now(&callsign);
            kept.push(KeptCallsign {
                was_logged: true,
                answers: Some(repeating.map_or(0, |repeating| self.answers.of(&repeating))),
                grid_locator: last.grid_locator,
                callsign,
            });
        }
        kept
    }

    pub fn qso_exchange_sent(&self) -> Option<&QSOExchange> {
        self.active.as_ref()?.exchange_sent.as_ref()
    }

    pub fn qso_exchange_rcvd(&self) -> Option<&QSOExchange> {
        self.active.as_ref()?.exchange_rcvd.as_ref()
    }

    /// Messages of the active exchange, oldest first.
    pub fn dialogue(&self) -> &[DialogueEntry] {
        self.active
            .as_ref()
            .map_or(&[], |active| active.dialogue.entries())
    }

    /// QSO::qsoCounts, StartPort::qsoCounts.
    pub fn qso_counts(&self) -> Option<QSOCounts> {
        self.active
            .as_ref()?
            .counts
            .as_ref()
            .map(Counts::qso_counts)
    }

    pub fn leave_count(&self) -> Option<LeaveCount> {
        self.leave_count
    }

    pub fn left(&self) -> Option<&Leaving> {
        self.left.as_ref()
    }

    /// The refusal every CallStation gets now, whatever message it names: the one the operator chose
    /// may be gone by then.
    pub fn call_refused(&self) -> Option<StartRefused> {
        (!self.seams.station.receive_ready()).then_some(StartRefused {
            reason: StartRefusal::ReceiveNotReady,
        })
    }

    /// QSO::foxVerificationResult, in the order the answers came: the results of the latest period
    /// of each parity that has one, also across the end of a QSO ('CL-024-07').
    pub fn fox_verification_result(&self) -> &[FoxVerificationResult] {
        self.fox.results()
    }

    pub fn hound_verified(&self) -> bool {
        self.seams
            .station
            .fox_verified_minute_ms()
            .is_some_and(|minute_ms| (0..2 * MINUTE_MS).contains(&(self.now_ms() - minute_ms)))
    }
}

// The starts.
impl QSO {
    /// Calls the station of a received message; `end_cause`: how what is active ends by it.
    fn call(&mut self, message: &DecodedMessage, end_cause: QSOEndCause) -> Option<StartRefused> {
        if let Some(refused) = self.call_refused() {
            return Some(refused);
        }
        let refused =
            self.start_in_place(|qso, replaced| qso.start_with(message, replaced, end_cause));
        if refused.is_none() {
            self.renew_leave_count();
        }
        refused
    }

    /// Gives a start in place of what is active, as from starting. One that begins nothing leaves
    /// everything as it was ('CL-111-02'). Keep the running QSO available for continuation
    /// until the start has passed the last check.
    fn start_in_place(
        &mut self,
        start: impl FnOnce(&mut Self, Option<Active>) -> Result<(), StartRefusal>,
    ) -> Option<StartRefused> {
        let before = (self.active.clone(), self.unlogged.clone());
        self.follow_dial();
        let replaced = self.active.take();
        if let Some(replaced) = replaced.clone() {
            self.keep(replaced);
        }
        if let Err(reason) = start(self, replaced) {
            (self.active, self.unlogged) = before;
            return Some(StartRefused { reason });
        }
        self.left = None;
        self.leave_count = None;
        self.answers_until_ms = None;
        None
    }

    /// The shack's side of the messages of a start, else what refuses every start.
    fn own_of_start(&self) -> Result<Own, StartRefusal> {
        if !self.seams.receive.slice_live() {
            return Err(StartRefusal::SliceNotLive);
        }
        self.own()
            .filter(|own| messages::own_usable(self.activity, own))
            .ok_or(StartRefusal::CallsignOrGridUnusable)
    }

    /// An accepted start ends a different QSO without a QSOEnded ('CL-011-04').
    fn end_replaced(&mut self, replaced: Option<Active>, end_cause: QSOEndCause) {
        if let Some(ended) = replaced {
            let log_handover = LogHandover::NotCompleted;
            self.finished(&ended, end_cause, None, log_handover);
        }
    }

    fn begin_cq(&mut self, replaced: Option<Active>) -> Result<(), StartRefusal> {
        let own = self.own_of_start()?;
        if self.activity == Activity::Hound {
            return Err(StartRefusal::HoundCallsNoCq);
        }
        let basis = self.basis_of_start(0, false);
        let cq = messages::cq(&own, &basis).ok_or_else(|| messages::why_not_made(&basis))?;
        self.end_replaced(replaced, QSOEndCause::NewStart);
        let now_ms = self.now_ms();
        self.active = Some(Active::new(Step::Calling, own, basis, vec![cq], now_ms));
        self.answer = None;
        self.publish();
        Ok(())
    }

    /// Starts the QSO with the station of a received message, or the answer to the repeat of the
    /// station logged last.
    fn start_with(
        &mut self,
        message: &DecodedMessage,
        replaced: Option<Active>,
        end_cause: QSOEndCause,
    ) -> Result<(), StartRefusal> {
        let own = self.own_of_start()?;
        let reading = Reading::of(message)
            .filter(|reading| !reading.multi_message)
            .ok_or(StartRefusal::StationNotCallable)?;
        let callsign = reading
            .from
            .callsign()
            .filter(|callsign| *callsign != own.callsign && allows_callsign(callsign))
            .ok_or(StartRefusal::StationNotCallable)?;
        let is_hound = self.activity == Activity::Hound;
        let parity = self.parity_of(message.period_start_ms);
        if is_hound && (parity == PeriodParity::Odd || is_of_a_hound(&reading)) {
            return Err(StartRefusal::StationNotCallable);
        }
        let said = reading.said_to(&own.callsign);
        let step = Step::of_start(self.activity, said);
        let now_ms = self.now_ms();
        let class = said.and_then(|said| said.class(self.activity));
        let stations_worked = StationsWorked::at_call(
            callsign,
            &own.callsign,
            (message.period_start_ms, &reading),
            self.ranked.iter(),
        );
        let alike = said.and_then(|_| self.alike_now(callsign));
        let repeating = said
            .and_then(|said| self.logged_last_now(callsign, said.grid()))
            .and_then(|_| self.repeating_now(callsign));
        let is_replaced = alike.is_some()
            && replaced
                .as_ref()
                .and_then(|replaced| self.alike_of(replaced))
                == alike;
        // Of the station logged last only the active QSO goes on, no kept one ('CL-010-34').
        let earlier = alike
            .as_ref()
            .filter(|_| repeating.is_none() || is_replaced)
            .and_then(|alike| self.unlogged.take(alike, now_ms));
        let replaced_goes_on = earlier.is_some() && is_replaced;
        let answered = repeating.filter(|_| earlier.is_none() && !is_hound);
        if answered.is_some() && class == Some(Class::Signoff) {
            return Err(StartRefusal::AlreadyLogged);
        }
        let mut basis = self.basis_of_start(message.snr_db, true);
        // The contest serial an earlier QSO that goes on has sent stays its serial.
        if let Some(serial) = earlier.as_ref().and_then(|earlier| earlier.serial_sent) {
            basis.contest_serial = serial;
        }
        let texts = messages::with_station(&own, callsign, &basis)
            .ok_or_else(|| messages::why_not_made(&basis))?;
        self.end_replaced(replaced.filter(|_| !replaced_goes_on), end_cause);

        let his_signals_hz = self.signals_of(callsign, message);
        // The received message counts also where the QSO has not had it as a decoded one.
        self.follow_signals(callsign, message);
        let offset_hz = message.frequency_hz.round();
        // The Hound answers the Fox's signal report on the Fox's frequency.
        let answers_fox = is_hound && step == Step::RogerSignalReport;
        self.answer = answered.and_then(|repeating| {
            let number = match class {
                Some(Class::RogerReport) => Number::Tx4,
                _ => Number::Tx5,
            };
            let text = texts.iter().find(|text| text.number == number)?.clone();
            Some(Answer { text, repeating })
        });
        if self.answer.is_none() {
            let mut active = Active::new(step, own, basis, texts, now_ms);
            active.other = Some(OtherStation::of(callsign, message, &reading));
            if let Some(earlier) = earlier {
                active.go_on_as(earlier);
            }
            if let Some(said) = said {
                active.started_by(message.period_start_ms);
                active.take(message, said, self.activity, now_ms);
                // A selected RR73 can open the same window for thanks as a later decode.
                if *said == (Said::Rogers { rr73: true }) {
                    self.seams.station.set_previous_rr73_ms(now_ms);
                }
            }
            if answers_fox {
                active.take_fox_report(message);
            }
            active.counts = Some(Counts::at_call(
                message.period_start_ms,
                stations_worked,
                said.is_some(),
                self.ranked_message(message),
                active.message_to_send().map(str::to_string),
            ));
            self.active = Some(active);
        }

        self.kept_offset = None;
        self.set_own_parity(opposite(parity));
        self.ask_rx_offset_of(message);
        if answers_fox {
            self.ask_tx_offset(offset_hz);
        } else if !is_hound {
            self.take_tx_offset_clear_of(&his_signals_hz, said.is_some());
        }
        self.publish();
        Ok(())
    }

    /// Keeps a list, in place of the one of the same period given before.
    fn remember_ranked(&mut self, list: &RankedList) {
        let start_ms = list.period_decoded.period_start_ms;
        self.ranked
            .retain(|kept| kept.period_decoded.period_start_ms != start_ms);
        if self.ranked.len() == RANKED_LISTS {
            self.ranked.pop_front();
        }
        self.ranked.push_back(list.clone());
    }

    /// The RankedMessage of a decoded message in the lists kept.
    fn ranked_message(&self, message: &DecodedMessage) -> Option<RankedMessage> {
        let list = self
            .ranked
            .iter()
            .find(|list| list.period_decoded.period_start_ms == message.period_start_ms)?;
        let is_same = |ranked: &&RankedMessage| is_of(ranked, message);
        list.ranked_messages.iter().find(is_same).cloned()
    }

    /// The decoded message of a RankedMessage, as the band picture gave it to the QSO.
    fn decoded_message_of(&self, ranked: &RankedMessage) -> Option<DecodedMessage> {
        let mut newest = self.recent.iter().rev().map(|recent| &recent.message);
        newest
            .find(|message| {
                message.period_start_ms == ranked.decoded_message.period_start_ms
                    && is_of(ranked, message)
            })
            .cloned()
    }

    /// The signals of a station in the period of a message of his: the frequencies of his messages
    /// decoded in it. The message itself may be older than those kept.
    fn signals_of(&self, callsign: &str, message: &DecodedMessage) -> Vec<i64> {
        let mut signals_hz = vec![message.frequency_hz.round() as i64];
        for recent in &self.recent {
            let hz = recent.message.frequency_hz.round() as i64;
            if recent.message.period_start_ms == message.period_start_ms
                && recent.callsign == callsign
                && !signals_hz.contains(&hz)
            {
                signals_hz.push(hz);
            }
        }
        signals_hz
    }

    /// Keeps a decoded message among the newest.
    fn remember(&mut self, message: &DecodedMessage) {
        let Some(reading) = Reading::of(message) else {
            return;
        };
        let Some(callsign) = reading.from.callsign() else {
            return;
        };
        if self.recent.len() == RECENT_MESSAGES {
            self.recent.pop_front();
        }
        self.recent.push_back(Recent {
            callsign: callsign.to_string(),
            message: message.clone(),
        });
        self.follow_signals(callsign, message);
    }

    /// Takes a message of a station into the signals of his newest period.
    fn follow_signals(&mut self, callsign: &str, message: &DecodedMessage) {
        let hz = message.frequency_hz.round() as i64;
        let period_start_ms = message.period_start_ms;
        match self.newest_signals.get_mut(callsign) {
            Some(newest) if newest.period_start_ms > period_start_ms => {}
            Some(newest) if newest.period_start_ms == period_start_ms => {
                if !newest.signals_hz.contains(&hz) {
                    newest.signals_hz.push(hz);
                }
            }
            _ => {
                let newest = NewestSignals {
                    period_start_ms,
                    signals_hz: vec![hz],
                };
                self.newest_signals.insert(callsign.to_string(), newest);
            }
        }
    }

    /// Asks receive for the Rx offset of a message of the other station ('CL-010-11').
    fn ask_rx_offset_of(&mut self, message: &DecodedMessage) {
        self.seams.receive.set_rx_offset(SetRxOffset {
            frequency_hz: message.frequency_hz.round(),
        });
    }

    /// The Tx offset of a start with a station, clear of his signals ('CL-010-11'); `to_shack`:
    /// the received message is to the shack's callsign.
    fn take_tx_offset_clear_of(&mut self, his_signals_hz: &[i64], to_shack: bool) {
        // WSJT-X normally moves Tx onto a selected CQ and can hold it on his signal.
        // Seek a clear offset so our reply does not cover him. Even with Hold Tx we
        // ask for the nearest suitable offset when our signal is too close.
        let purpose = if to_shack || self.seams.settings.hold_tx() {
            ChoicePurpose::ForCallFromCq
        } else {
            ChoicePurpose::ForCall
        };
        let tx_offset_hz = self.seams.transmit.tx_offset_hz();
        let choice = tx_offset_choice(
            self.seams.receive.free_slot_status().as_ref(),
            self.seams.station.operating_mode(),
            tx_offset_hz,
            his_signals_hz,
            purpose,
        );
        if let Some(choice) = choice.filter(|c| c.tx_offset_hz != tx_offset_hz.round() as i64) {
            self.ask_tx_offset(choice.tx_offset_hz as f64);
        }
    }

    /// The station logged last, while he is it on the station's band and in its OperatingMode
    /// ('CL-010-42').
    fn station_logged_last_now(&self) -> Option<StationLoggedLast> {
        let band = self.band_now()?;
        let operating_mode = self.seams.station.operating_mode();
        let last = self.seams.shack_log.station_logged_last()?;
        last.holds_for(&last.callsign, &band, operating_mode, None)
            .then_some(last)
    }

    /// The same where he is the station of `callsign`; `his_grid`: the grid locator in his message.
    fn logged_last_now(&self, callsign: &str, his_grid: Option<&str>) -> Option<StationLoggedLast> {
        self.station_logged_last_now().filter(|last| {
            let operating_mode = last.operating_mode.properties();
            last.holds_for(callsign, &last.band, operating_mode, his_grid)
        })
    }

    /// Whose repeats the answers to a station count for now; None while the band is unknown.
    fn repeating_now(&self, callsign: &str) -> Option<Repeating> {
        Some(Repeating {
            other_callsign: callsign.to_string(),
            band: self.band_now()?,
            operating_mode: self.seams.station.operating_mode(),
        })
    }

    /// The band of the dial frequency receive gives now.
    fn band_now(&self) -> Option<String> {
        band(self.seams.receive.actual_dial_frequency_hz()?)
    }

    /// What a start with a station now has alike with a kept QSO ('CL-010-34'); None while the band
    /// is unknown.
    fn alike_now(&self, other_callsign: &str) -> Option<Alike> {
        self.alike(
            other_callsign,
            self.seams.receive.actual_dial_frequency_hz(),
        )
    }

    /// What a QSO that ends now is found by; None for a CQ and while its band is unknown.
    fn alike_of(&self, ended: &Active) -> Option<Alike> {
        self.alike(&ended.other.as_ref()?.callsign, ended.dial_hz)
    }

    fn alike(&self, other_callsign: &str, dial_hz: Option<f64>) -> Option<Alike> {
        let settings = &self.seams.settings;
        Some(Alike {
            contest: settings
                .selected_contest()
                .map(|contest| (contest.id, settings.contest_selected_at())),
            other_callsign: other_callsign.to_string(),
            band: band(dial_hz?)?,
            operating_mode: self.seams.station.operating_mode(),
            activity: self.activity,
        })
    }

    /// The shack's side of the messages; None without a callsign or a grid locator.
    fn own(&self) -> Option<Own> {
        let in_capitals = |text: String| text.trim().to_ascii_uppercase();
        let own = Own {
            callsign: in_capitals(self.seams.settings.callsign()),
            grid_locator: in_capitals(self.seams.settings.grid_locator()),
        };
        (!own.callsign.is_empty() && own.grid_locator.len() >= GRID_CHARACTERS).then_some(own)
    }

    /// The basis of the messages of a QSO that starts now.
    fn basis_of_start(&self, snr_db: i32, by_call_station: bool) -> Basis {
        let station = &self.seams.station;
        let now_ms = self.now_ms();
        // WSJT-X genStdMsgs checks elapsed whole seconds with strict bounds on a double
        // click. Our Roundup start includes both exact deadlines. Tightening either
        // would drop the thanks from a reply exactly at that boundary.
        let within = |time_ms: Option<i64>, longest_s: i64| {
            time_ms.is_some_and(|time_ms| (0..=longest_s * 1000).contains(&(now_ms - time_ms)))
        };
        Basis {
            activity: self.activity,
            qso_exchange: station.qso_exchange(),
            contest_serial: self.seams.shack_log.next_contest_serial(),
            report_db: within_report_range(snr_db),
            with_thanks: by_call_station
                && station.operating_mode().thanks_with_next_message
                && self.activity == Activity::Rtty
                && within(
                    station.last_transmission_start_ms(),
                    tu_window::LAST_TRANSMISSION_S,
                )
                && within(station.previous_rr73_ms(), tu_window::LAST_RR73_S),
        }
    }
}

// What goes on and ends.
impl QSO {
    fn is_of_other(&self, reading: &Reading) -> bool {
        self.active
            .as_ref()
            .and_then(|active| active.other.as_ref())
            .is_some_and(|other| reading.from.is(&other.callsign))
    }

    /// Whether a free text with 73, which names nobody, is taken as the other station's: from the
    /// shack's R and signal report on, near the Rx or the Tx offset. Never under the Hound, for
    /// which WSJT-X runs no auto sequence.
    fn takes_free_text_73(&self, message: &DecodedMessage) -> bool {
        let Some(active) = &self.active else {
            return false;
        };
        let has_his_report = matches!(
            active.step_before_period(message.period_start_ms),
            Step::RogerSignalReport | Step::Rogers | Step::Signoff
        );
        let rx_offset_hz = self.seams.receive.rx_offset_hz();
        let tx_offset_hz = self.seams.transmit.tx_offset_hz().round() as i64;
        let frequency_hz = message.frequency_hz.round() as i64;
        let is_near =
            |offset_hz: i64| (frequency_hz - offset_hz).abs() <= FREE_TEXT_73_TOLERANCE_HZ;
        self.activity != Activity::Hound
            && has_his_report
            && (is_near(rx_offset_hz) || is_near(tx_offset_hz))
    }

    /// Counts what a message of the other station in his parity says to the shack.
    fn count(&mut self, message: &DecodedMessage, said: &Said) {
        let now_ms = self.now_ms();
        let activity = self.activity;
        let Some(active) = &self.active else {
            return;
        };
        let Some(class) = said.class(activity) else {
            return;
        };
        if active.has_counted(message) {
            return;
        }
        let earlier = self.continued_by(class, said.grid(), now_ms);
        let goes_on = earlier.is_some();
        let Some(active) = &mut self.active else {
            return;
        };
        if let Some(earlier) = earlier {
            active.go_on_as(earlier);
        }
        active.take(message, said, activity, now_ms);
        let is_rr73 = *said == Said::Rogers { rr73: true };
        if is_rr73 {
            self.seams.station.set_previous_rr73_ms(now_ms);
        }
        let period_start_ms = message.period_start_ms;
        if activity == Activity::Hound {
            if class == Class::Report {
                let offset_hz = active.take_fox_report(message);
                self.kept_offset = None;
                self.ask_tx_offset(offset_hz as f64);
            } else if is_rr73 {
                self.complete(period_start_ms);
            }
        } else if goes_on {
            active.step = Step::of_start(activity, Some(said));
            active.hound_limit_reached = false;
            active.started_by(period_start_ms);
        } else {
            let step = active.furthest_of_period(period_start_ms, |from| from.after(class));
            if step != active.step {
                active.step = step;
                active.hound_limit_reached = false;
            }
        }
    }

    /// The kept QSO the other station goes on with by the first message counted in a new one: only
    /// what he sends after a signal report says that he does ('CL-010-34').
    fn continued_by(
        &mut self,
        class: Class,
        his_grid: Option<&str>,
        now_ms: i64,
    ) -> Option<Active> {
        let active = self.active.as_ref()?;
        if !active.has_counted_none() || !follows_report(class) {
            return None;
        }
        let other_callsign = &active.other.as_ref()?.callsign;
        let alike = self.alike_now(other_callsign)?;
        if self.logged_last_now(other_callsign, his_grid).is_some() {
            return None;
        }
        self.unlogged.take(&alike, now_ms)
    }

    /// Takes the Tx offset transmit has published: the operator's own choice reaches transmit
    /// without passing the QSO, and ends the keeping.
    fn follow_tx_offset(&mut self) {
        let published_hz = self.seams.transmit.tx_offset_hz();
        if !self.tx_offset_kept() {
            self.kept_offset = None;
        } else if let Some(kept) = &mut self.kept_offset {
            kept.is_published = kept.frequency_hz == published_hz;
        }
    }

    /// Takes a change of the Tx offset, of the selection and of activityInForce.
    fn follow_station(&mut self) {
        self.follow_tx_offset();
        let selection = selection_of(&self.seams);
        if selection != self.selection {
            self.selection = selection;
            self.begin_counts_anew();
        }
        let activity = self.seams.station.activity_in_force();
        if activity == self.activity {
            return;
        }
        let hound_ends = self.activity == Activity::Hound;
        if hound_ends {
            self.seams.station.set_fox_verified_minute_ms(None);
            self.fox.forget_queries();
        }
        self.activity = activity;
        if activity == Activity::Hound {
            self.answer = None;
            self.answers_until_ms = None;
            self.set_own_parity(PeriodParity::Odd);
            let now_ms = self.now_ms();
            if let Some(active) = &mut self.active {
                if active.step == Step::Calling {
                    self.end(QSOEndCause::ActivityChanged, None, None);
                    return;
                }
                if active.step != Step::RogerSignalReport {
                    active.step = Step::Replying;
                }
                active.calling_from_ms = now_ms;
                active.busy_with = None;
                active.end_wait();
            }
            self.leave_count = None;
        } else if hound_ends {
            if let Some(active) = &mut self.active {
                active.end_wait();
            }
            self.begin_counts_anew();
        }
        self.make_messages();
        self.publish();
    }

    /// Begins the counts of the QSO with a station anew ('CL-010-44').
    fn begin_counts_anew(&mut self) {
        let counts = self.active.as_mut().and_then(|a| a.counts.as_mut());
        if let Some(counts) = counts {
            counts.begin_anew();
            self.renew_leave_count();
        }
    }

    /// Makes leaveCount as the counts stand ('CL-010-46').
    fn renew_leave_count(&mut self) {
        self.leave_count = self.active.as_ref().and_then(|active| {
            let counts = active.counts.as_ref()?;
            (self.activity != Activity::Hound).then(|| counts.leave_count(&self.keys()))
        });
    }

    /// The other station of the QSO in progress.
    fn other_callsign(&self) -> Option<&str> {
        let other = self.active.as_ref()?.other.as_ref()?;
        Some(&other.callsign)
    }

    /// The keys of the selection.
    fn keys(&self) -> AutoKeys {
        match self.seams.settings.selected_contest() {
            Some(contest) => contest.auto_keys,
            None => self.seams.station.selected_strategy().auto_keys,
        }
    }

    fn psk_case(&self, callsign: &str) -> PskCase {
        let station = &self.seams.station;
        PskCase::of(
            callsign,
            station.psk_spots_in_use(),
            &station.heard_by(),
            &station.sending_psk_spots(),
        )
    }

    /// Makes the messages anew where what they are made of has changed.
    fn make_messages(&mut self) {
        let Some(active) = &mut self.active else {
            return;
        };
        let basis = active.basis_now(
            self.activity,
            self.seams.station.qso_exchange(),
            self.seams.shack_log.next_contest_serial(),
        );
        active.make_messages(basis);
    }

    /// A message completes the QSO: it is given to the shack log and ends.
    /// `period_start_ms`: the period of that message.
    fn complete(&mut self, period_start_ms: i64) {
        self.follow_dial();
        if let Some(ended) = self.active.take() {
            let log_handover = self.log(&ended);
            self.finished(&ended, QSOEndCause::Completed, None, log_handover);
        }
        self.tell_ended(QSOEnd::Logged, Some(period_start_ms));
    }

    /// Gives a QSO that completes to the shack log, and one with the station logged last to the
    /// controls instead ('CL-085-02'). The one kept of the same station goes ('CL-010-34'), and the
    /// number of answers to him begins anew ('CL-010-42').
    fn log(&mut self, active: &Active) -> LogHandover {
        let (now_ms, period_ms) = (self.now_ms(), self.period_ms());
        // The last known one, which `active` has, is not for the record.
        let dial_hz = self.seams.receive.actual_dial_frequency_hz();
        let Some(other) = active.other.clone() else {
            return LogHandover::NotCompleted;
        };
        if let Some(alike) = self.alike_of(active) {
            self.unlogged.take(&alike, now_ms);
        }
        if let Some(band) = dial_hz.and_then(band) {
            let operating_mode = self.seams.station.operating_mode();
            let last = self.seams.shack_log.station_logged_last();
            let is_logged_last = last.is_some_and(|last| {
                last.holds_for(
                    &other.callsign,
                    &band,
                    operating_mode,
                    other.grid.as_deref(),
                )
            });
            let repeating = Repeating {
                other_callsign: other.callsign.clone(),
                band,
                operating_mode,
            };
            self.answers.begin(repeating);
            if is_logged_last {
                self.seams.controls.qso_in_log_already(QSOInLogAlready {
                    other_callsign: other.callsign,
                });
                return LogHandover::LoggedAlready;
            }
        }
        // WSJT-X's Log QSO dialog lets the operator edit each record. Without that
        // prompt take operator and comment from settings, power and propagation from
        // this station and omit the name, for which we have no source.
        let written = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
        let (settings, station) = (&self.seams.settings, &self.seams.station);
        let completion = Completion {
            random: [
                self.seams.random.random_u64(),
                self.seams.random.random_u64(),
            ],
            other_callsign: other.callsign,
            other_grid: other.grid,
            operating_mode: station.operating_mode(),
            activity: self.activity,
            contest: settings.selected_contest(),
            exchange_sent: active.exchange_sent.clone(),
            exchange_rcvd: active.exchange_rcvd.clone(),
            start_ms: active.record_start_ms(period_ms),
            end_ms: now_ms,
            dial_hz,
            tx_offset_hz: self.seams.transmit.tx_offset_hz(),
            station_callsign: active.own.callsign.clone(),
            my_gridsquare: active.own.grid_locator.clone(),
            operator: written(settings.operator_callsign()),
            comment: written(settings.qso_comment()),
            tx_power: written(station.tx_power()),
            propagation_mode: written(station.propagation_mode()),
        };
        // WSJT-X normally asks for confirmation unless automatic logging applies.
        // Hand the record over at completion so another start cannot lose it while
        // waiting for an operator who has no Log QSO dialog here.
        self.seams
            .shack_log
            .completed_qso(completed_qso(completion));
        LogHandover::HandedOver
    }

    /// Tells the journal of an ended QSO or CQ.
    fn finished(
        &mut self,
        ended: &Active,
        end_cause: QSOEndCause,
        leave_reason: Option<LeaveReason>,
        log_handover: LogHandover,
    ) {
        let other = ended.other.as_ref();
        self.seams.journal.qso_finished(QSOFinished {
            other_callsign: other.map(|other| other.callsign.clone()),
            end_cause,
            leave_reason,
            log_handover: other.map(|_| log_handover),
        });
    }

    /// The QSO gives up its station at the list of a period.
    fn give_up(&mut self, leave_reason: LeaveReason, period_start_ms: i64) {
        self.left = self.other_callsign().map(|other_callsign| Leaving {
            other_callsign: other_callsign.to_string(),
            leave_reason,
        });
        self.end(
            QSOEndCause::GivenUp,
            Some(leave_reason),
            Some(period_start_ms),
        );
    }

    /// The QSO ends otherwise than by a message that completes it. `leave_reason`: of one given up.
    fn end(
        &mut self,
        end_cause: QSOEndCause,
        leave_reason: Option<LeaveReason>,
        period_start_ms: Option<i64>,
    ) {
        self.follow_dial();
        let how_ended = match end_cause {
            QSOEndCause::GivenUp => QSOEnd::GivenUp,
            QSOEndCause::CqCallsMade => QSOEnd::CqCallsMade,
            _ => QSOEnd::Halted,
        };
        if let Some(ended) = self.active.take() {
            let log_handover = LogHandover::NotCompleted;
            self.finished(&ended, end_cause, leave_reason, log_handover);
            self.keep(ended);
        }
        self.tell_ended(how_ended, period_start_ms);
    }

    /// The QSO is in starting again when the parts that give it starts are told.
    fn tell_ended(&mut self, how_ended: QSOEnd, period_start_ms: Option<i64>) {
        self.leave_count = None;
        self.publish();
        self.seams.selector.qso_ended(QSOEnded {
            how_ended,
            period_start_ms,
        });
    }

    /// Keeps a QSO with a station that ends unlogged ('CL-010-34').
    fn keep(&mut self, ended: Active) {
        // Without a known band a later reply could join two QSOs on different bands.
        let Some(alike) = self.alike_of(&ended) else {
            return;
        };
        self.unlogged.keep(alike, ended, self.now_ms());
    }

    /// Takes the dial frequency receive gives into the active QSO; while it gives none, the last
    /// one stays.
    fn follow_dial(&mut self) {
        let dial_hz = self.seams.receive.actual_dial_frequency_hz();
        if let Some(active) = &mut self.active {
            active.dial_hz = dial_hz.or(active.dial_hz);
        }
    }

    /// Asks the Fox verifier for the code in a message.
    fn check_fox_code(&mut self, message: &DecodedMessage) {
        let Some(query) = self.fox.query_for(message, self.now_ms()) else {
            return;
        };
        let url = self.seams.settings.fox_verification_url();
        let url = match url.trim() {
            "" => ShackSettings::FOX_VERIFICATION_URL,
            url => url,
        };
        self.seams.fox_verification.query(url, query);
    }
}

// What the neighbours are given.
impl QSO {
    /// Gives transmit and receive what has changed for them at an event.
    fn publish(&mut self) {
        self.follow_dial();
        self.move_hound_up();
        let for_transmit = (
            self.message_to_send().map(str::to_string),
            self.end_pending(),
            self.a_priori_context().other_callsign,
        );
        if for_transmit != self.given_to_transmit {
            self.given_to_transmit = for_transmit.clone();
            let (message_to_send, end_pending, other_callsign) = for_transmit;
            self.seams.transmit.message_to_send_changed(
                message_to_send,
                end_pending,
                other_callsign,
            );
        }
        let context = self.a_priori_context();
        if context != self.given_to_receive {
            self.given_to_receive = context;
            self.seams.receive.a_priori_context_changed();
        }
    }

    /// A Hound about to call calls from where a Fox listens for it ('CL-024-04').
    fn move_hound_up(&mut self) {
        let is_kept = self.tx_offset_kept();
        let Some(active) = &mut self.active else {
            return;
        };
        if self.seams.transmit.tx_offset_hz() >= HOUND_LOWEST_HZ {
            active.hound_offset_asked = false;
        } else if self.activity == Activity::Hound
            && active.step == Step::Replying
            && !active.hound_limit_reached
            && !active.hound_offset_asked
            && !is_kept
        {
            // Transmit shows the offset asked for only once it has taken it.
            active.hound_offset_asked = true;
            let drawn = self.seams.random.random_u64() % HOUND_DRAWN_OFFSETS;
            self.ask_tx_offset((HOUND_DRAWN_FROM_HZ + drawn) as f64);
        }
    }

    fn ask_tx_offset(&mut self, frequency_hz: f64) {
        self.seams
            .transmit
            .set_tx_offset(SetTxOffset { frequency_hz });
    }

    fn set_own_parity(&mut self, own_parity: PeriodParity) {
        if self.seams.station.own_parity() != own_parity {
            self.seams.station.set_own_parity(own_parity);
            self.seams.transmit.own_parity_changed(own_parity);
        }
    }

    fn now_ms(&self) -> i64 {
        self.seams.shack_time.current_time().0
    }

    fn period_ms(&self) -> i64 {
        self.seams.station.operating_mode().period_ms
    }

    fn parity_of(&self, period_start_ms: i64) -> PeriodParity {
        if period_start_ms.div_euclid(self.period_ms()) % 2 == 0 {
            PeriodParity::Even
        } else {
            PeriodParity::Odd
        }
    }
}

/// Whether a decoded message says something to the station of this callsign.
pub fn speaks_to(message: &DecodedMessage, callsign: &str) -> bool {
    let callsign = callsign.trim().to_ascii_uppercase();
    Reading::of(message).is_some_and(|reading| reading.said_to(&callsign).is_some())
}

/// Whether a RankedMessage is that of a decoded message of the same period.
fn is_of(ranked: &RankedMessage, message: &DecodedMessage) -> bool {
    ranked.decoded_message.message_number == message.message_number
        && ranked.decoded_message.content == message.content
}

fn selection_of(seams: &QSOSeams) -> Selection {
    match seams.settings.selected_contest() {
        Some(contest) => Selection::Contest(contest.id),
        None => Selection::Strategy(seams.station.selected_strategy().name),
    }
}

fn opposite(parity: PeriodParity) -> PeriodParity {
    match parity {
        PeriodParity::Even => PeriodParity::Odd,
        PeriodParity::Odd => PeriodParity::Even,
    }
}

/// Whether the other station sends it only after a signal report of the shack.
fn follows_report(class: Class) -> bool {
    matches!(class, Class::RogerReport | Class::Rogers | Class::Signoff)
}

/// Whether a message is another Hound's R and signal report.
fn is_of_a_hound(reading: &Reading) -> bool {
    reading
        .to
        .iter()
        .any(|(_, said)| matches!(said, Said::Report { roger: true, .. }))
}

fn context_of(active: Option<&Active>, answer_waits: bool) -> APrioriContext {
    let other = active.and_then(|active| active.other.as_ref());
    APrioriContext {
        other_callsign: other.map(|other| other.callsign.clone()),
        other_grid: other.and_then(|other| other.grid.clone()),
        step: active.map_or(0, |active| active.step.progress()),
        qso_active: active.is_some() || answer_waits,
    }
}
