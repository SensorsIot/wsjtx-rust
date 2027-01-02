//! Where the SliceAudio comes from and how it stands: the input AudioEndpoint of a radio through
//! CAT, or the DAX receive streams of a FlexRadio ('CL-008-08').

use wsjt_rust_settings::StationLetter;

use crate::audio::{audio_packet, AudioInputEvent, AudioInputStream, AudioPacket, NativeFormat};
use crate::core::{letter_char, Core, Fault, LinkPart, LETTERS};
use crate::limits::{reopen_wait, stream_intake};
use crate::port::InputBreak;
use crate::seams::SliceAudioValues;
use crate::slice_audio::SliceAudio;
use crate::values::AudioCondition;

/// The DAX receive stream of a slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stream {
    None,
    Opening,
    There,
}

#[derive(Default)]
pub(crate) struct Input {
    state: State,
    /// The failures in a row.
    failures: u32,
    /// Its linkError ends once it is open: a change of the settings has named it.
    ends_error: bool,
    /// It has given a buffer since it was opened.
    has_begun: bool,
}

#[derive(Default)]
enum State {
    #[default]
    Closed,
    Opening(Box<dyn AudioInputStream>),
    Open(Box<dyn AudioInputStream>, NativeFormat),
    Missing {
        again_ms: i64,
    },
    Refused,
}

impl Input {
    pub(crate) fn is_opening(&self) -> bool {
        matches!(self.state, State::Opening(_))
    }

    fn is_refused(&self) -> bool {
        matches!(self.state, State::Refused)
    }

    pub(crate) fn is_open(&self) -> bool {
        matches!(self.state, State::Open(..))
    }
}

/// The one slice of a radio through CAT.
const CAT_SLICE: StationLetter = StationLetter::A;

impl Core {
    /// audioCondition ('CL-008-08').
    pub(crate) fn audio_condition(&self, letter: StationLetter) -> AudioCondition {
        if self.on_cat() {
            if self.settings.input_audio_endpoint.is_none() {
                return AudioCondition::NoAudioEndpoint;
            }
            return match self.input.state {
                State::Refused => AudioCondition::AudioRefused,
                State::Opening(_) => AudioCondition::AudioOpening,
                State::Open(..) => AudioCondition::AudioRunning,
                State::Closed | State::Missing { .. } => AudioCondition::AudioMissing,
            };
        }
        match self.slice_of(letter).stream {
            Stream::None => AudioCondition::AudioMissing,
            Stream::Opening => AudioCondition::AudioOpening,
            Stream::There => AudioCondition::AudioRunning,
        }
    }

    /// audioInputMissing, but for the RadioLink: a radio through CAT whose slice hears nothing,
    /// where that is no fault ('CL-009-09').
    pub(crate) fn audio_input_missing(&self) -> bool {
        self.on_cat()
            && match self.audio_condition(CAT_SLICE) {
                AudioCondition::AudioMissing
                | AudioCondition::AudioOpening
                | AudioCondition::NoAudioEndpoint => true,
                AudioCondition::AudioRunning | AudioCondition::AudioRefused => false,
            }
    }

    fn slice_audio_values(&self, letter: StationLetter) -> SliceAudioValues {
        let slice = self.slice_of(letter);
        SliceAudioValues {
            slice_live: slice.live,
            audio_ready: slice.live && self.audio_condition(letter) == AudioCondition::AudioRunning,
            actual_dial_frequency_hz: slice.actual_dial_hz,
        }
    }

    /// Gives receive each change of what comes with the SliceAudio.
    pub(crate) fn give_slice_audio_values(&mut self, letter: StationLetter) {
        let values = self.slice_audio_values(letter);
        let slice = self.slice(letter);
        if slice.given == values {
            return;
        }
        slice.given = values;
        if !values.audio_ready {
            if let Some(audio) = &mut slice.audio {
                audio.start_anew();
            }
        }
        if slice.own_station.is_some() {
            self.seams.receive.slice_audio_changed(letter, values);
        }
    }

    fn give_packet(&mut self, letter: StationLetter, packet: &AudioPacket, format: (u32, usize)) {
        self.give_slice_audio_values(letter);
        let (rate_hz, channels) = format;
        let now = self.seams.slice_twin_time.time_of_day();
        let slice = self.slice(letter);
        if !slice.given.audio_ready || slice.own_station.is_none() {
            return;
        }
        if slice.audio.as_ref().map(SliceAudio::rate_hz) != Some(rate_hz) {
            slice.audio = None;
        }
        let audio = slice.audio.get_or_insert_with(|| SliceAudio::new(rate_hz));
        for block in audio.take(packet, channels, now.0 as f64) {
            self.seams.receive.audio_block(letter, block);
        }
    }

