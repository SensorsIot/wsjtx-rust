//! WstxReceive::Receive: the part, its CodeSeams filled, the items it takes and the values it
//! gives.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::decoder::{Decoder, Given};
use crate::decoder_run::{DecoderRun, Knowledge, RunKind, RunMessage};
use crate::dial::Dial;
use crate::free_slots::{Build, FreeSlots};
use crate::level::Level;
use crate::limits::cq_only_rule::AFTER_S;
use crate::limits::decoder_run_schedule::{
    FIRST_STALL_MS, FT4_STALL_MS, FT8_FIRST_LIMIT_MS, FT8_SECOND_LIMIT_MS, FT8_STALL_MS,
};
use crate::limits::rx_offset_range::{MAXIMUM_HZ, MINIMUM_HZ};
use crate::message::DecodedMessage;
use crate::neighbours::{
    Activity, AudioBlock, BandTiming, ClockCorrectionMs, ClockCorrectionRequest, OperatingMode,
    PeriodParity, TimingEvidence,
};
use crate::period::{decoder_runs, Period, Source};
use crate::port::{
    DetailedSpectrumRow, FT8DecoderRun, FreeSlotStatus, HashedCallsignTable, LevelMark, NewSource,
    PackedText, PeriodDecoded, ReceiveNotReady, SetRxOffset, SpectrumRow,
};
use crate::rhythm;
use crate::rows::{flattened, FinishedRows, Rows};
use crate::seams::{
    BandPictureSeam, DecoderPaceSeam, PassedTimeMs, PassedTimeSeam, QsoSeam, SettingsSeam,
    ShackTimeReading, ShackTimeSeam, SliceAudioAttribute, SliceAudioSeam, StationAttribute,
    StationSeam, WaterfallSeam,
};
use crate::shack_clock::{opposite, parity, period_ms, period_start_ms, SampleTime};
use crate::stations::{is_for_rx_frequency, told_by, Routing};
use crate::timing::{PeriodEnd, Timing};
use crate::transmitted::TransmitPeriods;

#[cfg(test)]
mod tests;

/// The ports, the bound attributes and the PC's means of WstxReceive::Receive, filled by the
/// entry point.
pub struct ReceiveSeams {
    /// Receive::sliceAudioPort, its attributes.
    pub slice_audio: Box<dyn SliceAudioSeam>,
    /// Receive::receiveShackTimePort.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// Receive::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// The attributes of Receive the station binds.
    pub station: Box<dyn StationSeam>,
    /// Receive::qsoReceivePort, its in attribute.
    pub qso: Box<dyn QsoSeam>,
    /// Receive::decodingPort, and Receive::decoderRunInWork as the band picture reads it.
    pub band_picture: Box<dyn BandPictureSeam>,
    /// Receive::receiveWaterfallPort, its out items.
    pub waterfall: Box<dyn WaterfallSeam>,
    /// The passed time; in the product an OperatingSystemPassedTime.
    pub passed_time: Box<dyn PassedTimeSeam>,
    /// The pace of the decoder; in the product OperatingSystemDecoderPace.
    pub decoder_pace: Arc<dyn DecoderPaceSeam>,
}

