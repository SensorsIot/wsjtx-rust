//! WsjtRustTransmit::Transmit: the part, its CodeSeams filled, its values and the items it takes.

use wsjt_rust_qso::{
    Message, PeriodParity, SetTxOffset, TransmissionCompleted, TransmissionStarted,
};
use wsjt_rust_receive::{pack_text, HashedCallsignTable, PackedMessage, PackedText, PassedTimeMs};
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_shacktime::ShackTimeCondition;

use crate::limits::{release_limits, tune_tone, tx_offset_range};
use crate::period::{period_gone_pct, timing, Period, SAMPLES_PER_MS};
use crate::port::{
    AudioEnded, AudioStarted, FindLevel, HaltAudio, ReleaseTransmitter, RequestTransmitter,
    SetTune, Tone, TransmissionRefusal, TransmitEndCause, TransmitEnded, TransmitStarted,
    TransmitterNeed, TransmitterRefusal, TransmitterRefused, TransmitterUse, Waveform,
};
use crate::seams::{
    JournalSeam, PassedTimeSeam, QsoSeam, ReceiveSeam, RxFrequencySeam, ShackTimeSeam,
    TransmitterTwinSeam,
};

/// The rate of the samples the transmitter twin plays.
const SAMPLES_PER_SECOND: u32 = 48_000;

/// The ports of WsjtRustTransmit::Transmit, filled by the entry point.
pub struct TransmitSeams {
    /// Transmit::txBeginPort.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// The passed time; in the product OperatingSystemPassedTime.
    pub passed_time: Box<dyn PassedTimeSeam>,
    /// Transmit::messageToSendPort.
    pub qso: Box<dyn QsoSeam>,
    /// Transmit::hashedCallsignsPort.
    pub receive: Box<dyn ReceiveSeam>,
    /// Transmit::transmitterSlicePort and transmissionAudioPort.
    pub transmitter_twin: Box<dyn TransmitterTwinSeam>,
    /// Transmit::sentMessagePort.
    pub rx_frequency: Box<dyn RxFrequencySeam>,
    /// Transmit::journalPort.
    pub journal: Box<dyn JournalSeam>,
}

/// WsjtRustTransmit::Transmit of one station.
pub struct Transmit {
    seams: TransmitSeams,
    operating_mode: OperatingMode,
    transmit_allowed: bool,
    auto_on: bool,
    qso_active: bool,
    message_to_send: Option<String>,
    transmitter_need: Option<TransmitterNeed>,
    own_parity: PeriodParity,
    hashed_callsign_table: HashedCallsignTable,
    slice_live: bool,
    tx_offset_hz: f64,
    approved: bool,
    shift_hz: i64,
    refusal: Option<TransmissionRefusal>,
    transmitter_refusal: Option<TransmitterRefusal>,
    course: Course,
    /// The period in which the last transmission started or was refused: the next own period is
    /// another one.
    spent: Option<Period>,
}

/// A pending message needs no course until its period and permission coincide.
enum Course {
    Nothing,
    /// Waiting for approval or for the approved waveform to start.
    Asking(Asked),
    Sending {
        sent_message: Message,
        /// The release deadline, in passed time.
        deadline_ms: i64,
    },
    Tuning(Tune),
}

/// A transmission the transmitter is asked for. What is planned of it counts the passed time.
struct Asked {
    operating_mode: OperatingMode,
    period: Period,
    /// The passed time at the period start.
    period_start_ms: i64,
    /// The Tx offset the request names.
    tx_offset_hz: f64,
    text: Box<PackedFor>,
    /// The waveform made ahead: making one takes time, which a late start would leave out.
    ready: Box<ReadyWaveform>,
    /// Its audio, once the transmitter twin has the waveform.
    given: Option<Given>,
}

/// A message to send and what it is packed into.
#[derive(Clone)]
struct PackedFor {
    message_to_send: String,
    packed: PackedMessage,
}

/// A waveform and what it is made of.
struct ReadyWaveform {
    packed: PackedMessage,
    played_frequency_hz: f64,
    samples: Vec<f32>,
}

/// The audio the transmitter twin has and has not started yet.
struct Given {
    message: Message,
    /// By when the transmission is ended where its audio does not start, in passed time.
    deadline_ms: i64,
}

