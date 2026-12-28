//! The output AudioEndpoint of a radio through CAT and the audio played on it ('CL-009-06',
//! 'CL-009-08', 'CL-009-14', 'CL-009-15').

use std::f64::consts::TAU;

use wsjt_rust_settings::StationLetter;
use wsjt_rust_transmit::{AudioEnded, AudioStarted, Tone, TransmitterUse, Waveform};

use crate::audio::{encode, AudioOutputState, AudioOutputStream, NativeFormat};
use crate::core::{Core, Fault, LinkPart};
use crate::levels::Levels;
use crate::limits::{audio_drive, level_finding, level_monitor, output_limits, reopen_wait};
use crate::transmitter::{MeterReading, ReadingOf};

/// How far the frames of the audio are written ahead; a change of its level counts from the next
/// frame written. It counts from the AudioEndpoint's position, which in shared mode lies some 30 ms
/// behind what it has taken: the lead leaves it enough beyond that, so that it does not run dry, and
/// the radio's meters still show a change within level_monitor::SETTLE_MS.
const AHEAD_MS: i64 = 100;

#[derive(Default)]
pub(crate) struct Output {
    state: State,
    /// The failures in a row.
    failures: u32,
    /// Its linkError ends once it is open: a change of the settings has named it.
    ends_error: bool,
    /// The frames written to the stream.
    written: u64,
    playing: Option<Playing>,
}

#[derive(Default)]
enum State {
    #[default]
    Closed,
    Opening {
        stream: Box<dyn AudioOutputStream>,
        since_ms: i64,
    },
    Open {
        stream: Box<dyn AudioOutputStream>,
        format: NativeFormat,
    },
    Missing {
        again_ms: i64,
    },
    Refused,
}

struct Playing {
    letter: StationLetter,
    audio: Audio,
    /// Given before the key is confirmed, at this time: nothing of it is written yet.
    waiting_since_ms: Option<i64>,
    /// The frames played at the last progress, and when it was.
    progress: (u64, i64),
}

enum Audio {
    Waveform {
        samples: Vec<f32>,
        next: usize,
    },
    Tone {
        step: f64,
        phase: f64,
        of_finding: bool,
    },
}

/// The scale of the audio at a level: 0 dB is full scale.
fn scale(drive_db: i64) -> f64 {
    10_f64.powf(drive_db as f64 / 20.0)
}

fn frames_of(ms: i64) -> u64 {
    u64::try_from(ms).unwrap_or(0) * u64::from(output_limits::SAMPLE_RATE_HZ) / 1000
}

impl Output {
    pub(crate) fn is_open(&self) -> bool {
        matches!(self.state, State::Open { .. })
    }

    pub(crate) fn is_opening(&self) -> bool {
        matches!(self.state, State::Opening { .. })
    }
}

impl Playing {
    /// The scale at which its next samples play.
    fn scale(&self, levels: &Levels) -> f64 {
        let level = match self.audio {
            Audio::Waveform { .. } => levels.transmission_level(),
            Audio::Tone { .. } => levels.tone_level(),
        };
        scale(level.unwrap_or(audio_drive::LEVEL_MIN_DB))
    }

    /// The next sample; none after the last of a waveform.
    fn sample(&mut self, scale: f64) -> Option<f32> {
        let sample = match &mut self.audio {
            Audio::Waveform { samples, next } => {
                let sample = samples.get(*next)?;
                *next += 1;
                f64::from(*sample)
            }
            Audio::Tone { step, phase, .. } => {
                let sample = phase.sin();
                *phase = (*phase + *step) % TAU;
                sample
            }
        };
        Some((sample * scale).clamp(-1.0, 1.0) as f32)
    }
}

impl Core {
    /// The output AudioEndpoint that is to be open.
    // Opening only when a message is due would reveal a missing device too late for
    // the station to know whether it can ask for the transmitter.
    fn output_wanted(&self) -> Option<String> {
        (self.in_service && !self.closing() && self.on_cat())
            .then(|| self.settings.output_audio_endpoint.clone())
            .flatten()
    }

