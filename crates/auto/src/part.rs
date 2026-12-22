//! WstxAuto::Auto: the part, its CodeSeams filled, its values and the items it takes.

use std::rc::Rc;

use wstx_qso::free_slot_choice_limits::CLEARANCE_HZ;
use wstx_qso::{
    qso_exchange_sendable, tx_offset_choice, Activity, ChoicePurpose, HaltQSO, QSOEnded,
    QSOExchangeKind, SetTxOffset, StartCQ, TxChoice,
};
use wstx_ranking::receive::PeriodDecoded;
use wstx_ranking::{calls_the_station, RankedList, RankedMessage};
use wstx_receive::free_slot_limits::{FT4_SIGNAL_HZ, FT8_SIGNAL_HZ};
use wstx_receive::FreeSlotStatus;
use wstx_settings::{AutoKeys, OperatingMode};

use crate::limits::move_off_limits::CLEARLY_HEARD_DB;
use crate::message::{completes, goes_to, is_standard_callsign, plain, sender};
use crate::periods::{parity, Transmissions};
use crate::port::{LeaveCount, LeaveReason, Leaving, RetryPause, WaitReason};
use crate::qso_work::{Heard, PskCase, QsoWork, Verdict};
use crate::ranked::{contest_order, first_of_each_callsign, messages_of, signals_of};
use crate::seams::{
    QsoSeam, ReceiveSeam, SettingsAttribute, SettingsSeam, StationAttribute, StationSeam,
    TransmitSeam,
};

#[cfg(test)]
pub(crate) mod tests;

const MS_PER_MINUTE: i64 = 60_000;
/// The characters of a grid locator below which no QSO starts ('CL-010-01'), and those euVHF needs
/// ('CL-010-12').
const GRID_LOCATOR_MIN: usize = 4;
const GRID_LOCATOR_EU_VHF: usize = 6;

/// The ports of WstxAuto::Auto, filled by the entry point.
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

/// WstxAuto::Auto of one station, from its switching on to its switching off: the station makes a
/// new one each time ('CL-039-22'). It reads no clock and needs no `run`.
pub struct Auto {
    seams: AutoSeams,
    choice: Choice,
    selection: Selection,
    memory: Memory,
    off_band: bool,
    wait_reason: Option<WaitReason>,
    leave_count: Option<LeaveCount>,
    tx_choice: Option<TxChoice>,
    work: Option<Work>,
    /// Auto has given a HaltQSO whose QSOEnded has not come. Until it comes Auto starts nothing
    /// ('CL-039-05').
    end_awaited: bool,
    /// The list to take as waiting at the QSOEnded.
    list_at_end: Option<Rc<RankedList>>,
    /// Auto left a station for a station that calls the station: the list taken as waiting at the
    /// QSOEnded calls such a station first ('CL-097-04').
    answer_calling: bool,
    /// The last list taken during the QSO in progress.
    list_in_qso: Option<ListInQso>,
    /// The PeriodDecoded of the last list taken. Ranking gives its list again when what it ranks
    /// by changes.
    last_taken: Option<PeriodDecoded>,
    transmissions: Transmissions,
    asked_offset: Option<AskedOffset>,
}

/// WstxQSO::TxOffsetChoice.
type Choice =
    fn(Option<&FreeSlotStatus>, OperatingMode, f64, &[i64], ChoicePurpose) -> Option<TxChoice>;

/// Whose autoKeys Auto works by ('CL-039-22').
#[derive(Debug, PartialEq, Eq)]
enum Selection {
    Contest(String),
    Strategy(String),
}

/// The memory of 'CL-039-22'; the count of the CQs without an answer stands with the CQ.
#[derive(Debug, Default)]
struct Memory {
    retry_pauses: Vec<RetryPause>,
    left_out: Option<String>,
    left: Option<Leaving>,
    cq_wait: i64,
    /// The CQ pause has taken the place of the CQ wait and is over.
    cq_due: bool,
    cq_pause_left: Option<i64>,
}

enum Work {
    Cq { unanswered: i64 },
    Qso(QsoWork),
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
    /// WstxAuto::Auto switched on. It takes the context reasons that hold then.
    pub fn new(seams: AutoSeams) -> Self {
        Self::with_choice(seams, tx_offset_choice)
    }

