//! The filler of the AudioEndpoints' seams by WASAPI in shared mode, in the AudioEndpoint's own
//! format. Each stream has a thread of its own, which ends when the stream is dropped; it wakes
//! with the AudioEndpoint's event, and without one at least every WAIT_MS, an output's thread at
//! least every period of its AudioEndpoint.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Instant;

use wasapi::{
    initialize_mta, AudioClient, AudioClock, Device, DeviceCollection, Direction, Handle,
    SampleType, StreamMode, WaveFormat,
};

use crate::audio::{
    AudioInputEvent, AudioInputSeam, AudioInputStream, AudioOutputSeam, AudioOutputState,
    AudioOutputStream, NativeBuffer, NativeFormat, SampleEncoding, WindowsAudio,
};
use crate::limits::capture_stream;

type Failed = Box<dyn std::error::Error>;

/// The longest wait for an AudioEndpoint's event, after which its state is asked.
const WAIT_MS: u32 = 100;

/// WASAPI counts times in units of 100 ns.
const UNITS_PER_MS: f64 = 10_000.0;

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    // What a panicked thread left is still whole: each change of it is one assignment or push.
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An AudioEndpoint opened and running.
struct Opened {
    client: AudioClient,
    event: Handle,
    format: NativeFormat,
    frame_bytes: usize,
    /// The period at which it takes and gives frames, in units of 100 ns.
    default_period_hns: i64,
}

fn open(audio_endpoint: &str, direction: Direction) -> Result<Opened, Failed> {
    initialize_mta().ok()?;
    let device = device_of(audio_endpoint, &direction)?;
    let mut client = device.get_iaudioclient()?;
    let format = client.get_mixformat()?;
    let (default_period, _) = client.get_device_period()?;
    let mode = StreamMode::EventsShared {
        autoconvert: false,
        buffer_duration_hns: 4 * default_period,
    };
    client.initialize_client(&format, &direction, &mode)?;
    let event = client.set_get_eventhandle()?;
    Ok(Opened {
        client,
        event,
        format: native_format(&format),
        frame_bytes: format.get_blockalign() as usize,
        default_period_hns: default_period,
    })
}

fn device_of(audio_endpoint: &str, direction: &Direction) -> Result<Device, Failed> {
    let active = DeviceCollection::new(direction)?;
    for index in 0..active.get_nbr_devices()? {
        let device = active.get_device_at_index(index)?;
        if device.get_id()? == audio_endpoint {
            return Ok(device);
        }
    }
    Err("no active AudioEndpoint has the id".into())
}

fn native_format(format: &WaveFormat) -> NativeFormat {
    let encoding = match (format.get_subformat(), format.get_bitspersample()) {
        (Ok(SampleType::Float), 32) => SampleEncoding::Float32,
        (Ok(SampleType::Int), 16) => SampleEncoding::Pcm16,
        (Ok(SampleType::Int), 24) => SampleEncoding::Pcm24,
        (Ok(SampleType::Int), 32) => SampleEncoding::Pcm32,
        _ => SampleEncoding::Other,
    };
    NativeFormat {
        rate_hz: format.get_samplespersec(),
        channels: format.get_nchannels(),
        encoding,
    }
}

// The input.

#[derive(Default)]
struct Captured {
    events: VecDeque<(Instant, AudioInputEvent)>,
    closed: bool,
}

impl Captured {
    /// Adds a buffer and drops those that waited longer than captureStream::QUEUE_MS.
    fn buffer(&mut self, now: Instant, buffer: NativeBuffer) {
        let waited = |since: &Instant| {
            now.saturating_duration_since(*since).as_millis() > capture_stream::QUEUE_MS as u128
        };
        let before = self.events.len();
        let mut first_buffer = None;
        let mut index = 0;
        self.events.retain(|(since, event)| {
            let old = match event {
                AudioInputEvent::Buffer(_) => waited(since),
                // It is put in again in front of the first buffer that stays.
                AudioInputEvent::BuffersLost => true,
                _ => false,
            };
            if !old {
                if matches!(event, AudioInputEvent::Buffer(_)) && first_buffer.is_none() {
                    first_buffer = Some(index);
                }
                index += 1;
            }
            !old
        });
        if self.events.len() < before {
            let place = first_buffer.unwrap_or(self.events.len());
            self.events
                .insert(place, (now, AudioInputEvent::BuffersLost));
        }
        self.events
            .push_back((now, AudioInputEvent::Buffer(buffer)));
    }
}

