//! WsjtRustAuto::Auto: the part, its CodeSeams filled, its values and the items it takes.

use wsjt_rust_manualselector::StationChosen;
use wsjt_rust_qso::free_slot_choice_limits::CLEARANCE_HZ;
use wsjt_rust_qso::ranked_list::sender;
use wsjt_rust_qso::{
    qso_exchange_sendable, tx_offset_choice, Activity, ChoicePurpose, PskCase, QSOCounts, QSOEnd,
    QSOEnded, QSOExchangeKind, QSOStage, SetTxOffset, StartCQ, StartRefusal, StartRefused,
    TxChoice,
};
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::{RankedList, RankedMessage};
use wsjt_rust_receive::FreeSlotStatus;
use wsjt_rust_settings::{AutoKeys, LeaveMode, OperatingModeProperties};

use crate::limits::move_off_limits::CLEARLY_HEARD_DB;
use crate::periods::parity;
use crate::port::{AutoStart, AutoStartReason, WaitReason};
use crate::ranked::{another_caller, is_caller, signals_of, to_call};
use crate::seams::{
    JournalSeam, QsoSeam, ReceiveSeam, SettingsAttribute, SettingsSeam, StationAttribute,
    StationSeam, TransmitSeam,
};

/// The characters of a grid locator below which no QSO starts ('CL-010-01'), and those euVHF needs
/// ('CL-010-12').
const GRID_LOCATOR_MIN: usize = 4;
const GRID_LOCATOR_EU_VHF: usize = 6;

/// The ports of WsjtRustAuto::Auto, filled by the entry point.
pub struct AutoSeams {
    /// Auto::startPort.
    pub qso: Box<dyn QsoSeam>,
    /// Auto::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// Auto::freeSlotsPort.
    pub receive: Box<dyn ReceiveSeam>,
    /// Auto::txOffsetPort.
    pub transmit: Box<dyn TransmitSeam>,
    /// The attributes the station binds.
    pub station: Box<dyn StationSeam>,
    /// Auto::journalPort.
    pub journal: Box<dyn JournalSeam>,
}

/// WsjtRustAuto::Auto of one station, from its switching on to its switching off: the station makes
/// a new one each time ('CL-039-22'). It reads no clock and needs no `run`.
pub struct Auto {
    seams: AutoSeams,
    choice: Choice,
    memory: Memory,
    off_band: bool,
    wait_reason: Option<WaitReason>,
    tx_choice: Option<TxChoice>,
    /// What is in progress, as Auto last saw it. It stands until the QSOEnded of what has ended.
    work: Option<Work>,
    /// The newest list that came between an end and its QSOEnded.
    list_since_end: Option<ListSinceEnd>,
    awaited_list: Option<AwaitedList>,
    /// The period of the last list taken. Ranking gives its list again when what it ranks by
    /// changes.
    last_list_ms: Option<i64>,
    asked_offset: Option<AskedOffset>,
}

/// WsjtRustQSO::TxOffsetChoice.
type Choice = fn(
    Option<&FreeSlotStatus>,
    &OperatingModeProperties,
    f64,
    &[i64],
    ChoicePurpose,
) -> Option<TxChoice>;

/// CQ timing belongs to this run of Auto. The count to the next move stays with QsoWork.
#[derive(Debug, Default)]
struct Memory {
    cq_wait: i64,
    /// The CQ pause has taken the place of the CQ wait and is over.
    cq_due: bool,
    cq_pause_left: Option<i64>,
    /// The QSO reports the end of CQ when the last transmission starts. Neither that
    /// period nor the chance to reply should consume the operator's quiet time.
    uncounted_to_ms: Option<i64>,
}

enum Work {
    Cq,
    Qso(QsoWork),
}

/// A QSO with a station as Auto works it.
struct QsoWork {
    other: String,
    /// Keep clear of the last known signals even if a decode is missed. When Auto joins
    /// a running QSO it has no starting message and must learn them from the lists.
    signals_hz: Vec<f64>,
    /// The UnansweredCalls and the change points at the last list.
    unanswered_calls: i64,
    change_points: i64,
    /// The UnansweredCalls since the last move of the PSK case that changed the Tx offset.
    since_move: i64,
}