/// A tune under way.
struct Tune {
    tx_offset_hz: f64,
    transmitter_use: TransmitterUse,
    stage: TuneStage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TuneStage {
    /// It waits for transmitAllowed.
    NotAsked,
    /// It waits for the approval.
    Asked,
    /// The transmitter twin has the tone.
    ToneGiven,
    /// The tone plays since this passed time.
    Playing { since_ms: i64 },
}

/// The operating mode as receive's crate names it.
fn receive_mode(operating_mode: OperatingMode) -> wsjt_rust_receive::OperatingMode {
    match operating_mode {
        OperatingMode::Ft8 => wsjt_rust_receive::OperatingMode::Ft8,
        OperatingMode::Ft4 => wsjt_rust_receive::OperatingMode::Ft4,
    }
}

/// Whether a frequency lies within txOffsetRange.
fn within_tx_offset_range(frequency_hz: f64) -> bool {
    (tx_offset_range::MINIMUM_HZ as f64..=tx_offset_range::MAXIMUM_HZ as f64)
        .contains(&frequency_hz)
}

impl ReadyWaveform {
    fn make(
        operating_mode: OperatingMode,
        packed: &PackedMessage,
        played_frequency_hz: f64,
    ) -> Self {
        let operating_mode = receive_mode(operating_mode);
        let tones = wsjt_rust_receive::tones(operating_mode, &packed.bits);
        Self {
            packed: packed.clone(),
            played_frequency_hz,
            samples: wsjt_rust_receive::waveform(
                operating_mode,
                &tones,
                played_frequency_hz,
                SAMPLES_PER_SECOND,
            ),
        }
    }
}

impl Transmit {
    /// The longest time between two calls of `run`, in ms.
    pub const RUN_INTERVAL_MS: u64 = 10;

    /// WsjtRustTransmit::Transmit at the shack's start. `tx_offset_hz` is the one the station's
    /// StationRecord keeps, none at the first start; it is clamped to txOffsetRange. Until it is
    /// told another value, transmitAllowed, autoOn, qsoActive, sliceLive and approved are false,
    /// ownParity is odd, messageToSend is absent and the table of hashed callsigns is empty.
    pub fn new(
        seams: TransmitSeams,
        operating_mode: OperatingMode,
        tx_offset_hz: Option<i64>,
    ) -> Self {
        /// WSJT-X widgets/mainwindow_settings.cpp defaults TxFreq to 1500 Hz.
        const FIRST_TX_OFFSET_HZ: i64 = 1500;
        Self {
            seams,
            operating_mode,
            transmit_allowed: false,
            auto_on: false,
            qso_active: false,
            message_to_send: None,
            transmitter_need: None,
            own_parity: PeriodParity::Odd,
            hashed_callsign_table: HashedCallsignTable {
                hashed_callsigns: Vec::new(),
            },
            slice_live: false,
            // StationRecord takes any offset; outside the range others may not read what is sent.
            tx_offset_hz: tx_offset_hz
                .unwrap_or(FIRST_TX_OFFSET_HZ)
                .clamp(tx_offset_range::MINIMUM_HZ, tx_offset_range::MAXIMUM_HZ)
                as f64,
            approved: false,
            shift_hz: 0,
            refusal: None,
            transmitter_refusal: None,
            course: Course::Nothing,
            spent: None,
        }
    }

    /// Takes transmit on to the present: the period start, the audio start, the release deadline
    /// and the limit of a tone. Only `run` ends a transmission at its release deadline, so the caller
    /// gives an `audio_ended` that waits before it calls `run`: a transmission whose audio ended in
    /// time then completes, however late that is taken ('CL-009-03').
    pub fn run(&mut self) {
        self.end_at_limit();
        self.start_audio_if_due();
        self.take_due_transmission();
    }

    /// A change of Transmit::operatingMode.
    pub fn operating_mode_changed(&mut self, operating_mode: OperatingMode) {
        self.operating_mode = operating_mode;
        self.drop_plan_of_other_periods();
    }