struct WindowsInput(Arc<Mutex<Captured>>);

impl AudioInputSeam for WindowsAudio {
    fn open(&mut self, audio_endpoint: &str) -> Box<dyn AudioInputStream> {
        let shared = Arc::new(Mutex::new(Captured::default()));
        let (captured, audio_endpoint) = (Arc::clone(&shared), audio_endpoint.to_owned());
        let begun = thread::Builder::new()
            .name("audio-input".to_owned())
            .spawn(move || {
                if capture(&audio_endpoint, &captured).is_err() {
                    let now = Instant::now();
                    lock(&captured)
                        .events
                        .push_back((now, AudioInputEvent::Missing));
                }
            });
        if begun.is_err() {
            let now = Instant::now();
            lock(&shared)
                .events
                .push_back((now, AudioInputEvent::Missing));
        }
        Box::new(WindowsInput(shared))
    }
}

impl AudioInputStream for WindowsInput {
    fn events(&mut self) -> Vec<AudioInputEvent> {
        let events = std::mem::take(&mut lock(&self.0).events);
        events
            .into_iter()
            .map(|(since, mut event)| {
                if let AudioInputEvent::Buffer(buffer) = &mut event {
                    buffer.age_ms = buffer
                        .age_ms
                        .map(|age| age + since.elapsed().as_secs_f64() * 1000.0);
                }
                event
            })
            .collect()
    }
}

impl Drop for WindowsInput {
    fn drop(&mut self) {
        lock(&self.0).closed = true;
    }
}

/// The PC's counter by which WASAPI gives the time of a buffer, read against Instant.
struct CounterClock {
    begun: Instant,
    /// The least time, in ms, by which `begun.elapsed()` lies after the counter. A reading of the
    /// counter can be late and never early, so the least one is the nearest.
    ahead_ms: Option<f64>,
}

impl CounterClock {
    fn read(&mut self, clock: &AudioClock) -> Result<(), Failed> {
        let (_, counter) = clock.get_position()?;
        if counter > 0 {
            let ahead = self.now_ms() - counter as f64 / UNITS_PER_MS;
            self.ahead_ms = Some(self.ahead_ms.map_or(ahead, |least| least.min(ahead)));
        }
        Ok(())
    }

    fn now_ms(&self) -> f64 {
        self.begun.elapsed().as_secs_f64() * 1000.0
    }

    /// How long ago the counter had this value.
    fn age_ms(&self, counter: u64) -> Option<f64> {
        Some(self.now_ms() - self.ahead_ms? - counter as f64 / UNITS_PER_MS)
    }
}

/// Runs until the stream is closed; an error is an AudioEndpoint missing or lost.
fn capture(audio_endpoint: &str, captured: &Mutex<Captured>) -> Result<(), Failed> {
    let opened = open(audio_endpoint, Direction::Capture)?;
    let buffers = opened.client.get_audiocaptureclient()?;
    let clock = opened.client.get_audioclock()?;
    let mut counter = CounterClock {
        begun: Instant::now(),
        ahead_ms: None,
    };
    opened.client.start_stream()?;
    let now = Instant::now();
    lock(captured)
        .events
        .push_back((now, AudioInputEvent::Opened(opened.format)));
    while !lock(captured).closed {
        if opened.event.wait_for_event(WAIT_MS).is_err() {
            // No buffer came: the AudioEndpoint stays open unless it says that it is gone.
            opened.client.get_current_padding()?;
        }
        counter.read(&clock)?;
        while let Some(frames) = buffers.get_next_packet_size()?.filter(|frames| *frames > 0) {
            let mut data = vec![0; frames as usize * opened.frame_bytes];
            let (frames, info) = buffers.read_from_device(&mut data)?;
            data.truncate(frames as usize * opened.frame_bytes);
            let now = Instant::now();
            let buffer = NativeBuffer {
                data,
                frames: frames as usize,
                first_frame: info.index,
                age_ms: if info.flags.timestamp_error {
                    None
                } else {
                    counter.age_ms(info.timestamp)
                },
                silent: info.flags.silent,
                discontinuity: info.flags.data_discontinuity,
            };
            lock(captured).buffer(now, buffer);
        }
    }
    opened.client.stop_stream()?;
    Ok(())
}