impl QsoWork {
    fn new(other: String, signals_hz: Vec<f64>, counts: Option<QSOCounts>) -> Self {
        Self {
            other,
            signals_hz,
            unanswered_calls: counts.map_or(0, |counts| counts.unanswered_calls),
            change_points: counts.map_or(0, |counts| counts.change_points),
            since_move: 0,
        }
    }

    /// A QSO in progress that Auto did not know of: its calls count as if Auto had been on for all
    /// of them, under the moveEvery value of now ('CL-039-22').
    fn taken_over(other: String, counts: Option<QSOCounts>, move_every: i64) -> Self {
        let mut qso = Self::new(other, Vec::new(), counts);
        qso.since_move = if move_every > 0 {
            qso.unanswered_calls % move_every
        } else {
            qso.unanswered_calls
        };
        qso
    }

    /// Takes the counts of a list; gives whether the Tx offset moves by the PSK case at it
    /// ('CL-097-05').
    fn is_move_due(&mut self, counts: QSOCounts, keys: &AutoKeys, psk_case: PskCase) -> bool {
        let is_unanswered = counts.unanswered_calls > self.unanswered_calls;
        let is_change_point = counts.change_points > self.change_points;
        self.unanswered_calls = counts.unanswered_calls;
        self.change_points = counts.change_points;
        if counts.has_progressed {
            self.since_move = 0;
            return false;
        }
        if is_unanswered {
            self.since_move += 1;
        }
        let move_every = psk_case.move_every(keys);
        move_every > 0
            && if keys.leave_mode == LeaveMode::Contest {
                is_change_point
            } else {
                is_unanswered && self.since_move >= move_every
            }
    }
}

struct ListSinceEnd {
    list: RankedList,
    /// Ranking has given it before.
    is_given_again: bool,
}

/// The list Auto takes first after an end ('CL-039-05').
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AwaitedList {
    /// That of this period or, where it does not come, the next one.
    Of(i64),
    /// The last list taken, as ranking gives it again.
    GivenAgain,
}

/// A Tx offset asked for that transmit may not have published yet.
struct AskedOffset {
    asked_hz: f64,
    published_hz: f64,
}

impl Auto {
    /// WsjtRustAuto::Auto switched on. It takes the context reasons that hold then.
    pub fn new(seams: AutoSeams) -> Self {
        Self::with_choice(seams, tx_offset_choice)
    }

    fn with_choice(seams: AutoSeams, choice: Choice) -> Self {
        let mut auto = Self {
            seams,
            choice,
            memory: Memory::default(),
            off_band: false,
            wait_reason: None,
            tx_choice: None,
            work: None,
            list_since_end: None,
            awaited_list: None,
            last_list_ms: None,
            asked_offset: None,
        };
        auto.find_work();
        auto.renew_wait_reason();
        auto
    }

    /// RankedListPort::rankedList, once the QSO has judged it.
    pub fn ranked_list(&mut self, list: RankedList) {
        let period = list.period_decoded;
        if !period.complete {
            return;
        }
        let start_ms = period.period_start_ms;
        let is_given_again = self.last_list_ms == Some(start_ms);
        if !is_given_again {
            self.last_list_ms = Some(start_ms);
            self.asked_offset = None;
            self.off_band = list.off_band;
            self.renew_wait_reason();
        }
        if self.work.is_some() && !self.seams.qso.qso_active() {
            self.list_since_end = Some(ListSinceEnd {
                list,
                is_given_again,
            });
            return;
        }
        match self.awaited_list {
            Some(AwaitedList::GivenAgain) => {}
            _ if is_given_again => return,
            Some(AwaitedList::Of(awaited_ms)) if start_ms < awaited_ms => return,
            Some(AwaitedList::Of(_)) | None => {}
        }
        self.awaited_list = None;
        self.find_work();
        match self.work.take() {
            None => self.take_waiting(&list),
            Some(Work::Cq) => self.take_in_cq(&list),
            Some(Work::Qso(qso)) => self.take_in_qso(&list, qso),
        }
    }

