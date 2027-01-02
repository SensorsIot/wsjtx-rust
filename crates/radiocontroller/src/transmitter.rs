//! The transmitter twin: who has the transmitter, what halts it, and what its meters say. The
//! commands to the radio that follow from it are the link's.

use wsjt_rust_settings::{BandPower, SplitOperation, StationLetter};
use wsjt_rust_transmit::{
    ReleaseTransmitter, RequestTransmitter, TransmitterNeed, TransmitterRefusal,
    TransmitterRefused, TransmitterUse,
};

use crate::core::{index, Core, Fault, Life, LETTERS};
use crate::levels::AudioGoes;
use crate::limits::{audio_drive, level_finding, output_limits, split_rule};
use crate::port::{AudioBreak, AudioBreakKind, HaltCause, HaltCauseSeen, InputBreak};
use crate::values::{
    LevelMode, LevelResult, MeterReadings, RadioAbility, RadioNotReady, TransmitterTwinValues,
};

#[derive(Default)]
pub(crate) struct Transmitter {
    pub(crate) approval: Option<Approval>,
    approvals: u64,
    pub(crate) check: Option<Check>,
    /// The OwnStation last approved for a message, until its transmitterNeed is absent.
    last_message: Option<StationLetter>,
    needs: [Option<TransmitterNeed>; 6],
    /// The OwnStations that wait, in the order of their first refusal.
    waiting: Vec<StationLetter>,
    /// The OwnStations a halt holds back until their own halt.
    pub(crate) halted: [bool; 6],

    /// From when a key command goes out until a release is confirmed.
    pub(crate) may_be_keyed: bool,
    /// The radio reported that it transmits, or an earlier link was closed without its release
    /// taken, and it is not confirmed released since.
    pub(crate) unconfirmed: bool,
    /// The radio has counted as released on this link.
    pub(crate) released_on_link: bool,
    /// A release is to go out as the next exchange.
    pub(crate) release_wanted: bool,
    pub(crate) release_in_work: bool,
    /// The slice whose dial a fakeIt shift has moved, with the dial from before.
    pub(crate) shifted: Option<(StationLetter, f64)>,

    pub(crate) transmitting: Option<bool>,
    pub(crate) actual_vox: Option<bool>,
    pub(crate) actual_power_pct: Option<i64>,

    pub(crate) key_not_confirmed: bool,
    /// valueNotSetBack, with the change of the RadioSettings after which it began.
    pub(crate) value_not_set_back: Option<u32>,
    /// linkError of each LinkPart, likewise.
    pub(crate) link_errors: [Option<u32>; 3],

    pub(crate) meter_reading: Option<MeterReading>,
}

impl Transmitter {
    pub(crate) fn forget_reports(&mut self) {
        self.transmitting = None;
        self.actual_vox = None;
        self.actual_power_pct = None;
        self.released_on_link = false;
    }

    /// The radio is confirmed released.
    pub(crate) fn released(&mut self) {
        self.may_be_keyed = false;
        self.unconfirmed = false;
        self.release_wanted = false;
        self.released_on_link = true;
    }

    pub(crate) fn key_due(&self) -> bool {
        self.approval.as_ref().is_some_and(|a| !a.keyed)
    }
}

pub(crate) struct Approval {
    pub(crate) number: u64,
    pub(crate) letter: StationLetter,
    pub(crate) transmitter_use: TransmitterUse,
    pub(crate) shift_hz: i64,
    pub(crate) split: SplitOperation,
    /// The key is confirmed.
    pub(crate) keyed: bool,
}

/// A TuneCheck ('CL-009-11').
pub(crate) struct Check {
    request: RequestTransmitter,
    pub(crate) letter: StationLetter,
    /// The link and endpoints passed the TuneCheck.
    pub(crate) link_checked: bool,
    /// The output AudioEndpoint was opened for it.
    output_opened: bool,
    /// From when it waits for the opening of the input AudioEndpoint.
    input_awaited_ms: Option<i64>,
}

