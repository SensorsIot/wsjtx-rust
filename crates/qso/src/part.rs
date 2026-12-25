//! WsjtRustQSO::QSO: the part, its CodeSeams filled, its values and the items it takes.

use std::collections::{HashMap, VecDeque};

use wsjt_rust_bandpicture::{DecodedMessage, PayloadFields, PeriodDecoded, QSOExchange};
use wsjt_rust_receive::{operating_mode_figures, APrioriContext, PeriodParity, SetRxOffset};
use wsjt_rust_settings::{Activity, OperatingMode, ShackSettings};
use wsjt_rust_shacklog::ContestSerialSent;

use crate::active::{Active, Next, OtherStation, SendingLimit, Step};
use crate::fox_code::FoxChecks;
use crate::limits::tu_window;
use crate::messages::{self, Basis, Own, Text, Tx4Form};
use crate::port::{
    CallStation, DialogueEntry, FoxVerificationResult, HaltQSO, MoveToFreeSlot, NoFreeSlot,
    QSOEnded, RepetitionCount, SetTxOffset, StartCQ, StartRefusal, StartRefused,
    TransmissionStarted,
};
use crate::reading::{within_report_range, Class, Party, Reading, Said};
use crate::record::{allows_callsign, band, completed_qso, Completion};
use crate::seams::{
    FoxVerificationSeam, RandomSeam, ReceiveSeam, SelectorSeam, SettingsAttribute, SettingsSeam,
    ShackLogSeam, ShackTimeSeam, StationAttribute, StationSeam, TransmitSeam,
};
use crate::tx_offset_choice::{tx_offset_choice, ChoicePurpose};
use crate::unlogged::{Alike, UnloggedQSOs};

#[cfg(test)]
mod tests;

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
    /// QSO::shackTimePort.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// QSO::foxVerificationPort; in the product a FoxVerificationLink.
    pub fox_verification: Box<dyn FoxVerificationSeam>,
    /// The PC's random source; in the product OperatingSystemRandom.
    pub random: Box<dyn RandomSeam>,
}

const MINUTE_MS: i64 = 60_000;

/// The shortest grid locator a QSO starts with.
const GRID_CHARACTERS: usize = 4;

/// The Tx offsets of a Hound that calls: one below the first is drawn anew from the others.
const HOUND_LOWEST_HZ: f64 = 999.0;
const HOUND_DRAWN_FROM_HZ: u64 = 1000;
const HOUND_DRAWN_OFFSETS: u64 = 1999;

/// WsjtRustQSO::QSO of one station.
///
/// One object serves the station for its whole run, also while no QSO is active: from logged and
/// from halted its life returns to starting by itself at once, with nothing of the QSO that ended
/// but `fox_verification_result` ('CL-011-04'). It keeps a QSO with a station that ended unlogged:
/// a start on his next message to the shack's callsign lets that QSO go on, and so does his
/// continuing it in a new QSO ('CL-010-34').
pub struct QSO {
    seams: QSOSeams,
    /// activityInForce as the QSO has last taken it.
    activity: Activity,
    /// None in starting.
    active: Option<Active>,
    unlogged: UnloggedQSOs,
    fox: FoxChecks,
    /// messageToSend and otherCallsign as transmit has them.
    given_to_transmit: (Option<String>, Option<String>),
    /// aPrioriContext as receive has been told of it.
    given_to_receive: APrioriContext,
    /// The message of the state, also while the sending is halted, at the last event.
    last_message: Option<String>,
    /// The newest decoded messages, also while no QSO is active: period start, callsign of the
    /// sender and frequency. A start takes the signals of its station from them ('CL-010-11').
    recent: VecDeque<(i64, String, i64)>,
    /// The signals of each callsign heard, also while no QSO is active: Free keeps clear of those
    /// of the other station, however long ago he was heard ('CL-010-35'). It grows only with the
    /// callsigns, not with the messages.
    newest_signals: HashMap<String, NewestSignals>,
}