    /// WSJT-X opens its output at each transmission. Here it stays open, so that a lost one shows
    /// before the next message and not in it.
    /// Opens the output AudioEndpoint now; false where none is to be open.
    pub(crate) fn open_output(&mut self) -> bool {
        let Some(audio_endpoint) = self.output_wanted() else {
            return false;
        };
        let rate_hz = output_limits::SAMPLE_RATE_HZ;
        self.output.state = State::Opening {
            stream: self.seams.audio_output.open(&audio_endpoint, rate_hz),
            since_ms: self.now(),
        };
        self.output.written = 0;
        true
    }

    /// Closes it, also one that was refused; what was to play does not.
    pub(crate) fn close_output(&mut self) {
        self.end_audio();
        self.output.state = State::Closed;
        self.output.failures = 0;
    }

    /// A change of the settings names it, with another id or with the one it has.
    pub(crate) fn output_named(&mut self, another: bool) {
        if another || !(self.output.is_open() || self.output.is_opening()) {
            self.close_output();
        }
        let error = &mut self.transmitter.link_errors[LinkPart::Output as usize];
        if self.settings.output_audio_endpoint.is_none() || self.output.is_open() {
            *error = None;
        } else {
            self.output.ends_error = true;
        }
        if !self.output.is_open() && !self.output.is_opening() {
            self.open_output();
        }
    }

    fn output_missing(&mut self) {
        self.end_audio();
        let wait = (reopen_wait::FIRST_RETRY_MS << self.output.failures.min(8))
            .min(reopen_wait::MAX_RETRY_MS);
        self.output.failures += 1;
        self.output.state = State::Missing {
            again_ms: self.now() + wait,
        };
    }

    fn output_refused(&mut self) {
        self.end_audio();
        self.output.state = State::Refused;
        self.output.ends_error = false;
        self.fault_begins(Fault::LinkError(LinkPart::Output));
    }

    /// Takes the output AudioEndpoint and its audio on to the present.
    pub(crate) fn serve_output(&mut self) {
        let now = self.now();
        match &mut self.output.state {
            State::Closed => {
                self.open_output();
            }
            State::Missing { again_ms } => {
                if now >= *again_ms && !self.open_output() {
                    self.output.state = State::Closed;
                }
            }
            State::Refused | State::Opening { .. } => {}
            State::Open { stream, .. } => match stream.state() {
                AudioOutputState::Open(_) | AudioOutputState::Opening => {}
                AudioOutputState::Missing | AudioOutputState::Refused => self.output_missing(),
            },
        }
        // An opening is judged in the run that began it too: one refused or missing is not held.
        self.follow_opening(now);
        self.audio_keyed();
        self.follow_audio();
        self.write_frames();
    }

    /// Takes the answer of an opening in work.
    fn follow_opening(&mut self, now: i64) {
        let State::Opening { stream, since_ms } = &mut self.output.state else {
            return;
        };
        let late = now - *since_ms > output_limits::OPEN_MAX_MS;
        match stream.state() {
            AudioOutputState::Opening if !late => {}
            AudioOutputState::Open(_) | AudioOutputState::Opening if late => {
                self.output_missing();
            }
            AudioOutputState::Open(format) if format.accepted_for_output() => {
                if let State::Opening { stream, .. } = std::mem::take(&mut self.output.state) {
                    self.output.state = State::Open { stream, format };
                }
                self.output.failures = 0;
                if std::mem::take(&mut self.output.ends_error) {
                    self.transmitter.link_errors[LinkPart::Output as usize] = None;
                }
            }
            AudioOutputState::Missing | AudioOutputState::Opening => self.output_missing(),
            AudioOutputState::Open(_) | AudioOutputState::Refused => self.output_refused(),
        }
    }