// The output.

struct Playing {
    state: AudioOutputState,
    /// What is written and not yet given to the AudioEndpoint.
    waits: VecDeque<u8>,
    /// The frames played, as of the thread's last round.
    played: u64,
    /// What the AudioEndpoint still holds is to be dropped; `played` stands meanwhile.
    drop: bool,
    closed: bool,
}

struct WindowsOutput(Arc<Mutex<Playing>>);

impl AudioOutputSeam for WindowsAudio {
    fn open(&mut self, audio_endpoint: &str, _rate_hz: u32) -> Box<dyn AudioOutputStream> {
        // In shared mode an AudioEndpoint has one rate, its own; the radio controller judges it.
        let shared = Arc::new(Mutex::new(Playing {
            state: AudioOutputState::Opening,
            waits: VecDeque::new(),
            played: 0,
            drop: false,
            closed: false,
        }));
        let (playing, audio_endpoint) = (Arc::clone(&shared), audio_endpoint.to_owned());
        let begun = thread::Builder::new()
            .name("audio-output".to_owned())
            .spawn(move || {
                if play(&audio_endpoint, &playing).is_err() {
                    lock(&playing).state = AudioOutputState::Missing;
                }
            });
        if begun.is_err() {
            lock(&shared).state = AudioOutputState::Missing;
        }
        Box::new(WindowsOutput(shared))
    }
}

impl AudioOutputStream for WindowsOutput {
    fn state(&mut self) -> AudioOutputState {
        lock(&self.0).state
    }

    fn write(&mut self, data: &[u8]) {
        lock(&self.0).waits.extend(data);
    }

    fn frames_played(&mut self) -> u64 {
        lock(&self.0).played
    }

    fn drop_unplayed(&mut self) {
        let mut playing = lock(&self.0);
        playing.waits.clear();
        playing.drop = true;
    }
}

impl Drop for WindowsOutput {
    fn drop(&mut self) {
        let mut playing = lock(&self.0);
        playing.waits.clear();
        playing.closed = true;
    }
}

/// What the output's thread asks of a running AudioEndpoint.
trait Render {
    /// Waits for the AudioEndpoint's event, at most `ms`.
    fn wait(&mut self, ms: u32);
    /// The frames it has played since it was started or reset.
    fn position(&mut self) -> Result<u64, Failed>;
    /// The frames it takes now.
    fn space(&mut self) -> Result<usize, Failed>;
    fn write(&mut self, frames: usize, data: &[u8]) -> Result<(), Failed>;
    fn stop(&mut self) -> Result<(), Failed>;
    /// Drops what it holds and sets its position to 0.
    fn reset(&mut self) -> Result<(), Failed>;
    fn start(&mut self) -> Result<(), Failed>;
}

struct WasapiRender<'a> {
    opened: &'a Opened,
    frames: wasapi::AudioRenderClient,
    clock: AudioClock,
    frequency: u64,
}

