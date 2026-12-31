//! The active QSO: what it has from its start to its end.

use std::collections::{BTreeSet, VecDeque};

use wsjt_rust_bandpicture::{DecodedMessage, QSOExchange};
use wsjt_rust_settings::{Activity, OperatingMode};

use crate::counts::Counts;
use crate::dialogue::Dialogue;
use crate::limits::{busy_other_station_limits, hound_limits};
use crate::messages::{self, skips_tx1, Basis, Number, Own, Text, Tx4Form};
use crate::reading::{within_report_range, Class, Party, Reading, Said};

/// The counted messages remembered. A message comes a second time within the runs of the decoder
/// for its period.
const REMEMBERED_MESSAGES: usize = 32;

/// The current reply determines both the outgoing message and receive's decoding hints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Calling,
    Replying,
    SignalReport,
    RogerSignalReport,
    Rogers,
    Signoff,
}

impl Step {
    /// WSJT-X's QSOProgress.
    pub fn progress(self) -> u8 {
        match self {
            Self::Calling => 0,
            Self::Replying => 1,
            Self::SignalReport => 2,
            Self::RogerSignalReport => 3,
            Self::Rogers => 4,
            Self::Signoff => 5,
        }
    }

    /// The message of the state.
    pub fn message(self) -> Number {
        match self {
            Self::Calling => Number::Tx6,
            Self::Replying => Number::Tx1,
            Self::SignalReport => Number::Tx2,
            Self::RogerSignalReport => Number::Tx3,
            Self::Rogers => Number::Tx4,
            Self::Signoff => Number::Tx5,
        }
    }

    /// The state of the first message of a start with a station, by what its received message says
    /// to the shack's callsign; None: it is not to it.
    pub fn of_start(activity: Activity, said: Option<&Said>) -> Self {
        let class = said.map(|said| said.class(activity));
        if activity == Activity::Hound {
            return match class {
                Some(Some(Class::Report)) => Self::RogerSignalReport,
                _ => Self::Replying,
            };
        }
        match class {
            None if skips_tx1(activity) => Self::SignalReport,
            None => Self::Replying,
            Some(Some(Class::Report)) => Self::RogerSignalReport,
            Some(Some(Class::RogerReport)) => Self::Rogers,
            Some(Some(Class::Rogers | Class::Signoff)) => Self::Signoff,
            Some(Some(Class::Grid | Class::Other) | None) => Self::SignalReport,
        }
    }

    /// Where a counted message takes the QSO when no Hound runs; `tx4_sent`: a Tx4 of the QSO has
    /// gone on the air.
    pub fn after(self, class: Class, tx4_sent: bool) -> Next {
        // WSJT-X lets the operator choose each message with Auto Seq off. Here the operator
        // chooses the station. There is no message selector, so each reply follows the decode.
        match (class, self) {
            (_, Self::Calling) | (Class::Other, _) => Next::Stay,
            (Class::Grid, _) => Next::Go(Self::SignalReport),
            (Class::Report, _) => Next::Go(Self::RogerSignalReport),
            (Class::RogerReport, _) => Next::Go(Self::Rogers),
            // In WSJT-X a plain 73 at RogerReport can leave Tx3 repeating until the watchdog
            // stops it. We have his report, so send one 73 to close the exchange.
            (Class::Rogers, _) | (Class::Signoff, Self::RogerSignalReport) => {
                Next::Go(Self::Signoff)
            }
            // WSJT-X can request logging at Rogers before RRR has gone out. Without a Tx4
            // on the air he still needs our acknowledgement, so let Tx5 complete the QSO.
            (Class::Signoff, Self::Rogers) if tx4_sent => Next::Complete,
            (Class::Signoff, Self::Rogers) => Next::Go(Self::Signoff),
            (Class::Signoff, _) => Next::Stay,
        }
    }
}

/// What a counted message does to the life of the QSO.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Stay,
    Go(Step),
    Complete,
}

impl Next {
    /// How far it takes the QSO, from `from`: calling first, the completion last.
    fn reach(self, from: Step) -> u8 {
        match self {
            Self::Stay => from.progress(),
            Self::Go(step) => step.progress(),
            Self::Complete => Step::Signoff.progress() + 1,
        }
    }
}