/// The next reading of the meters.
pub(crate) struct MeterReading {
    pub(crate) of: ReadingOf,
    pub(crate) due_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ReadingOf {
    /// The transmission with this number.
    Transmission(u64),
    Tone,
}

/// The shift of a split operation ('CL-009-07').
pub(crate) fn shift_hz(split: SplitOperation, tx_offset_hz: f64) -> i64 {
    if split == SplitOperation::NoSplit {
        return 0;
    }
    // MainWindow::setXIT in WSJT-X leaves the audio in a narrow part of the passband.
    // Rounding up would put tones below its lower edge.
    let step = split_rule::SHIFT_STEP_HZ;
    (tx_offset_hz / step as f64).floor() as i64 * step - split_rule::TONE_LOW_HZ
}

impl Core {
    /// radioNotReady: why the radio cannot transmit for any OwnStation.
    pub(crate) fn radio_not_ready(&self) -> Vec<RadioNotReady> {
        let transmitter = &self.transmitter;
        let linked = self.linked() && !self.closing();
        let link_missing = !linked || !transmitter.released_on_link;
        [
            (RadioNotReady::LinkMissing, link_missing),
            (
                RadioNotReady::CannotKey,
                linked && !self.can(RadioAbility::KeyOverLink),
            ),
            (
                RadioNotReady::AudioInputMissing,
                linked && self.audio_input_missing(),
            ),
            (
                RadioNotReady::AudioOutputMissing,
                linked && self.on_cat() && !self.output.is_open(),
            ),
            (
                RadioNotReady::KeyNotConfirmed,
                transmitter.key_not_confirmed,
            ),
            (
                RadioNotReady::ValueNotSetBack,
                transmitter.value_not_set_back.is_some(),
            ),
            (
                RadioNotReady::LinkError,
                transmitter.link_errors.iter().any(Option::is_some),
            ),
        ]
        .into_iter()
        .filter_map(|(reason, applies)| applies.then_some(reason))
        .collect()
    }

    /// The radio can go on transmitting for the OwnStation: a missing input AudioEndpoint alone
    /// takes no approval back ('CL-009-09').
    fn stays_ready_for(&self, letter: StationLetter) -> bool {
        let slice = self.slice_of(letter);
        let reasons = self.radio_not_ready();
        // WSJT-X goes on transmitting without its audio input. Here no new message begins.
        // Missing receive audio makes a new reply blind. It says nothing about the
        // signal already going out, which the OtherStation still needs to finish hearing.
        let input_alone = reasons
            .iter()
            .all(|r| *r == RadioNotReady::AudioInputMissing);
        input_alone && slice.attached && slice.fault.is_none()
    }

    /// The radio can begin to transmit a message for the OwnStation.
    fn ready_for(&self, letter: StationLetter) -> bool {
        self.stays_ready_for(letter) && self.radio_not_ready().is_empty()
    }

    fn refuse(&mut self, letter: StationLetter, reason: TransmitterRefusal) {
        self.seams
            .transmit
            .transmitter_refused(letter, TransmitterRefused { reason });
    }

    pub(crate) fn transmitter_need_changed(
        &mut self,
        letter: StationLetter,
        need: Option<TransmitterNeed>,
    ) {
        let transmitter = &mut self.transmitter;
        transmitter.needs[index(letter)] = need;
        if need.is_none() {
            transmitter.waiting.retain(|l| *l != letter);
            if transmitter.last_message == Some(letter) {
                transmitter.last_message = None;
            }
        }
    }

    /// otherStationTransmits applies.
    fn other_station_transmits(&self, letter: StationLetter) -> bool {
        let transmitter = &self.transmitter;
        let other = |l: StationLetter| l != letter;
        if transmitter
            .approval
            .as_ref()
            .is_some_and(|a| other(a.letter))
            || transmitter.check.as_ref().is_some_and(|c| other(c.letter))
        {
            return true;
        }
        // A QSO needs its next turn even during the listening period. A CQ can wait.
        let holder = transmitter
            .last_message
            .filter(|l| transmitter.needs[index(*l)] == Some(TransmitterNeed::ForQso));
        match holder {
            Some(holder) => other(holder),
            None => transmitter.waiting.first().is_some_and(|l| other(*l)),
        }
    }

    pub(crate) fn request_transmitter(
        &mut self,
        letter: StationLetter,
        request: RequestTransmitter,
    ) {
        if self.transmitter_requested(letter) {
            return;
        }
        let transmitter = &self.transmitter;
        let for_message = request.transmitter_use == TransmitterUse::ForMessage;
        if self.other_station_transmits(letter) {
            let transmitter = &mut self.transmitter;
            if for_message
                && transmitter.needs[index(letter)].is_some()
                && !transmitter.waiting.contains(&letter)
            {
                transmitter.waiting.push(letter);
            }
            self.refuse(letter, TransmitterRefusal::OtherStationTransmits);
        } else if transmitter.halted[index(letter)] || (for_message && !self.ready_for(letter)) {
            self.refuse(letter, TransmitterRefusal::RadioNotReady);
        } else if !for_message {
            self.check_begins(letter, request);
        } else if self.levels.swr_fault {
            self.refuse(letter, TransmitterRefusal::SwrFaultLasts);
        } else {
            self.approve(letter, request);
        }
    }

