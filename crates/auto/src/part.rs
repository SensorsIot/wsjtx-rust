//! WsjtRustAuto::Auto: the part, its CodeSeams filled, its values and the items it takes.

use std::rc::Rc;

use wsjt_rust_qso::free_slot_choice_limits::CLEARANCE_HZ;
use wsjt_rust_qso::{
    qso_exchange_sendable, tx_offset_choice, Activity, ChoicePurpose, HaltQSO, QSOEnded,
    QSOExchangeKind, SetTxOffset, StartCQ, TxChoice,
};
use wsjt_rust_ranking::receive::PeriodDecoded;
use wsjt_rust_ranking::{RankedList, RankedMessage, RankingResultKind};
use wsjt_rust_receive::free_slot_limits::{FT4_SIGNAL_HZ, FT8_SIGNAL_HZ};
use wsjt_rust_receive::FreeSlotStatus;
use wsjt_rust_settings::{AutoKeys, OperatingMode};

use crate::limits::move_off_limits::CLEARLY_HEARD_DB;
use crate::message::{completes, goes_to, is_standard_callsign, plain, sender};
use crate::periods::{parity, Transmissions};
use crate::port::{LeaveCount, LeaveReason, Leaving, WaitReason};
use crate::qso_work::{AtList, PskCase, QsoWork, Verdict};
use crate::ranked::{messages_of, signals_of};
use crate::seams::{
    QsoSeam, ReceiveSeam, SettingsAttribute, SettingsSeam, StationAttribute, StationSeam,
    TransmitSeam,
};

#[cfg(test)]
pub(crate) mod tests;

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
}

/// WsjtRustAuto::Auto of one station, from its switching on to its switching off: the station makes
/// a new one each time ('CL-039-22'). It reads no clock and needs no `run`.
pub struct Auto {
    seams: AutoSeams,
    choice: Choice,
    memory: Memory,
    off_band: bool,
    wait_reason: Option<WaitReason>,
    leave_count: Option<LeaveCount>,
    tx_choice: Option<TxChoice>,
    work: Option<Work>,
    /// Auto has given a HaltQSO whose QSOEnded has not come. Until it comes Auto starts nothing
    /// ('CL-039-05').
    end_awaited: Option<End>,
    /// The list of a new period that came between an end and its QSOEnded.
    list_at_end: Option<Rc<RankedList>>,
    /// The list ranking gave again between an end and its QSOEnded.
    list_given_again: Option<Rc<RankedList>>,
    /// The QSOEnded has come, and the list ranking gives again at that end is taken as waiting once
    /// it comes.
    takes_list_given_again: bool,
    /// The last list taken during the QSO in progress.
    list_in_qso: Option<ListInQso>,
    /// The PeriodDecoded of the last list taken. Ranking gives its list again when what it ranks
    /// by changes.
    last_taken: Option<PeriodDecoded>,
    transmissions: Transmissions,
    asked_offset: Option<AskedOffset>,
}

/// The first RankedMessage of a list, the station Auto calls, when it has a rank ('CL-039-05').
fn to_call(list: &RankedList) -> Option<&RankedMessage> {
    list.ranked_messages
        .first()
        .filter(|first| first.rank.is_some())
}

/// Whether another station than the QSO's calls the station in a list.
fn another_calls(list: &RankedList, other: &str) -> bool {
    list.ranked_messages.iter().any(|ranked| {
        ranked.result_kind == Some(RankingResultKind::CallsOwnCallsign)
            && sender(&ranked.decoded_message).as_deref() != Some(other)
    })
}

/// WsjtRustQSO::TxOffsetChoice.
type Choice =
    fn(Option<&FreeSlotStatus>, OperatingMode, f64, &[i64], ChoicePurpose) -> Option<TxChoice>;