/// The counted messages of one period of the other station, taken together ('CL-010-02').
#[derive(Debug, Clone, Copy)]
struct CountedPeriod {
    period_start_ms: i64,
    /// The state before its first counted message.
    from: Step,
    /// The furthest its messages give.
    furthest: Option<Next>,
}

/// What the messages of one period of the other station say of his other QSO ('CL-010-28').
#[derive(Debug, Clone, PartialEq, Eq)]
struct BusyPeriod {
    period_start_ms: i64,
    /// One of them is to the shack's callsign.
    to_shack: bool,
    /// What the last of them that begins or ends a busy says: busy with that callsign, or none.
    decides: Option<Option<String>>,
}

/// The busy periods kept until their PeriodDecoded; one whose PeriodDecoded does not come goes.
const BUSY_PERIODS_KEPT: usize = 4;

/// The other station.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherStation {
    pub callsign: String,
    /// His grid locator, 4 or 6 characters.
    pub grid: Option<String>,
    /// The frequency of his newest decoded message.
    pub signal_hz: i64,
}

impl OtherStation {
    /// The station that sends a message.
    pub fn of(callsign: &str, message: &DecodedMessage, reading: &Reading) -> Self {
        Self {
            callsign: callsign.to_string(),
            grid: reading.to.iter().find_map(|(_, said)| valid_grid(said)),
            signal_hz: message.frequency_hz.round() as i64,
        }
    }
}

/// A Maidenhead locator of 4 or 6 characters in a message.
fn valid_grid(said: &Said) -> Option<String> {
    let grid = said.grid()?;
    let is_valid = matches!(grid.len(), 4 | 6)
        && grid.bytes().enumerate().all(|(index, c)| match index {
            0 | 1 => (b'A'..=b'R').contains(&c),
            2 | 3 => c.is_ascii_digit(),
            _ => (b'A'..=b'X').contains(&c),
        });
    is_valid.then(|| grid.to_string())
}

/// The active QSO.
#[derive(Debug, Clone)]
pub struct Active {
    pub step: Step,
    pub own: Own,
    /// None while it calls CQ.
    pub other: Option<OtherStation>,
    /// What is counted for the QSO with a station; None while it calls CQ.
    pub counts: Option<Counts>,
    /// The transmissions of the CQ that have started ('CL-010-41').
    pub cq_calls_made: i64,
    /// What its messages were last made of, also where they could not be made.
    basis: Basis,
    texts: Vec<Text>,
    /// The messages before the last change: transmit may have one under way.
    older_texts: Vec<Text>,
    /// One of the Hound's limits has halted its sending ('CL-111-10').
    pub hound_limit_reached: bool,
    /// The period of its newest transmission to its station, until the list of a later period is
    /// taken or he brings progress in one.
    unjudged_ms: Option<i64>,
    /// After that transmission a message of his can complete the QSO without another of the shack.
    can_be_completed: bool,
    /// QSO::endPending: the message waits until his period says whether the QSO ends
    /// ('CL-010-03').
    pub end_pending: bool,
    /// The contest serial that has gone on the air.
    pub serial_sent: Option<i64>,
    /// The signal report it sends.
    pub report_db: i32,
    counted: VecDeque<(i64, String)>,
    pub dialogue: Dialogue,
    pub busy_with: Option<String>,
    /// His periods whose PeriodDecoded has not come, oldest first.
    busy_periods: Vec<BusyPeriod>,
    /// His period whose messages were counted last.
    counted_period: Option<CountedPeriod>,
    /// The periods in which its Tx4 has gone on the air.
    tx4_periods: BTreeSet<i64>,
    /// The period of a Tx4 RRR on the air whose end is still to come.
    pub rrr_on_air: Option<i64>,
    /// A Tx4 RRR has gone out to its end.
    tx4_completed: bool,
    /// His periods with an R and signal report to the shack.
    roger_report_periods: BTreeSet<i64>,
    pub exchange_sent: Option<QSOExchange>,
    pub exchange_rcvd: Option<QSOExchange>,
    pub started_ms: i64,
    first_sent_ms: Option<i64>,
    first_tx2_ms: Option<i64>,
    first_tx3_ms: Option<i64>,
    /// When the Hound's calling limit began.
    pub calling_from_ms: i64,
    /// When the other station's last signal report was counted.
    pub reported_ms: Option<i64>,
    /// After a Fox's signal report: its repeat has moved the Tx offset off the Fox's frequency.
    pub off_fox: Option<bool>,
    /// The Hound has asked for an offset for its next Tx1.
    pub hound_offset_asked: bool,
    /// The dial frequency receive gave last.
    pub dial_hz: Option<f64>,
}