/// WstxReceive::Receive. Each station has one of its own.
///
/// The entry point calls its operations one after the other, and none of them waits for the
/// decoder, which works on a thread of its own. It calls `run` again and again, at most
/// RUN_INTERVAL_MS apart, also while the station is not active. Any operation may come first
/// after a longer time, as after a sleep of the PC, and after a move of the PC clock.
///
/// Receive takes up what its decoder has given, messages and ends, in `run` and in `audio_block`
/// only, before anything else the call brings. A decoder run is in work until its end is taken
/// up, and a message comes at the moment it is taken up.
///
/// The entry point tells Receive each change of an attribute that SliceAudioAttribute,
/// StationAttribute or `a_priori_context_changed` names, once the seam gives the new value and
/// before the next change or item. Receive takes the values the seams give at `new` without
/// being told.
///
/// What a call gives its readers goes out through the seams during the call. The shack's end
/// comes to it as its drop, which does not wait for the decoder either.
pub struct Receive {
    seams: ReceiveSeams,
    decoder: Decoder,
    rx_offset_hz: i64,
    ready: bool,
    /// The OperatingMode in force.
    mode: OperatingMode,
    in_work: Option<RunInWork>,
    /// A decoder run has gone to an end not withdrawn since the shack's start or the last
    /// restart.
    run_ended: bool,
    source: Option<Source>,
    /// Counts the sources.
    sources: u64,
    /// Counts the new starts.
    new_starts: u64,
    /// The next sample begins a new period, after a change of the OperatingMode.
    period_break: bool,
    /// The start of the latest period in work.
    latest_period_ms: Option<i64>,
    /// For each period start in which a decoder run was made, the new start of it, since the
    /// latest set back of the shack time.
    run_starts: BTreeMap<i64, u64>,
    level: Level,
    rows: Rows,
    dial: Dial,
    transmitted: TransmitPeriods,
    /// The lastTransmissionStartMs read last.
    transmission_start_ms: Option<i64>,
    free_slots: FreeSlots,
    free_slot_status: Option<FreeSlotStatus>,
    /// The period in progress at the latest build of the free slots at a period start.
    built_period_ms: Option<i64>,
    qso_active: bool,
    timing: Timing,
    /// When the station was last allowed to transmit or on the air.
    allowed_at: Option<PassedTimeMs>,
}

/// The decoder run in work.
struct RunInWork {
    source: u64,
    period_start_ms: i64,
    kind: RunKind,
    last: bool,
    /// The period's dial frequency when it was made.
    dial_hz: Option<f64>,
    activity: Activity,
    callsign: String,
    context_changed: bool,
    /// Its last progress.
    progress: PassedTimeMs,
    time_limited: bool,
}

/// The moment of a call.
#[derive(Debug, Clone, Copy)]
struct Moment {
    passed: PassedTimeMs,
    shack: ShackTimeReading,
}

impl Moment {
    /// The shack time.
    fn now_ms(self) -> i64 {
        self.shack.current_time.0
    }
}

impl Receive {
    /// The longest time between two calls of `run`.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// WstxReceive::Receive at the shack's start. `stored_rx_offset_hz` is the rxOffset of the
    /// station's StationRecord, none without one ('CL-006-10', 'CL-045-01').
    pub fn new(seams: ReceiveSeams, stored_rx_offset_hz: Option<i64>) -> Self {
        const FIRST_RX_OFFSET_HZ: i64 = 1500;
        let mode = seams.station.operating_mode();
        let mut receive = Self {
            decoder: Decoder::new(Arc::clone(&seams.decoder_pace)),
            rx_offset_hz: stored_rx_offset_hz
                .unwrap_or(FIRST_RX_OFFSET_HZ)
                .clamp(MINIMUM_HZ, MAXIMUM_HZ),
            ready: seams.slice_audio.audio_ready(),
            mode,
            in_work: None,
            run_ended: false,
            source: None,
            sources: 0,
            new_starts: 0,
            period_break: false,
            latest_period_ms: None,
            run_starts: BTreeMap::new(),
            level: Level::default(),
            rows: Rows::new(),
            dial: Dial::default(),
            transmitted: TransmitPeriods::default(),
            transmission_start_ms: None,
            free_slots: FreeSlots::new(mode),
            free_slot_status: None,
            built_period_ms: None,
            qso_active: seams.qso.a_priori_context().qso_active,
            timing: Timing::default(),
            allowed_at: None,
            seams,
        };
        let now = receive.moment();
        let dial_hz = receive.seams.slice_audio.actual_dial_frequency_hz();
        if receive.dial.set(dial_hz, mode, now.passed) {
            receive.free_slots.dial_changed(now.now_ms());
        }
        receive.allowed(now);
        receive.note_transmission_start();
        if receive.ready {
            receive.level.start(now.passed);
        }
        receive
    }

    /// Does what the decoder and then what the clocks have brought since the last call.
    pub fn run(&mut self) {
        let now = self.moment();
        self.take_given(now);
        self.clocks(now);
    }

    /// Receive::sliceAudioPort.audioBlock. Receive takes the block in the call.
    pub fn audio_block(&mut self, audio_block: AudioBlock) {
        let now = self.moment();
        self.take_given(now);
        self.clocks(now);
        if self.ready && !audio_block.samples.is_empty() {
            self.take_block(&audio_block, now);
        }
    }