    /// StartPort::qsoEnded.
    pub fn qso_ended(&mut self, qso_ended: QSOEnded) {
        if self.seams.qso.qso_active() {
            // The operator has chosen a station since, and that call took over what Auto keeps.
            return;
        }
        let had_station = matches!(self.work.take(), Some(Work::Qso(_)));
        let since_end = self.list_since_end.take();
        self.memory.cq_wait = 0;
        self.memory.cq_due = false;
        let ended_ms = qso_ended.period_start_ms;
        if qso_ended.how_ended == QSOEnd::CqCallsMade {
            let quiet_periods = self.keys().cq_quiet_periods;
            self.memory.cq_pause_left = (quiet_periods > 0).then_some(quiet_periods);
            let next_period = self.operating_mode().period_ms;
            self.memory.uncounted_to_ms = ended_ms.map(|ended_ms| ended_ms + next_period);
        }
        self.awaited_list = ended_ms
            .filter(|_| self.last_list_ms < ended_ms)
            .map(AwaitedList::Of);
        if self.awaited_list.is_some() {
            return;
        }
        // Only at the end of a QSO with a station ranking gives the list again.
        let takes_given_again = had_station && ended_ms.is_some();
        match since_end {
            Some(since_end) if since_end.is_given_again == takes_given_again => {
                self.take_waiting(&since_end.list);
            }
            _ if takes_given_again => self.awaited_list = Some(AwaitedList::GivenAgain),
            _ => {}
        }
    }

    /// bandActivityChoicePort and rxFrequencyChoicePort, ManualChoicePort::stationChosen; gives the
    /// startRefused that goes back over the port it came by ('CL-039-37').
    pub fn station_chosen(&mut self, station_chosen: StationChosen) -> Option<StartRefused> {
        let message = station_chosen.ranked_message.decoded_message;
        let signals_hz = vec![message.frequency_hz];
        self.call(&message, AutoStartReason::ChosenByOperator, |_| signals_hz)
            .err()
            .map(|reason| StartRefused { reason })
    }

    /// FreeSlotsPort::receiveReady has changed.
    pub fn receive_ready_changed(&mut self) {
        self.context_changed();
    }

    /// StartPort::txOffsetKept has become true: the station transmits where the operator put the Tx
    /// offset, and the last choice goes.
    pub fn tx_offset_kept(&mut self) {
        self.tx_choice = None;
    }

    /// An attribute of SettingsSeam has changed. A change of the selected contest can change
    /// attributes of StationSeam too: each is told once all of them, at both seams, have their new
    /// values.
    pub fn settings_changed(&mut self, _attribute: SettingsAttribute) {
        self.context_changed();
    }

    /// An attribute of StationSeam has changed. Where several change together, each is told once
    /// all of them have their new values.
    pub fn station_changed(&mut self, _attribute: StationAttribute) {
        self.context_changed();
    }

    fn context_changed(&mut self) {
        self.renew_wait_reason();
    }

    pub fn wait_reason(&self) -> Option<WaitReason> {
        self.wait_reason
    }

    pub fn cq_pause_left(&self) -> Option<i64> {
        self.memory.cq_pause_left
    }

    pub fn tx_choice(&self) -> Option<TxChoice> {
        self.tx_choice
    }

    /// Takes up what is in progress that Auto did not know of.
    fn find_work(&mut self) {
        if !self.seams.qso.qso_active() {
            return;
        }
        match (self.seams.qso.other_callsign(), &self.work) {
            (None, _) => self.work = Some(Work::Cq),
            (Some(other), Some(Work::Qso(qso))) if qso.other == other => {}
            (Some(other), _) => {
                let counts = self.seams.qso.qso_counts();
                let move_every = self.psk_case(&other).move_every(&self.keys());
                self.work = Some(Work::Qso(QsoWork::taken_over(other, counts, move_every)));
            }
        }
    }

    fn renew_wait_reason(&mut self) {
        let wait_reason = self.context_reason();
        if self.wait_reason != wait_reason {
            self.wait_reason = wait_reason;
            self.seams.journal.wait_reason_changed(wait_reason);
        }
    }