impl Active {
    /// A QSO at its start.
    pub fn new(step: Step, own: Own, basis: Basis, texts: Vec<Text>, now_ms: i64) -> Self {
        Self {
            step,
            own,
            other: None,
            counts: None,
            cq_calls_made: 0,
            report_db: basis.report_db,
            basis,
            texts,
            older_texts: Vec::new(),
            hound_limit_reached: false,
            unjudged_ms: None,
            can_be_completed: false,
            end_pending: false,
            serial_sent: None,
            counted: VecDeque::new(),
            dialogue: Dialogue::default(),
            busy_with: None,
            busy_periods: Vec::new(),
            counted_period: None,
            tx4_periods: BTreeSet::new(),
            rrr_on_air: None,
            tx4_completed: false,
            roger_report_periods: BTreeSet::new(),
            exchange_sent: None,
            exchange_rcvd: None,
            started_ms: now_ms,
            first_sent_ms: None,
            first_tx2_ms: None,
            first_tx3_ms: None,
            calling_from_ms: now_ms,
            reported_ms: None,
            off_fox: None,
            hound_offset_asked: false,
            dial_hz: None,
        }
    }

    /// Goes on as an earlier QSO with its other station that ended unlogged ('CL-010-34'), before it
    /// has counted a message: what it has sent itself follows that of the earlier one, and the
    /// message that lets it go on is taken after it.
    pub fn go_on_as(&mut self, earlier: Self) {
        if let (Some(other), Some(before)) = (&mut self.other, earlier.other) {
            other.grid = other.grid.take().or(before.grid);
        }
        self.serial_sent = self.serial_sent.or(earlier.serial_sent);
        self.counted = earlier.counted;
        self.dialogue.follow(earlier.dialogue);
        self.tx4_periods.extend(earlier.tx4_periods);
        self.tx4_completed |= earlier.tx4_completed;
        self.roger_report_periods
            .extend(earlier.roger_report_periods);
        self.exchange_sent = self.exchange_sent.take().or(earlier.exchange_sent);
        self.exchange_rcvd = earlier.exchange_rcvd;
        self.started_ms = earlier.started_ms;
        self.first_sent_ms = earlier.first_sent_ms.or(self.first_sent_ms);
        self.first_tx2_ms = earlier.first_tx2_ms.or(self.first_tx2_ms);
        self.first_tx3_ms = earlier.first_tx3_ms.or(self.first_tx3_ms);
    }

    /// A Tx4 has gone on the air.
    pub fn tx4_sent(&self) -> bool {
        !self.tx4_periods.is_empty()
    }

    /// A transmission has gone out to its end. One the QSO did not start, or whose QSO has ended
    /// since, says nothing of it ('CL-010-02').
    pub fn take_completed(&mut self, period_start_ms: i64) {
        if self.rrr_on_air == Some(period_start_ms) {
            self.rrr_on_air = None;
            self.tx4_completed = true;
        }
    }

    /// Whether an end now completes it, whatever ends it ('CL-010-02').
    pub fn completes_at_end(&self) -> bool {
        // WSJT-X leaves an unanswered RRR to the operator's Log QSO command. We have no
        // such prompt. Preserve the exchange on departure only if a whole RRR went out.
        self.step == Step::Rogers && self.tx4_completed
    }

    /// The Tx4 that count as answers to his R and signal report: the first, and each in the period
    /// directly after one with it ('CL-010-42').
    pub fn tx4_answers(&self, period_ms: i64) -> u32 {
        let answers = self.tx4_periods.iter().enumerate();
        let answers = answers.filter(|(place, period)| {
            *place == 0 || self.roger_report_periods.contains(&(**period - period_ms))
        });
        answers.count() as u32
    }