    /// A change of an attribute of Receive::sliceAudioPort.
    pub fn slice_audio_changed(&mut self, changed: SliceAudioAttribute) {
        let now = self.moment();
        match changed {
            SliceAudioAttribute::AudioReady => {
                let ready = self.seams.slice_audio.audio_ready();
                if ready == self.ready {
                    return;
                }
                self.ready = ready;
                self.seams.band_picture.receive_ready_changed(ready);
                if ready {
                    self.level.start(now.passed);
                } else {
                    self.end_source();
                    self.level.halt();
                    self.free_slot_status = None;
                }
            }
            SliceAudioAttribute::ActualDialFrequency => {
                let dial_hz = self.seams.slice_audio.actual_dial_frequency_hz();
                if self.dial.set(dial_hz, self.mode, now.passed) {
                    self.free_slots.dial_changed(now.now_ms());
                    self.build_free_slots(now);
                }
            }
        }
    }

    /// A change of an attribute of Receive the station binds.
    pub fn station_changed(&mut self, changed: StationAttribute) {
        let now = self.moment();
        match changed {
            StationAttribute::OperatingMode => {
                let mode = self.seams.station.operating_mode();
                if mode == self.mode {
                    return;
                }
                self.mode = mode;
                self.period_break = true;
                self.rows.break_off(0);
                if self.ready {
                    self.level.start(now.passed);
                }
                self.free_slots.mode_changed(mode);
                if self.source.is_some() {
                    self.begin_source(now);
                } else {
                    self.build_free_slots(now);
                }
            }
            StationAttribute::TransmitAllowed | StationAttribute::OnAir => {
                // The moment it changes it was allowed or on the air until then, or is from now.
                self.allowed_at = Some(now.passed);
                if self.seams.station.on_air() {
                    self.level.halt();
                }
            }
            StationAttribute::OwnParity => {
                if self.qso_active {
                    self.build_free_slots(now);
                }
            }
            StationAttribute::LastTransmissionStartMs => self.note_transmission_start(),
        }
    }

    /// A change of Receive::qsoReceivePort.aPrioriContext.
    pub fn a_priori_context_changed(&mut self) {
        let now = self.moment();
        let qso_active = self.seams.qso.a_priori_context().qso_active;
        if qso_active != self.qso_active {
            self.qso_active = qso_active;
            self.build_free_slots(now);
        }
    }

    /// Receive::qsoReceivePort.setRxOffset.
    pub fn set_rx_offset_by_qso(&mut self, set_rx_offset: SetRxOffset) {
        self.set_rx_offset(set_rx_offset);
    }

    /// Receive::receiveWaterfallPort.setRxOffset.
    pub fn set_rx_offset_by_waterfall(&mut self, set_rx_offset: SetRxOffset) {
        if !self.seams.station.auto_on() {
            self.set_rx_offset(set_rx_offset);
        }
    }

    fn set_rx_offset(&mut self, set_rx_offset: SetRxOffset) {
        let asked = set_rx_offset.frequency_hz.round();
        if (MINIMUM_HZ as f64..=MAXIMUM_HZ as f64).contains(&asked) {
            self.rx_offset_hz = asked as i64;
        }
    }

    /// Receive::hashedCallsignsPort.packedText.
    pub fn packed_text(&mut self, packed_text: PackedText) {
        let own_callsign = self.seams.settings.callsign();
        self.decoder.learn_packed(&packed_text.text, &own_callsign);
    }

    /// Receive::receiveReady.
    pub fn receive_ready(&self) -> bool {
        self.ready
    }

    /// Receive::notReadyReason.
    pub fn not_ready_reason(&self) -> Option<ReceiveNotReady> {
        (!self.ready).then_some(ReceiveNotReady::NoSliceAudio)
    }

    /// Receive::decoderRunInWork.
    pub fn decoder_run_in_work(&self) -> bool {
        self.in_work.is_some()
    }

    /// Receive::rxOffset, in whole Hz.
    pub fn rx_offset_hz(&self) -> i64 {
        self.rx_offset_hz
    }

    /// Receive::qsoReceivePort.actualDialFrequency.
    pub fn actual_dial_frequency_hz(&self) -> Option<f64> {
        self.seams.slice_audio.actual_dial_frequency_hz()
    }

    /// Receive::receiveLevelDb.
    pub fn receive_level_db(&self) -> Option<i32> {
        self.level_shown().value_db()
    }