    fn approve(&mut self, letter: StationLetter, request: RequestTransmitter) {
        let split = self.settings.split;
        let shift_hz = shift_hz(split, request.tx_offset_hz);
        let transmitter = &mut self.transmitter;
        transmitter.approvals += 1;
        transmitter.approval = Some(Approval {
            number: transmitter.approvals,
            letter,
            transmitter_use: request.transmitter_use,
            shift_hz,
            split,
            keyed: false,
        });
        if request.transmitter_use == TransmitterUse::ForMessage {
            transmitter.last_message = Some(letter);
            transmitter.waiting.retain(|l| *l != letter);
        }
        self.seams.transmit.approval_changed(letter, true, shift_hz);
    }

    /// The approval that holds ends: its audio ends and a radio that may be keyed is released.
    fn end_approval(&mut self) -> Option<Approval> {
        let approval = self.transmitter.approval.take()?;
        self.end_audio();
        if self.transmitter.may_be_keyed && !self.transmitter.release_in_work {
            self.transmitter.release_wanted = true;
        }
        self.levels.finding_ends(LevelResult::Interrupted);
        Some(approval)
    }

    pub(crate) fn take_approval_back(&mut self, reason: TransmitterRefusal) {
        if let Some(approval) = self.end_approval() {
            self.refuse(approval.letter, reason);
        }
    }

    pub(crate) fn release_transmitter(
        &mut self,
        letter: StationLetter,
        release: ReleaseTransmitter,
    ) {
        if release.at_halt {
            self.transmitter.halted[index(letter)] = false;
        }
        if self
            .transmitter
            .check
            .as_ref()
            .is_some_and(|c| c.letter == letter)
        {
            self.transmitter.check = None;
            self.levels.finding_ends(LevelResult::Interrupted);
        }
        if self
            .transmitter
            .approval
            .as_ref()
            .is_some_and(|a| a.letter == letter)
        {
            self.end_approval();
            self.seams.transmit.approval_changed(letter, false, 0);
        }
    }

    /// A halt of the transmitter ('CL-008-09'). `reason` goes to the OwnStation that has it.
    pub(crate) fn halt(&mut self, reason: TransmitterRefusal) {
        self.take_approval_back(reason);
        self.check_fails(reason);
        for letter in LETTERS {
            if self.slice_of(letter).own_station.is_some() {
                self.transmitter.halted[index(letter)] = true;
            }
        }
        if self.linked()
            && !self.closing()
            && self.can(RadioAbility::KeyOverLink)
            && !self.transmitter.release_in_work
        {
            self.transmitter.release_wanted = true;
        }
    }

    /// The link begins to close: no approval and no check in its steps outlasts it.
    pub(crate) fn link_closes(&mut self) {
        self.radio_place = None;
        self.take_approval_back(TransmitterRefusal::RadioNotReady);
        if self.ending
            || self
                .transmitter
                .check
                .as_ref()
                .is_some_and(|c| c.link_checked)
        {
            self.check_fails(TransmitterRefusal::RadioNotReady);
        }
    }

    /// An approval the radio cannot transmit for now is taken back.
    pub(crate) fn follow_approval(&mut self) {
        let approval = self.transmitter.approval.as_ref();
        if approval.is_some_and(|a| !self.stays_ready_for(a.letter)) {
            self.take_approval_back(TransmitterRefusal::RadioNotReady);
        }
    }

    // The TuneCheck.

    fn check_begins(&mut self, letter: StationLetter, request: RequestTransmitter) {
        if request.transmitter_use == TransmitterUse::ForLevelFinding
            && self.levels.level_mode() == LevelMode::Automatic
            && self.slice_of(letter).band().is_some()
        {
            self.levels.finding_begins();
        }
        self.transmitter.check = Some(Check {
            request,
            letter,
            link_checked: false,
            output_opened: false,
            input_awaited_ms: None,
        });
        if self.life == Life::Waiting {
            self.attempt_now = true;
        }
        self.reopen_refused_input();
    }