    /// Whether it has counted no message yet.
    pub fn has_counted_none(&self) -> bool {
        self.counted.is_empty()
    }

    /// The message of its state, also while its sending is halted.
    pub fn text(&self) -> Option<&Text> {
        let number = self.step.message();
        self.texts.iter().find(|text| text.number == number)
    }

    /// The message to send, also while `end_pending` withholds it. None: a limit of the Hound has
    /// halted the sending.
    pub fn message_or_withheld(&self) -> Option<&str> {
        if self.hound_limit_reached {
            return None;
        }
        self.text().map(|text| text.to_send.as_str())
    }

    pub fn message_to_send(&self) -> Option<&str> {
        self.message_or_withheld().filter(|_| !self.end_pending)
    }

    /// A transmission to its station has started that did not complete the QSO.
    pub fn await_his_period(&mut self, sent: Number, period_start_ms: i64, activity: Activity) {
        self.unjudged_ms = Some(period_start_ms);
        // The Hound's Tx1 is left out: a Fox gives his report before his RR73.
        let completed_from = match activity {
            Activity::Hound => Step::RogerSignalReport,
            _ => Step::Rogers,
        };
        self.can_be_completed = self.step == completed_from && sent == completed_from.message();
    }

    /// Whether a message of his can complete the QSO after the newest transmission.
    pub fn can_be_completed(&self) -> bool {
        self.can_be_completed
    }

    /// A message of his of this period has changed the step: the new message is to go out, also
    /// where he sent his before the newest transmission.
    pub fn step_changed_at(&mut self, period_start_ms: i64) {
        self.can_be_completed = false;
        self.end_pending = false;
        self.end_wait_at(period_start_ms);
    }

    /// Whether the list of this period is of an earlier one than the transmission still to be judged.
    pub fn is_before_unjudged(&self, list_start_ms: i64) -> bool {
        self.unjudged_ms
            .is_some_and(|sent_ms| list_start_ms < sent_ms)
    }

    /// Something of this period has come that ends the wait for the judgement, if it is a later one
    /// than the transmission.
    pub fn end_wait_at(&mut self, period_start_ms: i64) {
        if self
            .unjudged_ms
            .is_some_and(|sent_ms| period_start_ms > sent_ms)
        {
            self.end_wait();
        }
    }

    /// Ends the wait for the judgement, also where there is none.
    pub fn end_wait(&mut self) {
        self.unjudged_ms = None;
        self.can_be_completed = false;
        self.end_pending = false;
    }

    /// The basis of its messages now.
    pub fn basis_now(
        &self,
        activity: Activity,
        operating_mode: OperatingMode,
        qso_exchange: Option<String>,
        next_contest_serial: i64,
    ) -> Basis {
        Basis {
            activity,
            qso_exchange,
            contest_serial: self.serial_sent.unwrap_or(next_contest_serial),
            report_db: self.report_db,
            tx4_form: match operating_mode {
                OperatingMode::Ft4 => Tx4Form::Rr73,
                OperatingMode::Ft8 => self.basis.tx4_form,
            },
            with_thanks: self.basis.with_thanks,
        }
    }

    /// Makes the messages anew where their basis has changed; those that cannot be made leave it
    /// the messages it has.
    pub fn make_messages(&mut self, basis: Basis) {
        if basis == self.basis {
            return;
        }
        let texts = match &self.other {
            None => messages::cq(&self.own, &basis).map(|cq| vec![cq]),
            Some(other) => messages::with_station(&self.own, &other.callsign, &basis),
        };
        self.basis = basis;
        if let Some(texts) = texts.filter(|texts| *texts != self.texts) {
            self.older_texts = std::mem::replace(&mut self.texts, texts);
        }
    }

    /// Takes a message of the other station to the shack's callsign into what the QSO has counted;
    /// one an earlier QSO that goes on has counted enters nothing again.
    pub fn take(&mut self, message: &DecodedMessage, said: &Said, activity: Activity, now_ms: i64) {
        if !self.has_counted(message) {
            if self.counted.len() == REMEMBERED_MESSAGES {
                self.counted.pop_front();
            }
            self.counted
                .push_back((message.period_start_ms, message.content.clone()));
            self.dialogue
                .enter_received(&message.content, message.snr_db, message.period_start_ms);
        }
        let class = said.class(activity);
        if class.is_some() {
            if let Some(exchange) = said.exchange(activity) {
                self.exchange_rcvd = Some(exchange);
            }
        }
        if class == Some(Class::RogerReport) {
            self.roger_report_periods.insert(message.period_start_ms);
        }
        if class == Some(Class::Report) {
            self.reported_ms = Some(now_ms);
        }
        if let (Some(other), Some(grid)) = (&mut self.other, valid_grid(said)) {
            other.grid = Some(grid);
        }
    }

