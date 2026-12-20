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