/// The decoded messages `recent` keeps: more than one period brings.
const RECENT_MESSAGES: usize = 256;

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
        Self {
            seams,
            activity,
            active: None,
            unlogged: UnloggedQSOs::default(),
            fox: FoxChecks::default(),
            given_to_transmit: (None, None),
            given_to_receive: context_of(None),
            last_message: None,
            recent: VecDeque::new(),
            newest_signals: HashMap::new(),
        }
    }

    /// Takes the QSO on to the present: the Hound's limits, the Fox verifier's answers,
    /// houndVerified, and a changed contest serial in a message not yet sent ('CL-010-12').
    pub fn run(&mut self) {
        self.take_activity();
        for answer in self.seams.fox_verification.answers() {
            if self.fox.take(&answer) {
                let minute_ms = self.now_ms().div_euclid(MINUTE_MS) * MINUTE_MS;
                self.seams
                    .station
                    .set_fox_verified_minute_ms(Some(minute_ms));
            }
        }
        self.make_messages();
        let (now_ms, period_ms) = (self.now_ms(), self.period_ms());
        if let Some(active) = &mut self.active {
            if self.activity == Activity::Hound && active.is_past_hound_limit(now_ms, period_ms) {
                // What has halted the sending first stays its cause.
                active.halted_by.get_or_insert(SendingLimit::Hound);
            }
        }
        self.publish();
    }

    /// StartPort::callStation; gives its startRefused where it begins nothing, which leaves
    /// everything as it is ('CL-111-02').
    pub fn call_station(&mut self, call_station: CallStation) -> Option<StartRefused> {
        self.take_activity();
        let is_with_station = self
            .active
            .as_ref()
            .is_some_and(|active| active.other.is_some());
        if is_with_station {
            return None;
        }
        let begun = self.start_with(&call_station.received_message);
        begun.err().map(|reason| StartRefused { reason })
    }

    /// StartPort::startCQ; gives its startRefused where it begins nothing ('CL-111-02'), and none
    /// where the QSO is active already.
    pub fn start_cq(&mut self, _start_cq: StartCQ) -> Option<StartRefused> {
        self.take_activity();
        if self.active.is_some() {
            return None;
        }
        self.begin_cq().err().map(|reason| StartRefused { reason })
    }

    /// StartPort::haltQSO, HaltQSOPort::haltQSO and the station's own HaltQSO.
    pub fn halt_qso(&mut self, _halt_qso: HaltQSO) {
        if self.active.is_some() {
            self.end(false);
        }
    }

    /// FreeSlotMovePort::moveToFreeSlot. Ok: transmit is asked, or Auto is on and nothing is done.
    pub fn move_to_free_slot(
        &mut self,
        move_to_free_slot: MoveToFreeSlot,
    ) -> Result<(), NoFreeSlot> {
        self.take_activity();
        if self.seams.station.auto_on() {
            return Ok(());
        }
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
        if let Some(active) = &mut self.active {
            // It replaces an offset the Hound has asked for and transmit has not shown yet.
            active.hound_offset_asked = offset_hz >= HOUND_LOWEST_HZ;
        }
        self.ask_tx_offset(offset_hz);
        Ok(())
    }

    /// DecodedMessagePort::decodedMessage, in the band picture's order.
    pub fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        self.take_activity();
        let message = &decoded_message;
        self.remember(message);
        if self.activity == Activity::Hound {
            self.check_fox_code(message);
        }
        let Some(active) = &self.active else {
            return;
        };
        let from_other_parity =
            self.parity_of(message.period_start_ms) != self.seams.station.own_parity();
        if active.other.is_none() {
            if from_other_parity {
                // A station that cannot be answered leaves the CQ as it is.
                let _ = self.answer_first_call(message);
            }
            return;
        }
        let reading = Reading::of(message);
        if let Some(reading) = reading.filter(|reading| self.is_of_other(reading)) {
            if let Some(active) = &mut self.active {
                active.follow_busy(message, &reading);
            }
            if from_other_parity {
                self.count(message, &reading);
            }
        } else if from_other_parity && matches!(message.fields, Some(PayloadFields::FreeText(_))) {
            if let Some(active) = &mut self.active {
                active.follow_free_text(message);
            }
        }
        self.make_messages();
        self.publish();
    }

    /// DecodedMessagePort::periodDecoded: the period's messages of the other station settle
    /// busyWith, which stays absent under the Hound ('CL-010-28').
    pub fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        self.take_activity();
        let Some(active) = &mut self.active else {
            return;
        };
        active.settle_busy(period_decoded.period_start_ms);
        if self.activity == Activity::Hound {
            active.busy_with = None;
        }
        self.publish();
    }

    /// MessageToSendPort::transmissionStarted.
    pub fn transmission_started(&mut self, transmission_started: TransmissionStarted) {
        let now_ms = self.now_ms();
        self.seams.station.set_last_transmission_start_ms(now_ms);
        self.take_activity();
        let sent = transmission_started.sent_message;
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
        if completes {
            self.complete();
            return;
        }
        self.make_messages();
        self.apply_repetition_limit();
        self.publish();
    }

    /// An attribute of SettingsSeam has changed.
    pub fn settings_changed(&mut self, attribute: SettingsAttribute) {
        match attribute {
            SettingsAttribute::RepetitionLimit => {
                self.apply_repetition_limit();
                self.publish();
            }
        }
    }

    /// An attribute of StationSeam has changed, by another than the QSO.
    pub fn station_changed(&mut self, attribute: StationAttribute) {
        match attribute {
            StationAttribute::ActivityInForce => self.take_activity(),
            StationAttribute::QsoExchange => {
                self.make_messages();
                self.publish();
            }
            StationAttribute::AutoOn => {
                self.apply_repetition_limit();
                self.publish();
            }
        }
    }

    /// QSO::aPrioriContext; its qsoActive and otherCallsign are those of StartPort too. Its step is
    /// 0 in calling, 1 in replying, 2 in signalReport, 3 in rogerSignalReport, 4 in rogers, 5 in
    /// signoff and in logged, else 0 ('CL-010-02').
    pub fn a_priori_context(&self) -> APrioriContext {
        context_of(self.active.as_ref())
    }

    /// QSO::messageToSend.
    pub fn message_to_send(&self) -> Option<&str> {
        self.active.as_ref()?.message_to_send()
    }

    /// QSO::repetitionCount, judged now: it changes with autoOn and the setting too ('CL-039-06').
    pub fn repetition_count(&self) -> Option<RepetitionCount> {
        let active = self.active.as_ref()?;
        if self.seams.station.auto_on() || active.message_to_send().is_none() {
            return None;
        }
        Some(RepetitionCount {
            transmissions: active.count(),
            limit: self.seams.settings.repetition_limit(),
        })
    }

    /// QSO::repetitionLimitReached.
    pub fn repetition_limit_reached(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.halted_by == Some(SendingLimit::Repetition))
    }

    /// QSO::houndLimitReached.
    pub fn hound_limit_reached(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.halted_by == Some(SendingLimit::Hound))
    }

    /// QSO::busyWith.
    pub fn busy_with(&self) -> Option<&str> {
        self.active.as_ref()?.busy_with.as_deref()
    }

    /// QSO::keptCallsigns, judged now: it changes with the time too ('CL-010-34').
    pub fn kept_callsigns(&self) -> Vec<String> {
        let Some(own) = self.own() else {
            return Vec::new();
        };
        self.unlogged
            .alikes(self.now_ms())
            .filter(|kept| {
                let now = self.alike_now(&kept.other_callsign, &own.callsign);
                now.as_ref() == Some(kept)
            })
            .map(|kept| kept.other_callsign.clone())
            .collect()
    }

    /// QSO::qsoExchangeSent.
    pub fn qso_exchange_sent(&self) -> Option<&QSOExchange> {
        self.active.as_ref()?.exchange_sent.as_ref()
    }

    /// QSO::qsoExchangeRcvd.
    pub fn qso_exchange_rcvd(&self) -> Option<&QSOExchange> {
        self.active.as_ref()?.exchange_rcvd.as_ref()
    }

    /// QSO::dialogue, the oldest entry first.
    pub fn dialogue(&self) -> &[DialogueEntry] {
        self.active
            .as_ref()
            .map_or(&[], |active| active.dialogue.entries())
    }

    /// QSO::started, which StartPort gives too.
    pub fn started(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.dialogue.is_of_both())
    }

    /// QSO::foxVerificationResult, in the order the answers came: the results of the latest period
    /// of each parity that has one, also across the end of a QSO ('CL-024-07').
    pub fn fox_verification_result(&self) -> &[FoxVerificationResult] {
        self.fox.results()
    }

    /// QSO::houndVerified.
    pub fn hound_verified(&self) -> bool {
        self.seams
            .station
            .fox_verified_minute_ms()
            .is_some_and(|minute_ms| (0..2 * MINUTE_MS).contains(&(self.now_ms() - minute_ms)))
    }
}