    /// Whether it has counted a message: the same text in the same period is the same message.
    pub fn has_counted(&self, message: &DecodedMessage) -> bool {
        self.counted
            .iter()
            .any(|(period, text)| *period == message.period_start_ms && *text == message.content)
    }

    /// What the Hound does at a Fox's signal report: its answer, and the Tx offset it asks for.
    pub fn take_fox_report(&mut self, message: &DecodedMessage) -> i64 {
        // Treat a direct start like a decoded Fox report so repeated replies alternate
        // frequencies as in WSJT-X HoundTransmissionPolicy.cpp.
        const FOX_IS_LOW_HZ: i64 = 600;
        const SHIFT_HZ: i64 = 300;
        self.report_db = within_report_range(message.snr_db);
        self.step = Step::RogerSignalReport;
        self.hound_limit_reached = false;
        let fox_hz = message.frequency_hz.round() as i64;
        let off_fox = self.off_fox == Some(false);
        self.off_fox = Some(off_fox);
        match off_fox {
            false => fox_hz,
            true if fox_hz <= FOX_IS_LOW_HZ => fox_hz + SHIFT_HZ,
            true => fox_hz - SHIFT_HZ,
        }
    }

    /// Takes the frequency of a message of the other station, and what it says of his other QSO
    /// into its period ('CL-010-28'), which its PeriodDecoded settles.
    pub fn follow_busy(&mut self, message: &DecodedMessage, reading: &Reading) {
        let said_to_shack = reading.said_to(&self.own.callsign).is_some();
        let Some(other) = &mut self.other else {
            return;
        };
        other.signal_hz = message.frequency_hz.round() as i64;
        let period = self.busy_period(message.period_start_ms);
        if said_to_shack {
            period.to_shack = true;
            return;
        }
        if reading.multi_message {
            return;
        }
        for (to, said) in &reading.to {
            if *to == Party::Everybody || matches!(said, Said::Rogers { .. } | Said::SeventyThree) {
                period.decides = Some(None);
            } else if said.carries_exchange() {
                period.decides = Some(to.shown());
            }
        }
    }

    /// A free text in a period of the other station's parity ends his other QSO when it is his.
    pub fn follow_free_text(&mut self, message: &DecodedMessage) {
        let is_his = self.other.as_ref().is_some_and(|other| {
            (message.frequency_hz - other.signal_hz as f64).abs()
                <= busy_other_station_limits::FREE_TEXT_HZ as f64
        });
        if is_his {
            self.busy_period(message.period_start_ms).decides = Some(None);
        }
    }

    /// What is known of his period that starts at `period_start_ms`.
    fn busy_period(&mut self, period_start_ms: i64) -> &mut BusyPeriod {
        let place = match self
            .busy_periods
            .iter()
            .position(|period| period.period_start_ms == period_start_ms)
        {
            Some(place) => place,
            None => {
                if self.busy_periods.len() == BUSY_PERIODS_KEPT {
                    self.busy_periods.remove(0);
                }
                self.busy_periods.push(BusyPeriod {
                    period_start_ms,
                    to_shack: false,
                    decides: None,
                });
                self.busy_periods.len() - 1
            }
        };
        &mut self.busy_periods[place]
    }

    /// The PeriodDecoded of a period: what his messages of it say of his other QSO becomes
    /// busyWith ('CL-010-28').
    pub fn settle_busy(&mut self, period_start_ms: i64) {
        let Some(place) = self
            .busy_periods
            .iter()
            .position(|period| period.period_start_ms == period_start_ms)
        else {
            return;
        };
        let period = self.busy_periods.remove(place);
        if period.to_shack {
            self.busy_with = None;
        } else if let Some(decides) = period.decides {
            self.busy_with = decides;
        }
    }

