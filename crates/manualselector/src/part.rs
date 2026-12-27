//! WsjtRustManualSelector::ManualSelector: the part, its CodeSeams filled, its values and the items
//! it takes.

use wsjt_rust_auto::{
    AtList, LeaveCount, LeaveReason, Leaving, PskCase, QsoWork, Transmissions, Verdict,
};
use wsjt_rust_qso::{Activity, HaltQSO, QSOEnded, StartCQ, StartRefusal, StartRefused};
use wsjt_rust_ranking::receive::PeriodDecoded;
use wsjt_rust_ranking::RankedList;
use wsjt_rust_settings::AutoKeys;

use crate::port::StationChosen;
use crate::seams::{
    ManualCQSeam, ManualChoiceSeam, QsoSeam, SettingsAttribute, SettingsSeam, StationAttribute,
    StationSeam,
};

#[cfg(test)]
mod tests;

/// The ports of WsjtRustManualSelector::ManualSelector, filled by the entry point.
pub struct ManualSelectorSeams {
    /// ManualSelector::startPort.
    pub qso: Box<dyn QsoSeam>,
    /// ManualSelector::manualChoicePort, of Band Activity.
    pub manual_choice: Box<dyn ManualChoiceSeam>,
    /// ManualSelector::rxFrequencyChoicePort, of Rx Frequency.
    pub rx_frequency_choice: Box<dyn ManualChoiceSeam>,
    /// ManualSelector::manualCQPort, of the controls.
    pub manual_cq: Box<dyn ManualCQSeam>,
    /// ManualSelector::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// The attributes the station binds.
    pub station: Box<dyn StationSeam>,
}

/// WsjtRustManualSelector::ManualSelector of one station, while Auto is off: the station makes a
/// new one each time Auto goes off ('CL-010-29'). It reads no clock and needs no `run`.
pub struct ManualSelector {
    seams: ManualSelectorSeams,
    work: Option<Work>,
    left: Option<Leaving>,
    leave_count: Option<LeaveCount>,
    selection: Selection,
    is_hound: bool,
    /// The PeriodDecoded of the last list taken. Ranking gives a list again when what it ranks by
    /// changes.
    last_taken: Option<PeriodDecoded>,
    transmissions: Transmissions,
}

/// The QSO or the CQ in progress.
enum Work {
    Cq {
        /// The transmissions started since the StartCQ.
        started: i64,
    },
    Qso(QsoWork),
}

/// The contest or the operating strategy that counts, by its id or its name.
#[derive(Debug, PartialEq, Eq)]
enum Selection {
    Contest(String),
    Strategy(String),
}

impl ManualSelector {
    /// WsjtRustManualSelector::ManualSelector when Auto has gone off.
    pub fn new(seams: ManualSelectorSeams) -> Self {
        let mut selector = Self {
            work: None,
            left: None,
            leave_count: None,
            selection: selection_of(&seams),
            is_hound: seams.station.activity_in_force() == Activity::Hound,
            last_taken: None,
            transmissions: Transmissions::default(),
            seams,
        };
        selector.note_transmission();
        selector.find_work();
        selector.end_unheard();
        selector
    }

    /// manualChoicePort, ManualChoicePort::stationChosen.
    pub fn station_chosen(&mut self, station_chosen: StationChosen) {
        if let Some(refused) = self.call(station_chosen) {
            self.seams.manual_choice.start_refused(refused);
        }
    }

    /// rxFrequencyChoicePort, ManualChoicePort::stationChosen.
    pub fn station_chosen_in_rx_frequency(&mut self, station_chosen: StationChosen) {
        if let Some(refused) = self.call(station_chosen) {
            self.seams.rx_frequency_choice.start_refused(refused);
        }
    }