// The starts.
impl QSO {
    /// The shack's side of the messages of a start, else what refuses every start.
    fn own_of_start(&self) -> Result<Own, StartRefusal> {
        if !self.seams.receive.slice_live() {
            return Err(StartRefusal::SliceNotLive);
        }
        self.own()
            .filter(|own| messages::own_usable(self.activity, own))
            .ok_or(StartRefusal::CallsignOrGridUnusable)
    }

    /// Starts calling CQ.
    fn begin_cq(&mut self) -> Result<(), StartRefusal> {
        let own = self.own_of_start()?;
        if self.activity == Activity::Hound {
            return Err(StartRefusal::HoundCallsNoCq);
        }
        let basis = self.basis_of_start(0, false);
        let cq = messages::cq(&own, &basis).ok_or_else(|| messages::why_not_made(&basis))?;
        let now_ms = self.now_ms();
        self.active = Some(Active::new(Step::Calling, own, basis, vec![cq], now_ms));
        self.last_message = None;
        self.publish();
        Ok(())
    }

    /// Starts the QSO with the station of a received message, in place of a CQ where one runs.
    fn start_with(&mut self, message: &DecodedMessage) -> Result<(), StartRefusal> {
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
        let alike = said.and_then(|_| self.alike_now(callsign, &own.callsign));
        let mut basis = self.basis_of_start(message.snr_db, true);
        self.keep_serial_sent(&mut basis, alike.as_ref(), now_ms);
        let texts = messages::with_station(&own, callsign, &basis)
            .ok_or_else(|| messages::why_not_made(&basis))?;

        let mut active = Active::new(step, own, basis, texts, now_ms);
        let his_signals_hz = self.signals_of(callsign, message);
        // The received message counts also where the QSO has not had it as a decoded one.
        self.follow_signals(callsign, message);
        active.other = Some(OtherStation::of(callsign, message, &reading));
        if let Some(earlier) = alike.and_then(|alike| self.unlogged.take(&alike, now_ms)) {
            active.go_on_as(earlier);
        }
        if let Some(said) = said {
            active.started_by(message.period_start_ms);
            active.take(message, said, self.activity, now_ms);
            // The received message counts as one of his messages for the TU window ('CL-010-12').
            if *said == (Said::Rogers { rr73: true }) {
                self.seams.station.set_previous_rr73_ms(now_ms);
            }
        }
        let offset_hz = message.frequency_hz.round();
        // The Hound answers the Fox's signal report on the Fox's frequency.
        let answers_fox = is_hound && step == Step::RogerSignalReport;
        if answers_fox {
            active.take_fox_report(message);
        }
        self.active = Some(active);
        self.last_message = None;

        self.set_own_parity(opposite(parity));
        self.seams.receive.set_rx_offset(SetRxOffset {
            frequency_hz: offset_hz,
        });
        if answers_fox {
            self.ask_tx_offset(offset_hz);
        } else if !is_hound {
            self.take_tx_offset_clear_of(&his_signals_hz, said.is_some());
        }
        self.publish();
        Ok(())
    }