    /// Receive::levelMark.
    pub fn level_mark(&self) -> Option<LevelMark> {
        self.level_shown().mark()
    }

    fn level_shown(&self) -> &Level {
        const NONE: &Level = &Level::NONE;
        if self.ready && !self.seams.station.on_air() {
            &self.level
        } else {
            NONE
        }
    }

    /// Receive::freeSlotStatus, of the latest build.
    pub fn free_slot_status(&self) -> Option<&FreeSlotStatus> {
        self.free_slot_status.as_ref().filter(|_| self.ready)
    }

    /// Receive::hashedCallsignTable.
    pub fn hashed_callsign_table(&self) -> HashedCallsignTable {
        self.decoder.hashed_callsigns()
    }

    /// Reads the clocks; the period's dial frequency is taken on to this moment.
    fn moment(&mut self) -> Moment {
        let passed = self.seams.passed_time.read();
        let shack = self.seams.shack_time.read();
        self.dial.advance(passed);
        Moment { passed, shack }
    }

    /// Notes whether the station is allowed to transmit or on the air.
    fn allowed(&mut self, now: Moment) {
        let station = &self.seams.station;
        if station.transmit_allowed() || station.on_air() {
            self.allowed_at = Some(now.passed);
        }
    }

    /// Marks the period of a new lastTransmissionStartMs as a transmit period.
    fn note_transmission_start(&mut self) {
        let start_ms = self.seams.station.last_transmission_start_ms();
        if start_ms != self.transmission_start_ms {
            self.transmission_start_ms = start_ms;
            if let Some(start_ms) = start_ms {
                self.transmitted.mark(start_ms, self.mode);
            }
        }
    }

    /// Takes up what the decoder has given.
    fn take_given(&mut self, now: Moment) {
        while let Some(given) = self.decoder.take() {
            match given {
                Given::Message(message) => self.message(*message, now),
                Given::End { withdrawn } => {
                    if let Some(mut run) = self.in_work.take() {
                        run.context_changed |= self.context_changed(&run);
                        self.seams.band_picture.decoder_run_in_work_changed(false);
                        self.run_ended |= !withdrawn;
                        self.run_over(run, withdrawn, now);
                    }
                }
            }
        }
    }

    /// Whether the context of a decoder run is another now ('CL-007-01').
    fn context_changed(&self, run: &RunInWork) -> bool {
        self.dial.is_other_than(run.dial_hz)
            || self.seams.station.activity_in_force() != run.activity
            || self.seams.settings.callsign() != run.callsign
    }

    /// A message of the decoder run in work comes.
    fn message(&mut self, message: RunMessage, now: Moment) {
        let Some(mut run) = self.in_work.take() else {
            return;
        };
        run.progress = now.passed;
        run.context_changed |= self.context_changed(&run);
        let (start_ms, context_changed, source_id) =
            (run.period_start_ms, run.context_changed, run.source);
        self.in_work = Some(run);
        let Some(source) = self.source.as_mut().filter(|source| source.id == source_id) else {
            return;
        };
        let Some(period) = source.period(start_ms) else {
            return;
        };
        if context_changed {
            period.context_changed = true;
            return;
        }
        let message_number = source.next_number;
        source.next_number += 1;
        let period = source
            .period(start_ms)
            .expect("the period of the decoder run in work");
        period.written(message_number);
        let own_callsign = self.seams.settings.callsign();
        let context = self.seams.qso.a_priori_context();
        let routing = Routing {
            own_callsign: &own_callsign.to_ascii_uppercase(),
            other_callsign: &context
                .other_callsign
                .unwrap_or_default()
                .to_ascii_uppercase(),
            rx_offset_hz: self.rx_offset_hz,
            activity: self.seams.station.activity_in_force(),
        };
        let for_rx_frequency = is_for_rx_frequency(&message.text, message.frequency_hz, &routing);
        let told = told_by(message.fields.as_ref(), &own_callsign);
        let decoded = told.decoded;
        if decoded {
            period.decoded_station = true;
        }
        let heard = told.heard.map(str::to_owned);
        if heard.is_some() {
            period.heard_station = true;
        }
        let correction = period.correction;
        let decoded_message = DecodedMessage {
            content: message.text,
            frequency_hz: message.frequency_hz,
            period_start_ms: start_ms,
            snr_db: message.snr_db,
            dt_s: message.dt_s,
            a_priori: message.a_priori,
            low_confidence: message.low_confidence,
            family: Some(message.family),
            fields: message.fields,
            message_number,
            for_rx_frequency,
        };
        self.seams.band_picture.decoded_message(decoded_message);
        if decoded {
            self.seams.shack_time.band_timing(BandTiming {
                evidence: TimingEvidence::StationDecoded,
            });
            self.free_slots
                .station_decoded(start_ms, message.frequency_hz);
            if self.free_slots.counts(start_ms, &self.build_moment(now)) {
                self.build_free_slots(now);
            }
        }
        if let Some(callsign) = heard {
            let dt_ms = (message.dt_s * 1000.0).round() as i64 - correction.0;
            self.timing
                .station_heard(&callsign, message.snr_db, dt_ms, now.passed);
        }
    }

