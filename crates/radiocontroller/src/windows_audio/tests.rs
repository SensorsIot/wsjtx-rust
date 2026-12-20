use std::time::Duration;

use super::*;

fn buffer(first_frame: u64) -> NativeBuffer {
    NativeBuffer {
        data: Vec::new(),
        frames: 1,
        first_frame,
        age_ms: None,
        silent: false,
        discontinuity: false,
    }
}

#[test]
fn buffers_not_taken_in_time_leave_one_mark_in_their_place() {
    let start = Instant::now();
    let at = |ms: i64| start + Duration::from_millis(u64::try_from(ms).unwrap_or(0));
    let queue = capture_stream::QUEUE_MS;
    let format = NativeFormat {
        rate_hz: 48_000,
        channels: 2,
        encoding: SampleEncoding::Float32,
    };
    let mut captured = Captured::default();
    captured
        .events
        .push_back((start, AudioInputEvent::Opened(format)));
    captured.buffer(at(0), buffer(0));
    captured.buffer(at(10), buffer(1));
    captured.buffer(at(queue), buffer(2));
    let shown = |captured: &Captured| -> Vec<Option<u64>> {
        captured
            .events
            .iter()
            .skip(1)
            .map(|(_, event)| match event {
                AudioInputEvent::Buffer(b) => Some(b.first_frame),
                AudioInputEvent::BuffersLost => None,
                other => panic!("{other:?}"),
            })
            .collect()
    };
    assert_eq!(shown(&captured), [Some(0), Some(1), Some(2)]);
    captured.buffer(at(queue + 1), buffer(3));
    assert_eq!(shown(&captured), [None, Some(1), Some(2), Some(3)]);
    captured.buffer(at(queue + 11), buffer(4));
    assert_eq!(shown(&captured), [None, Some(2), Some(3), Some(4)]);
    captured.buffer(at(3 * queue), buffer(5));
    assert_eq!(shown(&captured), [None, Some(5)]);
    assert!(matches!(captured.events[0].1, AudioInputEvent::Opened(_)));
}

#[test]
fn an_outputs_wait_for_the_event_lasts_at_most_one_period_of_the_audio_endpoint() {
    assert_eq!(wait_ms_of(100_000), 10);
    assert_eq!(wait_ms_of(30_001), 4);
    assert_eq!(wait_ms_of(0), 1);
    assert_eq!(wait_ms_of(-1), 1);
    assert_eq!(wait_ms_of(1_000_000), WAIT_MS);
    assert_eq!(wait_ms_of(10_000_000), WAIT_MS);
}

/// What the output's thread did to the AudioEndpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    Wait(u32),
    Write(usize),
    Stop,
    Reset,
    Start,
}

/// An AudioEndpoint that takes `space` frames at each round and has played `position`.
struct FakeRender {
    calls: Vec<Call>,
    position: u64,
    space: usize,
}

impl Render for FakeRender {
    fn wait(&mut self, ms: u32) {
        self.calls.push(Call::Wait(ms));
    }

    fn position(&mut self) -> Result<u64, Failed> {
        Ok(self.position)
    }

    fn space(&mut self) -> Result<usize, Failed> {
        Ok(self.space)
    }

    fn write(&mut self, frames: usize, data: &[u8]) -> Result<(), Failed> {
        assert_eq!(data.len(), frames * 4);
        self.calls.push(Call::Write(frames));
        Ok(())
    }

    fn stop(&mut self) -> Result<(), Failed> {
        self.calls.push(Call::Stop);
        Ok(())
    }

    fn reset(&mut self) -> Result<(), Failed> {
        self.position = 0;
        self.calls.push(Call::Reset);
        Ok(())
    }

    fn start(&mut self) -> Result<(), Failed> {
        self.calls.push(Call::Start);
        Ok(())
    }
}

fn stream() -> WindowsOutput {
    WindowsOutput(Arc::new(Mutex::new(Playing {
        state: AudioOutputState::Open(NativeFormat {
            rate_hz: 48_000,
            channels: 1,
            encoding: SampleEncoding::Float32,
        }),
        waits: VecDeque::new(),
        played: 0,
        drop: false,
        closed: false,
    })))
}

/// 50 ms of mono Float32 at 48 kHz.
const TONE_FRAMES: usize = 2400;