    /// The signals of a station in the period of a message of his: the frequencies of his messages
    /// decoded in it. The message itself may be older than those kept.
    fn signals_of(&self, callsign: &str, message: &DecodedMessage) -> Vec<i64> {
        let mut signals_hz = vec![message.frequency_hz.round() as i64];
        for (period, from, hz) in &self.recent {
            if *period == message.period_start_ms && from == callsign && !signals_hz.contains(hz) {
                signals_hz.push(*hz);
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
        let hz = message.frequency_hz.round() as i64;
        self.recent
            .push_back((message.period_start_ms, callsign.to_string(), hz));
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

    /// The Tx offset of a start with a station, clear of his signals ('CL-010-11'); `to_shack`:
    /// the received message is to the shack's callsign.
    fn take_tx_offset_clear_of(&mut self, his_signals_hz: &[i64], to_shack: bool) {
        if self.seams.station.auto_on() {
            return;
        }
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

    /// Call 1st: takes the station of a message that calls the CQ; None where it does not.
    fn answer_first_call(&mut self, message: &DecodedMessage) -> Option<()> {
        let activity = self.activity;
        let active = self.active.as_ref()?;
        if !self.seams.settings.call_first()
            || self.seams.station.auto_on()
            || active.message_to_send().is_none()
            || active.has_counted(message)
        {
            return None;
        }
        let reading = Reading::of(message).filter(|reading| !reading.multi_message)?;
        let callsign = reading.from.callsign()?.to_string();
        let said = reading.said_to(&active.own.callsign)?;
        let class = said.class(activity)?;
        if callsign == active.own.callsign || !allows_callsign(&callsign) {
            return None;
        }
        let now_ms = self.now_ms();
        let alike = self
            .alike_now(&callsign, &active.own.callsign)
            .filter(|alike| self.unlogged.find(alike, now_ms).is_some());
        if alike.is_none() {
            // Of a station whose QSO does not go on only a plain call begins one.
            let parties = [&reading.from, &reading.to.first()?.0];
            let is_plain = |party: &&Party| matches!(party, Party::Station { hashed: false, .. });
            if !parties.iter().all(is_plain) || !matches!(class, Class::Grid | Class::Report) {
                return None;
            }
        }
        let step = Step::of_start(activity, Some(said));
        let mut basis = self.basis_of_start(message.snr_db, false);
        self.keep_serial_sent(&mut basis, alike.as_ref(), now_ms);
        let texts = messages::with_station(&active.own, &callsign, &basis)?;
        let his_signals_hz = self.signals_of(&callsign, message);
        let other = OtherStation::of(&callsign, message, &reading);
        let active = self.active.as_mut()?;
        active.answer(step, other, basis, texts);
        if let Some(earlier) = alike.and_then(|alike| self.unlogged.take(&alike, now_ms)) {
            active.forget_cq();
            active.go_on_as(earlier);
        }
        active.started_by(message.period_start_ms);
        active.take(message, said, activity, now_ms);
        if *said == (Said::Rogers { rr73: true }) {
            self.seams.station.set_previous_rr73_ms(now_ms);
        }
        if activity != Activity::Hound {
            self.take_tx_offset_clear_of(&his_signals_hz, true);
        }
        self.publish();
        Some(())
    }

    /// What a start with a station now has alike with a kept QSO ('CL-010-34'); None while the band
    /// is unknown.
    fn alike_now(&self, other_callsign: &str, own_callsign: &str) -> Option<Alike> {
        self.alike(
            other_callsign,
            own_callsign,
            self.seams.receive.actual_dial_frequency_hz(),
        )
    }

    fn alike(
        &self,
        other_callsign: &str,
        own_callsign: &str,
        dial_hz: Option<f64>,
    ) -> Option<Alike> {
        let settings = &self.seams.settings;
        Some(Alike {
            contest: settings
                .selected_contest()
                .map(|contest| (contest.id, settings.contest_selected_at())),
            other_callsign: other_callsign.to_string(),
            band: band(dial_hz?)?,
            operating_mode: self.seams.station.operating_mode(),
            activity: self.activity,
            own_callsign: own_callsign.to_string(),
        })
    }

    /// The contest serial an earlier QSO that goes on has sent stays its serial.
    fn keep_serial_sent(&self, basis: &mut Basis, alike: Option<&Alike>, now_ms: i64) {
        let earlier = alike.and_then(|alike| self.unlogged.find(alike, now_ms));
        if let Some(serial) = earlier.and_then(|earlier| earlier.serial_sent) {
            basis.contest_serial = serial;
        }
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
        let is_ft4 = station.operating_mode() == OperatingMode::Ft4;
        let now_ms = self.now_ms();
        let within = |time_ms: Option<i64>, longest_s: i64| {
            time_ms.is_some_and(|time_ms| (0..=longest_s * 1000).contains(&(now_ms - time_ms)))
        };
        Basis {
            activity: self.activity,
            qso_exchange: station.qso_exchange(),
            contest_serial: self.seams.shack_log.next_contest_serial(),
            report_db: within_report_range(snr_db),
            tx4_form: if is_ft4 { Tx4Form::Rr73 } else { Tx4Form::Rrr },
            with_thanks: by_call_station
                && is_ft4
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

    /// Counts a message of the other station in his parity, where it is to the shack's callsign.
    fn count(&mut self, message: &DecodedMessage, reading: &Reading) {
        let now_ms = self.now_ms();
        let activity = self.activity;
        let Some(active) = &self.active else {
            return;
        };
        let Some(said) = reading.said_to(&active.own.callsign) else {
            return;
        };
        let Some(class) = said.class(activity) else {
            return;
        };
        if active.has_counted(message) {
            return;
        }
        let earlier = self.continued_by(class, now_ms);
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
        let next = if goes_on && activity != Activity::Hound {
            active.step = Step::of_start(activity, Some(said));
            active.halted_by = None;
            active.started_by(message.period_start_ms);
            return;
        } else if activity != Activity::Hound {
            let tx4_sent = active.tx4_sent;
            let period_start_ms = message.period_start_ms;
            active.furthest_of_period(period_start_ms, |from| from.after(class, tx4_sent))
        } else if class == Class::Report {
            let offset_hz = active.take_fox_report(message);
            self.ask_tx_offset(offset_hz as f64);
            return;
        } else if is_rr73 {
            Next::Complete
        } else {
            Next::Stay
        };
        match next {
            Next::Go(step) if step != active.step => {
                active.step = step;
                active.halted_by = None;
            }
            Next::Stay | Next::Go(_) => {}
            Next::Complete => self.complete(),
        }
    }

    /// The kept QSO the other station goes on with by the first message counted in a new one: only
    /// what he sends after a signal report says that he does ('CL-010-34').
    fn continued_by(&mut self, class: Class, now_ms: i64) -> Option<Active> {
        let active = self.active.as_ref()?;
        if !active.has_counted_none()
            || !matches!(class, Class::RogerReport | Class::Rogers | Class::Signoff)
        {
            return None;
        }
        let alike = self.alike_now(&active.other.as_ref()?.callsign, &active.own.callsign)?;
        self.unlogged.take(&alike, now_ms)
    }

    /// Halts the sending whose message has been transmitted as often as the limit allows
    /// ('CL-039-06').
    fn apply_repetition_limit(&mut self) {
        let Some(active) = &mut self.active else {
            return;
        };
        if active.halted_by.is_some()
            || self.seams.station.auto_on()
            || i64::from(active.count()) < self.seams.settings.repetition_limit()
        {
            return;
        }
        active.halted_by = Some(SendingLimit::Repetition);
        if self.activity == Activity::Hound && active.step == Step::RogerSignalReport {
            active.step = Step::Replying;
        }
    }

    /// Takes a change of activityInForce.
    fn take_activity(&mut self) {
        let activity = self.seams.station.activity_in_force();
        if activity == self.activity {
            return;
        }
        if self.activity == Activity::Hound {
            self.seams.station.set_fox_verified_minute_ms(None);
            self.fox.forget_queries();
        }
        self.activity = activity;
        if activity == Activity::Hound {
            self.set_own_parity(PeriodParity::Odd);
            let now_ms = self.now_ms();
            if let Some(active) = &mut self.active {
                if active.step == Step::Calling {
                    self.end(false);
                    return;
                }
                if active.step != Step::RogerSignalReport {
                    active.step = Step::Replying;
                }
                active.calling_from_ms = now_ms;
                active.busy_with = None;
            }
        }
        self.make_messages();
        self.publish();
    }

    /// Makes the messages anew where what they are made of has changed.
    fn make_messages(&mut self) {
        let Some(active) = &mut self.active else {
            return;
        };
        let basis = active.basis_now(
            self.activity,
            self.seams.station.operating_mode(),
            self.seams.station.qso_exchange(),
            self.seams.shack_log.next_contest_serial(),
        );
        active.make_messages(basis);
    }

    /// The QSO completes: it is given to the shack log and ends.
    fn complete(&mut self) {
        let (now_ms, period_ms) = (self.now_ms(), self.period_ms());
        let Some(active) = &self.active else {
            return;
        };
        let Some(other) = active.other.clone() else {
            return;
        };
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
            dial_hz: self.seams.receive.actual_dial_frequency_hz(),
            tx_offset_hz: self.seams.transmit.tx_offset_hz(),
            station_callsign: active.own.callsign.clone(),
            my_gridsquare: active.own.grid_locator.clone(),
            operator: written(settings.operator_callsign()),
            comment: written(settings.qso_comment()),
            tx_power: written(station.tx_power()),
            propagation_mode: written(station.propagation_mode()),
        };
        self.seams
            .shack_log
            .completed_qso(completed_qso(completion));
        self.end(true);
    }

    /// The QSO ends; it is in starting again when its selector is told.
    fn end(&mut self, was_logged: bool) {
        self.follow_dial();
        if let Some(ended) = self.active.take() {
            self.keep_unlogged(ended, was_logged);
        }
        self.publish();
        self.seams.selector.qso_ended(QSOEnded { was_logged });
    }

    /// Keeps a QSO with a station that ends unlogged; one that is logged drops the one kept of him
    /// ('CL-010-34').
    fn keep_unlogged(&mut self, ended: Active, was_logged: bool) {
        let Some(other) = &ended.other else {
            return;
        };
        let Some(alike) = self.alike(&other.callsign, &ended.own.callsign, ended.dial_hz) else {
            return;
        };
        let now_ms = self.now_ms();
        if was_logged {
            self.unlogged.take(&alike, now_ms);
        } else {
            self.unlogged.keep(alike, ended, now_ms);
        }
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
        let message = self
            .active
            .as_ref()
            .and_then(Active::text)
            .map(|text: &Text| text.on_air.clone());
        if message != self.last_message {
            // Another message is a new count.
            if let Some(active) = &mut self.active {
                active.dialogue.close_own();
            }
            self.last_message = message;
        }
        let for_transmit = (
            self.message_to_send().map(str::to_string),
            self.a_priori_context().other_callsign,
        );
        if for_transmit != self.given_to_transmit {
            self.given_to_transmit = for_transmit.clone();
            self.seams
                .transmit
                .message_to_send_changed(for_transmit.0, for_transmit.1);
        }
        let context = self.a_priori_context();
        if context != self.given_to_receive {
            self.given_to_receive = context;
            self.seams.receive.a_priori_context_changed();
        }
    }

    /// A Hound about to call calls from where a Fox listens for it ('CL-024-04').
    fn move_hound_up(&mut self) {
        let Some(active) = &mut self.active else {
            return;
        };
        if self.seams.transmit.tx_offset_hz() >= HOUND_LOWEST_HZ {
            active.hound_offset_asked = false;
        } else if self.activity == Activity::Hound
            && active.step == Step::Replying
            && active.halted_by.is_none()
            && !active.hound_offset_asked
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
        match self.seams.station.operating_mode() {
            OperatingMode::Ft8 => operating_mode_figures::FT8_PERIOD_MS,
            OperatingMode::Ft4 => operating_mode_figures::FT4_PERIOD_MS,
        }
    }

    fn parity_of(&self, period_start_ms: i64) -> PeriodParity {
        if period_start_ms.div_euclid(self.period_ms()) % 2 == 0 {
            PeriodParity::Even
        } else {
            PeriodParity::Odd
        }
    }
}

fn opposite(parity: PeriodParity) -> PeriodParity {
    match parity {
        PeriodParity::Even => PeriodParity::Odd,
        PeriodParity::Odd => PeriodParity::Even,
    }
}

/// Whether a message is another Hound's R and signal report.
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