    /// A decoder run is over: ended, or left behind by a restart.
    fn run_over(&mut self, run: RunInWork, withdrawn: bool, now: Moment) {
        let mode = self.mode;
        let transmitted = &self.transmitted;
        let Some(source) = self
            .source
            .as_mut()
            .filter(|source| source.id == run.source)
        else {
            return;
        };
        let in_work = source
            .current
            .as_ref()
            .is_some_and(|current| current.start_ms == run.period_start_ms);
        let Some(period) = source.period(run.period_start_ms) else {
            return;
        };
        period.in_work = false;
        period.context_changed |= run.context_changed;
        if run.last {
            period.end_withdrawn = withdrawn;
        }
        let later_run = in_work
            && period.next_run < decoder_runs(mode).len()
            && !transmitted.contains(run.period_start_ms, mode);
        if !later_run {
            self.done(run.period_start_ms, now);
        }
    }

    /// Judges the time limits, the stall time and a period start on the shack time.
    fn clocks(&mut self, now: Moment) {
        if let Some(run) = self.in_work.as_mut() {
            let limit_ms = match run.kind {
                RunKind::Ft8(FT8DecoderRun::First) => Some(FT8_FIRST_LIMIT_MS),
                RunKind::Ft8(FT8DecoderRun::Second) => Some(FT8_SECOND_LIMIT_MS),
                RunKind::Ft8(FT8DecoderRun::Final) | RunKind::Ft4 => None,
            };
            let at_limit =
                limit_ms.is_some_and(|limit| now.now_ms() >= run.period_start_ms + limit);
            if at_limit && !run.time_limited {
                run.time_limited = true;
                self.decoder.end_at_time_limit();
            }
            let stall_ms = match run.kind {
                _ if !self.run_ended => FIRST_STALL_MS,
                RunKind::Ft8(_) => FT8_STALL_MS,
                RunKind::Ft4 => FT4_STALL_MS,
            };
            if now.passed.0 - run.progress.0 >= stall_ms {
                self.restart(now);
            }
        }
        let in_progress_ms = period_start_ms(now.now_ms(), self.mode);
        // DebugAid: the period before has ended; the CPU line of that period is written.
        wstx_eventlog::period_began(in_progress_ms);
        if self.ready && self.built_period_ms != Some(in_progress_ms) {
            self.built_period_ms = Some(in_progress_ms);
            self.build_free_slots(now);
        }
    }

    /// Withdraws the decoder run in work, which shows no progress, and restarts the decoder.
    fn restart(&mut self, now: Moment) {
        self.decoder.restart();
        self.run_ended = false;
        if let Some(run) = self.in_work.take() {
            self.seams.band_picture.decoder_run_in_work_changed(false);
            let source = self
                .source
                .as_mut()
                .filter(|source| source.id == run.source);
            if let Some(period) = source.and_then(|source| source.period(run.period_start_ms)) {
                period.cut_short = true;
            }
            self.run_over(run, true, now);
        }
    }

    /// Ends the source; the decoder run in work is withdrawn.
    fn end_source(&mut self) {
        if self.source.take().is_some() {
            if self.in_work.is_some() {
                self.decoder.withdraw();
            }
            self.free_slots.source_ended();
            self.seams.shack_time.band_timing(BandTiming {
                evidence: TimingEvidence::NoEvidence,
            });
        }
    }