    pub(crate) fn check_fails(&mut self, reason: TransmitterRefusal) {
        if let Some(check) = self.transmitter.check.take() {
            self.levels.finding_ends(LevelResult::Interrupted);
            self.refuse(check.letter, reason);
        }
    }

    /// An attempt at the RadioLink has failed, or the link has gone missing.
    pub(crate) fn attempt_failed(&mut self) {
        self.check_fails(TransmitterRefusal::RadioNotReady);
    }

    /// Checks the link and audio before the release and value checks.
    pub(crate) fn follow_check(&mut self) {
        let Some(check) = &self.transmitter.check else {
            return;
        };
        if check.link_checked {
            return;
        }
        let (letter, opened) = (check.letter, check.output_opened);
        let no_attempt = match self.life {
            Life::Idle => !self.relink,
            Life::Linked => false,
            Life::Searching | Life::Connecting | Life::Waiting => return,
        };
        if no_attempt {
            return self.check_fails(TransmitterRefusal::RadioNotReady);
        }
        if self.closing() || !self.transmitter.released_on_link {
            return;
        }
        if !self.can(RadioAbility::KeyOverLink) || !self.slice_of(letter).attached {
            return self.check_fails(TransmitterRefusal::RadioNotReady);
        }
        if self.on_cat() {
            if self.output.is_opening() {
                return;
            }
            if !self.output.is_open() {
                if opened || !self.open_output() {
                    return self.check_fails(TransmitterRefusal::RadioNotReady);
                }
                if let Some(check) = &mut self.transmitter.check {
                    check.output_opened = true;
                }
                return;
            }
            if !self.input.is_open() {
                if self.input.is_opening() && self.awaits_input() {
                    return;
                }
                return self.check_fails(TransmitterRefusal::RadioNotReady);
            }
            if !self.first_poll_done {
                return;
            }
        }
        self.transmitter.link_errors = [None; 3];
        if let Some(check) = &mut self.transmitter.check {
            check.link_checked = true;
        }
    }

    /// The check may still wait for the opening of the input AudioEndpoint.
    fn awaits_input(&mut self) -> bool {
        let now = self.now();
        self.transmitter.check.as_mut().is_some_and(|check| {
            let since = *check.input_awaited_ms.get_or_insert(now);
            now - since < output_limits::OPEN_MAX_MS
        })
    }

    /// Every step of the check has passed.
    pub(crate) fn check_passed(&mut self) {
        // The input AudioEndpoint may have been lost while the radio was checked.
        if self.on_cat() && !self.input.is_open() {
            return self.check_fails(TransmitterRefusal::RadioNotReady);
        }
        let Some(check) = self.transmitter.check.take() else {
            return;
        };
        let letter = check.letter;
        if check.request.transmitter_use == TransmitterUse::ForLevelFinding {
            let refusal = if !self.levels.finding {
                if self.levels.level_mode() == LevelMode::Manual {
                    Some(TransmitterRefusal::NotAutomatic)
                } else {
                    Some(TransmitterRefusal::BandUnknown)
                }
            } else {
                None
            };
            if let Some(refusal) = refusal {
                self.levels.finding_ends(LevelResult::Interrupted);
                return self.refuse(letter, refusal);
            }
        }
        self.approve(letter, check.request);
    }

    // The meters.

    /// A reading falls due only while the radio may be keyed; one of a tone that does not is made
    /// due again.
    pub(crate) fn follow_meter_reading(&mut self) {
        let now = self.now();
        let keyed = self.transmitter.may_be_keyed;
        let steps_up = self.levels.tone_steps_up();
        let Some(reading) = &mut self.transmitter.meter_reading else {
            return;
        };
        if now < reading.due_ms || keyed {
            return;
        }
        match reading.of {
            ReadingOf::Transmission(_) => self.transmitter.meter_reading = None,
            ReadingOf::Tone if steps_up => reading.due_ms = now + level_finding::SETTLE_MS,
            ReadingOf::Tone => reading.due_ms += audio_drive::TUNE_READ_MS,
        }
    }

    pub(crate) fn meter_reading_due(&self) -> bool {
        let reading = self.transmitter.meter_reading.as_ref();
        reading.is_some_and(|r| r.due_ms <= self.now())
    }