/// The memory of 'CL-039-22'; the count of the CQs without an answer stands with the CQ.
#[derive(Debug, Default)]
struct Memory {
    left: Option<Leaving>,
    cq_wait: i64,
    /// The CQ pause has taken the place of the CQ wait and is over.
    cq_due: bool,
    cq_pause_left: Option<i64>,
}

enum Work {
    Cq {
        unanswered: i64,
    },
    Qso {
        qso: QsoWork,
        /// His signals Auto knows: those of his newest period in the newest list that has any of
        /// his, first the message he was called on ('CL-039-09').
        signals_hz: Vec<f64>,
    },
}

/// Why Auto ended a QSO or a CQ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Leaving,
    Other,
}

/// What a CallStation of Auto began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Begun {
    Qso,
    /// The answer to a repeat after a logged QSO ('CL-010-42').
    Answer,
    Nothing,
}

struct ListInQso {
    list: Rc<RankedList>,
    last_transmission_start_ms: Option<i64>,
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
            leave_count: None,
            tx_choice: None,
            work: None,
            end_awaited: None,
            list_at_end: None,
            list_given_again: None,
            takes_list_given_again: false,
            list_in_qso: None,
            last_taken: None,
            transmissions: Transmissions::default(),
            asked_offset: None,
        };
        auto.note_transmission();
        auto.find_work();
        auto.renew_wait_reason();
        auto
    }

    pub fn ranked_list(&mut self, ranked_list: RankedList) {
        self.note_transmission();
        let period = ranked_list.period_decoded;
        if !period.complete {
            return;
        }
        let list = Rc::new(ranked_list);
        let ended =
            self.end_awaited.is_some() || (self.work.is_some() && !self.seams.qso.qso_active());
        if self.last_taken == Some(period) {
            if ended {
                self.list_given_again = Some(list);
            } else if std::mem::take(&mut self.takes_list_given_again) {
                self.take_after_end(&list);
            }
            return;
        }
        self.last_taken = Some(period);
        self.list_given_again = None;
        self.takes_list_given_again = false;
        self.asked_offset = None;
        self.off_band = list.off_band;
        self.renew_wait_reason();
        if ended || self.end_awaited.is_some() {
            self.list_at_end = Some(list);
            return;
        }
        self.find_work();
        match self.work.take() {
            None => self.take_waiting(&list),
            Some(Work::Cq { unanswered }) => self.take_in_cq(&list, unanswered),
            Some(Work::Qso { qso, signals_hz }) => self.take_in_qso(list, qso, signals_hz),
        }
    }

    pub fn qso_ended(&mut self, qso_ended: QSOEnded) {
        self.note_transmission();
        let work = self.work.take();
        let last = self.list_in_qso.take();
        let given_again = self.list_given_again.take();
        self.leave_count = None;
        self.memory.cq_wait = 0;
        self.memory.cq_due = false;
        let takes_again = match (self.end_awaited.take(), work, last) {
            (Some(end), _, _) => end == End::Leaving,
            (None, Some(Work::Qso { qso, .. }), Some(last)) => {
                qso_ended.was_logged && self.brought_completion(&last, qso.other())
            }
            _ => false,
        };
        if let Some(list) = self.list_at_end.take() {
            self.take_after_end(&list);
        } else if takes_again {
            match given_again {
                Some(list) => self.take_after_end(&list),
                None => self.takes_list_given_again = true,
            }
        }
    }

    fn take_after_end(&mut self, list: &RankedList) {
        if !self.seams.qso.qso_active() {
            self.take_waiting(list);
        }
    }

    /// FreeSlotsPort::receiveReady has changed.
    pub fn receive_ready_changed(&mut self) {
        self.note_transmission();
        self.renew_wait_reason();
    }

    /// An attribute of SettingsSeam has changed. A change of the selected contest can change
    /// attributes of StationSeam too: each is told once all of them, at both seams, have their new
    /// values.
    pub fn settings_changed(&mut self, _attribute: SettingsAttribute) {
        self.values_changed();
    }

    /// An attribute of StationSeam has changed. Where several change together, each is told once
    /// all of them have their new values.
    pub fn station_changed(&mut self, _attribute: StationAttribute) {
        self.values_changed();
    }

    pub fn wait_reason(&self) -> Option<WaitReason> {
        self.wait_reason
    }

    pub fn left(&self) -> Option<&Leaving> {
        self.memory.left.as_ref()
    }

    pub fn leave_count(&self) -> Option<LeaveCount> {
        self.leave_count
    }

    pub fn cq_pause_left(&self) -> Option<i64> {
        self.memory.cq_pause_left
    }

    pub fn tx_choice(&self) -> Option<TxChoice> {
        self.tx_choice
    }

    fn note_transmission(&mut self) {
        self.transmissions
            .note(self.seams.station.last_transmission_start_ms());
    }

    fn values_changed(&mut self) {
        self.note_transmission();
        self.renew_wait_reason();
    }

    /// Takes up the QSO or the CQ in progress that Auto did not know of.
    fn find_work(&mut self) {
        if !self.seams.qso.qso_active() {
            return;
        }
        match (self.seams.qso.other_callsign(), &self.work) {
            (None, Some(Work::Cq { .. })) => {}
            (None, _) => self.work = Some(Work::Cq { unanswered: 0 }),
            (Some(other), work) => {
                let other = plain(&other);
                if !matches!(work, Some(Work::Qso { qso, .. }) if qso.other() == other) {
                    self.work = Some(Work::Qso {
                        qso: QsoWork::found(other),
                        signals_hz: Vec::new(),
                    });
                }
            }
        }
    }

    /// Renews waitReason, and ends what a reason ends: the CQ, and while receive is not ready also
    /// a QSO, which no list would bring to an end.
    fn renew_wait_reason(&mut self) {
        self.wait_reason = self.context_reason();
        let Some(reason) = self.wait_reason else {
            return;
        };
        let in_cq = self.seams.qso.other_callsign().is_none();
        if self.seams.qso.qso_active() && (in_cq || reason == WaitReason::NoReceive) {
            self.halt(End::Other);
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
        } else if self.off_band {
            Some(WaitReason::OffBand)
        } else if in_contest
            && !qso_exchange_sendable(activity, self.seams.station.qso_exchange().as_deref())
        {
            Some(WaitReason::NoQsoExchange)
        } else {
            None
        }
    }

    fn keys(&self) -> AutoKeys {
        match self.seams.settings.selected_contest() {
            Some(contest) => contest.auto_keys,
            None => self.seams.station.selected_strategy().auto_keys,
        }
    }

    /// Ends what is in progress; its QSOEnded comes after this call.
    fn halt(&mut self, end: End) {
        self.work = None;
        self.list_in_qso = None;
        self.leave_count = None;
        if self.end_awaited.is_none() {
            self.end_awaited = Some(end);
            self.list_at_end = None;
            self.list_given_again = None;
            self.seams.qso.halt_qso(HaltQSO);
        }
    }

    /// Takes a list while no QSO and no CQ is in progress.
    fn take_waiting(&mut self, list: &RankedList) {
        if self.wait_reason.is_some() {
            return;
        }
        if let Some(first) = to_call(list) {
            self.call(list, first, ChoicePurpose::ForCall);
            return;
        }
        let keys = self.keys();
        if !keys.cq_when_idle {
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
        self.seams.qso.start_cq(StartCQ);
        if self.seams.qso.qso_active() {
            self.memory.cq_wait = 0;
            self.memory.cq_due = false;
            self.work = Some(Work::Cq { unanswered: 0 });
        }
    }

    /// Calls the station of a RankedMessage of a list.
    fn call(&mut self, list: &RankedList, ranked: &RankedMessage, purpose: ChoicePurpose) -> Begun {
        let callsign = sender(&ranked.decoded_message);
        let signals_hz = callsign
            .as_deref()
            .map_or_else(Vec::new, |callsign| signals_of(list, callsign));
        self.choose_offset(purpose, &signals_hz);
        self.seams.qso.call_station(ranked.decoded_message.clone());
        let message_to_send = self.seams.qso.message_to_send();
        if !self.seams.qso.qso_active() {
            return match message_to_send {
                Some(_) => Begun::Answer,
                None => Begun::Nothing,
            };
        }
        // A CQ that goes on after a refused CallStation has no other station.
        let Some(other) = self.seams.qso.other_callsign().map(|other| plain(&other)) else {
            return Begun::Nothing;
        };
        let on_to_shack = goes_to(&ranked.decoded_message, &self.seams.settings.callsign());
        let qso = QsoWork::called(other, ranked.clone(), on_to_shack, message_to_send);
        self.memory.cq_wait = 0;
        self.memory.cq_due = false;
        self.memory.cq_pause_left = None;
        self.leave_count = Some(qso.leave_count(
            &self.keys(),
            self.psk_case(qso.other()),
            list.period_decoded.period_start_ms,
        ));
        self.list_in_qso = None;
        self.work = Some(Work::Qso { qso, signals_hz });
        Begun::Qso
    }

    /// Whether a list is of the parity the station receives its QSO in.
    fn is_received_parity(&self, list: &RankedList) -> bool {
        parity(
            list.period_decoded.period_start_ms,
            self.seams.station.operating_mode(),
        ) != self.seams.station.own_parity()
    }

    fn transmitted_before(&self, list: &RankedList) -> bool {
        self.transmissions.before(
            list.period_decoded.period_start_ms,
            self.seams.station.operating_mode(),
        )
    }

    /// Takes a list during the CQ ('CL-097-08').
    fn take_in_cq(&mut self, list: &RankedList, mut unanswered: i64) {
        if self.is_received_parity(list) {
            let begun = to_call(list).map_or(Begun::Nothing, |first| {
                self.call(list, first, ChoicePurpose::ForCallFromCq)
            });
            match begun {
                Begun::Qso => return,
                // It ends the CQ without a QSOEnded ('CL-097-08').
                Begun::Answer => {
                    self.memory.cq_wait = 0;
                    self.memory.cq_due = false;
                    return;
                }
                Begun::Nothing => {}
            }
            if self.transmitted_before(list) {
                unanswered += 1;
            }
            let keys = self.keys();
            if unanswered >= keys.cq_calls {
                self.halt(End::Other);
                self.memory.cq_pause_left =
                    (keys.cq_quiet_periods > 0).then_some(keys.cq_quiet_periods);
                return;
            }
            if self.another_on_offset(list, None) {
                self.choose_offset(ChoicePurpose::ForMove, &[]);
            }
        }
        self.work = Some(Work::Cq { unanswered });
    }

    /// Takes a list during a QSO ('CL-097-04', 'CL-097-05', 'CL-097-13').
    fn take_in_qso(&mut self, list: Rc<RankedList>, mut qso: QsoWork, mut signals_hz: Vec<f64>) {
        let Some(message_to_send) = self.seams.qso.message_to_send() else {
            self.halt(End::Other);
            return;
        };
        let keys = self.keys();
        let now = AtList {
            keys: &keys,
            operating_mode: self.seams.station.operating_mode(),
            own_parity: self.seams.station.own_parity(),
            transmitted_before: self.transmitted_before(&list),
            message_to_send: &message_to_send,
            busy: self.seams.qso.busy_with().is_some(),
            psk_case: self.psk_case(qso.other()),
            in_contest: self.seams.settings.selected_contest().is_some(),
        };
        let progress = qso.follow(&list, &now);
        let newest_hz = signals_of(&list, qso.other());
        if !newest_hz.is_empty() {
            signals_hz = newest_hz.clone();
        }
        if keys.leave_for_calling_stations
            && !qso.answered()
            && self.wait_reason.is_none()
            && another_calls(&list, qso.other())
        {
            self.leave(qso.other(), LeaveReason::CallingStation);
            return;
        }
        let verdict = qso.judge(&list, &now, progress);
        if let Verdict::Leave(reason) = verdict {
            self.leave(qso.other(), reason);
            return;
        }
        if verdict == Verdict::Move {
            if self.choose_offset(ChoicePurpose::ForMove, &signals_hz) {
                qso.moved();
            }
        } else if self.is_received_parity(&list) {
            // The clearance of the Tx offset choice ('CL-039-09'): lower edges less than
            // clearanceHz plus the signal's width apart.
            let clearance_hz = (CLEARANCE_HZ + self.signal_width_hz()) as f64;
            let tx_offset_hz = self.tx_offset_hz();
            let on_him = newest_hz
                .iter()
                .any(|hz| (hz - tx_offset_hz).abs() < clearance_hz);
            let on_another = !progress
                && !self.hears_clearly()
                && self.another_on_offset(&list, Some(qso.other()));
            if on_him || on_another {
                self.choose_offset(ChoicePurpose::ForMove, &signals_hz);
            }
        }
        self.leave_count =
            Some(qso.leave_count(&keys, now.psk_case, list.period_decoded.period_start_ms));
        self.list_in_qso = Some(ListInQso {
            list,
            last_transmission_start_ms: self.seams.station.last_transmission_start_ms(),
        });
        self.work = Some(Work::Qso { qso, signals_hz });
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

    /// Leaves the other station at a list, which Auto takes as waiting as ranking gives it again at
    /// the end of the QSO.
    fn leave(&mut self, other: &str, reason: LeaveReason) {
        self.memory.left = Some(Leaving {
            other_callsign: other.to_string(),
            leave_reason: reason,
        });
        self.halt(End::Leaving);
    }

    /// Whether the last list taken during a logged QSO carried the message that completed it: no
    /// transmission has started since, at whose start a QSO completes too.
    fn brought_completion(&self, last: &ListInQso, other: &str) -> bool {
        let my_callsign = self.seams.settings.callsign();
        let activity = self.seams.station.activity_in_force();
        last.last_transmission_start_ms == self.seams.station.last_transmission_start_ms()
            && messages_of(&last.list, other)
                .any(|message| completes(message, &my_callsign, activity))
    }

    /// Whether the other station's last signal report is above clearlyHeardDb ('CL-097-13').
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
        let width_hz = self.signal_width_hz() as f64;
        let tx_offset_hz = self.tx_offset_hz();
        list.ranked_messages.iter().any(|ranked| {
            let message = &ranked.decoded_message;
            (message.frequency_hz - tx_offset_hz).abs() < width_hz
                && sender(message).is_some_and(|callsign| Some(callsign.as_str()) != other)
        })
    }

    /// The width of a signal of the OperatingMode.
    fn signal_width_hz(&self) -> i64 {
        match self.seams.station.operating_mode() {
            OperatingMode::Ft8 => FT8_SIGNAL_HZ,
            OperatingMode::Ft4 => FT4_SIGNAL_HZ,
        }
    }

    /// The Tx offset: transmit's, or the one asked for since while transmit has not published it.
    fn tx_offset_hz(&self) -> f64 {
        let published_hz = self.seams.transmit.tx_offset_hz();
        match &self.asked_offset {
            Some(asked) if asked.published_hz == published_hz => asked.asked_hz,
            _ => published_hz,
        }
    }

    /// Makes the Tx offset choice and asks transmit for it ('CL-039-09'); says whether it changes
    /// the Tx offset.
    fn choose_offset(&mut self, purpose: ChoicePurpose, signals_hz: &[f64]) -> bool {
        let current_hz = self.tx_offset_hz();
        let signals_hz: Vec<i64> = signals_hz.iter().map(|hz| hz.round() as i64).collect();
        let choice = (self.choice)(
            self.seams.receive.free_slot_status().as_ref(),
            self.seams.station.operating_mode(),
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