    /// The first context reason that applies ('CL-039-05', 'CL-098-08').
    fn context_reason(&self) -> Option<WaitReason> {
        let activity = self.seams.station.activity_in_force();
        let in_contest = self.seams.settings.selected_contest().is_some();
        let grid_characters = self.seams.settings.grid_locator().trim().chars().count();
        let grid_needed = if activity == Activity::EuVhf {
            GRID_LOCATOR_EU_VHF
        } else {
            GRID_LOCATOR_MIN
        };
        if !self.seams.receive.receive_ready() {
            Some(WaitReason::NoReceive)
        } else if !is_standard_callsign(&self.seams.settings.callsign())
            || grid_characters < grid_needed
        {
            Some(WaitReason::CallsignOrGridUnusable)
        } else if activity != Activity::None && !in_contest {
            Some(WaitReason::ActivitySet)
        } else if in_contest
            && !qso_exchange_sendable(activity, self.seams.station.qso_exchange().as_deref())
        {
            Some(WaitReason::NoQsoExchange)
        } else if self.off_band {
            Some(WaitReason::OffBand)
        } else {
            None
        }
    }

    /// Whether no WaitReason holds back Auto's call to the station of a RankedMessage. The bands of
    /// a contest say whom to look for, and hinder nobody who calls ('CL-039-05').
    fn may_call(&self, ranked: &RankedMessage) -> bool {
        match self.wait_reason {
            None => true,
            Some(WaitReason::OffBand) => is_caller(ranked),
            Some(_) => false,
        }
    }

    fn keys(&self) -> AutoKeys {
        match self.seams.settings.selected_contest() {
            Some(contest) => contest.auto_keys,
            None => self.seams.station.selected_strategy().auto_keys,
        }
    }

    /// Takes a list while no QSO and no CQ is in progress.
    fn take_waiting(&mut self, list: &RankedList) {
        if let Some(first) = to_call(list).filter(|first| self.may_call(first)) {
            // WSJT-X can select a reply to a pending CQ when Enable Tx is armed
            // (widgets/mainwindow_slots.cpp, on_autoButton_clicked). Auto also starts
            // QSOs while idle. Trying a lower row after refusal would call someone
            // other than the station the operator sees first in Band Activity.
            self.call_of_list(list, first, AutoStartReason::TopLine);
            return;
        }
        if self.wait_reason.is_some() {
            return;
        }
        let keys = self.keys();
        let start_ms = list.period_decoded.period_start_ms;
        if !keys.cq_when_idle || Some(start_ms) <= self.memory.uncounted_to_ms {
            return;
        }
        if let Some(left) = self.memory.cq_pause_left {
            self.memory.cq_pause_left = (left > 1).then(|| left - 1);
            self.memory.cq_due = left <= 1;
            return;
        }
        self.memory.cq_wait += 1;
        if self.memory.cq_due || self.memory.cq_wait >= keys.cq_wait_periods {
            self.start_cq();
        }
    }

    fn start_cq(&mut self) {
        self.choose_offset(ChoicePurpose::ForCq, &[]);
        let refused = self.seams.qso.start_cq(StartCQ);
        self.seams.journal.auto_start(AutoStart {
            other_callsign: None,
            start_reason: AutoStartReason::NothingToCall,
            start_refusal: refused.as_ref().map(|refused| refused.reason),
        });
        if refused.is_none() {
            self.memory = Memory::default();
            self.work = Some(Work::Cq);
        }
    }

