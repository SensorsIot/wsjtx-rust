//! The PC's AudioEndpoints at AudioInputSeam and AudioOutputSeam, which open in Float32 with two
//! channels, and its serial ports at SerialPortsSeam.

use std::cell::{Cell, RefCell};
use std::mem;
use std::rc::Rc;

use wsjt_rust_radiocontroller::{
    output_limits, AudioInputEvent, AudioInputSeam, AudioInputStream, AudioOutputSeam,
    AudioOutputState, AudioOutputStream, NativeFormat, PcSerialPort, SampleEncoding,
    SerialPortsSeam, SerialPortsUnreadable,
};

use super::{Event, Events};

pub const FLOAT_STEREO: NativeFormat = NativeFormat {
    rate_hz: 48_000,
    channels: 2,
    encoding: SampleEncoding::Float32,
};

/// The bytes of a frame of FLOAT_STEREO.
const FRAME_BYTES: usize = 8;

// ---------------------------------------------------------------------------------------------
// Input.

/// A clone is the same AudioEndpoint.
#[derive(Clone)]
pub struct FakeInput {
    /// It is not there, by `goes`.
    missing: Rc<Cell<bool>>,
    /// How often it went away. A stream opened before that has ended.
    losses: Rc<Cell<u64>>,
    events: Events,
}

impl FakeInput {
    pub fn new(events: Events) -> FakeInput {
        FakeInput {
            missing: Rc::default(),
            losses: Rc::default(),
            events,
        }
    }

    /// The SoundDevice leaves the PC: its open stream ends, and none can be opened.
    pub fn goes(&self) {
        self.losses.set(self.losses.get() + 1);
        self.missing.set(true);
    }

    /// The SoundDevice is there again, for the next opening.
    pub fn comes(&self) {
        self.missing.set(false);
    }
}

impl AudioInputSeam for FakeInput {
    fn open(&mut self, audio_endpoint: &str) -> Box<dyn AudioInputStream> {
        self.events.push(Event::InputOpens(audio_endpoint.into()));
        let first = if self.missing.get() {
            AudioInputEvent::Missing
        } else {
            AudioInputEvent::Opened(FLOAT_STEREO)
        };
        Box::new(InputHandle {
            to_give: vec![first],
            opened_after: self.losses.get(),
            input: self.clone(),
        })
    }
}

struct InputHandle {
    /// The events it has not given yet.
    to_give: Vec<AudioInputEvent>,
    /// `losses` at its last look.
    opened_after: u64,
    input: FakeInput,
}

impl AudioInputStream for InputHandle {
    fn events(&mut self) -> Vec<AudioInputEvent> {
        let losses = self.input.losses.get();
        if mem::replace(&mut self.opened_after, losses) != losses {
            self.to_give.push(AudioInputEvent::Missing);
        }
        mem::take(&mut self.to_give)
    }
}

// ---------------------------------------------------------------------------------------------
// Output.

pub struct OutputStream {
    id: String,
    dropped: bool,
    /// The bytes written and not dropped before they played.
    data: Vec<u8>,
    played: u64,
    /// The frames of them that the last `plays` played.
    last_played: u64,
    /// Its SoundDevice went away: it plays nothing more.
    gone: bool,
    /// The frames of silence the AudioEndpoint itself played because none was there.
    pub starved: u64,
    /// The breaks it has told ('AudioOutputStream::breaks'), which the test counts up.
    pub breaks: u64,
}

impl OutputStream {
    /// The frames it has been given and not dropped.
    fn frames(&self) -> u64 {
        (self.data.len() / FRAME_BYTES) as u64
    }

    /// Whether the last `plays` played anything but silence.
    fn sounded(&self) -> bool {
        // Compared as a whole, since the tests are not optimized.
        const SILENCE: &[u8] = &[0; 4096];
        let last = (self.played - self.last_played) as usize..self.played as usize;
        let mut last = self.data[last.start * FRAME_BYTES..last.end * FRAME_BYTES].chunks(4096);
        !self.dropped && last.any(|part| *part != SILENCE[..part.len()])
    }

    /// The Float32 samples of one channel of the frames it has played.
    pub fn heard(&self, channel: usize) -> Vec<f32> {
        let frames = self
            .data
            .as_chunks::<FRAME_BYTES>()
            .0
            .iter()
            .take(self.played as usize);
        frames
            .map(|f| {
                let at = channel * 4;
                f32::from_le_bytes(f[at..at + 4].try_into().expect("4 bytes"))
            })
            .collect()
    }
}

#[derive(Clone)]
pub struct FakeOutput {
    streams: Rc<RefCell<Vec<OutputStream>>>,
    /// The SoundDevice is not there, by `goes`.
    missing: Rc<Cell<bool>>,
    events: Events,
}

impl FakeOutput {
    pub fn new(events: Events) -> FakeOutput {
        FakeOutput {
            streams: Rc::default(),
            missing: Rc::default(),
            events,
        }
    }

    /// The SoundDevice leaves the PC: its open streams play nothing more, and none can be opened.
    pub fn goes(&self) {
        self.missing.set(true);
        for stream in self.streams.borrow_mut().iter_mut() {
            stream.gone = true;
            stream.last_played = 0;
        }
    }

    /// The SoundDevice is there again, for the next opening.
    pub fn comes(&self) {
        self.missing.set(false);
    }