    /// The input AudioEndpoint that is to be open.
    fn input_wanted(&self) -> Option<String> {
        (self.in_service && !self.closing() && self.on_cat())
            .then(|| self.settings.input_audio_endpoint.clone())
            .flatten()
    }

    fn open_input(&mut self) -> bool {
        let Some(audio_endpoint) = self.input_wanted() else {
            return false;
        };
        self.slice(CAT_SLICE).audio = None;
        self.input.has_begun = false;
        self.input.state = State::Opening(self.seams.audio_input.open(&audio_endpoint));
        true
    }

    /// Opens an input AudioEndpoint again whose format was refused.
    pub(crate) fn reopen_refused_input(&mut self) {
        if self.input.is_refused() {
            self.open_input();
        }
    }

    pub(crate) fn close_input(&mut self) {
        self.input.state = State::Closed;
        self.input.failures = 0;
        self.slice(CAT_SLICE).audio = None;
    }

    /// A change of the settings names it, with another id or with the one it has.
    pub(crate) fn input_named(&mut self, another: bool) {
        if another || !(self.input.is_open() || self.input.is_opening()) {
            self.close_input();
        }
        if self.settings.input_audio_endpoint.is_none() || self.input.is_open() {
            self.transmitter.link_errors[LinkPart::Input as usize] = None;
        } else {
            self.input.ends_error = true;
        }
        if !self.input.is_open() && !self.input.is_opening() {
            self.open_input();
        }
    }

    /// Takes the SliceAudio on to the present.
    pub(crate) fn serve_inputs(&mut self) {
        let now = self.now();
        let events = match &mut self.input.state {
            State::Closed => {
                self.open_input();
                return self.serve_streams();
            }
            State::Missing { again_ms } => {
                if now >= *again_ms && !self.open_input() {
                    self.input.state = State::Closed;
                }
                return;
            }
            State::Refused => return,
            State::Opening(stream) | State::Open(stream, _) => stream.events(),
        };
        for event in events {
            match event {
                AudioInputEvent::Opened(format) if format.accepted_for_input() => {
                    if let State::Opening(stream) = std::mem::take(&mut self.input.state) {
                        self.input.state = State::Open(stream, format);
                    }
                    self.input.failures = 0;
                    if std::mem::take(&mut self.input.ends_error) {
                        self.transmitter.link_errors[LinkPart::Input as usize] = None;
                    }
                }
                AudioInputEvent::Opened(_) | AudioInputEvent::Refused => {
                    self.input.state = State::Refused;
                    self.input.ends_error = false;
                    self.slice(CAT_SLICE).audio = None;
                    return self.fault_begins(Fault::LinkError(LinkPart::Input));
                }
                AudioInputEvent::Missing => {
                    let wait = (reopen_wait::FIRST_RETRY_MS << self.input.failures.min(8))
                        .min(reopen_wait::MAX_RETRY_MS);
                    self.input.failures += 1;
                    self.input.state = State::Missing {
                        again_ms: now + wait,
                    };
                    self.slice(CAT_SLICE).audio = None;
                    return;
                }
                AudioInputEvent::BuffersLost => {
                    if let Some(audio) = &mut self.slice(CAT_SLICE).audio {
                        audio.packets_lost();
                    }
                }
                AudioInputEvent::Buffer(buffer) => {
                    let State::Open(_, format) = &self.input.state else {
                        continue;
                    };
                    let format = *format;
                    // The PC marks the first buffer of every opening. A buffer read too late, like
                    // BuffersLost, is the program's own loss ('CL-009-19').
                    let is_first = !std::mem::replace(&mut self.input.has_begun, true);
                    if buffer.discontinuity && !buffer.read_late && !is_first {
                        self.input_break(CAT_SLICE, InputBreak);
                    }
                    let now = self.seams.slice_twin_time.time_of_day();
                    if let Some(packet) = audio_packet(format, &buffer, now) {
                        let channels = usize::from(format.channels);
                        self.give_packet(CAT_SLICE, &packet, (format.rate_hz, channels));
                    }
                }
            }
        }
    }

    fn serve_streams(&mut self) {
        for letter in LETTERS {
            if self.slice_of(letter).stream != Stream::There {
                continue;
            }
            let now = self.seams.slice_twin_time.time_of_day();
            let packets = self
                .seams
                .flex_session
                .audio_packets(letter_char(letter), now);
            for packet in packets {
                let format = (stream_intake::RATE_HZ, stream_intake::CHANNELS);
                self.give_packet(letter, &packet, format);
            }
        }
    }
}