#[test]
fn after_a_drop_what_was_written_is_in_the_audio_endpoint_before_it_starts_and_follows_at_once() {
    let mut output = stream();
    let mut render = FakeRender {
        calls: Vec::new(),
        position: 480,
        space: 1920,
    };
    let mut pacing = Pacing::new(4, 10);
    assert!(pacing.round(&mut render, &output.0).unwrap());
    assert_eq!(output.frames_played(), 480);
    // The key: what was written ahead is dropped, and the tone written.
    output.drop_unplayed();
    assert_eq!(output.frames_played(), 480);
    output.write(&[0; TONE_FRAMES * 4]);
    render.calls.clear();
    assert!(pacing.round(&mut render, &output.0).unwrap());
    let restarted = [
        Call::Wait(10),
        Call::Stop,
        Call::Reset,
        Call::Write(1920),
        Call::Start,
    ];
    assert_eq!(render.calls, restarted);
    assert_eq!(output.frames_played(), 480);
    // The next round takes the rest without a wait, and counts on from the frames before.
    render.calls.clear();
    render.position = 96;
    assert!(pacing.round(&mut render, &output.0).unwrap());
    assert_eq!(render.calls, [Call::Write(TONE_FRAMES - 1920)]);
    assert_eq!(output.frames_played(), 480 + 96);
    // The round after waits again.
    render.calls.clear();
    assert!(pacing.round(&mut render, &output.0).unwrap());
    assert_eq!(render.calls, [Call::Wait(10)]);
}

/// The key comes between a round's look at the drop and its giving: what was written after the
/// drop was asked is not given before the reset, which would discard it, but after it, whole.
#[test]
fn what_is_written_after_a_drop_is_asked_is_given_only_after_the_reset() {
    let mut output = stream();
    let mut render = FakeRender {
        calls: Vec::new(),
        position: 480,
        space: 1920,
    };
    let mut pacing = Pacing::new(4, 10);
    output.drop_unplayed();
    output.write(&[0; TONE_FRAMES * 4]);
    pacing.give(&mut render, &output.0, 1920).unwrap();
    assert_eq!(render.calls, []);
    assert!(pacing.round(&mut render, &output.0).unwrap());
    let restarted = [
        Call::Wait(10),
        Call::Stop,
        Call::Reset,
        Call::Write(1920),
        Call::Start,
    ];
    assert_eq!(render.calls, restarted);
    render.calls.clear();
    assert!(pacing.round(&mut render, &output.0).unwrap());
    assert_eq!(render.calls, [Call::Write(TONE_FRAMES - 1920)]);
}

#[test]
fn a_drop_with_nothing_written_after_it_starts_the_audio_endpoint_empty() {
    let mut output = stream();
    let mut render = FakeRender {
        calls: Vec::new(),
        position: 0,
        space: 1920,
    };
    let mut pacing = Pacing::new(4, 10);
    output.drop_unplayed();
    assert!(pacing.round(&mut render, &output.0).unwrap());
    let restarted = [Call::Wait(10), Call::Stop, Call::Reset, Call::Start];
    assert_eq!(render.calls, restarted);
}

#[test]
fn a_closed_stream_ends_the_rounds() {
    let output = stream();
    let mut render = FakeRender {
        calls: Vec::new(),
        position: 0,
        space: 1920,
    };
    let mut pacing = Pacing::new(4, 10);
    let shared = Arc::clone(&output.0);
    drop(output);
    assert!(!pacing.round(&mut render, &shared).unwrap());
    assert_eq!(render.calls, [Call::Wait(10)]);
}

const NOWHERE: &str = "{0.0.1.00000000}.{00000000-0000-0000-0000-000000000000}";

fn wait_until(what: &str, mut there: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !there() {
        assert!(begun.elapsed() < Duration::from_secs(10), "{what}");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn an_audio_endpoint_the_pc_does_not_have_is_missing() {
    let mut input = AudioInputSeam::open(&mut WindowsAudio, NOWHERE);
    let mut events = Vec::new();
    wait_until("the input's end", || {
        events.extend(input.events());
        !events.is_empty()
    });
    assert_eq!(events, [AudioInputEvent::Missing]);
    let mut output = AudioOutputSeam::open(&mut WindowsAudio, NOWHERE, 48_000);
    wait_until("the output's end", || {
        output.state() != AudioOutputState::Opening
    });
    assert_eq!(output.state(), AudioOutputState::Missing);
}
