//! The output AudioEndpoint of a radio through CAT and the audio played on it ('CL-009-06',
//! 'CL-009-08', 'CL-009-14', 'CL-009-15').

use std::f64::consts::{PI, TAU};

use wsjt_rust_settings::StationLetter;
use wsjt_rust_transmit::{AudioEnded, AudioStarted, Tone, TransmitterUse, Waveform};

use crate::audio::{encode, AudioOutputState, AudioOutputStream, NativeFormat};
use crate::core::{Core, Fault, LinkPart};
use crate::limits::{audio_drive, level_finding, level_monitor, output_limits, reopen_wait};
use crate::port::AudioBreakKind;
use crate::transmitter::{MeterReading, ReadingOf};

/// How far the frames of a tone are written ahead; a change of its level counts from the next frame
/// written. It counts from the AudioEndpoint's position, which in shared mode lies some 30 ms behind
/// what it has taken: the lead leaves it enough beyond that, so that it does not run dry, and the
/// radio's meters still show a change within level_finding::SETTLE_MS. A message, whose level never
/// changes, is written whole.
const TONE_AHEAD_MS: i64 = 100;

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
    stage: Stage,
    /// The frames played at the last progress, and when it was.
    progress: (u64, i64),
    /// AudioOutputStream::breaks, up to the last break told.
    breaks: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// Given before the key is confirmed, at this time: nothing of it is written yet.
    WaitsForKey {
        since_ms: i64,
    },
    Sounds,
    /// Every frame of a message was played at this time, and the sound is on its way to the radio
    /// and out of it.
    LeavesRadio {
        since_ms: i64,
    },
}

enum Audio {
    Message(Message),
    Tone {
        step: f64,
        phase: f64,
        of_finding: bool,
    },
}

/// A waveform with its frames ready for the AudioEndpoint, made before its start: making them takes
/// time by which its first sample would be late.
struct Message {
    samples: Vec<f32>,
    skip_samples: usize,
    format: NativeFormat,
    /// The level of `data`.
    level_db: i64,
    /// The frames of all samples.
    data: Vec<u8>,
}

impl Message {
    fn new(waveform: Waveform, level_db: i64, format: NativeFormat) -> Self {
        let mut message = Message {
            data: Vec::new(),
            samples: waveform.samples,
            skip_samples: waveform.skip_samples,
            format,
            level_db,
        };
        message.data = message.frames(message.samples.iter().map(|s| f64::from(*s)));
        message
    }

    fn goes_to_level(&mut self, level_db: i64) {
        if self.level_db != level_db {
            self.level_db = level_db;
            self.data = self.frames(self.samples.iter().map(|s| f64::from(*s)));
        }
    }

    fn frames(&self, samples: impl ExactSizeIterator<Item = f64>) -> Vec<u8> {
        let scale = scale(self.level_db);
        // No encoding takes more than 4 bytes for a sample.
        let mut data = Vec::with_capacity(samples.len() * usize::from(self.format.channels) * 4);
        for sample in samples {
            write_frame(self.format, sample * scale, &mut data);
        }
        data
    }

    /// The frames from this sample on, which is one of its samples. A message that begins later than
    /// its first sample has lost its own rise: it rises from nothing, as those of FT4 do, else the
    /// start is a click over the whole band.
    fn starts_at(&mut self, first: usize) -> &[u8] {
        let begin = first * (self.data.len() / self.samples.len());
        if first > 0 {
            let count = frames_of(output_limits::LATE_RISE_MS) as usize;
            let rising = &self.samples[first..self.samples.len().min(first + count)];
            let rise = self.frames(rising.iter().enumerate().map(|(at, sample)| {
                let share = (1.0 - (PI * at as f64 / count as f64).cos()) / 2.0;
                f64::from(*sample) * share
            }));
            self.data[begin..begin + rise.len()].copy_from_slice(&rise);
        }
        &self.data[begin..]
    }
}