    /// manualCQPort, ManualCQPort::startCQ.
    pub fn start_cq(&mut self, start_cq: StartCQ) {
        self.find_work();
        if let Some(refused) = self.seams.qso.start_cq(start_cq) {
            self.seams.manual_cq.start_refused(refused);
        } else if !matches!(self.work, Some(Work::Cq { .. })) {
            self.begin(Some(Work::Cq { started: 0 }));
        }
    }

    pub fn qso_ended(&mut self, _qso_ended: QSOEnded) {
        self.find_work();
    }

    /// rankedListPort, RankedListPort::rankedList.
    pub fn ranked_list(&mut self, ranked_list: &RankedList) {
        self.note_transmission();
        let period = ranked_list.period_decoded;
        if !period.complete || self.last_taken == Some(period) {
            return;
        }
        self.last_taken = Some(period);
        self.find_work();
        match self.work.take() {
            Some(Work::Qso(qso)) => self.take_in_qso(ranked_list, qso),
            other => self.work = other,
        }
    }

    /// A transmission of the station has started, and the QSO has taken it.
    pub fn transmission_started(&mut self) {
        self.note_transmission();
        self.find_work();
        let cq_calls = self.keys().cq_calls;
        if let Some(Work::Cq { started }) = &mut self.work {
            *started += 1;
            if *started >= cq_calls {
                self.halt();
            }
        }
    }

    /// An attribute of SettingsSeam has changed. A change of the selected contest can change
    /// attributes of StationSeam too: each is told once all of them, at both seams, have their new
    /// values.
    pub fn settings_changed(&mut self, attribute: SettingsAttribute) {
        match attribute {
            SettingsAttribute::SelectedContest => self.take_selection(),
        }
    }

    /// An attribute of StationSeam has changed. Where several change together, each is told once
    /// all of them have their new values.
    pub fn station_changed(&mut self, attribute: StationAttribute) {
        match attribute {
            StationAttribute::SelectedStrategy => self.take_selection(),
            StationAttribute::ActivityInForce => {
                let was_hound = std::mem::replace(
                    &mut self.is_hound,
                    self.seams.station.activity_in_force() == Activity::Hound,
                );
                if self.is_hound {
                    self.leave_count = None;
                } else if was_hound {
                    self.restart_counts();
                }
            }
            StationAttribute::ReceiveReady => self.end_unheard(),
        }
    }

    pub fn leave_count(&self) -> Option<LeaveCount> {
        self.leave_count
    }

    pub fn left(&self) -> Option<&Leaving> {
        self.left.as_ref()
    }

    /// The refusal of every StationChosen while receive is not ready, whatever message it names: its
    /// RankedMessage may be gone by then.
    pub fn refusal_unheard(&self) -> Option<StartRefused> {
        (!self.seams.station.receive_ready()).then_some(StartRefused {
            reason: StartRefusal::ReceiveNotReady,
        })
    }

    /// Gives the call of a chosen station on; gives the refusal of one that begins nothing.
    fn call(&mut self, station_chosen: StationChosen) -> Option<StartRefused> {
        if let Some(refused) = self.refusal_unheard() {
            return Some(refused);
        }
        let ranked = station_chosen.ranked_message;
        let refused = self.seams.qso.call_station(ranked.decoded_message.clone());
        if refused.is_some() {
            return refused;
        }
        let period_start_ms = ranked.decoded_message.period_start_ms;
        // An answer to a repeat after a logged QSO is no QSO in progress ('CL-010-42').
        let qso = self.other_callsign().map(|other| {
            let message_to_send = self.seams.qso.message_to_send();
            let shack_callsign = self.seams.settings.callsign();
            QsoWork::called(&other, ranked, &shack_callsign, message_to_send)
        });
        self.begin(qso.map(Work::Qso));
        self.renew_leave_count(period_start_ms);
        None
    }

    /// A start has begun, in place of what was in progress.
    fn begin(&mut self, work: Option<Work>) {
        self.work = work;
        self.left = None;
        self.leave_count = None;
        // The transmissions before are none of this start's.
        self.note_transmission();
        self.transmissions.forget();
    }