    /// Whether anything but silence sounded in the last `plays`, without a copy of what did.
    pub fn sounded(&self) -> bool {
        self.streams.borrow().iter().any(OutputStream::sounded)
    }

    /// The last opening, also when it was dropped since.
    pub fn last<T>(&self, of: impl FnOnce(&mut OutputStream) -> T) -> T {
        let mut streams = self.streams.borrow_mut();
        of(streams.last_mut().expect("an opening"))
    }

    fn at<T>(&self, opening: usize, of: impl FnOnce(&mut OutputStream) -> T) -> T {
        of(&mut self.streams.borrow_mut()[opening])
    }

    /// The time goes on: every open AudioEndpoint plays what it has.
    pub fn plays(&self, ms: i64) {
        for stream in self.streams.borrow_mut().iter_mut() {
            if stream.dropped || stream.gone {
                continue;
            }
            let due = u64::from(FLOAT_STEREO.rate_hz) * ms as u64 / 1000;
            let left = stream.frames() - stream.played;
            stream.last_played = due.min(left);
            stream.played += due.min(left);
            stream.starved += due - due.min(left);
        }
    }
}

impl AudioOutputSeam for FakeOutput {
    fn open(&mut self, audio_endpoint: &str, rate_hz: u32) -> Box<dyn AudioOutputStream> {
        assert_eq!(rate_hz, output_limits::SAMPLE_RATE_HZ);
        self.events.push(Event::OutputOpens(audio_endpoint.into()));
        let mut streams = self.streams.borrow_mut();
        streams.push(OutputStream {
            id: audio_endpoint.into(),
            dropped: false,
            data: Vec::new(),
            played: 0,
            last_played: 0,
            gone: self.missing.get(),
            starved: 0,
            breaks: 0,
        });
        Box::new(OutputHandle {
            at: streams.len() - 1,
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
        if self.output.at(self.at, |s| s.gone) {
            AudioOutputState::Missing
        } else {
            AudioOutputState::Open(FLOAT_STEREO)
        }
    }

    fn write(&mut self, data: &[u8]) {
        self.output.at(self.at, |s| {
            let whole = data.len().is_multiple_of(FRAME_BYTES);
            assert!(whole, "whole frames to {}", s.id);
            s.data.extend_from_slice(data);
        });
    }

    fn frames_played(&mut self) -> u64 {
        self.output.at(self.at, |s| s.played)
    }

    fn drop_unplayed(&mut self) {
        self.output.at(self.at, |s| {
            let played = s.played as usize * FRAME_BYTES;
            s.data.truncate(played);
        });
    }

    fn breaks(&mut self) -> u64 {
        self.output.at(self.at, |s| s.breaks)
    }
}

impl Drop for OutputHandle {
    fn drop(&mut self) {
        if let Ok(mut streams) = self.output.streams.try_borrow_mut() {
            streams[self.at].dropped = true;
        }
    }
}

/// What a sample is multiplied by at this level, 0 dB being full scale ('CL-009-06').
pub fn scale(drive_db: i64) -> f32 {
    10_f64.powf(drive_db as f64 / 20.0) as f32
}

// ---------------------------------------------------------------------------------------------
// The serial ports.

/// A clone has the same list.
#[derive(Clone)]
pub struct FakePorts {
    list: Rc<RefCell<Vec<PcSerialPort>>>,
    /// When the reading begun ends.
    reading: Option<i64>,
    /// The time of a reading.
    reading_ms: Rc<Cell<i64>>,
    events: Events,
}

impl FakePorts {
    /// The ports of these names, each with facts of its own.
    pub fn new(events: Events, names: &[&str]) -> FakePorts {
        let list = names.iter().map(|name| port(name)).collect();
        FakePorts {
            list: Rc::new(RefCell::new(list)),
            reading: None,
            reading_ms: Rc::default(),
            events,
        }
    }

    /// Each reading from now on takes this time, in place of none.
    pub fn takes(&self, reading_ms: i64) {
        self.reading_ms.set(reading_ms);
    }

    /// The port leaves the PC's list.
    pub fn goes(&self, name: &str) {
        self.list.borrow_mut().retain(|p| p.name != name);
    }

    /// The PC lists the port as the last one, with the facts `port` gives it.
    pub fn comes(&self, name: &str) {
        self.goes(name);
        self.list.borrow_mut().push(port(name));
    }
}

fn port(name: &str) -> PcSerialPort {
    PcSerialPort {
        name: name.into(),
        friendly_name: Some(format!("Serial port ({name})")),
        usb_vendor: Some("10C4".into()),
        usb_product: Some("EA60".into()),
        container: Some(format!("container of {name}")),
        usb_parent: Some(format!("parent of {name}")),
    }
}

impl SerialPortsSeam for FakePorts {
    fn begin_reading(&mut self) {
        assert!(self.reading.is_none(), "a reading begun in another");
        self.reading = Some(self.events.clock.passed_ms() + self.reading_ms.get());
        self.events.push(Event::PortsRead);
    }

    fn reading(&mut self) -> Option<Result<Vec<PcSerialPort>, SerialPortsUnreadable>> {
        let now = self.events.clock.passed_ms();
        self.reading.take_if(|ends_at| *ends_at <= now)?;
        Some(Ok(self.list.borrow().clone()))
    }
}