/// Appends a sample on every channel, within full scale.
fn write_frame(format: NativeFormat, sample: f64, data: &mut Vec<u8>) {
    let sample = sample.clamp(-1.0, 1.0) as f32;
    for _ in 0..format.channels {
        encode(format.encoding, sample, data);
    }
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

    /// The OwnStation whose audio waits for the key.
    fn waits_for_key(&self) -> Option<StationLetter> {
        let playing = self.playing.as_ref()?;
        matches!(playing.stage, Stage::WaitsForKey { .. }).then_some(playing.letter)
    }

    /// A message of the OwnStation sounds: from its first frame until every frame was played.
    pub(crate) fn message_sounds(&self, letter: StationLetter) -> bool {
        self.playing.as_ref().is_some_and(|p| {
            p.letter == letter && p.stage == Stage::Sounds && matches!(p.audio, Audio::Message(_))
        })
    }
}

impl Core {
    /// The output AudioEndpoint that is to be open.
    // Opening only when a message is due would reveal a missing device too late for
    // the OwnStation to know whether it can ask for the transmitter.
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

    /// What has played of the audio: its breaks, its end and its stall.
    fn follow_audio(&mut self) {
        let now = self.now();
        let output = &mut self.output;
        let (State::Open { stream, .. }, Some(playing)) = (&mut output.state, &mut output.playing)
        else {
            return;
        };
        let letter = playing.letter;
        match playing.stage {
            Stage::WaitsForKey { .. } => return,
            Stage::LeavesRadio { since_ms } => {
                if now - since_ms >= output_limits::LEAVES_RADIO_MS {
                    output.playing = None;
                    self.seams.transmit.audio_ended(letter, AudioEnded);
                }
                return;
            }
            Stage::Sounds => {}
        }
        let is_message = matches!(playing.audio, Audio::Message(_));
        let played = stream.frames_played();
        let (before, at) = playing.progress;
        if played != before {
            // Where it has played all it was given of a tone, it has played nothing since those
            // frames ran out: the frames come late.
            let frames = i64::try_from(played.saturating_sub(before)).unwrap_or(i64::MAX);
            let ran_out =
                at + frames.saturating_mul(1000) / i64::from(output_limits::SAMPLE_RATE_HZ);
            if !is_message && played >= output.written && now - ran_out > output_limits::STALL_MS {
                return self.output_missing();
            }
            playing.progress = (played, now);
        } else if now - at > output_limits::STALL_MS {
            return self.output_missing();
        }
        if !is_message {
            return;
        }
        let breaks = stream.breaks();
        let new_breaks = breaks - std::mem::replace(&mut playing.breaks, breaks);
        let has_ended = played >= output.written;
        if has_ended {
            playing.stage = Stage::LeavesRadio { since_ms: now };
        }
        for _ in 0..new_breaks {
            self.audio_breaks(letter, AudioBreakKind::InProgram);
        }
        if has_ended {
            // A reading of the meters in the silence that follows would say nothing of the message.
            self.levels_of_audio_end();
        }
    }

    /// Writes the frames that follow: a tone, or silence while nothing sounds. A message was written
    /// whole at its start.
    fn write_frames(&mut self) {
        let output = &mut self.output;
        let State::Open { stream, format } = &mut output.state else {
            return;
        };
        let sounding = output
            .playing
            .as_mut()
            .filter(|p| p.stage == Stage::Sounds)
            .map(|p| &mut p.audio);
        let mut tone = match sounding {
            Some(Audio::Message(_)) => return,
            Some(Audio::Tone { step, phase, .. }) => {
                let level = self.levels.tone_level();
                let scale = scale(level.unwrap_or(audio_drive::LEVEL_MIN_DB));
                Some((*step, phase, scale))
            }
            None => None,
        };
        let ahead_ms = match tone {
            Some(_) => TONE_AHEAD_MS,
            None => output_limits::SILENCE_PREFILL_MS,
        };
        // After a pause the AudioEndpoint has played more than was written of nothing; what comes
        // follows from where it is.
        let played = stream.frames_played();
        let missing = (played + frames_of(ahead_ms)).saturating_sub(output.written);
        let mut data = Vec::new();
        for _ in 0..missing {
            let sample = tone.as_mut().map_or(0.0, |(step, phase, scale)| {
                let sample = phase.sin() * *scale;
                **phase = (**phase + *step) % TAU;
                sample
            });
            write_frame(*format, sample, &mut data);
        }
        output.written += missing;
        if !data.is_empty() {
            stream.write(&data);
        }
    }