    /// What has played of the audio: its end and its stall.
    fn follow_audio(&mut self) {
        let now = self.now();
        let output = &mut self.output;
        let (State::Open { stream, .. }, Some(playing)) = (&mut output.state, &mut output.playing)
        else {
            return;
        };
        if playing.waiting_since_ms.is_some() {
            return;
        }
        let letter = playing.letter;
        let played = stream.frames_played();
        let (before, at) = playing.progress;
        if played != before {
            // Where it has played all it was given, it has played nothing since those frames ran
            // out: the frames come late.
            let frames = i64::try_from(played.saturating_sub(before)).unwrap_or(i64::MAX);
            let ran_out =
                at + frames.saturating_mul(1000) / i64::from(output_limits::SAMPLE_RATE_HZ);
            let more = match &playing.audio {
                Audio::Waveform { samples, next, .. } => *next < samples.len(),
                Audio::Tone { .. } => true,
            };
            if more && played >= output.written && now - ran_out > output_limits::STALL_MS {
                return self.output_missing();
            }
            playing.progress = (played, now);
        } else if now - at > output_limits::STALL_MS {
            return self.output_missing();
        }
        let ended = match &playing.audio {
            Audio::Waveform { samples, next, .. } => {
                *next >= samples.len() && played >= output.written
            }
            Audio::Tone { .. } => false,
        };
        if ended {
            self.output.playing = None;
            self.levels_of_audio_end();
            self.seams.transmit.audio_ended(letter, AudioEnded);
        }
    }

    /// Writes the frames that follow: the audio, or silence while nothing plays.
    fn write_frames(&mut self) {
        let output = &mut self.output;
        let State::Open { stream, format } = &mut output.state else {
            return;
        };
        let played = stream.frames_played();
        // Audio that waits for the key is written as nothing plays: silence.
        let mut playing = output
            .playing
            .as_mut()
            .filter(|p| p.waiting_since_ms.is_none());
        let (ahead, scale) = playing
            .as_ref()
            .map_or((output_limits::SILENCE_PREFILL_MS, 0.0), |p| {
                (AHEAD_MS, p.scale(&self.levels))
            });
        // After a pause the AudioEndpoint has played more than was written of nothing; what comes
        // follows from where it is.
        let missing = (played + frames_of(ahead)).saturating_sub(output.written);
        let mut data = Vec::new();
        for _ in 0..missing {
            let sample = match &mut playing {
                Some(playing) => playing.sample(scale),
                None => Some(0.0),
            };
            let Some(sample) = sample else { break };
            for _ in 0..format.channels {
                encode(format.encoding, sample, &mut data);
            }
            output.written += 1;
        }
        if !data.is_empty() {
            stream.write(&data);
        }
    }

    /// Whether the station may play now on an output AudioEndpoint. On a FlexRadio nothing plays
    /// while 'CL-013-09' is NotStated.
    fn plays(&self, letter: StationLetter) -> Option<TransmitterUse> {
        let approval = self.transmitter.approval.as_ref()?;
        (approval.letter == letter && self.output.is_open()).then_some(approval.transmitter_use)
    }

    /// The audio given now: it waits until the key of the approval is confirmed ('CL-009-06').
    fn audio_begins(&mut self, letter: StationLetter, audio: Audio) {
        let now = self.now();
        let output = &mut self.output;
        let State::Open { stream, .. } = &mut output.state else {
            return;
        };
        output.playing = Some(Playing {
            letter,
            audio,
            waiting_since_ms: Some(now),
            progress: (stream.frames_played(), now),
        });
        self.audio_keyed();
    }