    /// Transmit::transmitAllowed as the station gives it. Each false is a halt ('CL-009-16'), also
    /// when it was false already: the caller gives one at every halt and leaves none out.
    pub fn transmit_allowed_changed(&mut self, transmit_allowed: bool) {
        self.transmit_allowed = transmit_allowed;
        if transmit_allowed {
            self.ask_for_tune();
        } else {
            // Even an idle station may still be waiting for the radio to confirm release.
            let halted = self.transmitter_use();
            self.course = Course::Nothing;
            self.seams.transmitter_twin.halt_audio(HaltAudio);
            self.release(true);
            if let Some(transmitter_use) = halted {
                self.ended(transmitter_use, TransmitEndCause::Halted);
            }
        }
    }

    /// A change of Transmit::autoOn.
    pub fn auto_on_changed(&mut self, auto_on: bool) {
        self.auto_on = auto_on;
    }

    /// A change of Transmit::qsoActive.
    pub fn qso_active_changed(&mut self, qso_active: bool) {
        self.qso_active = qso_active;
    }

    /// A change of MessageToSendPort::messageToSend, giveUpPending or otherCallsign, with all three
    /// values.
    pub fn message_to_send_changed(
        &mut self,
        message_to_send: Option<String>,
        give_up_pending: bool,
        other_callsign: Option<String>,
    ) {
        let transmitter_need = match (&message_to_send, &other_callsign) {
            // It still listens for his answer, over which no other station may transmit.
            _ if give_up_pending => Some(TransmitterNeed::ForQso),
            (None, _) => None,
            (Some(_), None) => Some(TransmitterNeed::ForCq),
            (Some(_), Some(_)) => Some(TransmitterNeed::ForQso),
        };
        self.message_to_send = message_to_send;
        if self.transmitter_need != transmitter_need {
            self.transmitter_need = transmitter_need;
            self.seams
                .transmitter_twin
                .transmitter_need_changed(transmitter_need);
        }
        // Once the waveform is given, the message taken away leaves the transmission ('CL-009-03').
        let waveform_given = matches!(&self.course, Course::Asking(asked) if asked.given.is_some());
        if self.message_to_send.is_none() && !waveform_given {
            self.give_back_what_is_asked(TransmitEndCause::MessageGone);
        }
    }

    /// A change of MessageToSendPort::ownParity.
    pub fn own_parity_changed(&mut self, own_parity: PeriodParity) {
        self.own_parity = own_parity;
        self.drop_plan_of_other_periods();
    }

    /// A change of HashedCallsignsPort::hashedCallsignTable.
    pub fn hashed_callsign_table_changed(&mut self, hashed_callsign_table: HashedCallsignTable) {
        self.hashed_callsign_table = hashed_callsign_table;
    }

    /// A change of HashedCallsignsPort::sliceLive.
    pub fn slice_live_changed(&mut self, slice_live: bool) {
        self.slice_live = slice_live;
    }

    /// messageToSendPort, MessageToSendPort::setTxOffset. Taken also during a tune, whose tone
    /// keeps its own frequency; the new txOffset counts from the next transmission.
    pub fn set_tx_offset_by_qso(&mut self, set_tx_offset: SetTxOffset) {
        self.set_tx_offset(set_tx_offset);
    }

    /// waterfallTxOffsetPort, TxOffsetPort::setTxOffset.
    pub fn set_tx_offset_by_waterfall(&mut self, set_tx_offset: SetTxOffset) {
        if !self.auto_on {
            self.set_tx_offset(set_tx_offset);
        }
    }

    /// autoTxOffsetPort, TxOffsetPort::setTxOffset.
    pub fn set_tx_offset_by_auto(&mut self, set_tx_offset: SetTxOffset) {
        self.set_tx_offset(set_tx_offset);
    }

    /// A change of TransmitterSlicePort::approved or shiftHz, with both values. An approval taken
    /// back comes as `transmitter_refused` alone.
    pub fn approval_changed(&mut self, approved: bool, shift_hz: i64) {
        let was_approved = self.approved;
        self.approved = approved;
        self.shift_hz = shift_hz;
        if !approved {
            return;
        }
        self.transmitter_refusal = None;
        if let Some(transmitter_use) = self.transmitter_use().filter(|_| !was_approved) {
            let started = TransmitStarted { transmitter_use };
            self.seams.journal.transmit_started(started);
        }
        match self.course {
            Course::Asking(_) => self.start_audio_if_due(),
            Course::Tuning(ref mut tune) => {
                if tune.stage == TuneStage::Asked {
                    tune.stage = TuneStage::ToneGiven;
                    let played_frequency_hz = tune.tx_offset_hz - shift_hz as f64;
                    self.seams.transmitter_twin.tone(Tone {
                        played_frequency_hz,
                    });
                }
            }
            Course::Sending { .. } => {}
            // The answer to a request given back meanwhile: nothing of this station may hold the
            // transmitter.
            Course::Nothing => self.release(false),
        }
    }