impl Render for WasapiRender<'_> {
    fn wait(&mut self, ms: u32) {
        // Without an event the calls that follow still tell whether the AudioEndpoint is gone.
        let _ = self.opened.event.wait_for_event(ms);
    }

    fn position(&mut self) -> Result<u64, Failed> {
        let position = self.clock.get_position()?.0;
        let rate = u64::from(self.opened.format.rate_hz);
        let here = u128::from(position) * u128::from(rate) / u128::from(self.frequency);
        Ok(u64::try_from(here).unwrap_or(0))
    }

    fn space(&mut self) -> Result<usize, Failed> {
        Ok(self.opened.client.get_available_space_in_frames()? as usize)
    }

    fn write(&mut self, frames: usize, data: &[u8]) -> Result<(), Failed> {
        Ok(self.frames.write_to_device(frames, data, None)?)
    }

    fn stop(&mut self) -> Result<(), Failed> {
        Ok(self.opened.client.stop_stream()?)
    }

    fn reset(&mut self) -> Result<(), Failed> {
        Ok(self.opened.client.reset_stream()?)
    }

    fn start(&mut self) -> Result<(), Failed> {
        Ok(self.opened.client.start_stream()?)
    }
}

/// The longest wait of an output's thread for the event: one period of the AudioEndpoint, so
/// that what is written reaches it in time also where its event does not come.
fn wait_ms_of(default_period_hns: i64) -> u32 {
    let ms = (default_period_hns.max(0) as f64 / UNITS_PER_MS).ceil() as u32;
    ms.clamp(1, WAIT_MS)
}

/// The output's thread from round to round.
struct Pacing {
    frame_bytes: usize,
    wait_ms: u32,
    /// `played` when the AudioEndpoint's position was 0.
    played_before: u64,
    /// The next round waits for the event first.
    waits: bool,
}

impl Pacing {
    fn new(frame_bytes: usize, wait_ms: u32) -> Self {
        Pacing {
            frame_bytes: frame_bytes.max(1),
            wait_ms,
            played_before: 0,
            waits: true,
        }
    }

    /// One round; false once the stream is closed.
    fn round(
        &mut self,
        render: &mut impl Render,
        playing: &Mutex<Playing>,
    ) -> Result<bool, Failed> {
        if std::mem::replace(&mut self.waits, true) {
            render.wait(self.wait_ms);
        }
        let position = render.position()?;
        let space = render.space()?;
        let mut shared = lock(playing);
        if shared.closed {
            return Ok(false);
        }
        if shared.drop {
            shared.drop = false;
            self.played_before = shared.played;
            drop(shared);
            render.stop()?;
            render.reset()?;
            // What was written after the drop is in the AudioEndpoint before it starts, and the
            // next round follows at once: it neither starts empty nor waits for an event that an
            // AudioEndpoint started empty may not give.
            let space = render.space()?;
            self.give(render, playing, space)?;
            render.start()?;
            self.waits = false;
            return Ok(true);
        }
        shared.played = self.played_before + position;
        drop(shared);
        self.give(render, playing, space)?;
        Ok(true)
    }

    /// Gives the AudioEndpoint what waits, as far as it takes it.
    fn give(
        &self,
        render: &mut impl Render,
        playing: &Mutex<Playing>,
        space: usize,
    ) -> Result<(), Failed> {
        let mut shared = lock(playing);
        // What was written after a drop was asked waits for the round that drops: given now, the
        // drop's reset would discard it, and the audio would begin later than its first sample.
        if shared.drop {
            return Ok(());
        }
        let count = space.min(shared.waits.len() / self.frame_bytes);
        let data: Vec<u8> = shared.waits.drain(..count * self.frame_bytes).collect();
        drop(shared);
        if count > 0 {
            render.write(count, &data)?;
        }
        Ok(())
    }
}

/// Runs until the stream is closed; an error is an AudioEndpoint missing or lost.
fn play(audio_endpoint: &str, playing: &Mutex<Playing>) -> Result<(), Failed> {
    let opened = open(audio_endpoint, Direction::Render)?;
    let clock = opened.client.get_audioclock()?;
    let mut render = WasapiRender {
        frames: opened.client.get_audiorenderclient()?,
        frequency: clock.get_frequency()?.max(1),
        clock,
        opened: &opened,
    };
    let mut pacing = Pacing::new(opened.frame_bytes, wait_ms_of(opened.default_period_hns));
    render.start()?;
    lock(playing).state = AudioOutputState::Open(opened.format);
    while pacing.round(&mut render, playing)? {}
    render.stop()?;
    render.reset()?;
    Ok(())
}

#[cfg(test)]
mod tests;