    /// Begins a new source.
    fn begin_source(&mut self, now: Moment) {
        self.end_source();
        self.sources += 1;
        self.source = Some(Source::new(self.sources, self.mode));
        self.seams.band_picture.new_source(NewSource);
        self.timing.new_source();
        self.build_free_slots(now);
    }

    fn take_block(&mut self, block: &AudioBlock, now: Moment) {
        let mode = self.mode;
        let on_air = self.seams.station.on_air();
        self.note_transmission_start();
        let correction = now.shack.clock_correction;
        let first = SampleTime::new(block.first_sample_time_ms, correction);
        let set_back = self
            .latest_period_ms
            .is_some_and(|latest| first < SampleTime::of_ms(latest - period_ms(mode)));
        if set_back {
            self.transmitted.forget();
            self.run_starts.clear();
            self.free_slots.time_set_back();
        }
        if on_air {
            // After the set back, which this very block may bring and which forgets the marks.
            self.transmitted.mark(now.now_ms(), mode);
        }
        let new_start = block.new_start || self.source.is_none();
        if new_start {
            self.new_starts += 1;
            self.level.start(now.passed);
        }
        let new_source = new_start || set_back;
        if new_source {
            self.begin_source(now);
        }
        let gap = block.gap_samples;
        if new_source || gap > 0 || self.period_break {
            self.rows.break_off(gap);
        }
        let mut begins_period = new_source || std::mem::take(&mut self.period_break);
        if gap > 0 && !begins_period {
            if let Some(current) = self.source.as_mut().and_then(|s| s.current.as_mut()) {
                // A gap that begins at the next period start is no gap of this period.
                let next_start = SampleTime::of_ms(current.start_ms + period_ms(mode));
                if first.after(-(gap as i64)) < next_start {
                    current.next_place += gap as i64;
                    current.gap = true;
                }
            }
        }
        self.free_slots.source_sample(first);

        let samples = &block.samples[..];
        let mut index = 0;
        while index < samples.len() {
            let time = first.after(index as i64);
            let start_ms = time.period_start_ms(mode);
            let in_work = self.source.as_ref().and_then(|s| s.current.as_ref());
            let later = in_work.map_or(true, |p| start_ms > p.start_ms);
            if begins_period || later {
                begins_period = false;
                let place = time.since_ms(start_ms);
                self.begin_period(start_ms, place, correction, now);
                if gap > 0 && place > 0 && index == 0 {
                    self.current_mut().gap = true;
                }
            }
            let current = self.current();
            let next_start = SampleTime::of_ms(current.start_ms + period_ms(mode));
            let end = samples
                .len()
                .min(index + (next_start.0 - time.0).max(0) as usize);
            while let Some(&(place, _)) = decoder_runs(mode).get(self.current().next_run) {
                let current = self.current_mut();
                if place <= current.first_place {
                    current.next_run += 1;
                    continue;
                }
                // The samples up to place - 1, which reaches it; one that lies beyond it after a
                // gap reaches it too.
                let before = (place - current.next_place).max(0) as usize;
                let reached = if before == 0 {
                    index < end
                } else {
                    index + before <= end
                };
                if !reached {
                    break;
                }
                current.take(&samples[index..index + before]);
                index += before;
                self.run_due(now);
            }
            self.current_mut().take(&samples[index..end]);
            index = end;
        }

        let in_transmit_period = on_air
            || self
                .transmitted
                .contains(period_start_ms(now.now_ms(), mode), mode);
        if in_transmit_period {
            self.level.halt();
        } else {
            self.level.take(samples, now.passed);
        }
        // DebugAid: the spectrum rows, where they take long.
        let timed = wstx_eventlog::Timed::start();
        let finished = self.rows.take(samples, first);
        let rows = (finished.rows.len(), finished.detailed.len());
        self.give_rows(finished, on_air);
        wstx_eventlog::long_step(timed, wstx_eventlog::LONG_MS, || {
            format!(
                "spectrum rows: {} rows, {} detailed, of {} samples",
                rows.0,
                rows.1,
                samples.len()
            )
        });
    }

    fn current(&self) -> &Period {
        let source = self.source.as_ref().expect("a source");
        source.current.as_ref().expect("a period in work")
    }

    fn current_mut(&mut self) -> &mut Period {
        let source = self.source.as_mut().expect("a source");
        source.current.as_mut().expect("a period in work")
    }

