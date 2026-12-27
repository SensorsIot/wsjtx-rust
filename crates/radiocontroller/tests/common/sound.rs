//! The PC's AudioEndpoints at AudioInputSeam and AudioOutputSeam, and its serial ports at
//! SerialPortsSeam, whose answers a test writes.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::mem;
use std::rc::Rc;

use wsjt_rust_radiocontroller::{
    audio_drive, capture_stream, output_limits, AudioInputEvent, AudioInputSeam, AudioInputStream,
    AudioOutputSeam, AudioOutputState, AudioOutputStream, NativeBuffer, NativeFormat, PcSerialPort,
    SampleEncoding, SerialPortsSeam, SerialPortsUnreadable,
};

use super::{Event, Events};

pub const FLOAT_STEREO: NativeFormat = NativeFormat {
    rate_hz: 48_000,
    channels: 2,
    encoding: SampleEncoding::Float32,
};

/// How an AudioEndpoint answers its opening.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Opens {
    With(NativeFormat),
    Missing,
    Refused,
    /// The answer waits for the test.
    Waits,
}

// ---------------------------------------------------------------------------------------------
// Input.

pub struct InputStream {
    pub id: String,
    pub dropped: bool,
    events: Vec<AudioInputEvent>,
}

#[derive(Default)]
pub struct Inputs {
    /// How each AudioEndpoint opens; one not named here opens with FLOAT_STEREO.
    pub opens: BTreeMap<String, Opens>,
    pub streams: Vec<InputStream>,
}

#[derive(Clone)]
pub struct FakeInput {
    pub state: Rc<RefCell<Inputs>>,
    events: Events,
}

impl FakeInput {
    pub fn new(events: Events) -> FakeInput {
        FakeInput {
            state: Rc::default(),
            events,
        }
    }

    pub fn opens(&self, id: &str, opens: Opens) {
        self.state.borrow_mut().opens.insert(id.into(), opens);
    }

    /// An event of the last opening, also when it was dropped since.
    pub fn gives(&self, event: AudioInputEvent) {
        let last = self.openings().len() - 1;
        self.gives_at(last, event);
    }

    /// An event of the opening with this number, counted from 0.
    pub fn gives_at(&self, opening: usize, event: AudioInputEvent) {
        self.state.borrow_mut().streams[opening].events.push(event);
    }

    pub fn buffer(&self, buffer: NativeBuffer) {
        self.gives(AudioInputEvent::Buffer(buffer));
    }

    /// The id of each opening so far.
    pub fn openings(&self) -> Vec<String> {
        let state = self.state.borrow();
        state.streams.iter().map(|s| s.id.clone()).collect()
    }

    /// The ids of the streams not dropped.
    pub fn held(&self) -> Vec<String> {
        let state = self.state.borrow();
        let held = state.streams.iter().filter(|s| !s.dropped);
        held.map(|s| s.id.clone()).collect()
    }
}

impl AudioInputSeam for FakeInput {
    fn open(&mut self, audio_endpoint: &str) -> Box<dyn AudioInputStream> {
        self.events.push(Event::InputOpens(audio_endpoint.into()));
        let mut state = self.state.borrow_mut();
        let opens = state.opens.get(audio_endpoint).copied();
        let events = match opens.unwrap_or(Opens::With(FLOAT_STEREO)) {
            Opens::With(format) => vec![AudioInputEvent::Opened(format)],
            Opens::Missing => vec![AudioInputEvent::Missing],
            Opens::Refused => vec![AudioInputEvent::Refused],
            Opens::Waits => Vec::new(),
        };
        state.streams.push(InputStream {
            id: audio_endpoint.into(),
            dropped: false,
            events,
        });
        Box::new(InputHandle {
            at: state.streams.len() - 1,
            input: self.clone(),
        })
    }
}

struct InputHandle {
    at: usize,
    input: FakeInput,
}

impl AudioInputStream for InputHandle {
    fn events(&mut self) -> Vec<AudioInputEvent> {
        mem::take(&mut self.input.state.borrow_mut().streams[self.at].events)
    }
}

impl Drop for InputHandle {
    fn drop(&mut self) {
        if let Ok(mut state) = self.input.state.try_borrow_mut() {
            state.streams[self.at].dropped = true;
        }
    }
}

/// `frames` frames of a steady tone of `hz` on full scale `peak`, from `first_frame` on, the same
/// on every channel, as the bytes of a Float32 AudioEndpoint.
pub fn tone_buffer(
    format: NativeFormat,
    first_frame: u64,
    frames: usize,
    hz: f64,
    peak: f64,
) -> NativeBuffer {
    let mut data = Vec::new();
    for frame in 0..frames as u64 {
        let turns = (first_frame + frame) as f64 * hz / f64::from(format.rate_hz);
        let sample = (peak * (turns * std::f64::consts::TAU).sin()) as f32;
        for _ in 0..format.channels {
            data.extend(sample.to_le_bytes());
        }
    }
    NativeBuffer {
        data,
        frames,
        first_frame,
        age_ms: Some(0.0),
        silent: false,
        discontinuity: false,
    }
}

