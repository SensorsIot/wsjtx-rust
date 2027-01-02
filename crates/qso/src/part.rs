//! WsjtRustQSO::QSO: the part, its CodeSeams filled, its values and the items it takes.

use std::collections::{HashMap, VecDeque};

use wsjt_rust_bandpicture::{DecodedMessage, PayloadFields, PeriodDecoded, QSOExchange};
use wsjt_rust_ranking::{RankedList, RankedMessage, RankingResultKind};
use wsjt_rust_receive::{APrioriContext, PeriodParity, SetRxOffset};
use wsjt_rust_settings::{Activity, AnswerCallers, AutoKeys, ShackSettings};
use wsjt_rust_shacklog::ContestSerialSent;

use crate::active::{Active, OtherStation, Step};
use crate::counts::{Addressee, AtList, Counts, PskCase, StationsWorked};
use crate::fox_code::FoxChecks;
use crate::limits::tu_window;
use crate::messages::{self, Basis, Number, Own};
use crate::port::{
    CQAnswered, CallStation, DialogueEntry, FoxVerificationResult, HaltQSO, LeaveCount,
    LeaveReason, Leaving, LogHandover, MoveToFreeSlot, MoveToRxOffset, NoFreeSlot, QSOCounts,
    QSOEnd, QSOEndCause, QSOEnded, QSOFinished, QSOInLogAlready, QSOStage, SetTxOffset,
    StartAccepted, StartCQ, StartRefusal, StartRefused, TransmissionStarted, WaitingCaller,
};
use crate::ranked_list::sender;
use crate::reading::{free_text_says_73, within_report_range, Class, Party, Reading, Said};
use crate::record::{allows_callsign, band, completed_qso, Completion};
use crate::seams::{
    ControlsSeam, FoxVerificationSeam, JournalSeam, RandomSeam, ReceiveSeam, SelectorSeam,
    SettingsSeam, ShackLogSeam, ShackTimeSeam, StationAttribute, StationSeam, TransmitSeam,
};
use crate::tx_offset_choice::tx_offset_choice;
use crate::unlogged::{Alike, Heard, LeftCounts, LoggedQSOs, OtherStations, Place, UnloggedQSOs};

/// The ports of WsjtRustQSO::QSO, filled by the entry point.
pub struct QSOSeams {
    /// QSO::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// The attributes the OwnStation binds.
    pub own_station: Box<dyn StationSeam>,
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

/// How far from the Rx or the Tx offset a free text with 73 is still the OtherStation's, the limit
/// included: startTolerance of WSJT-X, `auto_sequence (decodedtext, 25, 50)` in
/// widgets/mainwindow.cpp.
const FREE_TEXT_73_TOLERANCE_HZ: i64 = 25;

/// WsjtRustQSO::QSO of one OwnStation.
///
/// The OwnStation keeps this object between starts so a late reply can resume an unlogged
/// exchange, and nobody who called is forgotten.
pub struct QSO {
    seams: QSOSeams,
    /// activityInForce as the QSO has last taken it.
    activity: Activity,
    /// The SelectionInForce as the QSO has last taken it.
    selection: Selection,
    /// None in starting.
    active: Option<Active>,
    unlogged: UnloggedQSOs,
    logged: LoggedQSOs,
    other_stations: OtherStations,
    /// The OtherStation given up or halted last, until a QSO with it starts ('CL-010-46').
    left: Option<Leaving>,
    leave_count: Option<LeaveCount>,
    /// The period of the last list taken. Ranking gives its list again when what it ranks by
    /// changes.
    last_list_ms: Option<i64>,
    /// The newest lists given, the newest last: a CallStation finds in them whom its OtherStation
    /// works.
    ranked: VecDeque<RankedList>,
    fox: FoxChecks,
    /// messageToSend, endPending and otherCallsign as transmit has them.
    given_to_transmit: (Option<String>, bool, Option<String>),
    /// aPrioriContext as receive has been told of it.
    given_to_receive: APrioriContext,
    /// From a CQ on, the waiting callers are called one after the other ('CL-010-54'). "Always" does
    /// not set it, so that back on "After a CQ" nobody is called without a CQ.
    works_callers: bool,
    /// The period of the newest transmission of the shack.
    last_sent_ms: Option<i64>,
    /// The newest period known, by a decoded message or its PeriodDecoded.
    newest_period_ms: Option<i64>,
    /// The newest decoded messages, also while no QSO is active.
    recent: VecDeque<Recent>,
    /// The signals of each callsign heard, also while no QSO is active: Free keeps clear of those
    /// of the OtherStation, however long ago he was heard ('CL-010-35'). It grows only with the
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

/// The SelectionInForce ('CL-010-41'): the contest by its id or the operating strategy by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Selection {
    Contest(String),
    Strategy(String),
}

/// A decoded message that names its sender, with his callsign.
struct Recent {
    callsign: String,
    message: DecodedMessage,
}

/// The decoded messages `recent` keeps: more than one period brings.
const RECENT_MESSAGES: usize = 256;

/// The lists `ranked` keeps: those whose OtherStations the operator still calls.
const RANKED_LISTS: usize = 8;

/// The signals of one OtherStation in the newest period with a message of his.
struct NewestSignals {
    period_start_ms: i64,
    signals_hz: Vec<i64>,
}

impl QSO {
    /// The longest time between two calls of `run`, in ms.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// WsjtRustQSO::QSO in starting.
    pub fn new(seams: QSOSeams) -> Self {
        let activity = seams.own_station.activity_in_force();
        let selection = selection_of(&seams);
        Self {
            seams,
            activity,
            selection,
            active: None,
            unlogged: UnloggedQSOs::default(),
            logged: LoggedQSOs::default(),
            other_stations: OtherStations::default(),
            left: None,
            leave_count: None,
            last_list_ms: None,
            ranked: VecDeque::new(),
            fox: FoxChecks::default(),
            given_to_transmit: (None, false, None),
            given_to_receive: context_of(None),
            works_callers: false,
            last_sent_ms: None,
            newest_period_ms: None,
            recent: VecDeque::new(),
            newest_signals: HashMap::new(),
            kept_offset: None,
        }
    }