    /// Takes a list during a QSO with a station ('CL-010-41').
    fn take_in_qso(&mut self, list: &RankedList, mut qso: QsoWork) {
        let message_to_send = self.seams.qso.message_to_send();
        let Some(message_to_send) = message_to_send else {
            self.work = Some(Work::Qso(qso));
            if !self.is_hound {
                self.halt();
            }
            return;
        };
        let start_ms = list.period_decoded.period_start_ms;
        let keys = self.keys();
        let operating_mode = self.seams.station.operating_mode();
        let now = AtList {
            keys: &keys,
            operating_mode,
            own_parity: self.seams.station.own_parity(),
            transmitted_before: self.transmissions.before(start_ms, operating_mode),
            message_to_send: &message_to_send,
            busy: self.seams.qso.busy_with().is_some(),
            psk_case: self.psk_case(qso.other()),
            in_contest: matches!(self.selection, Selection::Contest(_)),
        };
        let progress = qso.follow(list, &now);
        if !self.is_hound {
            // Verdict::Move moves no Tx offset here.
            if let Verdict::Leave(reason) = qso.judge(list, &now, progress) {
                self.give_up(qso.other(), reason);
                return;
            }
        }
        self.work = Some(Work::Qso(qso));
        self.renew_leave_count(start_ms);
    }

    fn give_up(&mut self, other: &str, leave_reason: LeaveReason) {
        self.left = Some(Leaving {
            other_callsign: other.to_string(),
            leave_reason,
        });
        self.halt();
    }

    fn halt(&mut self) {
        self.work = None;
        self.leave_count = None;
        self.seams.qso.halt_qso(HaltQSO);
    }

    /// Ends a QSO with a station while receive is not ready.
    fn end_unheard(&mut self) {
        if !self.seams.station.receive_ready() && self.other_callsign().is_some() {
            self.halt();
        }
    }

    fn take_selection(&mut self) {
        let selection = selection_of(&self.seams);
        if selection != self.selection {
            self.selection = selection;
            self.restart_counts();
        }
    }

    /// Starts the counts of the QSO with a station anew.
    fn restart_counts(&mut self) {
        self.find_work();
        if let Some(Work::Qso(qso)) = &mut self.work {
            qso.restart();
            // Until the next list no time of the QSO is known, so the period plays no part.
            self.renew_leave_count(0);
        }
    }

    fn renew_leave_count(&mut self, period_start_ms: i64) {
        self.leave_count = match &self.work {
            Some(Work::Qso(qso)) if !self.is_hound => {
                let psk_case = self.psk_case(qso.other());
                Some(qso.leave_count(&self.keys(), psk_case, period_start_ms))
            }
            _ => None,
        };
    }

    /// Takes what the QSO has in progress, also what the manual selector did not start.
    fn find_work(&mut self) {
        if !self.seams.qso.qso_active() {
            self.work = None;
            self.leave_count = None;
            return;
        }
        match (self.other_callsign().as_deref(), &self.work) {
            (None, Some(Work::Cq { .. })) => {}
            (Some(other), Some(Work::Qso(qso))) if qso.is_with(other) => {}
            (other, _) => {
                self.leave_count = None;
                self.work = Some(match other {
                    None => Work::Cq { started: 0 },
                    Some(other) => Work::Qso(QsoWork::found(other)),
                });
            }
        }
    }

    /// The other station of the QSO in progress.
    fn other_callsign(&self) -> Option<String> {
        let qso = &self.seams.qso;
        qso.other_callsign().filter(|_| qso.qso_active())
    }

    fn note_transmission(&mut self) {
        self.transmissions
            .note(self.seams.station.last_transmission_start_ms());
    }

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
}

fn selection_of(seams: &ManualSelectorSeams) -> Selection {
    match seams.settings.selected_contest() {
        Some(contest) => Selection::Contest(contest.id),
        None => Selection::Strategy(seams.station.selected_strategy().name),
    }
}