    /// Calls the station of a decoded message, in place of what is in progress; `signals_of` gives
    /// his signals by his callsign. Where that begins nothing, everything stays as it was.
    fn call(
        &mut self,
        message: &DecodedMessage,
        start_reason: AutoStartReason,
        signals_of: impl FnOnce(&str) -> Vec<f64>,
    ) -> Result<(), StartRefusal> {
        let chosen_by_operator = start_reason == AutoStartReason::ChosenByOperator;
        let refused = self
            .seams
            .qso
            .call_station(message.clone(), chosen_by_operator);
        self.seams.journal.auto_start(AutoStart {
            other_callsign: sender(message),
            start_reason,
            start_refusal: refused.as_ref().map(|refused| refused.reason),
        });
        if let Some(refused) = refused {
            return Err(refused.reason);
        }
        // It has taken the place of the choice by the list Auto waited for.
        self.awaited_list = None;
        self.list_since_end = None;
        self.memory = Memory::default();
        self.tx_choice = None;
        self.work = self.seams.qso.other_callsign().map(|other| {
            let signals_hz = signals_of(&other);
            let counts = self.seams.qso.qso_counts();
            Work::Qso(QsoWork::new(other, signals_hz, counts))
        });
        Ok(())
    }

    /// Calls the station of a RankedMessage of a list in place of what is in progress; gives whether
    /// that has begun.
    fn call_of_list(
        &mut self,
        list: &RankedList,
        ranked: &RankedMessage,
        start_reason: AutoStartReason,
    ) -> bool {
        let message = &ranked.decoded_message;
        let signals = |other: &str| {
            let signals_hz = signals_of(list, other);
            // Who waits from an earlier period may be silent in this one.
            if signals_hz.is_empty() {
                vec![message.frequency_hz]
            } else {
                signals_hz
            }
        };
        self.call(message, start_reason, signals).is_ok()
    }

    /// Whether a list is of the parity the station receives its QSO in.
    fn is_received_parity(&self, list: &RankedList) -> bool {
        parity(
            list.period_decoded.period_start_ms,
            self.seams.station.operating_mode(),
        ) != self.seams.station.own_parity()
    }

    /// Takes a list during the CQ ('CL-097-08', 'CL-097-13').
    fn take_in_cq(&mut self, list: &RankedList) {
        if self.is_received_parity(list) {
            let first = to_call(list).filter(|first| self.may_call(first));
            let start_reason = |first: &RankedMessage| match is_caller(first) {
                true => AutoStartReason::AnswersCq,
                false => AutoStartReason::TopLine,
            };
            if first.is_some_and(|first| self.call_of_list(list, first, start_reason(first))) {
                return;
            }
            if self.another_on_offset(list, None) {
                self.choose_offset(ChoicePurpose::ForMove, &[]);
            }
        }
        self.work = Some(Work::Cq);
    }

    /// Takes a list during a QSO ('CL-039-36', 'CL-097-05', 'CL-097-13').
    fn take_in_qso(&mut self, list: &RankedList, mut qso: QsoWork) {
        let Some(counts) = self.seams.qso.qso_counts() else {
            self.work = Some(Work::Qso(qso));
            return;
        };
        let keys = self.keys();
        let newest_hz = signals_of(list, &qso.other);
        if !newest_hz.is_empty() {
            qso.signals_hz = newest_hz;
        }
        // A new start lets the QSO keep the unfinished QSO for a possible return.
        let leaves = counts.qso_stage == QSOStage::BeforeRunningQSO
            && counts.nothing_new
            && self.seams.station.activity_in_force() != Activity::Hound;
        let caller =
            another_caller(list, &qso.other).filter(|caller| leaves && self.may_call(caller));
        let calls = AutoStartReason::CallsStation;
        if caller.is_some_and(|caller| self.call_of_list(list, caller, calls)) {
            return;
        }
        if qso.is_move_due(counts, &keys, self.psk_case(&qso.other)) {
            // If the offset stays put, the next UnansweredCall can try again.
            // Contest mode still waits for a change point.
            if self.choose_offset(ChoicePurpose::ForMove, &qso.signals_hz) {
                qso.since_move = 0;
            }
        } else if self.is_received_parity(list) && !counts.last_list_progressed {
            // The clearance of the Tx offset choice ('CL-010-47'): lower edges less than
            // clearanceHz plus the signal's width apart.
            let clearance_hz = (CLEARANCE_HZ + self.operating_mode().signal_width_hz) as f64;
            let tx_offset_hz = self.tx_offset_hz();
            let on_him = qso
                .signals_hz
                .iter()
                .any(|hz| (hz - tx_offset_hz).abs() < clearance_hz);
            let on_another =
                !self.hears_clearly() && self.another_on_offset(list, Some(&qso.other));
            if on_him || on_another {
                self.choose_offset(ChoicePurpose::ForMove, &qso.signals_hz);
            }
        }
        self.work = Some(Work::Qso(qso));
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

    /// Only a report tells us how well the other station hears us ('CL-097-13').
    fn hears_clearly(&self) -> bool {
        self.seams.qso.qso_exchange_rcvd().is_some_and(|exchange| {
            exchange.exchange_kind == QSOExchangeKind::Report
                && exchange
                    .numeric_value
                    .is_some_and(|db| db > CLEARLY_HEARD_DB)
        })
    }

    /// Whether the signal of a callsign other than the QSO's overlaps the signal of the Tx offset.
    fn another_on_offset(&self, list: &RankedList, other: Option<&str>) -> bool {
        let width_hz = self.operating_mode().signal_width_hz as f64;
        let tx_offset_hz = self.tx_offset_hz();
        let start_ms = list.period_decoded.period_start_ms;
        list.ranked_messages.iter().any(|ranked| {
            let message = &ranked.decoded_message;
            message.period_start_ms == start_ms
                && (message.frequency_hz - tx_offset_hz).abs() < width_hz
                && sender(message).is_some_and(|callsign| Some(callsign.as_str()) != other)
        })
    }

    fn operating_mode(&self) -> &'static OperatingModeProperties {
        self.seams.station.operating_mode().properties()
    }