    /// Begins a period; the one in work ends.
    fn begin_period(
        &mut self,
        start_ms: i64,
        place: i64,
        correction: ClockCorrectionMs,
        now: Moment,
    ) {
        let mode = self.mode;
        self.latest_period_ms = Some(start_ms);
        let source = self.source.as_mut().expect("a source");
        let next = Period::new(start_ms, mode, place, correction);
        let Some(ended) = source.current.replace(next) else {
            return;
        };
        let ended_ms = ended.start_ms;
        if ended.done || !ended.due {
            return;
        }
        let in_work = ended.in_work;
        source.ended.push(ended);
        if !in_work {
            self.done(ended_ms, now);
        }
    }

    /// The decoder run of the next place of the period in work comes due.
    fn run_due(&mut self, now: Moment) {
        let mode = self.mode;
        let new_starts = self.new_starts;
        let current = self.current_mut();
        let runs = decoder_runs(mode);
        let (place, kind) = runs[current.next_run];
        current.next_run += 1;
        let last = current.next_run == runs.len();
        let start_ms = current.start_ms;
        if self
            .run_starts
            .get(&start_ms)
            .is_some_and(|&made_in| made_in < new_starts)
        {
            return;
        }
        let current = self.current_mut();
        current.due = true;
        if current.done {
            return;
        }
        let transmit = self.transmitted.contains(start_ms, mode);
        if transmit || self.in_work.is_some() {
            let current = self.current_mut();
            current.cut_short |= last && !transmit;
            if last && !current.in_work {
                self.done(start_ms, now);
            }
            return;
        }
        let knowledge = self.knowledge(now);
        let current = self.current_mut();
        current.in_work = true;
        current.last_run_made |= last;
        let samples = current.samples[..place as usize].to_vec();
        let source = self.source.as_ref().expect("a source").id;
        let run = DecoderRun {
            period_start_ms: start_ms,
            source,
            kind,
            samples,
            knowledge: knowledge.clone(),
        };
        self.in_work = Some(RunInWork {
            source,
            period_start_ms: start_ms,
            kind,
            last,
            dial_hz: self.dial.decoder_run_made(),
            activity: knowledge.activity,
            callsign: knowledge.own_callsign,
            context_changed: false,
            progress: now.passed,
            time_limited: false,
        });
        const KEPT_STARTS: usize = 64;
        self.run_starts.insert(start_ms, new_starts);
        while self.run_starts.len() > KEPT_STARTS {
            self.run_starts.pop_first();
        }
        self.seams.band_picture.decoder_run_in_work_changed(true);
        self.decoder.make(run);
        // DebugAid: the end of the period on the PC's clock, against which the run's end is read.
        if wstx_eventlog::is_open() {
            let to_end_ms = start_ms + period_ms(mode) - now.now_ms();
            self.decoder
                .deadline_is(wstx_eventlog::utc_ms() + to_end_ms);
        }
    }

    /// The a-priori knowledge of a decoder run made now ('CL-010-26').
    fn knowledge(&mut self, now: Moment) -> Knowledge {
        self.allowed(now);
        let context = self.seams.qso.a_priori_context();
        let settings = &self.seams.settings;
        let station = &self.seams.station;
        Knowledge {
            own_callsign: settings.callsign(),
            other_callsign: context.other_callsign.unwrap_or_default(),
            other_grid: context.other_grid.unwrap_or_default(),
            step: context.step,
            rx_offset_hz: self.rx_offset_hz as f64,
            tx_offset_hz: station.tx_offset_hz(),
            enable_ap: settings.enable_ap(),
            depth: settings.decode_depth(),
            activity: station.activity_in_force(),
            cq_only: self
                .allowed_at
                .map_or(true, |at| now.passed.0 - at.0 > AFTER_S * 1000),
        }
    }

