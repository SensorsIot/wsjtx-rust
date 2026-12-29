//! The CodeSeams to the AudioEndpoints of the PC: the carriers of SliceAudioLink and
//! TransmitterAudioLink on a radio through CAT.
//!
//! The fillers give and take bytes in the AudioEndpoint's own format, unjudged; the check of the
//! format and the encoding of the samples are the part's. Each stream runs on a thread of its own
//! and no operation waits. A stream ends when it is dropped.

use wsjt_rust_shacktime::TimeOfDayMs;

use crate::limits::output_limits;

/// How a sample is written in a native buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleEncoding {
    /// Floating point, 32 bits.
    Float32,
    /// Integer, 16 bits.
    Pcm16,
    /// Integer, 24 bits in 3 bytes.
    Pcm24,
    /// Integer, 32 bits.
    Pcm32,
    /// Any other.
    Other,
}

/// The format in which an AudioEndpoint was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NativeFormat {
    /// The frames of a second.
    pub rate_hz: u32,
    /// The channels of a frame.
    pub channels: u16,
    /// How a sample is written.
    pub encoding: SampleEncoding,
}

/// One buffer of an input AudioEndpoint.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeBuffer {
    /// The bytes of its frames in the format of the stream.
    pub data: Vec<u8>,
    /// The count of its frames, also when it is silent.
    pub frames: usize,
    /// The place of its first frame in the stream, as the PC counts it.
    pub first_frame: u64,
    /// How long before the call that gives it its first frame came; none where the PC marks the
    /// time as wrong.
    pub age_ms: Option<f64>,
    /// The PC marks it as silent: whatever `data` holds, its AudioPacket carries a zero for every
    /// channel of each of its frames ('CL-008-14').
    pub silent: bool,
    /// The PC marks a break before it.
    pub discontinuity: bool,
    /// The program has lately read the AudioEndpoint so late that its buffer ran over: a break the PC
    /// marks here can be the program's own.
    pub read_late: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioPacket {
    /// samples: those of every channel of a frame, then those of the next frame, on full scale 1;
    /// zeros when it is silent.
    pub samples: Vec<f32>,
    pub first_frame: u64,
    pub arrival_time_ms: Option<f64>,
    pub silent: bool,
    pub discontinuity: bool,
}

/// The AudioPacket of a buffer of an open input AudioEndpoint, whose format was accepted
/// ('CL-008-14'); none for a buffer without frames. `now` is the time of day of the call that gave
/// the buffer.
pub fn audio_packet(
    format: NativeFormat,
    buffer: &NativeBuffer,
    now: TimeOfDayMs,
) -> Option<AudioPacket> {
    if buffer.frames == 0 {
        return None;
    }
    let count = buffer.frames * usize::from(format.channels);
    let mut samples = if buffer.silent {
        Vec::new()
    } else {
        decoded(format.encoding, &buffer.data)
    };
    samples.resize(count, 0.0);
    Some(AudioPacket {
        samples,
        first_frame: buffer.first_frame,
        arrival_time_ms: buffer.age_ms.map(|age| now.0 as f64 - age),
        silent: buffer.silent,
        discontinuity: buffer.discontinuity,
    })
}

const PCM16_SCALE: f64 = (1_i64 << 15) as f64;
const PCM24_SCALE: f64 = (1_i64 << 23) as f64;
const PCM32_SCALE: f64 = (1_i64 << 31) as f64;

fn decoded(encoding: SampleEncoding, data: &[u8]) -> Vec<f32> {
    let pcm = |value: i32, scale: f64| (f64::from(value) / scale) as f32;
    match encoding {
        SampleEncoding::Float32 => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect(),
        SampleEncoding::Pcm16 => data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| pcm(i32::from(i16::from_le_bytes([b[0], b[1]])), PCM16_SCALE))
            .collect(),
        // The three bytes stand at the top of 32 bits, so that the sign comes along.
        SampleEncoding::Pcm24 => data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|b| pcm(i32::from_le_bytes([0, b[0], b[1], b[2]]), PCM32_SCALE))
            .collect(),
        SampleEncoding::Pcm32 => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| pcm(i32::from_le_bytes([b[0], b[1], b[2], b[3]]), PCM32_SCALE))
            .collect(),
        SampleEncoding::Other => Vec::new(),
    }
}