    fn with_choice(seams: AutoSeams, choice: Choice) -> Self {
        let mut auto = Self {
            selection: selection(&seams),
            seams,
            choice,
            memory: Memory::default(),
            off_band: false,
            wait_reason: None,
            leave_count: None,
            tx_choice: None,
            work: None,
            end_awaited: false,
            list_at_end: None,
            answer_calling: false,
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

    /// RankedListPort::rankedList.
    pub fn ranked_list(&mut self, ranked_list: RankedList) {
        self.note_transmission();
        let period = ranked_list.period_decoded;
        if !period.complete || self.last_taken == Some(period) {
            return;
        }
        self.take_list(ranked_list);
        // DebugAid: the leave count at each list taken.
        match self.leave_count {
            Some(count) => wstx_eventlog::event!(
                "Auto list {}: leave count remaining {}, staying {}",
                period.period_start_ms,
                count.remaining,
                count.staying
            ),
            None => wstx_eventlog::event!("Auto list {}: no leave count", period.period_start_ms),
        }
    }

    fn take_list(&mut self, ranked_list: RankedList) {
        let period = ranked_list.period_decoded;
        self.last_taken = Some(period);
        self.asked_offset = None;
        self.off_band = ranked_list.off_band;
        self.memory
            .retry_pauses
            .retain(|pause| pause.end_ms > period.period_start_ms);
        self.renew_wait_reason();
        let list = Rc::new(ranked_list);
        let ended = self.work.is_some() && !self.seams.qso.qso_active();
        if self.end_awaited || ended {
            self.list_at_end = Some(list);
            return;
        }
        self.find_work();
        match self.work.take() {
            None => self.take_waiting(&list, false),
            Some(Work::Cq { unanswered }) => self.take_in_cq(&list, unanswered),
            Some(Work::Qso(qso)) => self.take_in_qso(list, qso),
        }
    }

    /// StartPort::qsoEnded.
    pub fn qso_ended(&mut self, qso_ended: QSOEnded) {
        self.note_transmission();
        let work = self.work.take();
        let last = self.list_in_qso.take();
        let mut list = self.list_at_end.take();
        let answer_calling = std::mem::take(&mut self.answer_calling);
        self.leave_count = None;
        self.memory.cq_wait = 0;
        self.memory.cq_due = false;
        if !std::mem::take(&mut self.end_awaited) {
            if let Some(Work::Qso(qso)) = work {
                if qso_ended.was_logged && list.is_none() {
                    list = last
                        .filter(|last| self.brought_completion(last, &qso.other))
                        .map(|last| last.list);
                }
                self.memory.left_out = Some(qso.other);
            }
        }
        if let Some(list) = list.filter(|_| !self.seams.qso.qso_active()) {
            self.take_waiting(&list, answer_calling);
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

    /// Auto::waitReason.
    pub fn wait_reason(&self) -> Option<WaitReason> {
        self.wait_reason
    }

    /// Auto::left.
    pub fn left(&self) -> Option<&Leaving> {
        self.memory.left.as_ref()
    }

    /// Auto::retryPauses.
    pub fn retry_pauses(&self) -> &[RetryPause] {
        &self.memory.retry_pauses
    }

    /// Auto::leaveCount.
    pub fn leave_count(&self) -> Option<LeaveCount> {
        self.leave_count
    }

    /// Auto::cqPauseLeft.
    pub fn cq_pause_left(&self) -> Option<i64> {
        self.memory.cq_pause_left
    }

    /// Auto::txChoice.
    pub fn tx_choice(&self) -> Option<TxChoice> {
        self.tx_choice
    }

    fn note_transmission(&mut self) {
        self.transmissions
            .note(self.seams.station.last_transmission_start_ms());
    }

    fn values_changed(&mut self) {
        self.note_transmission();
        let selection = selection(&self.seams);
        if selection != self.selection {
            self.selection = selection;
            self.start_anew();
        }
        self.renew_wait_reason();
    }

    /// Another selection ('CL-039-22').
    fn start_anew(&mut self) {
        self.memory = Memory::default();
        self.off_band = false;
        self.leave_count = None;
        self.list_at_end = None;
        self.answer_calling = false;
        self.find_work();
        let goes_on = match &mut self.work {
            Some(Work::Qso(qso)) if self.seams.qso.started() => {
                qso.restart_counts();
                // Auto did not call him under this selection ('CL-097-04').
                qso.silent = false;
                true
            }
            _ => false,
        };
        if !goes_on && self.seams.qso.qso_active() {
            self.halt();
        }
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
                if !matches!(work, Some(Work::Qso(qso)) if qso.other == other) {
                    self.work = Some(Work::Qso(QsoWork::found(other)));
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
            self.halt();
        }
    }

    /// The first context reason that applies ('CL-039-05', 'CL-098-08').
    fn context_reason(&self) -> Option<WaitReason> {
        let activity = self.seams.station.activity_in_force();
        let in_contest = matches!(self.selection, Selection::Contest(_));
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
    fn halt(&mut self) {
        self.work = None;
        self.list_in_qso = None;
        self.leave_count = None;
        if !self.end_awaited {
            self.end_awaited = true;
            self.list_at_end = None;
            self.seams.qso.halt_qso(HaltQSO);
        }
    }

    /// Takes a list while no QSO and no CQ is in progress; with `callers_first` the stations that
    /// call the station are called before the others ('CL-097-04').
    fn take_waiting(&mut self, list: &RankedList, callers_first: bool) {
        if self.wait_reason.is_some()
            || self.call_first(list, ChoicePurpose::ForCall, callers_first)
        {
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
            wstx_eventlog::event!("Auto picks CQ");
            self.memory.cq_wait = 0;
            self.memory.cq_due = false;
            self.work = Some(Work::Cq { unanswered: 0 });
        }
    }

    /// Calls the first station of a list that can be called and whose call starts a QSO; with
    /// `callers_first` the stations that call the station come first, each group in the list's
    /// order.
    fn call_first(
        &mut self,
        list: &RankedList,
        purpose: ChoicePurpose,
        callers_first: bool,
    ) -> bool {
        let mut callable = self.callable(list);
        if callers_first {
            // A stable sort: the list's order stays within each group.
            callable
                .sort_by_key(|(place, _)| !self.calls_the_station(&list.ranked_messages[*place]));
        }
        self.memory.left_out = None;
        callable
            .into_iter()
            .any(|(place, callsign)| self.call(list, place, callsign, purpose))
    }

    /// The RankedMessages of a list that can be called, in the list's order, with their callsigns
    /// ('CL-039-05'). A retry pause keeps out only a station that does not call the station. A
    /// RankedMessage whose sender is not known (a hash not resolved) can be called by its rank
    /// alone: its CallStation says whether it starts a QSO.
    fn callable(&self, list: &RankedList) -> Vec<(usize, Option<String>)> {
        let band = self.seams.station.band();
        let mode = self.seams.station.operating_mode();
        let start_ms = list.period_decoded.period_start_ms;
        let in_pause = |callsign: &str| {
            self.memory.retry_pauses.iter().any(|pause| {
                pause.other_callsign == callsign
                    && pause.band == band
                    && pause.operating_mode == mode
                    && start_ms < pause.end_ms
            })
        };
        let firsts = first_of_each_callsign(list);
        list.ranked_messages
            .iter()
            .enumerate()
            .filter(|(_, ranked)| ranked.rank.is_some())
            .filter_map(|(place, ranked)| match sender(&ranked.decoded_message) {
                None => Some((place, None)),
                Some(callsign) => (firsts.iter().any(|(first, _)| *first == place)
                    && self.memory.left_out.as_ref() != Some(&callsign)
                    && (!in_pause(&callsign) || self.calls_the_station(ranked)))
                .then_some((place, Some(callsign))),
            })
            .collect()
    }

    /// Whether a RankedMessage is of a station that calls the station ('CL-097-02').
    fn calls_the_station(&self, ranked: &RankedMessage) -> bool {
        calls_the_station(
            ranked,
            &self.seams.settings.callsign(),
            &self.seams.station.kept_callsigns(),
        )
    }

    /// Whether a station that calls the station, other than the QSO's, can be called in a list.
    fn calling_station_callable(&self, list: &RankedList, other: &str) -> bool {
        self.callable(list).into_iter().any(|(place, callsign)| {
            callsign.as_deref() != Some(other)
                && self.calls_the_station(&list.ranked_messages[place])
        })
    }

    /// Calls a station, `None` one whose callsign is not known, and says whether a QSO with it is
    /// active then.
    fn call(
        &mut self,
        list: &RankedList,
        place: usize,
        callsign: Option<String>,
        purpose: ChoicePurpose,
    ) -> bool {
        let ranked = &list.ranked_messages[place];
        let signals_hz = callsign
            .as_deref()
            .map_or_else(Vec::new, |callsign| signals_of(list, callsign));
        self.choose_offset(purpose, &signals_hz);
        self.seams.qso.call_station(ranked.decoded_message.clone());
        let other = self.seams.qso.other_callsign().map(|other| plain(&other));
        let Some(callsign) = other.filter(|other| {
            self.seams.qso.qso_active() && callsign.as_ref().map_or(true, |known| known == other)
        }) else {
            return false;
        };
        // DebugAid: the pick and why: its rank, whether he calls the station, whether he calls CQ.
        wstx_eventlog::event!(
            "Auto picks {callsign} for {purpose:?}: rank {:?}, calls the station {}, CQ {}, {:?}",
            ranked.rank,
            self.calls_the_station(ranked),
            ranked.decoded_message.content.starts_with("CQ "),
            ranked.decoded_message.content,
        );
        let on_to_shack = goes_to(&ranked.decoded_message, &self.seams.settings.callsign());
        let mut qso = QsoWork::called(callsign, ranked.clone(), on_to_shack);
        if !signals_hz.is_empty() {
            qso.signals_hz = signals_hz;
        }
        self.memory.cq_wait = 0;
        self.memory.cq_due = false;
        self.memory.cq_pause_left = None;
        self.leave_count = Some(qso.leave_count(
            &self.keys(),
            self.psk_case(&qso.other),
            list.period_decoded.period_start_ms,
        ));
        self.list_in_qso = None;
        self.work = Some(Work::Qso(qso));
        true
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
        if self.seams.qso.message_to_send().is_none() {
            self.halt();
            return;
        }
        if self.is_received_parity(list) {
            if self.call_first(list, ChoicePurpose::ForCallFromCq, false) {
                return;
            }
            if self.transmitted_before(list) {
                unanswered += 1;
            }
            let keys = self.keys();
            if unanswered >= keys.cq_calls {
                self.halt();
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
    fn take_in_qso(&mut self, list: Rc<RankedList>, mut qso: QsoWork) {
        if self.seams.qso.message_to_send().is_none() {
            self.halt();
            return;
        }
        let keys = self.keys();
        let heard = self.heard(&list, &qso);
        let newest_hz = signals_of(&list, &qso.other);
        if !newest_hz.is_empty() {
            qso.signals_hz = newest_hz.clone();
        }
        if keys.leave_for_calling_stations
            && qso.silent
            && self.wait_reason.is_none()
            && !heard.progress
            && self.calling_station_callable(&list, &qso.other)
        {
            self.leave(list, qso.other, LeaveReason::CallingStation, &keys);
            self.answer_calling = true;
            return;
        }
        let verdict = qso.take(&heard, &keys);
        if let Verdict::Leave(reason) = verdict {
            self.leave(list, qso.other, reason, &keys);
            return;
        }
        if verdict == Verdict::Move {
            if self.choose_offset(ChoicePurpose::ForMove, &qso.signals_hz) {
                qso.moved();
            }
        } else if heard.his_parity {
            // The clearance of the Tx offset choice ('CL-039-09'): lower edges less than
            // clearanceHz plus the signal's width apart.
            let clearance_hz = (CLEARANCE_HZ + self.signal_width_hz()) as f64;
            let tx_offset_hz = self.tx_offset_hz();
            let on_him = newest_hz
                .iter()
                .any(|hz| (hz - tx_offset_hz).abs() < clearance_hz);
            let on_another = !heard.progress
                && !self.hears_clearly()
                && self.another_on_offset(&list, Some(&qso.other));
            if on_him || on_another {
                self.choose_offset(ChoicePurpose::ForMove, &qso.signals_hz);
            }
        }
        self.leave_count =
            Some(qso.leave_count(&keys, heard.psk_case, list.period_decoded.period_start_ms));
        self.list_in_qso = Some(ListInQso {
            list,
            last_transmission_start_ms: self.seams.station.last_transmission_start_ms(),
        });
        self.work = Some(Work::Qso(qso));
    }

    /// What a list says of the QSO's other station.
    fn heard(&self, list: &RankedList, qso: &QsoWork) -> Heard {
        let my_callsign = self.seams.settings.callsign();
        let start_ms = list.period_decoded.period_start_ms;
        // The message he was called on tells, repeated, that he has not heard the call.
        let called_on = qso
            .called_on
            .as_ref()
            .map(|ranked| &ranked.decoded_message)
            .filter(|message| goes_to(message, &my_callsign));
        let progress = messages_of(list, &qso.other).any(|message| {
            message.period_start_ms == start_ms
                && goes_to(message, &my_callsign)
                && called_on.map_or(true, |on| on.content != message.content)
        });
        Heard {
            period_start_ms: start_ms,
            his_parity: self.is_received_parity(list),
            called: self.transmitted_before(list),
            decoded: messages_of(list, &qso.other).next().is_some(),
            progress,
            busy: self.seams.qso.busy_with().is_some(),
            psk_case: self.psk_case(&qso.other),
            better_callable: self.better_callable(list, qso),
        }
    }

    /// Whether a ranking result that can be called stands before the other station's own.
    fn better_callable(&self, list: &RankedList, qso: &QsoWork) -> bool {
        let Some((his_place, _)) = first_of_each_callsign(list)
            .into_iter()
            .find(|(_, callsign)| *callsign == qso.other)
        else {
            return false;
        };
        let in_contest = matches!(self.selection, Selection::Contest(_));
        let stand_in = qso
            .called_on
            .as_ref()
            .filter(|_| in_contest && list.ranked_messages[his_place].rank.is_none());
        self.callable(list)
            .into_iter()
            .filter(|(_, callsign)| callsign.as_deref() != Some(qso.other.as_str()))
            .any(|(place, _)| match stand_in {
                Some(his) => contest_order(&list.ranked_messages[place], his).is_lt(),
                None => place < his_place,
            })
    }

    fn psk_case(&self, callsign: &str) -> PskCase {
        let holds = |callsigns: Vec<String>| callsigns.iter().any(|known| plain(known) == callsign);
        if !self.seams.station.psk_spots_in_use() {
            PskCase::NoPskSpots
        } else if holds(self.seams.station.heard_by()) {
            PskCase::Heard
        } else if holds(self.seams.station.sending_psk_spots()) {
            PskCase::NotHeard
        } else {
            PskCase::NoPskSpots
        }
    }

    /// Leaves the other station at a list, which Auto takes as waiting once the QSO has ended.
    fn leave(&mut self, list: Rc<RankedList>, other: String, reason: LeaveReason, keys: &AutoKeys) {
        let pause = RetryPause {
            other_callsign: other.clone(),
            band: self.seams.station.band(),
            operating_mode: self.seams.station.operating_mode(),
            end_ms: list.period_decoded.period_start_ms + keys.retry_minutes * MS_PER_MINUTE,
        };
        self.memory.retry_pauses.retain(|known| {
            known.other_callsign != pause.other_callsign
                || known.band != pause.band
                || known.operating_mode != pause.operating_mode
        });
        // DebugAid: the leaving with its reason, and the retry pause it starts.
        wstx_eventlog::event!(
            "Auto leaves {other}: {reason:?}; retry pause on {:?} {:?} until {} ms",
            pause.band,
            pause.operating_mode,
            pause.end_ms
        );
        self.memory.retry_pauses.push(pause);
        self.memory.left = Some(Leaving {
            other_callsign: other,
            leave_reason: reason,
        });
        self.halt();
        self.list_at_end = Some(list);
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

fn selection(seams: &AutoSeams) -> Selection {
    match seams.settings.selected_contest() {
        Some(contest) => Selection::Contest(contest.id),
        None => Selection::Strategy(seams.station.selected_strategy().name),
    }
}