    /// Whether the OwnStation may play now on an output AudioEndpoint. On a FlexRadio nothing plays
    /// while 'CL-013-09' is NotStated.
    fn plays(&self, letter: StationLetter) -> Option<TransmitterUse> {
        let approval = self.transmitter.approval.as_ref()?;
        (approval.letter == letter && self.output.is_open()).then_some(approval.transmitter_use)
    }

    /// The audio given at this time: it waits until the key of the approval is confirmed
    /// ('CL-009-06').
    fn audio_begins(&mut self, letter: StationLetter, audio: Audio, since_ms: i64) {
        self.output.playing = Some(Playing {
            letter,
            audio,
            stage: Stage::WaitsForKey { since_ms },
            progress: (0, since_ms),
            breaks: 0,
        });
        self.audio_keyed();
    }

    /// Starts the audio that waits, once the key of its approval is confirmed: a tone from its
    /// start, a message from the sample it would have reached had it played since it was given.
    /// One whose samples have all passed ends and plays nothing. The silence written ahead is
    /// dropped, so its first sample is the next one played, and AudioStarted comes now.
    pub(crate) fn audio_keyed(&mut self) {
        let Some(letter) = self.output.waits_for_key() else {
            return;
        };
        let approval = self.transmitter.approval.as_ref();
        if !approval.is_some_and(|a| a.keyed && a.letter == letter) {
            return;
        }
        let band = self.slice_of(letter).band().map(str::to_owned);
        let level_db = self.levels.counting_db(band.as_deref());
        let output = &mut self.output;
        let (State::Open { stream, .. }, Some(playing)) = (&mut output.state, &mut output.playing)
        else {
            return;
        };
        let Stage::WaitsForKey { since_ms } = playing.stage else {
            return;
        };
        if let Audio::Message(message) = &mut playing.audio {
            message.goes_to_level(level_db);
        }
        let now = self.seams.passed_time.read().0;
        let message = match &mut playing.audio {
            Audio::Message(message) => {
                // The receiving OtherStation's period kept running while CAT confirmed PTT.
                let waited = usize::try_from(frames_of(now - since_ms)).unwrap_or(usize::MAX);
                let first = message.skip_samples.saturating_add(waited);
                let left = message.samples.len().saturating_sub(first);
                if left == 0 {
                    output.playing = None;
                    return;
                }
                Some((message.starts_at(first), left))
            }
            Audio::Tone { .. } => None,
        };
        stream.drop_unplayed();
        output.written = stream.frames_played();
        playing.progress = (output.written, now);
        playing.breaks = stream.breaks();
        if let Some((data, frames)) = message {
            stream.write(data);
            output.written += frames as u64;
        }
        playing.stage = Stage::Sounds;
        let (of, settles) = match &playing.audio {
            Audio::Message(_) => {
                let number = self.levels.transmission_begins(band, level_db);
                (ReadingOf::Transmission(number), level_monitor::SETTLE_MS)
            }
            Audio::Tone { of_finding, .. } => {
                let settles = if *of_finding {
                    level_finding::SETTLE_MS
                } else {
                    0
                };
                (ReadingOf::Tone, settles)
            }
        };
        self.write_frames();
        self.seams.transmit.audio_started(letter, AudioStarted);
        self.transmitter.meter_reading = Some(MeterReading {
            of,
            due_ms: now + settles,
        });
    }

    pub(crate) fn waveform(&mut self, letter: StationLetter, waveform: Waveform) {
        let given_ms = self.now();
        if self.plays(letter).is_none() {
            return;
        }
        self.end_audio();
        let State::Open { format, .. } = &self.output.state else {
            return;
        };
        let level_db = self.levels.counting_db(self.slice_of(letter).band());
        let message = Message::new(waveform, level_db, *format);
        self.audio_begins(letter, Audio::Message(message), given_ms);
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
        self.audio_begins(letter, audio, self.now());
    }

    /// A key that fails: audio that waits for it plays nothing.
    pub(crate) fn key_failed_for_audio(&mut self) {
        if self.output.waits_for_key().is_some() {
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