    /// Takes the QSO on to the present: the Hound's limits, the Fox verifier's answers,
    /// houndVerified, and a changed ContestSerial in a message not yet sent ('CL-010-12').
    pub fn run(&mut self) {
        self.follow_station();
        let period_ms = self.period_ms();
        for answer in self.seams.fox_verification.answers() {
            if self.fox.take(&answer, period_ms) {
                let minute_ms = self.now_ms().div_euclid(MINUTE_MS) * MINUTE_MS;
                self.seams
                    .own_station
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
        self.call_station_with(call_station, &mut |_| {})
    }

    /// The same for who moves the Tx offset for the start: `accepted` is called once the start is
    /// accepted and before transmit is given anything of it, so that a SetTxOffset given there is
    /// before the first message in transmit's queue. At a refusal it is not called.
    pub fn call_station_with(
        &mut self,
        call_station: CallStation,
        accepted: &mut dyn FnMut(StartAccepted),
    ) -> Option<StartRefused> {
        self.follow_station();
        self.call(
            &call_station.received_message,
            call_station.chosen_by_operator,
            QSOEndCause::NewStart,
            accepted,
        )
    }

    /// StartPort::startCQ; gives its startRefused where it begins nothing, and none while the QSO
    /// calls CQ already.
    pub fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused> {
        self.start_cq_with(start_cq, &mut |_| {})
    }

    /// The same with `accepted` as at `call_station_with`; it is not called either where the QSO
    /// calls CQ already.
    pub fn start_cq_with(
        &mut self,
        _start_cq: StartCQ,
        accepted: &mut dyn FnMut(StartAccepted),
    ) -> Option<StartRefused> {
        self.follow_station();
        if self.calls_cq() {
            return None;
        }
        self.start_in_place(|qso, replaced| qso.begin_cq(replaced, accepted))
    }

    /// HaltQSOPort::haltQSO and the OwnStation's own HaltQSO.
    pub fn halt_qso(&mut self, _halt_qso: HaltQSO) {
        self.follow_station();
        self.works_callers = false;
        if self.active.is_some() {
            self.leave(LeaveReason::HaltQsoGiven);
            self.end(QSOEndCause::HaltQsoGiven, None, None);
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
            self.seams.own_station.operating_mode(),
            self.seams.transmit.tx_offset_hz(),
            his_signals_hz,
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
        self.know_period(message.period_start_ms);
        self.remember(message);
        if self.activity == Activity::Hound {
            self.check_fox_code(message);
        }
        // WSJT-X's Call 1st picks an answer to a CQ as it is decoded. Here the period's list
        // selects it, once all who answered are known and ranked ('CL-010-54').
        let step_before = self.active.as_ref().map(|active| active.step);
        let from_other_parity =
            self.parity_of(message.period_start_ms) != self.seams.own_station.own_parity();
        let reading = Reading::of(message);
        match &reading {
            Some(reading) if self.is_of_other(reading) => {
                self.take_of_other(message, reading, from_other_parity);
            }
            Some(reading) => self.hear(message, reading),
            None if from_other_parity => self.take_free_text(message),
            None => {}
        }
        if let Some(active) = &mut self.active {
            // By the state, not by the text: a changed ContestSerial alters the text without an
            // answer.
            if Some(active.step) != step_before {
                if let Some(counts) = &mut active.counts {
                    counts.step_changed();
                }
                active.step_changed_at(message.period_start_ms);
            }
        }
        self.make_messages();
        self.publish();
    }

    /// Takes a decoded message of the QSO's OtherStation.
    fn take_of_other(
        &mut self,
        message: &DecodedMessage,
        reading: &Reading,
        from_other_parity: bool,
    ) {
        let Some(active) = &mut self.active else {
            return;
        };
        // WSJT-X can stop a call when he answers someone else within 50 Hz of Tx
        // (planAutoSequence). Show whom he is working and leave the offset alone.
        // He may still answer us before the operator's calling limit.
        active.follow_busy(message, reading);
        if let Some(said) = reading.said_to(&active.own.callsign) {
            if from_other_parity {
                // Also one that `count` leaves out.
                active.hears_from_him();
            }
            // WSJT-X moves Rx only where it reacts to a message. Here a repeat moves it too, so
            // that Tx=Rx sends where the OtherStation is now.
            if self.activity != Activity::Hound {
                self.ask_rx_offset_of(message);
            }
            if from_other_parity {
                self.count(message, said);
                // Neither a message without a QSO exchange nor one of another contest counts for the
                // OtherStation being worked.
                if matches!(said.class(self.activity), None | Some(Class::Other)) {
                    return;
                }
            }
        }
        if from_other_parity {
            self.follow_waiting(message, reading);
        }
    }

    /// Takes a decoded message that names no sender, of a period of the OtherStation's parity.
    fn take_free_text(&mut self, message: &DecodedMessage) {
        let Some(PayloadFields::FreeText(free_text)) = &message.fields else {
            return;
        };
        let Some(active) = self.active.as_mut().filter(|active| active.other.is_some()) else {
            return;
        };
        active.follow_free_text(message);
        if free_text_says_73(&free_text.value) && self.takes_free_text_73(message) {
            self.count(message, &Said::SeventyThree);
        }
    }

    /// Takes a decoded message of an OtherStation that is not the QSO's: his interrupted QSO goes
    /// on by it ('CL-010-34'), and he may wait for an answer ('CL-010-55').
    fn hear(&mut self, message: &DecodedMessage, reading: &Reading) {
        if self.activity == Activity::Hound || reading.multi_message {
            return;
        }
        let own_callsign = self.own_callsign();
        if let (Some(callsign), Some(said)) =
            (reading.from.callsign(), reading.said_to(&own_callsign))
        {
            if let Some(alike) = self.alike_now(callsign) {
                self.take_into_kept(&alike, message, said);
            }
        }
        self.follow_waiting(message, reading);
    }

    /// Takes a message to the shack into the interrupted QSO of its OtherStation, unless it belongs
    /// to a logged one. A confirmation that makes that QSO complete logs it at once ('CL-085-02').
    fn take_into_kept(&mut self, alike: &Alike, message: &DecodedMessage, said: &Said) {
        let (activity, now_ms) = (self.activity, self.now_ms());
        let Some(class) = said.class(activity) else {
            return;
        };
        if follows_report(class) && self.logged.has(alike) {
            return;
        }
        let Some(kept) = self.unlogged.get_mut(alike, now_ms) else {
            return;
        };
        if kept.has_counted(message) {
            return;
        }
        kept.take(message, said, activity, now_ms);
        if matches!(class, Class::Rogers | Class::Signoff) && kept.has_both_reports() {
            if let Some(completed) = self.unlogged.take(alike, now_ms) {
                let log_handover = self.log(&completed);
                self.finished(&completed, QSOEndCause::Completed, None, log_handover);
            }
        }
    }

    /// Takes what a message says of the waiting of its OtherStation ('CL-010-55').
    fn follow_waiting(&mut self, message: &DecodedMessage, reading: &Reading) {
        let own_callsign = self.own_callsign();
        let Some(callsign) = reading.from.callsign() else {
            return;
        };
        if self.activity == Activity::Hound || reading.multi_message || callsign == own_callsign {
            return;
        }
        let heard = match reading.said_to(&own_callsign) {
            Some(said) => Heard::Shack(self.answer_to(callsign, said)),
            None if reading.to.iter().all(|(to, _)| *to == Party::Everybody) => Heard::Everybody,
            None => Heard::Another,
        };
        self.other_stations.heard(callsign, message, heard);
    }

    /// The answer a message to the shack asks for ('CL-010-02'). Whoever sends the QSO exchange of
    /// another contest calls the shack all the same.
    fn answer_to(&self, callsign: &str, said: &Said) -> Option<Step> {
        let Some(class) = said.class(self.activity) else {
            return Some(Step::SignalReport);
        };
        Step::answering(class, self.has_report_of(callsign))
    }

    /// Whether the SignalReport or QSO exchange of an OtherStation has come, in his QSO in
    /// progress, an interrupted or a logged one.
    fn has_report_of(&self, callsign: &str) -> bool {
        let has_in = |qso: &Active| qso.exchange_rcvd.is_some() || qso.logged.is_some();
        if self.other_callsign() == Some(callsign) && self.active.as_ref().is_some_and(has_in) {
            return true;
        }
        self.alike_now(callsign).is_some_and(|alike| {
            self.logged.has(&alike) || self.unlogged.get(&alike, self.now_ms()).is_some_and(has_in)
        })
    }

    /// DecodedMessagePort::periodDecoded: the period's messages of the OtherStation settle
    /// busyWith, which stays absent under the Hound ('CL-010-28'), and the OtherStation of an
    /// earlier QSO is judged before ranking gives the period's list ('CL-010-45').
    pub fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        self.follow_station();
        let start_ms = period_decoded.period_start_ms;
        self.know_period(start_ms);
        if period_decoded.complete {
            self.judge_left(start_ms);
        }
        if let Some(active) = &mut self.active {
            active.settle_busy(start_ms);
            if self.activity == Activity::Hound {
                active.busy_with = None;
            }
        }
        self.publish();
    }

    /// Counts for each OtherStation that had a transmission in the period before and is not the
    /// QSO's now, and gives up one that repeats after his complete QSO ('CL-010-44', 'CL-010-45').
    fn judge_left(&mut self, period_start_ms: i64) {
        if self.activity == Activity::Hound {
            return;
        }
        let own_callsign = self.own_callsign();
        let keys = self.keys();
        for callsign in self
            .other_stations
            .left_after(period_start_ms - self.period_ms())
        {
            if self.other_callsign() == Some(callsign.as_str()) {
                continue;
            }
            let Some(mut left) = self.other_stations.take_counts(&callsign) else {
                continue;
            };
            let (mut to, mut signs_off, mut brings_new) = (Vec::new(), false, false);
            for recent in &self.recent {
                if recent.callsign != callsign || recent.message.period_start_ms != period_start_ms
                {
                    continue;
                }
                let Some(reading) = Reading::of(&recent.message) else {
                    continue;
                };
                to.extend(reading.to.iter().map(|(to, _)| Addressee::of_party(to)));
                if let Some(said) = reading.said_to(&own_callsign) {
                    match self.answer_to(&callsign, said) {
                        None => signs_off = true,
                        Some(step) => {
                            brings_new |= left.counts.newest_sent() != Some(step.message());
                        }
                    }
                }
            }
            if signs_off {
                // Nothing of his is open now, and a later call of his begins at zero.
                continue;
            }
            let psk_case = self.psk_case(&callsign);
            left.counts
                .count_left(&to, brings_new, &own_callsign, &keys, psk_case);
            if left.is_complete && left.counts.is_limit_reached(&keys) {
                self.exclude(&callsign);
            } else {
                self.other_stations.leave_counts(&callsign, left);
            }
        }
    }

    /// RankedListPort::rankedList. Update the counts and decide whether to end calling, or call
    /// who waits.
    pub fn ranked_list(&mut self, ranked_list: &RankedList) {
        self.follow_station();
        self.remember_ranked(ranked_list);
        let period = ranked_list.period_decoded;
        let start_ms = period.period_start_ms;
        if let Some(active) = &mut self.active {
            active.end_wait_at(start_ms);
        }
        // An incomplete list judges nobody, so the calls go on.
        if period.complete && self.last_list_ms != Some(start_ms) {
            self.last_list_ms = Some(start_ms);
            self.judge(ranked_list);
            self.work_callers(ranked_list);
        }
        // Once a caller has taken the QSO's place: the message given back before would go out.
        self.publish();
    }

    /// Judges the QSO with an OtherStation at a complete list.
    fn judge(&mut self, ranked_list: &RankedList) {
        let start_ms = ranked_list.period_decoded.period_start_ms;
        let is_hound = self.activity == Activity::Hound;
        let (keys, period_ms) = (self.keys(), self.period_ms());
        let of_his_parity = self.parity_of(start_ms) != self.seams.own_station.own_parity();
        let Some(other_callsign) = self.other_callsign().map(str::to_string) else {
            return;
        };
        let psk_case = self.psk_case(&other_callsign);
        let Some(active) = &mut self.active else {
            return;
        };
        let Some(message_to_send) = active.text_or_withheld().map(|text| text.number) else {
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
            message_to_send,
            qso_stage: active.stage(),
            psk_case,
        };
        let Some(counts) = &mut active.counts else {
            return;
        };
        let in_list = counts.follow(ranked_list, &now);
        if is_hound {
            return;
        }
        match counts.count(ranked_list, &now, in_list) {
            Some(leave_reason) => self.give_up(leave_reason, start_ms),
            None => {
                self.leave_count = Some(counts.leave_count(&keys));
                if active.is_before_unjudged(start_ms) {
                    self.decide_end_pending();
                }
            }
        }
    }

    /// Whether the QSO calls the waiting callers itself while Auto is off. After an emergency halt
    /// only the operator keys the transmitter again ('CL-008-20').
    fn answers_callers(&self) -> bool {
        let is_always = self.seams.settings.answer_callers() == AnswerCallers::Always;
        (is_always || self.works_callers) && !self.seams.own_station.emergency_halted()
    }

    /// Calls the waiting caller on top of a complete list without Auto ('CL-010-54').
    fn work_callers(&mut self, list: &RankedList) {
        // Only the first: where he is refused, a lower row would call another than the OtherStation
        // the operator sees on top in Band Activity.
        let first = list
            .ranked_messages
            .first()
            .filter(|first| first.result_kind == Some(RankingResultKind::CallsOwnCallsign));
        let is_over = |sent_ms: i64| sent_ms < list.period_decoded.period_start_ms;
        if first.is_none() && self.active.is_none() && self.last_sent_ms.is_none_or(is_over) {
            self.works_callers = false;
        }
        let is_free = self.active.as_ref().is_none_or(|active| {
            active.counts.as_ref().is_none_or(|counts| {
                active.stage() == QSOStage::BeforeRunningQSO && counts.nothing_new()
            })
        });
        let calls_callers = self.answers_callers() && !self.seams.own_station.auto_on();
        if !calls_callers || !is_free || self.activity == Activity::Hound {
            return;
        }
        let Some((first, other_callsign)) =
            first.and_then(|first| Some((first, sender(&first.decoded_message)?)))
        else {
            return;
        };
        if self.other_callsign() == Some(other_callsign.as_str()) {
            return;
        }
        let waiting = self
            .other_stations
            .waiting_message(&other_callsign)
            .cloned();
        let Some(message) = waiting.or_else(|| self.decoded_message_of(first)) else {
            return;
        };
        let refused = self.call(&message, false, QSOEndCause::CqAnswered, &mut |_| {});
        self.seams.journal.cq_answered(CQAnswered {
            other_callsign,
            start_refusal: refused.map(|refused| refused.reason),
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
        let can_hand_over = self.answers_callers() || self.seams.own_station.auto_on();
        let Some(active) = &mut self.active else {
            return;
        };
        let qso_stage = active.stage();
        let can_hand_over = can_hand_over && qso_stage == QSOStage::BeforeRunningQSO;
        if let (Some(counts), Some(text)) = (&active.counts, active.text_or_withheld()) {
            let can_give_up =
                || counts.next_list_can_give_up(&keys, psk_case, text.number, qso_stage);
            active.end_pending =
                active.can_be_completed() || !is_hound && (can_hand_over || can_give_up());
        }
    }

    pub fn transmission_started(&mut self, transmission_started: TransmissionStarted) {
        let now_ms = self.now_ms();
        self.seams
            .own_station
            .set_last_transmission_start_ms(now_ms);
        self.follow_station();
        let sent = transmission_started.sent_message;
        let Some(active) = &mut self.active else {
            return;
        };
        // A transmission of the QSO before this one enters nothing here.
        let Some(text) = active.sent_text(&sent.content).cloned() else {
            return;
        };
        self.last_sent_ms = Some(sent.period_start_ms);
        let ends = active.take_transmission(&text, &sent.content, sent.period_start_ms);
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
            counts.transmitted(sent.period_start_ms, text.number);
        } else {
            active.cq_calls_made += 1;
            if active.cq_calls_made >= self.keys().cq_calls {
                self.end(QSOEndCause::CqCallsMade, None, Some(sent.period_start_ms));
                return;
            }
        }
        self.sent_to_station(text.number);
        if ends {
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

    /// A message to the QSO's OtherStation has gone on the air.
    fn sent_to_station(&mut self, number: Number) {
        let Some(active) = &self.active else {
            return;
        };
        let Some(other) = &active.other else {
            return;
        };
        self.other_stations.sent(&other.callsign, number);
        // The shack's report in a new QSO: what he sends after it belongs to the new one.
        if active.logged.is_none() && matches!(number, Number::Tx2 | Number::Tx3) {
            if let Some(alike) = self.alike_now(&other.callsign) {
                self.logged.remove(&alike);
            }
        }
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
                if !self.seams.own_station.receive_ready() {
                    self.works_callers = false;
                    if self.other_callsign().is_some() {
                        self.end(QSOEndCause::ReceiveNotReady, None, None);
                    }
                }
            }
        }
    }

    /// QSO::aPrioriContext; its otherCallsign is that of StartPort too.
    pub fn a_priori_context(&self) -> APrioriContext {
        context_of(self.active.as_ref())
    }

    /// QSO::qsoInProgress, StartPort::qsoActive.
    pub fn qso_in_progress(&self) -> bool {
        self.active.is_some()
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
        self.active.as_ref()?.message_or_withheld()
    }

    /// QSO::callsCQ ('CL-011-04'); false from the start of the last call on, while that is still on the
    /// air.
    pub fn calls_cq(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.other.is_none())
    }

    /// QSO::endPending: the OtherStation's period can end the QSO without another transmission,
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

    /// QSO::waitingCallers ('CL-010-55'); none while the band is another than the one they called on.
    pub fn waiting_callers(&self) -> Vec<WaitingCaller> {
        if self.seams.own_station.activity_in_force() == Activity::Hound {
            return Vec::new();
        }
        self.other_stations
            .waiting_callers(self.place_now().as_ref(), self.other_callsign())
    }

    pub fn qso_exchange_sent(&self) -> Option<&QSOExchange> {
        self.active.as_ref()?.exchange_sent.as_ref()
    }

    /// Messages of the active exchange, oldest first.
    pub fn dialogue(&self) -> &[DialogueEntry] {
        self.active
            .as_ref()
            .map_or(&[], |active| active.dialogue.entries())
    }

    /// QSO::qsoCounts, StartPort::qsoCounts.
    pub fn qso_counts(&self) -> Option<QSOCounts> {
        let active = self.active.as_ref()?;
        Some(active.counts.as_ref()?.qso_counts(active.stage()))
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
        (!self.seams.own_station.receive_ready()).then_some(StartRefused {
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
            .own_station
            .fox_verified_minute_ms()
            .is_some_and(|minute_ms| (0..2 * MINUTE_MS).contains(&(self.now_ms() - minute_ms)))
    }
}

// The starts.
impl QSO {
    /// Calls the OtherStation of a received message; `end_cause`: how what is active ends by it.
    fn call(
        &mut self,
        given: &DecodedMessage,
        chosen_by_operator: bool,
        end_cause: QSOEndCause,
        accepted: &mut dyn FnMut(StartAccepted),
    ) -> Option<StartRefused> {
        if let Some(refused) = self.call_refused() {
            return Some(refused);
        }
        let message = self.deciding_message(given);
        let refused = self.start_in_place(|qso, replaced| {
            qso.start_with(&message, chosen_by_operator, replaced, end_cause, accepted)
        });
        if refused.is_none() {
            self.renew_leave_count();
        }
        refused
    }

    /// The message by which the OtherStation of `given` is called: outside the Hound his last one.
    fn deciding_message(&self, given: &DecodedMessage) -> DecodedMessage {
        let reading = Reading::of(given)
            .filter(|reading| !reading.multi_message && self.activity != Activity::Hound);
        let callsign = reading.as_ref().and_then(|reading| reading.from.callsign());
        callsign
            .map_or(given, |callsign| {
                self.other_stations.deciding_message(callsign, given)
            })
            .clone()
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
        // The list that gives one OtherStation up can start the QSO with a caller, and ranking asks
        // only after that who was left ('CL-097-15').
        let other = self.other_callsign();
        if self.left.as_ref().map(|left| left.other_callsign.as_str()) == other {
            self.left = None;
        }
        self.leave_count = None;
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
            let log_handover = ended.logged.unwrap_or(LogHandover::NotCompleted);
            self.finished(&ended, end_cause, None, log_handover);
        }
    }

    /// Tells who gives the start of it. Transmit must have been given nothing of it before.
    fn tell_accepted(&self, own_parity: PeriodParity, accepted: &mut dyn FnMut(StartAccepted)) {
        accepted(StartAccepted {
            other_callsign: self.other_callsign().map(str::to_string),
            qso_counts: self.qso_counts(),
            own_parity,
            tx_offset_kept: self.tx_offset_kept(),
        });
    }

    fn begin_cq(
        &mut self,
        replaced: Option<Active>,
        accepted: &mut dyn FnMut(StartAccepted),
    ) -> Result<(), StartRefusal> {
        let own = self.own_of_start()?;
        if self.activity == Activity::Hound {
            return Err(StartRefusal::HoundCallsNoCq);
        }
        let basis = self.basis_of_start(0, false);
        let cq = messages::cq(&own, &basis).ok_or_else(|| messages::why_not_made(&basis))?;
        self.leave_counts_of(replaced.as_ref());
        self.end_replaced(replaced, QSOEndCause::NewStart);
        let now_ms = self.now_ms();
        self.active = Some(Active::new(Step::Calling, own, basis, vec![cq], now_ms));
        self.works_callers = true;
        self.kept_offset = None;
        self.tell_accepted(self.seams.own_station.own_parity(), accepted);
        self.publish();
        Ok(())
    }

    /// Starts the QSO with the OtherStation of a received message, his last one.
    fn start_with(
        &mut self,
        message: &DecodedMessage,
        chosen_by_operator: bool,
        replaced: Option<Active>,
        end_cause: QSOEndCause,
        accepted: &mut dyn FnMut(StartAccepted),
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
        let class = said.and_then(|said| said.class(self.activity));
        if !is_hound && class == Some(Class::Signoff) {
            return Err(StartRefusal::NothingToAnswer);
        }
        let now_ms = self.now_ms();
        let stations_worked = StationsWorked::at_call(
            callsign,
            &own.callsign,
            (message.period_start_ms, &reading),
            self.ranked.iter(),
        );
        let alike = self.alike_now(callsign);
        // Only his CQ, his call and his plain report begin a new QSO after a logged one.
        let answers_logged = !is_hound
            && class.is_some_and(follows_report)
            && alike.as_ref().is_some_and(|alike| self.logged.has(alike));
        let is_replaced = alike.is_some()
            && replaced
                .as_ref()
                .and_then(|replaced| self.alike_of(replaced))
                == alike;
        let earlier = alike
            .as_ref()
            .and_then(|alike| self.unlogged.take(alike, now_ms));
        let replaced_goes_on = earlier.is_some() && is_replaced;
        let has_his_report = answers_logged
            || earlier
                .as_ref()
                .is_some_and(|earlier| earlier.exchange_rcvd.is_some());
        let step = Step::of_start(self.activity, said, has_his_report);
        let mut basis = self.basis_of_start(message.snr_db, true);
        // What an earlier QSO that goes on has sent stays: its ContestSerial and its report.
        if let Some(earlier) = &earlier {
            basis.contest_serial = earlier.serial_sent.unwrap_or(basis.contest_serial);
            if !is_hound && earlier.exchange_sent.is_some() {
                basis.report_db = earlier.report_db;
            }
        }
        let texts = messages::with_station(&own, callsign, &basis)
            .ok_or_else(|| messages::why_not_made(&basis))?;
        self.leave_counts_of(replaced.as_ref());
        self.end_replaced(replaced.filter(|_| !replaced_goes_on), end_cause);

        // The received message counts also where the QSO has not had it as a decoded one.
        self.follow_signals(callsign, message);
        let offset_hz = message.frequency_hz.round();
        // The Hound answers the Fox's SignalReport on the Fox's frequency.
        let answers_fox = is_hound && step == Step::RogerSignalReport;
        let mut active = Active::new(step, own, basis, texts, now_ms);
        active.other = Some(OtherStation::of(callsign, message, &reading));
        if let Some(earlier) = earlier {
            active.go_on_as(earlier);
        }
        active.logged = answers_logged.then_some(LogHandover::LoggedAlready);
        if let Some(said) = said {
            active.started_by(message.period_start_ms);
            active.take(message, said, self.activity, now_ms);
            // A selected RR73 can open the same window for thanks as a later decode.
            if *said == (Said::Rogers { rr73: true }) {
                self.seams.own_station.set_previous_rr73_ms(now_ms);
            }
        }
        if answers_fox {
            active.take_fox_report(message);
        }
        let mut counts = Counts::at_call(
            message.period_start_ms,
            stations_worked,
            active.text_or_withheld().map(|text| text.number),
        );
        let left = self.other_stations.take_counts(callsign).filter(|left| {
            !chosen_by_operator && !is_hound && left.go_on_at(step.message(), said.is_some())
        });
        if let Some(left) = left {
            counts.go_on_from(&left.counts);
        }
        active.counts = Some(counts);
        self.active = Some(active);
        self.other_stations.called(callsign);
        // The QSO has not had every message it is started on as a decoded one.
        self.follow_waiting(message, &reading);
        if !is_hound && class == Some(Class::Rogers) {
            self.log_if_complete();
        }

        // Also a logged QSO in progress goes on where his message belongs to it.
        let goes_on = replaced_goes_on || is_replaced && answers_logged;
        if answers_fox || !goes_on {
            self.kept_offset = None;
        }
        let own_parity = opposite(parity);
        self.tell_accepted(own_parity, accepted);
        self.set_own_parity(own_parity);
        self.ask_rx_offset_of(message);
        if answers_fox {
            self.ask_tx_offset(offset_hz);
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

    /// The decoded message of a RankedMessage, as the band picture gave it to the QSO.
    fn decoded_message_of(&self, ranked: &RankedMessage) -> Option<DecodedMessage> {
        let mut newest = self.recent.iter().rev().map(|recent| &recent.message);
        newest.find(|message| is_of(ranked, message)).cloned()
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

    /// Takes a message of an OtherStation into the signals of his newest period.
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

    /// Asks receive for the Rx offset of a message of the OtherStation ('CL-010-11').
    fn ask_rx_offset_of(&mut self, message: &DecodedMessage) {
        self.seams.receive.set_rx_offset(SetRxOffset {
            frequency_hz: message.frequency_hz.round(),
        });
    }

    /// The place at which the shack is called now; None while the band is unknown.
    fn place_now(&self) -> Option<Place> {
        Some(Place {
            own_callsign: self.own_callsign(),
            band: self.band_now()?,
            operating_mode: self.seams.own_station.operating_mode(),
        })
    }

    /// The shack's callsign, in capitals.
    fn own_callsign(&self) -> String {
        self.seams.settings.callsign().trim().to_ascii_uppercase()
    }

    /// The counts of what is replaced stay with its OtherStation ('CL-010-44').
    fn leave_counts_of(&mut self, ended: Option<&Active>) {
        let Some((other, counts)) =
            ended.and_then(|ended| Some((ended.other.as_ref()?, ended.counts.clone()?)))
        else {
            return;
        };
        let is_complete = ended.is_some_and(|ended| ended.logged.is_some());
        let left = LeftCounts {
            counts,
            is_complete,
        };
        self.other_stations.leave_counts(&other.callsign, left);
    }

    /// Shuts an OtherStation out for the retry pause ('CL-010-55').
    fn exclude(&mut self, callsign: &str) {
        let newest_ms = self.newest_period_ms.unwrap_or_else(|| self.now_ms());
        self.other_stations.exclude(callsign, newest_ms);
    }

    fn know_period(&mut self, period_start_ms: i64) {
        self.newest_period_ms = self.newest_period_ms.max(Some(period_start_ms));
    }

    /// The band of the DialFrequency receive gives now.
    fn band_now(&self) -> Option<String> {
        band(self.seams.receive.actual_dial_frequency_hz()?)
    }

    /// What a start with an OtherStation now has alike with a kept QSO ('CL-010-34'); None while
    /// the band is unknown.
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
            operating_mode: self.seams.own_station.operating_mode(),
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
        let own_station = &self.seams.own_station;
        let now_ms = self.now_ms();
        // WSJT-X genStdMsgs checks elapsed whole seconds with strict bounds on a double
        // click. Our Roundup start includes both exact deadlines. Tightening either
        // would drop the thanks from a reply exactly at that boundary.
        let within = |time_ms: Option<i64>, longest_s: i64| {
            time_ms.is_some_and(|time_ms| (0..=longest_s * 1000).contains(&(now_ms - time_ms)))
        };
        Basis {
            activity: self.activity,
            qso_exchange: own_station.qso_exchange(),
            contest_serial: self.seams.shack_log.next_contest_serial(),
            report_db: within_report_range(snr_db),
            with_thanks: by_call_station
                && own_station.operating_mode().thanks_with_next_message
                && self.activity == Activity::Rtty
                && within(
                    own_station.last_transmission_start_ms(),
                    tu_window::LAST_TRANSMISSION_S,
                )
                && within(own_station.previous_rr73_ms(), tu_window::LAST_RR73_S),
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

    /// Whether a free text with 73, which names nobody, is taken as the OtherStation's: from the
    /// shack's R and SignalReport on, near the Rx or the Tx offset. Never under the Hound, for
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

    /// Counts what a message of the OtherStation in his parity says to the shack.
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
        let is_hound = activity == Activity::Hound;
        let belongs_to_logged = !is_hound
            && follows_report(class)
            && self
                .alike_of(active)
                .is_some_and(|alike| self.logged.has(&alike));
        let period_start_ms = message.period_start_ms;
        let Some(active) = &mut self.active else {
            return;
        };
        if active.logged.is_none() {
            active.logged = belongs_to_logged.then_some(LogHandover::LoggedAlready);
        } else if matches!(class, Class::Grid | Class::Report)
            && !active.has_counted_of(period_start_ms)
        {
            active.begin_anew(message, now_ms);
        }
        active.take(message, said, activity, now_ms);
        let is_rr73 = *said == Said::Rogers { rr73: true };
        if is_rr73 {
            self.seams.own_station.set_previous_rr73_ms(now_ms);
        }
        if is_hound {
            if class == Class::Report {
                let offset_hz = active.take_fox_report(message);
                self.kept_offset = None;
                self.ask_tx_offset(offset_hz as f64);
            } else if is_rr73 {
                self.complete(period_start_ms);
            }
        } else if class == Class::Signoff {
            self.sign_off(period_start_ms);
        } else {
            let has_his_report = active.exchange_rcvd.is_some() || active.logged.is_some();
            let step = active
                .furthest_of_period(period_start_ms, |from| from.after(class, has_his_report));
            if step != active.step {
                active.step = step;
                active.hound_limit_reached = false;
            }
            if class == Class::Rogers {
                self.log_if_complete();
            }
        }
    }

    /// Logs the QSO in progress at the reception of his confirmation, where it is complete
    /// ('CL-085-02'). It goes on for the shack's 73.
    fn log_if_complete(&mut self) {
        let complete = self
            .active
            .as_ref()
            .filter(|active| active.logged.is_none() && active.has_both_reports())
            .cloned();
        if let Some(complete) = complete {
            let log_handover = self.log(&complete);
            if let Some(active) = &mut self.active {
                active.logged = Some(log_handover);
            }
        }
    }

    /// His 73 ends the QSO at once ('CL-011-04').
    fn sign_off(&mut self, period_start_ms: i64) {
        self.log_if_complete();
        if let Some(other_callsign) = self.other_callsign().map(str::to_string) {
            self.other_stations.signed_off(&other_callsign);
        }
        let is_complete = self.active.as_ref().is_some_and(|a| a.logged.is_some());
        let end_cause = if is_complete {
            QSOEndCause::Completed
        } else {
            QSOEndCause::SignedOff
        };
        self.end(end_cause, None, Some(period_start_ms));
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

    /// Takes a change of the Tx offset, of the place, of the SelectionInForce and of
    /// activityInForce.
    fn follow_station(&mut self) {
        self.follow_tx_offset();
        let place = self.place_now();
        self.other_stations.follow(place);
        let selection = selection_of(&self.seams);
        let selection_changed = selection != self.selection;
        if selection_changed {
            self.selection = selection;
            self.follow_selection();
        }
        let activity = self.seams.own_station.activity_in_force();
        if activity == self.activity {
            if selection_changed {
                self.publish();
            }
            return;
        }
        let hound_ends = self.activity == Activity::Hound;
        if hound_ends {
            self.seams.own_station.set_fox_verified_minute_ms(None);
            self.fox.forget_queries();
        }
        self.activity = activity;
        if activity == Activity::Hound {
            self.works_callers = false;
            self.other_stations.clear();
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

    /// The counts go on under the new SelectionInForce ('CL-010-44'), and whether the next message
    /// waits is decided by it ('CL-010-03').
    fn follow_selection(&mut self) {
        let keys = self.keys();
        let own_station = &self.seams.own_station;
        let psk_spots_in_use = own_station.psk_spots_in_use();
        let (heard_by, sending) = (own_station.heard_by(), own_station.sending_psk_spots());
        let psk_case =
            |callsign: &str| PskCase::of(callsign, psk_spots_in_use, &heard_by, &sending);
        for (callsign, counts) in self.other_stations.counts_left() {
            counts.follow_selection(&keys, psk_case(callsign));
        }
        let Some(active) = &mut self.active else {
            return;
        };
        if let (Some(other), Some(counts)) = (&active.other, &mut active.counts) {
            counts.follow_selection(&keys, psk_case(&other.callsign));
        }
        // Once the newest call is judged, the next one is due, also past the new limit.
        let awaits_judgement = active.awaits_judgement();
        self.renew_leave_count();
        if awaits_judgement {
            self.decide_end_pending();
        }
    }

    /// Begins the counts of every OtherStation anew as the Hound is left ('CL-010-44').
    fn begin_counts_anew(&mut self) {
        self.other_stations.begin_counts_anew();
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

    /// The OtherStation of the QSO in progress.
    fn other_callsign(&self) -> Option<&str> {
        let other = self.active.as_ref()?.other.as_ref()?;
        Some(&other.callsign)
    }

    /// The keys of the selection.
    fn keys(&self) -> AutoKeys {
        match self.seams.settings.selected_contest() {
            Some(contest) => contest.auto_keys,
            None => self.seams.own_station.selected_strategy().auto_keys,
        }
    }

    fn psk_case(&self, callsign: &str) -> PskCase {
        let own_station = &self.seams.own_station;
        PskCase::of(
            callsign,
            own_station.psk_spots_in_use(),
            &own_station.heard_by(),
            &own_station.sending_psk_spots(),
        )
    }

    /// Makes the messages anew where what they are made of has changed.
    fn make_messages(&mut self) {
        let Some(active) = &mut self.active else {
            return;
        };
        let basis = active.basis_now(
            self.activity,
            self.seams.own_station.qso_exchange(),
            self.seams.shack_log.next_contest_serial(),
        );
        active.make_messages(basis);
    }

    /// The QSO ends with a message on the air or, in the Hound, with one received. It is logged with
    /// it where that has not been done. `period_start_ms`: the period of that message.
    fn complete(&mut self, period_start_ms: i64) {
        // The Fox's RR73 completes the Hound's QSO whatever was exchanged before ('CL-024-04').
        if self.activity == Activity::Hound {
            let complete = self.active.clone().filter(|active| active.logged.is_none());
            if let Some(complete) = complete {
                let log_handover = self.log(&complete);
                if let Some(active) = &mut self.active {
                    active.logged = Some(log_handover);
                }
            }
        }
        self.log_if_complete();
        let is_complete = self.active.as_ref().is_some_and(|a| a.logged.is_some());
        let end_cause = if is_complete {
            QSOEndCause::Completed
        } else {
            // He confirmed without ever having had the shack's report.
            QSOEndCause::SignedOff
        };
        self.end(end_cause, None, Some(period_start_ms));
    }

    /// Gives a QSO that completes to the shack log, and one with the LoggedLast OtherStation to the
    /// controls instead ('CL-085-02'). The one kept of the same OtherStation goes ('CL-010-34').
    fn log(&mut self, active: &Active) -> LogHandover {
        let (now_ms, period_ms) = (self.now_ms(), self.period_ms());
        // The last known one, which `active` has, is not for the record.
        let dial_hz = self.seams.receive.actual_dial_frequency_hz();
        let Some(other) = active.other.clone() else {
            return LogHandover::NotCompleted;
        };
        if let Some(alike) = self.alike_of(active) {
            self.unlogged.take(&alike, now_ms);
            self.logged.add(alike);
        }
        if let Some(band) = dial_hz.and_then(band) {
            let operating_mode = self.seams.own_station.operating_mode();
            let last = self.seams.shack_log.station_logged_last();
            let is_logged_last = last.is_some_and(|last| {
                last.holds_for(
                    &other.callsign,
                    &band,
                    operating_mode,
                    other.grid.as_deref(),
                )
            });
            if is_logged_last {
                self.seams.controls.qso_in_log_already(QSOInLogAlready {
                    other_callsign: other.callsign,
                });
                return LogHandover::LoggedAlready;
            }
        }
        // WSJT-X's Log QSO dialog lets the operator edit each record. Without that
        // prompt take operator and comment from settings, power and propagation from
        // this OtherStation and omit the name, for which we have no source.
        let written = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
        let (settings, own_station) = (&self.seams.settings, &self.seams.own_station);
        let completion = Completion {
            random: [
                self.seams.random.random_u64(),
                self.seams.random.random_u64(),
            ],
            other_callsign: other.callsign,
            other_grid: other.grid,
            operating_mode: own_station.operating_mode(),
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
            tx_power: written(own_station.tx_power()),
            propagation_mode: written(own_station.propagation_mode()),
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

    /// The QSO gives up its OtherStation at the list of a period.
    fn give_up(&mut self, leave_reason: LeaveReason, period_start_ms: i64) {
        self.leave(leave_reason);
        self.end(
            QSOEndCause::GivenUp,
            Some(leave_reason),
            Some(period_start_ms),
        );
    }

    /// Names the OtherStation of the QSO that is about to end in QSO::left ('CL-010-46'); a CQ has
    /// none.
    fn leave(&mut self, leave_reason: LeaveReason) {
        self.left = self.other_callsign().map(|other_callsign| Leaving {
            other_callsign: other_callsign.to_string(),
            leave_reason,
        });
    }

    /// The QSO or the CQ ends. `leave_reason`: of an OtherStation given up.
    fn end(
        &mut self,
        end_cause: QSOEndCause,
        leave_reason: Option<LeaveReason>,
        period_start_ms: Option<i64>,
    ) {
        self.follow_dial();
        let log_handover = self.active.as_ref().and_then(|active| active.logged);
        let how_ended = match end_cause {
            _ if log_handover.is_some() => QSOEnd::Logged,
            QSOEndCause::GivenUp => QSOEnd::GivenUp,
            QSOEndCause::CqCallsMade => QSOEnd::CqCallsMade,
            _ => QSOEnd::Halted,
        };
        if let Some(ended) = self.active.take() {
            let log_handover = log_handover.unwrap_or(LogHandover::NotCompleted);
            self.finished(&ended, end_cause, leave_reason, log_handover);
            self.leave_station(&ended, end_cause, leave_reason);
            self.keep(ended);
        }
        self.tell_ended(how_ended, period_start_ms);
    }

    /// What stays of the OtherStation of an ended QSO beside what was exchanged: his counts, or
    /// that he is shut out. Without either his counts begin anew at his next call.
    fn leave_station(
        &mut self,
        ended: &Active,
        end_cause: QSOEndCause,
        leave_reason: Option<LeaveReason>,
    ) {
        let Some(other) = &ended.other else {
            return;
        };
        match end_cause {
            QSOEndCause::GivenUp if leave_reason == Some(LeaveReason::WorksAnother) => {}
            QSOEndCause::GivenUp | QSOEndCause::HaltQsoGiven => self.exclude(&other.callsign),
            QSOEndCause::SignedOff => {}
            _ => self.leave_counts_of(Some(ended)),
        }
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

    /// Keeps a QSO with an OtherStation that ends unlogged ('CL-010-34').
    fn keep(&mut self, ended: Active) {
        if ended.logged.is_some() {
            return;
        }
        // Without a known band a later reply could join two QSOs on different bands.
        let Some(alike) = self.alike_of(&ended) else {
            return;
        };
        self.unlogged.keep(alike, ended, self.now_ms());
    }

    /// Takes the DialFrequency receive gives into the active QSO; while it gives none, the last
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
        if self.seams.own_station.own_parity() != own_parity {
            self.seams.own_station.set_own_parity(own_parity);
            self.seams.transmit.own_parity_changed(own_parity);
        }
    }

    fn now_ms(&self) -> i64 {
        self.seams.shack_time.current_time().0
    }

    fn period_ms(&self) -> i64 {
        self.seams.own_station.operating_mode().period_ms
    }

    fn parity_of(&self, period_start_ms: i64) -> PeriodParity {
        if period_start_ms.div_euclid(self.period_ms()) % 2 == 0 {
            PeriodParity::Even
        } else {
            PeriodParity::Odd
        }
    }
}

/// Whether a decoded message says something to the OtherStation of this callsign.
pub fn speaks_to(message: &DecodedMessage, callsign: &str) -> bool {
    let callsign = callsign.trim().to_ascii_uppercase();
    Reading::of(message).is_some_and(|reading| reading.said_to(&callsign).is_some())
}

/// Whether a RankedMessage is that of a decoded message.
fn is_of(ranked: &RankedMessage, message: &DecodedMessage) -> bool {
    ranked.decoded_message.period_start_ms == message.period_start_ms
        && ranked.decoded_message.message_number == message.message_number
        && ranked.decoded_message.content == message.content
}

fn selection_of(seams: &QSOSeams) -> Selection {
    match seams.settings.selected_contest() {
        Some(contest) => Selection::Contest(contest.id),
        None => Selection::Strategy(seams.own_station.selected_strategy().name),
    }
}

fn opposite(parity: PeriodParity) -> PeriodParity {
    match parity {
        PeriodParity::Even => PeriodParity::Odd,
        PeriodParity::Odd => PeriodParity::Even,
    }
}

/// Whether the OtherStation sends it only after a SignalReport of the shack.
fn follows_report(class: Class) -> bool {
    matches!(class, Class::RogerReport | Class::Rogers | Class::Signoff)
}

/// Whether a message is another Hound's R and SignalReport.
fn is_of_a_hound(reading: &Reading) -> bool {
    reading
        .to
        .iter()
        .any(|(_, said)| matches!(said, Said::Report { roger: true, .. }))
}

fn context_of(active: Option<&Active>) -> APrioriContext {
    let other = active.and_then(|active| active.other.as_ref());
    APrioriContext {
        other_callsign: other.map(|other| other.callsign.clone()),
        other_grid: other.and_then(|other| other.grid.clone()),
        step: active.map_or(0, |active| active.step.progress()),
        qso_active: active.is_some(),
    }
}