    /// TransmitterSlicePort::transmitterRefused; approved is false from then on.
    pub fn transmitter_refused(&mut self, transmitter_refused: TransmitterRefused) {
        self.approved = false;
        self.transmitter_refusal = Some(transmitter_refused.reason);
        let refused = |transmitter_use| TransmitEnded {
            transmitter_use,
            end_cause: TransmitEndCause::Refused,
            refusal: None,
            transmitter_refusal: Some(transmitter_refused.reason),
        };
        match &self.course {
            Course::Nothing => {}
            Course::Asking(asked) => {
                self.spent = Some(asked.period);
                self.refusal = Some(TransmissionRefusal::NotApproved);
                self.course = Course::Nothing;
                self.seams.transmitter_twin.halt_audio(HaltAudio);
                let refused = refused(TransmitterUse::ForMessage);
                self.seams.journal.transmit_ended(refused);
            }
            Course::Sending { .. } => {
                self.course = Course::Nothing;
                self.seams.transmitter_twin.halt_audio(HaltAudio);
                let refused = refused(TransmitterUse::ForMessage);
                self.seams.journal.transmit_ended(refused);
            }
            Course::Tuning(tune) => match tune.stage {
                // It answers a request of before this tune.
                TuneStage::NotAsked => {}
                TuneStage::Asked | TuneStage::ToneGiven => {
                    let refused = refused(tune.transmitter_use);
                    self.refusal = Some(TransmissionRefusal::NotApproved);
                    self.end_tune(refused);
                }
                TuneStage::Playing { .. } => {
                    let refused = refused(tune.transmitter_use);
                    self.end_tune(refused);
                }
            },
        }
    }

    pub fn audio_started(&mut self, audio_started: AudioStarted) {
        let AudioStarted = audio_started;
        let now_ms = self.passed_ms();
        match &mut self.course {
            Course::Asking(Asked {
                period,
                given: Some(given),
                ..
            }) => {
                // The deadline fixed when the waveform was given: waiting for the key moves it not.
                let deadline_ms = given.deadline_ms;
                let sent_message = given.message.clone();
                self.spent = Some(*period);
                self.refusal = None;
                self.course = Course::Sending {
                    sent_message: sent_message.clone(),
                    deadline_ms,
                };
                self.seams.qso.transmission_started(TransmissionStarted {
                    sent_message: sent_message.clone(),
                });
                self.seams.rx_frequency.sent_message(sent_message.clone());
                self.seams.journal.sent_message(sent_message);
            }
            Course::Tuning(tune) if tune.stage == TuneStage::ToneGiven => {
                tune.stage = TuneStage::Playing { since_ms: now_ms };
                self.refusal = None;
            }
            // The audio was halted meanwhile.
            _ => {}
        }
    }

    pub fn audio_ended(&mut self, audio_ended: AudioEnded) {
        let AudioEnded = audio_ended;
        if let Course::Sending { sent_message, .. } = &self.course {
            let sent_message = sent_message.clone();
            self.course = Course::Nothing;
            self.release(false);
            let completed = TransmissionCompleted { sent_message };
            self.seams.qso.transmission_completed(completed);
            self.ended(TransmitterUse::ForMessage, TransmitEndCause::RanToEnd);
        }
    }

    pub fn set_tune(&mut self, set_tune: SetTune) {
        if set_tune.enabled {
            let tx_offset_hz = set_tune.tx_offset_hz.unwrap_or(tune_tone::TONE_HZ as f64);
            self.take_tune(tx_offset_hz, TransmitterUse::ForTune);
        } else if let Course::Tuning(tune) = &self.course {
            self.end_tune(ended_by(
                tune.transmitter_use,
                TransmitEndCause::SwitchedOff,
            ));
        }
    }

    pub fn find_level(&mut self, find_level: FindLevel) {
        let FindLevel = find_level;
        self.take_tune(tune_tone::TONE_HZ as f64, TransmitterUse::ForLevelFinding);
    }