    /// The reading that was made, begun at this time, has ended, with its values or failed. When it
    /// began decides nothing: the next one follows from when this one was due or has ended.
    pub(crate) fn meters_read(
        &mut self,
        reading: MeterReading,
        _began_ms: i64,
        meters: Option<MeterReadings>,
    ) {
        self.levels.meter_read_failed = meters.is_none();
        let goes = match (reading.of, meters) {
            (ReadingOf::Transmission(number), Some(meters)) => {
                self.levels.transmission_read(meters, number)
            }
            (ReadingOf::Transmission(_), None) => AudioGoes::On,
            (ReadingOf::Tone, Some(meters)) => self.levels.tone_read(meters),
            (ReadingOf::Tone, None) => self.levels.tone_read_failed(),
        };
        let plays = match reading.of {
            ReadingOf::Transmission(number) => self.levels.transmits(number),
            ReadingOf::Tone => self.levels.tone_level().is_some(),
        };
        let now = self.now();
        let due_ms = match goes {
            AudioGoes::On => (reading.due_ms + audio_drive::TUNE_READ_MS).max(now),
            AudioGoes::OnSettling => now + level_finding::SETTLE_MS,
            AudioGoes::Ends(reason) => return self.take_approval_back(reason),
            AudioGoes::SwrFault => return self.swr_fault(),
        };
        if plays {
            self.transmitter.meter_reading = Some(MeterReading {
                of: reading.of,
                due_ms,
            });
        }
    }

    fn swr_fault(&mut self) {
        self.halt(TransmitterRefusal::SwrFaultLasts);
        self.seams.shack.halt_cause_seen(HaltCauseSeen {
            halt_cause: HaltCause::SwrFault,
        });
    }

    /// The slice twin of the OwnStation reports it: a break of the transmission that sounds, or of
    /// none.
    pub(crate) fn input_break(&mut self, letter: StationLetter, input_break: InputBreak) {
        let InputBreak = input_break;
        if self.output.message_sounds(letter) {
            self.audio_breaks(letter, AudioBreakKind::ReportedByWindows);
        }
    }

    pub(crate) fn audio_breaks(&mut self, letter: StationLetter, kind: AudioBreakKind) {
        self.seams.audio_journal.audio_break(AudioBreak {
            station_letter: letter,
            kind,
        });
    }

    /// The radio's report whether it transmits. One that transmits without the twin's key is
    /// released, where it can be keyed over its link.
    pub(crate) fn transmitting_reported(&mut self, transmitting: bool) {
        let can_key = self.can(RadioAbility::KeyOverLink);
        let transmitter = &mut self.transmitter;
        transmitter.transmitting = Some(transmitting);
        if transmitter.may_be_keyed || transmitter.release_in_work {
            transmitter.unconfirmed |= transmitting;
        } else if transmitting {
            transmitter.unconfirmed = true;
            transmitter.release_wanted |= can_key;
        } else if !transmitter.release_wanted {
            transmitter.released();
        }
    }

    pub(crate) fn key_fails(&mut self) {
        self.key_failed_for_audio();
        self.fault_begins(Fault::KeyNotConfirmed);
    }

    /// txPowers: of the bands of the working frequencies, of those the OwnStations are on, and of
    /// those with an entered OutputPower.
    fn tx_powers(&self) -> Vec<BandPower> {
        let working = self.settings.working_frequencies.iter();
        let working = working.map(|f| f.band.as_str());
        let own_stations = self.slices.iter().filter_map(|s| s.band());
        self.levels.tx_powers(working.chain(own_stations))
    }

    pub(crate) fn transmitter_twin(&self) -> TransmitterTwinValues {
        let (transmitter, levels) = (&self.transmitter, &self.levels);
        TransmitterTwinValues {
            current_slice: self.current_slice,
            audio_drives: levels.audio_drives.clone(),
            common_audio_drive: levels.common_audio_drive,
            tone_level: levels.tone_level(),
            tune_levels: levels.tune_levels.clone(),
            tx_powers: self.tx_powers(),
            level_mode: levels.level_mode(),
            finding: levels.finding,
            result: levels.result,
            meters: levels.meters,
            meter_read_failed: levels.meter_read_failed,
            warnings: levels.warnings(),
            transmitting: transmitter.transmitting,
            actual_vox: transmitter.actual_vox,
            actual_power_pct: transmitter.actual_power_pct,
            radio_not_ready: self.radio_not_ready(),
        }
    }
}