    /// Transmit publishes asynchronously. A second decision in the same period must
    /// take account of the move already queued.
    fn tx_offset_hz(&self) -> f64 {
        let published_hz = self.seams.transmit.tx_offset_hz();
        match &self.asked_offset {
            Some(asked) if asked.published_hz == published_hz => asked.asked_hz,
            _ => published_hz,
        }
    }

    /// Makes the Tx offset choice and asks transmit for it ('CL-039-09'); says whether it changes
    /// the Tx offset. The Hound's Tx offset follows its own rules ('CL-024-04'), and one the
    /// operator put on the Rx offset stays ('CL-010-53').
    fn choose_offset(&mut self, purpose: ChoicePurpose, signals_hz: &[f64]) -> bool {
        if self.seams.station.activity_in_force() == Activity::Hound
            || self.seams.qso.tx_offset_kept()
        {
            return false;
        }
        let current_hz = self.tx_offset_hz();
        let signals_hz: Vec<i64> = signals_hz.iter().map(|hz| hz.round() as i64).collect();
        let choice = (self.choice)(
            self.seams.receive.free_slot_status().as_ref(),
            self.operating_mode(),
            current_hz,
            &signals_hz,
            purpose,
        );
        let Some(choice) = choice else {
            return false;
        };
        self.tx_choice = Some(choice);
        let frequency_hz = choice.tx_offset_hz as f64;
        if frequency_hz == current_hz {
            return false;
        }
        self.asked_offset = Some(AskedOffset {
            asked_hz: frequency_hz,
            published_hz: self.seams.transmit.tx_offset_hz(),
        });
        self.seams
            .transmit
            .set_tx_offset(SetTxOffset { frequency_hz });
        true
    }
}

/// Use the standard call of Protocol.md 1.3.1 with the portable or rover suffix allowed
/// in standard messages.
fn is_standard_callsign(text: &str) -> bool {
    let text = text
        .strip_suffix("/R")
        .or_else(|| text.strip_suffix("/P"))
        .unwrap_or(text);
    let bytes = text.as_bytes();
    if !(3..=6).contains(&bytes.len()) || bytes[0] == b'Q' {
        return false;
    }
    let Some(area) = bytes.iter().rposition(u8::is_ascii_digit) else {
        return false;
    };
    let (before, after) = (&bytes[..area], &bytes[area + 1..]);
    (1..=2).contains(&area)
        && before
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && before.iter().any(u8::is_ascii_uppercase)
        && (1..=3).contains(&after.len())
        && after.iter().all(u8::is_ascii_uppercase)
}