    /// Transmit::txOffset.
    pub fn tx_offset_hz(&self) -> f64 {
        self.tx_offset_hz
    }

    pub fn on_air(&self) -> bool {
        self.approved
    }

    pub fn refusal(&self) -> Option<TransmissionRefusal> {
        self.refusal
    }

    pub fn transmitter_refusal(&self) -> Option<TransmitterRefusal> {
        self.transmitter_refusal
    }

    pub fn tune_on(&self) -> bool {
        matches!(self.course, Course::Tuning(_))
    }

    pub fn tune_remaining_seconds(&self) -> i64 {
        match &self.course {
            Course::Tuning(Tune {
                stage: TuneStage::Playing { since_ms },
                ..
            }) => {
                let left_ms = tune_tone::LIMIT_SECONDS * 1000 - (self.passed_ms() - since_ms);
                ((left_ms + 999) / 1000).max(0)
            }
            _ => 0,
        }
    }

    pub fn period_gone_pct(&self) -> i64 {
        let current_time = self.seams.shack_time.read().current_time;
        period_gone_pct(self.operating_mode, current_time.0)
    }

    fn passed_ms(&self) -> i64 {
        let PassedTimeMs(passed_ms) = self.seams.passed_time.read();
        passed_ms
    }

    /// Gives the transmitter back.
    fn release(&mut self, at_halt: bool) {
        self.approved = false;
        self.seams
            .transmitter_twin
            .release_transmitter(ReleaseTransmitter { at_halt });
    }

    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        if within_tx_offset_range(set_tx_offset.frequency_hz) {
            self.tx_offset_hz = set_tx_offset.frequency_hz;
        }
    }

    /// Ends what has reached its time: a transmission at its release deadline, a tone at its limit.
    fn end_at_limit(&mut self) {
        let now_ms = self.passed_ms();
        match &self.course {
            Course::Sending { deadline_ms, .. }
            | Course::Asking(Asked {
                given: Some(Given { deadline_ms, .. }),
                ..
            }) if now_ms >= *deadline_ms => {
                self.course = Course::Nothing;
                self.seams.transmitter_twin.halt_audio(HaltAudio);
                self.release(false);
                self.ended(TransmitterUse::ForMessage, TransmitEndCause::TimeLimit);
            }
            Course::Tuning(Tune {
                transmitter_use,
                stage: TuneStage::Playing { since_ms },
                ..
            }) if now_ms - since_ms >= tune_tone::LIMIT_SECONDS * 1000 => {
                self.end_tune(ended_by(*transmitter_use, TransmitEndCause::TimeLimit));
            }
            _ => {}
        }
    }

    /// Asks for the transmitter for a transmission that is due, or refuses it.
    fn take_due_transmission(&mut self) {
        if matches!(self.course, Course::Asking(_) | Course::Sending { .. })
            || !self.transmit_allowed
        {
            return;
        }
        let Some(message_to_send) = self.message_to_send.clone() else {
            return;
        };
        let values = self.seams.shack_time.read();
        let period = Period::at(self.operating_mode, values.current_time.0);
        let gone_ms = values.current_time.0 - period.start_ms;
        if period.parity() != self.own_parity
            || self.spent.is_some_and(|spent| spent.overlaps(&period))
            || !timing(self.operating_mode).may_start(gone_ms)
        {
            return;
        }
        if self.tune_on() {
            return self.refuse(period, TransmissionRefusal::Busy);
        }
        if values.time_condition == ShackTimeCondition::Unsynchronized {
            return self.refuse(period, TransmissionRefusal::ShackTimeNotSynchronized);
        }
        let Some(text) = self.pack(message_to_send) else {
            return self.refuse(period, TransmissionRefusal::PackRefused);
        };
        let period_start_ms = self.passed_ms() - gone_ms;
        self.seams
            .transmitter_twin
            .request_transmitter(RequestTransmitter {
                tx_offset_hz: self.tx_offset_hz,
                transmitter_use: TransmitterUse::ForMessage,
            });
        let ready = ReadyWaveform::make(self.operating_mode, &text.packed, self.tx_offset_hz);
        self.course = Course::Asking(Asked {
            operating_mode: self.operating_mode,
            period,
            period_start_ms,
            tx_offset_hz: self.tx_offset_hz,
            text: Box::new(text),
            ready: Box::new(ready),
            given: None,
        });
    }