/// Appends one sample as AudioOutputStream::write says.
pub(crate) fn encode(encoding: SampleEncoding, sample: f32, data: &mut Vec<u8>) {
    let pcm = |scale: f64| {
        (f64::from(sample) * scale)
            .round()
            .clamp(-scale, scale - 1.0)
    };
    match encoding {
        SampleEncoding::Float32 => data.extend(sample.to_le_bytes()),
        SampleEncoding::Pcm16 => data.extend((pcm(PCM16_SCALE) as i16).to_le_bytes()),
        SampleEncoding::Pcm24 => {
            data.extend(&(pcm(PCM24_SCALE) as i32).to_le_bytes()[..3]);
        }
        SampleEncoding::Pcm32 => data.extend((pcm(PCM32_SCALE) as i32).to_le_bytes()),
        SampleEncoding::Other => {}
    }
}

impl NativeFormat {
    /// The shack takes it for receive audio ('CL-008-14').
    pub(crate) fn accepted_for_input(&self) -> bool {
        matches!(self.rate_hz, 44_100 | 48_000) && self.frames_accepted()
    }

    /// The shack takes it for the audio of the transmitter ('CL-009-08').
    pub(crate) fn accepted_for_output(&self) -> bool {
        self.rate_hz == output_limits::SAMPLE_RATE_HZ && self.frames_accepted()
    }

    fn frames_accepted(&self) -> bool {
        matches!(self.channels, 1 | 2) && self.encoding != SampleEncoding::Other
    }
}

/// What happened at an input AudioEndpoint.
#[derive(Debug, Clone, PartialEq)]
pub enum AudioInputEvent {
    /// It is open; the buffers follow.
    Opened(NativeFormat),
    /// One buffer.
    Buffer(NativeBuffer),
    /// Buffers were dropped because no call took them within capture_stream::QUEUE_MS. It stands in
    /// their place, before the next buffer.
    BuffersLost,
    /// It is missing or gone, or it is in use elsewhere; the stream has ended.
    Missing,
    /// It refused the format; the stream has ended.
    Refused,
}

/// The input AudioEndpoints of the PC: the SoundDevice that carries the connection receiveAudio
/// (SliceAudioLink) to SliceTwin::audioPacketPort.
pub trait AudioInputSeam {
    /// Opens the AudioEndpoint of the id. How the opening went is the stream's first event.
    fn open(&mut self, audio_endpoint: &str) -> Box<dyn AudioInputStream>;
}

/// One opening of an input AudioEndpoint.
pub trait AudioInputStream {
    /// What happened since the last call, in order.
    fn events(&mut self) -> Vec<AudioInputEvent>;
}

/// The state of an output AudioEndpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioOutputState {
    /// It is being opened.
    Opening,
    /// It is open and plays what is written.
    Open(NativeFormat),
    /// It is missing or gone, or it is in use elsewhere.
    Missing,
    /// It refused the format.
    Refused,
}

/// The output AudioEndpoints of the PC: the SoundDevice that carries the connection transmitAudio
/// (TransmitterAudioLink) from TransmitterTwin::audioFramePort.
pub trait AudioOutputSeam {
    /// Opens the AudioEndpoint of the id at `rate_hz`.
    fn open(&mut self, audio_endpoint: &str, rate_hz: u32) -> Box<dyn AudioOutputStream>;
}

/// One opening of an output AudioEndpoint.
pub trait AudioOutputStream {
    /// How it stands.
    fn state(&mut self) -> AudioOutputState;
    /// WsjtRustRadioController::AudioFrames as the AudioEndpoint takes them: the bytes of whole
    /// frames in the format `state` gave with Open. They follow what was written before. The radio
    /// controller writes only while it is open.
    ///
    /// Float32 takes a sample as it is, on full scale 1. For Pcm16, Pcm24 and Pcm32 the sample is
    /// multiplied by 2^15, 2^23 or 2^31, rounded to the nearest integer, a half away from zero, and
    /// limited to the integers of the encoding: 1 gives the highest, -1 the lowest.
    fn write(&mut self, data: &[u8]);
    /// The count of the frames written that have been played.
    fn frames_played(&mut self) -> u64;
    /// Drops what is written and not yet played, so that the audio ends now.
    fn drop_unplayed(&mut self);
    /// The count of the breaks since the opening: the AudioEndpoint had nothing left to play while
    /// frames written before still waited to reach it. Nothing written, and a start after
    /// `drop_unplayed`, are none.
    fn breaks(&mut self) -> u64;
}

/// The filler of AudioInputSeam and AudioOutputSeam on a Windows PC.
#[derive(Debug, Clone, Copy)]
pub struct WindowsAudio;