// ---------------------------------------------------------------------------------------------
// Output.

pub struct OutputStream {
    pub id: String,
    pub dropped: bool,
    pub state: AudioOutputState,
    /// The bytes written and not dropped before they played.
    pub data: Vec<u8>,
    pub played: u64,
    /// It plays nothing while this is true, and stays open.
    pub stalls: bool,
    /// How often what was not played was dropped.
    pub drops: usize,
    /// The frames of silence the AudioEndpoint itself played because none was there.
    pub starved: u64,
}

impl OutputStream {
    fn frame_bytes(&self) -> usize {
        let AudioOutputState::Open(format) = self.state else {
            return 8;
        };
        let sample = match format.encoding {
            SampleEncoding::Pcm16 => 2,
            SampleEncoding::Pcm24 => 3,
            _ => 4,
        };
        sample * usize::from(format.channels)
    }

    /// The frames it has been given and not dropped; none in a format without channels.
    pub fn frames(&self) -> u64 {
        match self.frame_bytes() {
            0 => 0,
            bytes => (self.data.len() / bytes) as u64,
        }
    }

    /// Whether these bytes are whole frames; in a format without channels only no bytes are.
    fn whole_frames(&self, bytes: usize) -> bool {
        match self.frame_bytes() {
            0 => bytes == 0,
            frame => bytes.is_multiple_of(frame),
        }
    }

    /// The Float32 samples of one channel of the frames it has played.
    pub fn heard(&self, channel: usize) -> Vec<f32> {
        let bytes = self.frame_bytes();
        if bytes == 0 {
            return Vec::new();
        }
        let frames = self.data.chunks_exact(bytes).take(self.played as usize);
        frames
            .map(|f| {
                let at = channel * 4;
                f32::from_le_bytes(f[at..at + 4].try_into().expect("4 bytes"))
            })
            .collect()
    }
}

#[derive(Default)]
pub struct Outputs {
    /// How each AudioEndpoint opens; one not named here opens with FLOAT_STEREO.
    pub opens: BTreeMap<String, Opens>,
    pub streams: Vec<OutputStream>,
}

#[derive(Clone)]
pub struct FakeOutput {
    pub state: Rc<RefCell<Outputs>>,
    events: Events,
}

impl FakeOutput {
    pub fn new(events: Events) -> FakeOutput {
        FakeOutput {
            state: Rc::default(),
            events,
        }
    }

    pub fn opens(&self, id: &str, opens: Opens) {
        self.state.borrow_mut().opens.insert(id.into(), opens);
    }

    /// The last opening, also when it was dropped since.
    pub fn last<T>(&self, of: impl FnOnce(&mut OutputStream) -> T) -> T {
        let mut state = self.state.borrow_mut();
        of(state.streams.last_mut().expect("an opening"))
    }

    pub fn at<T>(&self, opening: usize, of: impl FnOnce(&mut OutputStream) -> T) -> T {
        of(&mut self.state.borrow_mut().streams[opening])
    }

    /// What an opening, counted from 0, played on a channel but its silence. No sample of
    /// super::waveform_of is 0.
    pub fn sound(&self, opening: usize, channel: usize) -> Vec<f32> {
        let mut heard = self.at(opening, |s| s.heard(channel));
        heard.retain(|s| *s != 0.0);
        heard
    }

    /// The id of each opening so far.
    pub fn openings(&self) -> Vec<String> {
        let state = self.state.borrow();
        state.streams.iter().map(|s| s.id.clone()).collect()
    }

    /// The ids of the streams not dropped.
    pub fn held(&self) -> Vec<String> {
        let state = self.state.borrow();
        let held = state.streams.iter().filter(|s| !s.dropped);
        held.map(|s| s.id.clone()).collect()
    }

    /// The time goes on: every open AudioEndpoint plays what it has.
    pub fn plays(&self, ms: i64) {
        for stream in &mut self.state.borrow_mut().streams {
            let AudioOutputState::Open(format) = stream.state else {
                continue;
            };
            if stream.dropped || stream.stalls {
                continue;
            }
            let due = u64::from(format.rate_hz) * ms as u64 / 1000;
            let left = stream.frames() - stream.played;
            stream.played += due.min(left);
            stream.starved += due - due.min(left);
        }
    }
}

impl AudioOutputSeam for FakeOutput {
    fn open(&mut self, audio_endpoint: &str, rate_hz: u32) -> Box<dyn AudioOutputStream> {
        assert_eq!(rate_hz, output_limits::SAMPLE_RATE_HZ);
        self.events.push(Event::OutputOpens(audio_endpoint.into()));
        let mut outputs = self.state.borrow_mut();
        let opens = outputs.opens.get(audio_endpoint).copied();
        let state = match opens.unwrap_or(Opens::With(FLOAT_STEREO)) {
            Opens::With(format) => AudioOutputState::Open(format),
            Opens::Missing => AudioOutputState::Missing,
            Opens::Refused => AudioOutputState::Refused,
            Opens::Waits => AudioOutputState::Opening,
        };
        outputs.streams.push(OutputStream {
            id: audio_endpoint.into(),
            dropped: false,
            state,
            data: Vec::new(),
            played: 0,
            stalls: false,
            drops: 0,
            starved: 0,
        });
        Box::new(OutputHandle {
            at: outputs.streams.len() - 1,
            output: self.clone(),
        })
    }
}