    /// The decoding of a period of the source is done.
    fn done(&mut self, start_ms: i64, now: Moment) {
        let Some(source) = self.source.as_mut() else {
            return;
        };
        let mode = source.mode;
        // The period in work is taken out while its decoding is done, and put back after it.
        let (mut period, in_work) = match source.ended.iter().position(|p| p.start_ms == start_ms) {
            Some(place) => (source.ended.remove(place), false),
            None => match source.current.take() {
                Some(current) if current.start_ms == start_ms => (current, true),
                other => {
                    source.current = other;
                    return;
                }
            },
        };
        period.done = true;
        let transmit = self.transmitted.contains(start_ms, mode);
        let next_number = source.next_number;
        let (first_number, next_number) = match period.numbers {
            Some(numbers) if !transmit => numbers,
            _ => (next_number, next_number),
        };
        let complete =
            period.last_run_made && !period.end_withdrawn && !period.gap && !period.context_changed;
        let length = period_ms(mode);
        let window_ms = length * self.seams.station.latest_start_pct() / 100;
        let after_window = now.now_ms() > start_ms + length + window_ms;
        let decoded_late = !transmit && (period.cut_short || after_window);
        let given = source
            .latest_given_ms
            .map_or(true, |latest| latest < start_ms);
        if given {
            source.latest_given_ms = Some(start_ms);
            self.seams.band_picture.period_decoded(PeriodDecoded {
                period_start_ms: start_ms,
                first_number,
                next_number,
                complete,
                transmit_period: transmit,
                decoded_late,
            });
            if complete {
                self.free_slots.period_complete(start_ms);
                let in_progress = period_start_ms(now.now_ms(), mode) == start_ms;
                if in_progress && parity(start_ms, mode) == self.judged_parity(now) {
                    self.build_free_slots(now);
                }
            }
        }
        if !transmit {
            self.period_end(&period, mode, now);
        }
        if in_work {
            if let Some(source) = self.source.as_mut() {
                source.current = Some(period);
            }
        }
    }

    /// Tells the shack time what the end of a period that is no transmit period shows.
    fn period_end(&mut self, period: &Period, mode: OperatingMode, now: Moment) {
        let rhythm_ms = if period.decoded_station {
            None
        } else {
            rhythm::period_start_ms(period.audio(), mode)
                .map(|found| period.start_ms + found - period.correction.0)
        };
        // Read here: an earlier period end of the same call may have changed it by its request.
        let correction = self.seams.shack_time.read().clock_correction;
        let (evidence, request) = self.timing.period_end(PeriodEnd {
            mode,
            start_ms: period.start_ms,
            decoded: period.decoded_station,
            heard: period.heard_station,
            rhythm_ms,
            correction,
            now: now.passed,
        });
        self.seams.shack_time.band_timing(BandTiming { evidence });
        if let Some(clock_correction) = request {
            self.seams
                .shack_time
                .clock_correction_request(ClockCorrectionRequest { clock_correction });
        }
    }

    fn judged_parity(&self, now: Moment) -> PeriodParity {
        if self.qso_active {
            opposite(self.seams.station.own_parity())
        } else {
            parity(period_start_ms(now.now_ms(), self.mode), self.mode)
        }
    }

    fn build_moment(&self, now: Moment) -> Build<'_> {
        Build {
            now_ms: now.now_ms(),
            judged: self.judged_parity(now),
            transmitted: &self.transmitted,
        }
    }

    fn build_free_slots(&mut self, now: Moment) {
        if self.ready {
            let status = self.free_slots.build(&self.build_moment(now));
            self.free_slot_status = Some(status);
        }
    }

    /// Gives the waterfall the rows finished, and the free slots those of received periods.
    fn give_rows(&mut self, finished: FinishedRows, on_air: bool) {
        let mode = self.mode;
        let flatten = self.seams.settings.flatten();
        let transmit = |middle: SampleTime| {
            on_air
                || self
                    .transmitted
                    .contains(middle.period_start_ms(mode), mode)
        };
        for row in finished.rows {
            let transmit_period = transmit(row.middle);
            self.seams.waterfall.spectrum_row(SpectrumRow {
                first_sample: row.first_sample,
                levels: if flatten {
                    flattened(&row.levels)
                } else {
                    row.levels
                },
                transmit_period,
            });
        }
        for row in finished.detailed {
            let transmit_period = transmit(row.middle);
            let period_start_ms = row.middle.period_start_ms(mode);
            if !transmit_period {
                self.free_slots.row(period_start_ms, &row.levels);
            }
            self.seams
                .waterfall
                .detailed_spectrum_row(DetailedSpectrumRow {
                    first_sample: row.first_sample,
                    levels: if flatten {
                        flattened(&row.levels)
                    } else {
                        row.levels
                    },
                    transmit_period,
                    period_start_ms,
                });
        }
    }
}