    /// Starts the audio that waits, once the key of its approval is confirmed: a tone from its
    /// start, a waveform from the sample it would have reached had it played since it was given.
    /// One whose samples have all passed ends and plays nothing. The silence written ahead is
    /// dropped, so its first sample is the next one played, and AudioStarted comes now.
    pub(crate) fn audio_keyed(&mut self) {
        let now = self.now();
        let keyed = self.transmitter.approval.as_ref().filter(|a| a.keyed);
        let output = &mut self.output;
        let (State::Open { stream, .. }, Some(playing)) = (&mut output.state, &mut output.playing)
        else {
            return;
        };
        let Some(since) = playing.waiting_since_ms else {
            return;
        };
        if !keyed.is_some_and(|a| a.letter == playing.letter) {
            return;
        }
        if let Audio::Waveform { samples, next, .. } = &mut playing.audio {
            // The receiving station's period kept running while CAT confirmed PTT.
            *next =
                next.saturating_add(usize::try_from(frames_of(now - since)).unwrap_or(usize::MAX));
            if *next >= samples.len() {
                output.playing = None;
                return;
            }
        }
        stream.drop_unplayed();
        output.written = stream.frames_played();
        playing.waiting_since_ms = None;
        playing.progress = (output.written, now);
        let letter = playing.letter;
        let of_finding = match &playing.audio {
            Audio::Waveform { .. } => None,
            Audio::Tone { of_finding, .. } => Some(*of_finding),
        };
        let (of, settles) = match of_finding {
            None => {
                let band = self.slice_of(letter).band().map(str::to_owned);
                let number = self.levels.transmission_begins(band);
                (ReadingOf::Transmission(number), level_monitor::SETTLE_MS)
            }
            Some(true) => (ReadingOf::Tone, level_finding::SETTLE_MS),
            Some(false) => (ReadingOf::Tone, 0),
        };
        self.write_frames();
        self.seams.transmit.audio_started(letter, AudioStarted);
        self.transmitter.meter_reading = Some(MeterReading {
            of,
            due_ms: now + settles,
        });
    }

    pub(crate) fn waveform(&mut self, letter: StationLetter, waveform: Waveform) {
        if self.plays(letter).is_none() {
            return;
        }
        self.end_audio();
        let audio = Audio::Waveform {
            samples: waveform.samples,
            next: waveform.skip_samples,
        };
        self.audio_begins(letter, audio);
    }

    pub(crate) fn tone(&mut self, letter: StationLetter, tone: Tone) {
        let Some(transmitter_use) = self.plays(letter) else {
            return;
        };
        self.end_audio();
        let of_finding = transmitter_use == TransmitterUse::ForLevelFinding;
        let band = self.slice_of(letter).band().map(str::to_owned);
        self.levels.tone_begins(of_finding, band);
        let audio = Audio::Tone {
            step: TAU * tone.played_frequency_hz / f64::from(output_limits::SAMPLE_RATE_HZ),
            phase: 0.0,
            of_finding,
        };
        self.audio_begins(letter, audio);
    }

    /// A key that fails: audio that waits for it plays nothing.
    pub(crate) fn key_failed_for_audio(&mut self) {
        if self
            .output
            .playing
            .as_ref()
            .is_some_and(|p| p.waiting_since_ms.is_some())
        {
            self.end_audio();
        }
    }

    /// The audio ends now, and nothing more of it plays.
    pub(crate) fn end_audio(&mut self) {
        let output = &mut self.output;
        if output.playing.take().is_some() {
            if let State::Open { stream, .. } = &mut output.state {
                stream.drop_unplayed();
                output.written = stream.frames_played();
            }
        }
        self.levels_of_audio_end();
    }

    /// The audio that played has ended: what the levels make of it, and no reading of it begins.
    fn levels_of_audio_end(&mut self) {
        self.levels.tone_ended();
        self.levels.transmission_ended();
        self.transmitter.meter_reading = None;
    }

    pub(crate) fn halt_audio(&mut self, letter: StationLetter) {
        if self
            .output
            .playing
            .as_ref()
            .is_some_and(|p| p.letter == letter)
        {
            self.end_audio();
            self.levels
                .finding_ends(crate::values::LevelResult::Interrupted);
        }
    }
}