    /// The state a counted message of a period of his takes the QSO to, with the other messages of
    /// that period counted before it: the furthest any of them gives from the state before the
    /// first ('CL-010-02'). `next` is where it takes the QSO from that state, by `Step::after`.
    pub fn furthest_of_period(
        &mut self,
        period_start_ms: i64,
        next: impl Fn(Step) -> Next,
    ) -> Next {
        let counted = match self.counted_period {
            Some(counted) if counted.period_start_ms == period_start_ms => counted,
            _ => CountedPeriod {
                period_start_ms,
                from: self.step,
                furthest: None,
            },
        };
        let from = counted.from;
        let this = match next(from) {
            Next::Stay => Next::Go(from),
            next => next,
        };
        let furthest = match counted.furthest {
            Some(before) if before.reach(from) >= this.reach(from) => before,
            _ => this,
        };
        self.counted_period = Some(CountedPeriod {
            furthest: Some(furthest),
            ..counted
        });
        furthest
    }

    /// The state before the first counted message of a period of his, from which every message of
    /// that period is judged.
    pub fn step_before_period(&self, period_start_ms: i64) -> Step {
        match self.counted_period {
            Some(counted) if counted.period_start_ms == period_start_ms => counted.from,
            _ => self.step,
        }
    }

    /// The received message of a start counts as the first of its period: it gave the state the
    /// QSO starts in.
    pub fn started_by(&mut self, period_start_ms: i64) {
        self.counted_period = Some(CountedPeriod {
            period_start_ms,
            from: self.step,
            furthest: Some(Next::Go(self.step)),
        });
    }

    /// The message of the QSO that a transmission sends.
    pub fn sent_text(&self, content: &str) -> Option<&Text> {
        self.text()
            .into_iter()
            .chain(&self.texts)
            .chain(&self.older_texts)
            .find(|text| text.is_sent_as(content))
    }

    /// Takes a transmission on the air. True: it completes the QSO.
    pub fn take_transmission(&mut self, text: &Text, content: &str, period_start_ms: i64) -> bool {
        self.dialogue.enter_transmitted(content, period_start_ms);
        self.hound_offset_asked = false;
        self.first_sent_ms.get_or_insert(period_start_ms);
        match text.number {
            Number::Tx2 => {
                self.first_tx2_ms.get_or_insert(period_start_ms);
            }
            Number::Tx3 => {
                self.first_tx3_ms.get_or_insert(period_start_ms);
            }
            Number::Tx4 => {
                self.tx4_periods.insert(period_start_ms);
                self.rrr_on_air = text.to_send.ends_with(" RRR").then_some(period_start_ms);
            }
            _ => {}
        }
        if let Some(exchange) = &text.exchange {
            self.exchange_sent = Some(exchange.clone());
        }
        match self.step {
            Step::Signoff => text.number == Number::Tx5,
            Step::Rogers => text.number == Number::Tx4 && text.to_send.ends_with(" RR73"),
            _ => false,
        }
    }

    /// Whether a limit of the Hound has ended ('CL-111-10').
    pub fn is_past_hound_limit(&self, now_ms: i64, period_ms: i64) -> bool {
        match (self.step, self.reported_ms) {
            (Step::Replying, _) => now_ms - self.calling_from_ms >= hound_limits::CALLING_MS,
            (Step::RogerSignalReport, Some(reported_ms)) => {
                now_ms - reported_ms >= hound_limits::REPLY_PERIODS * period_ms
            }
            _ => false,
        }
    }

    /// The start the record gives.
    pub fn record_start_ms(&self, period_ms: i64) -> i64 {
        // Taken at whichever of Tx2 and Tx3 went out first, not at a Tx2 after a step back.
        let by_tx3 = self.first_tx3_ms.map(|tx3_ms| tx3_ms - period_ms);
        let first = match (self.first_tx2_ms, self.first_tx3_ms) {
            (Some(tx2_ms), Some(tx3_ms)) if tx3_ms < tx2_ms => by_tx3,
            (Some(tx2_ms), _) => Some(tx2_ms),
            (None, _) => by_tx3,
        };
        first.or(self.first_sent_ms).unwrap_or(self.started_ms)
    }
}
