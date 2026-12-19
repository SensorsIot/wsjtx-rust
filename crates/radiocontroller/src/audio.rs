//! The CodeSeams to the AudioEndpoints of the PC: the carriers of SliceAudioLink and
//! TransmitterAudioLink on a radio through CAT.
//!
//! The fillers give what the PC gives, unjudged; the checks of the format and of the buffers are
//! the part's. Each stream runs on a thread of its own and no operation waits. A stream ends when
//! it is dropped.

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
}

/// What happened at an input AudioEndpoint.
#[derive(Debug, Clone, PartialEq)]
pub enum AudioInputEvent {
    /// It is open; the buffers follow.
    Opened(NativeFormat),
    /// One buffer.
    Buffer(NativeBuffer),
    /// It is missing or gone, or it is in use elsewhere; the stream has ended.
    Missing,
    /// It refused the format; the stream has ended.
    Refused,
}

/// The input AudioEndpoints of the PC.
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

/// The output AudioEndpoints of the PC.
pub trait AudioOutputSeam {
    /// Opens the AudioEndpoint of the id at `rate_hz`.
    fn open(&mut self, audio_endpoint: &str, rate_hz: u32) -> Box<dyn AudioOutputStream>;
}

/// One opening of an output AudioEndpoint.
pub trait AudioOutputStream {
    /// How it stands.
    fn state(&mut self) -> AudioOutputState;
    /// WstxRadioController::AudioFrames: the samples, mono on full scale 1, follow what was written
    /// before; each goes to every channel.
    fn write(&mut self, samples: &[f32]);
    /// The count of the frames written that have been played.
    fn frames_played(&mut self) -> u64;
    /// Drops what is written and not yet played, so that the audio ends now.
    fn drop_unplayed(&mut self);
}

/// The filler of AudioInputSeam and AudioOutputSeam on a Windows PC.
#[derive(Debug, Clone, Copy)]
pub struct WindowsAudio;

impl AudioInputSeam for WindowsAudio {
    fn open(&mut self, _audio_endpoint: &str) -> Box<dyn AudioInputStream> {
        todo!()
    }
}

impl AudioOutputSeam for WindowsAudio {
    fn open(&mut self, _audio_endpoint: &str, _rate_hz: u32) -> Box<dyn AudioOutputStream> {
        todo!()
    }
}