    /// Packs a message to send and lets receive's table learn from it.
    fn pack(&mut self, message_to_send: String) -> Option<PackedFor> {
        let packed = pack_text(&message_to_send, &self.hashed_callsign_table)?;
        self.seams.receive.packed_text(PackedText {
            text: message_to_send.clone(),
        });
        Some(PackedFor {
            message_to_send,
            packed,
        })
    }

    /// Refuses the transmission due in `period` and gives back a transmitter held for it.
    fn refuse(&mut self, period: Period, refusal: TransmissionRefusal) {
        self.refusal = Some(refusal);
        self.spent = Some(period);
        self.take_back_what_is_asked();
        self.refused(TransmitterUse::ForMessage, refusal);
    }

    /// Ends a transmission whose audio has not started, without a refusal.
    fn give_back_what_is_asked(&mut self, end_cause: TransmitEndCause) {
        if self.take_back_what_is_asked() {
            self.ended(TransmitterUse::ForMessage, end_cause);
        }
    }

    /// Gives back the transmitter a transmission has asked for; whether there was one.
    fn take_back_what_is_asked(&mut self) -> bool {
        let Course::Asking(asked) = &self.course else {
            return false;
        };
        let audio_given = asked.given.is_some();
        self.course = Course::Nothing;
        if audio_given {
            self.seams.transmitter_twin.halt_audio(HaltAudio);
        }
        self.release(false);
        true
    }

    /// Gives back what is asked for a period that is none of the own periods.
    fn drop_plan_of_other_periods(&mut self) {
        if let Course::Asking(asked) = &self.course {
            if asked.given.is_none()
                && (asked.operating_mode != self.operating_mode
                    || asked.period.parity() != self.own_parity)
            {
                self.give_back_what_is_asked(TransmitEndCause::MessageGone);
            }
        }
    }

    /// Gives the audio of the transmission asked for once it is approved and due, or refuses it.
    fn start_audio_if_due(&mut self) {
        let Course::Asking(asked) = &self.course else {
            return;
        };
        if !self.approved || asked.given.is_some() {
            return;
        }
        let (operating_mode, period, period_start_ms) =
            (asked.operating_mode, asked.period, asked.period_start_ms);
        let timing = timing(operating_mode);
        let gone_ms = self.passed_ms() - period_start_ms;
        if !timing.may_start(gone_ms) {
            return self.give_back_too_late(period);
        }
        if gone_ms < timing.audio_delay_ms {
            return;
        }
        if self.seams.shack_time.read().time_condition == ShackTimeCondition::Unsynchronized {
            return self.refuse(period, TransmissionRefusal::ShackTimeNotSynchronized);
        }
        // A nonzero shift was chosen for the requested offset. A later move could
        // put that shifted signal outside the radio's passband.
        let tx_offset_hz = if self.shift_hz == 0 {
            self.tx_offset_hz
        } else {
            asked.tx_offset_hz
        };
        let packed_before = PackedFor::clone(&asked.text);
        let text = match &self.message_to_send {
            Some(message) if *message != packed_before.message_to_send => {
                self.pack(message.clone())
            }
            _ => Some(packed_before),
        };
        let Some(text) = text else {
            return self.refuse(period, TransmissionRefusal::PackRefused);
        };
        let played_frequency_hz = tx_offset_hz - self.shift_hz as f64;
        if !within_tx_offset_range(played_frequency_hz) {
            return self.refuse(period, TransmissionRefusal::FrequencyOutOfRange);
        }
        let Course::Asking(asked) = &mut self.course else {
            return;
        };
        if asked.ready.packed != text.packed
            || asked.ready.played_frequency_hz != played_frequency_hz
        {
            *asked.ready = ReadyWaveform::make(operating_mode, &text.packed, played_frequency_hz);
        }
        let samples = std::mem::take(&mut asked.ready.samples);
        // The waveform may have taken time to make, which the sample to start from leaves out.
        let PassedTimeMs(now_ms) = self.seams.passed_time.read();
        let gone_ms = now_ms - period_start_ms;
        if !timing.may_start(gone_ms) {
            return self.give_back_too_late(period);
        }
        let late_ms = gone_ms - timing.audio_delay_ms;
        let audio_ms = timing.frame_ms - late_ms;
        asked.given = Some(Given {
            message: Message {
                content: text.packed.text,
                frequency_hz: tx_offset_hz,
                period_start_ms: period.start_ms,
                snr_db: None,
            },
            deadline_ms: now_ms + audio_ms + release_limits::RELEASE_MARGIN_MS,
        });
        // WSJT-X startTxAudioAfterPttDelay waits TxDelay after confirmed PTT (20 ms
        // in FT4). Here the twin plays from key confirmation without an extra delay,
        // skipping samples lost to that wait so the frame stays in its period.
        self.seams.transmitter_twin.waveform(Waveform {
            samples,
            skip_samples: (late_ms * SAMPLES_PER_MS) as usize,
        });
    }