struct OutputHandle {
    at: usize,
    output: FakeOutput,
}

impl AudioOutputStream for OutputHandle {
    fn state(&mut self) -> AudioOutputState {
        self.output.at(self.at, |s| s.state)
    }

    fn write(&mut self, data: &[u8]) {
        self.output.at(self.at, |s| {
            let open = matches!(s.state, AudioOutputState::Open(_));
            assert!(open, "written to {} while {:?}", s.id, s.state);
            assert!(s.whole_frames(data.len()), "whole frames to {}", s.id);
            s.data.extend_from_slice(data);
        });
    }

    fn frames_played(&mut self) -> u64 {
        self.output.at(self.at, |s| s.played)
    }

    fn drop_unplayed(&mut self) {
        self.output.at(self.at, |s| {
            let played = s.played as usize * s.frame_bytes();
            s.data.truncate(played);
            s.drops += 1;
        });
    }
}

impl Drop for OutputHandle {
    fn drop(&mut self) {
        if let Ok(mut state) = self.output.state.try_borrow_mut() {
            state.streams[self.at].dropped = true;
        }
    }
}

/// What a sample is multiplied by at this level ('CL-009-06').
pub fn scale(drive_db: i64) -> f32 {
    (audio_drive::PLAYBACK_SCALE * 10_f64.powf(drive_db as f64 / 20.0)) as f32
}

/// Every sample was heard once, in its order and at this scale.
#[track_caller]
pub fn same(heard: &[f32], samples: &[f32], scale: f32) {
    assert_eq!(heard.len(), samples.len());
    for (n, (heard, sample)) in heard.iter().zip(samples).enumerate() {
        let off = (heard - sample * scale).abs();
        assert!(off < 1e-6, "sample {n}: {heard}, not {}", sample * scale);
    }
}

/// The peak of the tone of `hz` in the samples, by least squares.
pub fn peak_of(samples: &[f64], hz: f64) -> f64 {
    let (mut ss, mut sc, mut cc, mut xs, mut xc) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (n, x) in samples.iter().enumerate() {
        let turn = n as f64 * hz / f64::from(capture_stream::RATE_HZ) * std::f64::consts::TAU;
        let (s, c) = turn.sin_cos();
        ss += s * s;
        sc += s * c;
        cc += c * c;
        xs += x * s;
        xc += x * c;
    }
    let of = ss * cc - sc * sc;
    let a = (xs * cc - xc * sc) / of;
    let b = (xc * ss - xs * sc) / of;
    a.hypot(b)
}

/// Every frame written to the last opening, played or not, is silence on both channels.
pub fn only_silence_written(output: &FakeOutput) -> bool {
    output.last(|s| {
        let played = s.played;
        s.played = s.frames();
        let silent = [0, 1].iter().all(|c| s.heard(*c).iter().all(|x| *x == 0.0));
        s.played = played;
        silent
    })
}

// ---------------------------------------------------------------------------------------------
// The serial ports.

#[derive(Clone)]
pub struct FakePorts {
    pub list: Rc<RefCell<Result<Vec<PcSerialPort>, SerialPortsUnreadable>>>,
    reading: bool,
    events: Events,
}

impl FakePorts {
    /// The ports of these names, each with facts of its own.
    pub fn new(events: Events, names: &[&str]) -> FakePorts {
        FakePorts {
            list: Rc::new(RefCell::new(Ok(ports(names)))),
            reading: false,
            events,
        }
    }

    pub fn are(&self, names: &[&str]) {
        *self.list.borrow_mut() = Ok(ports(names));
    }
}

pub fn port(name: &str) -> PcSerialPort {
    PcSerialPort {
        name: name.into(),
        friendly_name: Some(format!("Serial port ({name})")),
        usb_vendor: Some("10C4".into()),
        usb_product: Some("EA60".into()),
        container: Some(format!("container of {name}")),
        usb_parent: Some(format!("parent of {name}")),
    }
}

pub fn ports(names: &[&str]) -> Vec<PcSerialPort> {
    names.iter().map(|name| port(name)).collect()
}

impl SerialPortsSeam for FakePorts {
    fn begin_reading(&mut self) {
        assert!(!self.reading, "a reading begun in another");
        self.reading = true;
        self.events.push(Event::PortsRead);
    }

    fn reading(&mut self) -> Option<Result<Vec<PcSerialPort>, SerialPortsUnreadable>> {
        if !mem::take(&mut self.reading) {
            return None;
        }
        Some(self.list.borrow().clone())
    }
}