    /// Gives back a transmitter approved too late for a start in its period.
    fn give_back_too_late(&mut self, period: Period) {
        self.spent = Some(period);
        self.give_back_what_is_asked(TransmitEndCause::TooLate);
    }

    /// Takes a tune, or refuses it.
    fn take_tune(&mut self, tx_offset_hz: f64, transmitter_use: TransmitterUse) {
        if !self.slice_live {
            self.ended(transmitter_use, TransmitEndCause::SliceNotLive);
            return;
        }
        let awaiting_period = self.message_to_send.is_some() && self.transmit_allowed;
        let refusal = if self.auto_on {
            Some(TransmissionRefusal::AutoOn)
        } else if self.qso_active {
            Some(TransmissionRefusal::QsoActive)
        } else if awaiting_period || !matches!(self.course, Course::Nothing) {
            Some(TransmissionRefusal::Busy)
        } else if !within_tx_offset_range(tx_offset_hz) {
            Some(TransmissionRefusal::FrequencyOutOfRange)
        } else {
            None
        };
        if let Some(refusal) = refusal {
            self.refusal = Some(refusal);
            self.refused(transmitter_use, refusal);
            return;
        }
        self.course = Course::Tuning(Tune {
            tx_offset_hz,
            transmitter_use,
            stage: TuneStage::NotAsked,
        });
        if self.transmit_allowed {
            self.ask_for_tune();
        }
    }

    /// Asks for the transmitter for a tune that has waited for transmitAllowed.
    fn ask_for_tune(&mut self) {
        if let Course::Tuning(tune) = &mut self.course {
            if tune.stage == TuneStage::NotAsked {
                tune.stage = TuneStage::Asked;
                let request = RequestTransmitter {
                    tx_offset_hz: tune.tx_offset_hz,
                    transmitter_use: tune.transmitter_use,
                };
                self.seams.transmitter_twin.request_transmitter(request);
            }
        }
    }

    fn end_tune(&mut self, transmit_ended: TransmitEnded) {
        self.course = Course::Nothing;
        self.seams.transmitter_twin.halt_audio(HaltAudio);
        self.release(false);
        self.seams.journal.transmit_ended(transmit_ended);
    }

    /// What the transmitter is asked for or used for now.
    fn transmitter_use(&self) -> Option<TransmitterUse> {
        match &self.course {
            Course::Nothing => None,
            Course::Asking(_) | Course::Sending { .. } => Some(TransmitterUse::ForMessage),
            Course::Tuning(tune) => Some(tune.transmitter_use),
        }
    }

    fn ended(&mut self, transmitter_use: TransmitterUse, end_cause: TransmitEndCause) {
        let transmit_ended = ended_by(transmitter_use, end_cause);
        self.seams.journal.transmit_ended(transmit_ended);
    }

    /// Transmit itself has refused it.
    fn refused(&mut self, transmitter_use: TransmitterUse, refusal: TransmissionRefusal) {
        self.seams.journal.transmit_ended(TransmitEnded {
            refusal: Some(refusal),
            ..ended_by(transmitter_use, TransmitEndCause::Refused)
        });
    }
}

/// An end without a reason of a refusal.
fn ended_by(transmitter_use: TransmitterUse, end_cause: TransmitEndCause) -> TransmitEnded {
    TransmitEnded {
        transmitter_use,
        end_cause,
        refusal: None,
        transmitter_refusal: None,
    }
}
