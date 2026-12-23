//! An input AudioEndpoint that runs: its buffers come as its frames do, 10 ms in each step.

use wsjt_rust_radiocontroller::{capture_stream, AudioBlock, NativeBuffer, NativeFormat};

use super::sound::FLOAT_STEREO;
use super::{Setup, World, A, STEP_MS};

/// Samples of the slice audio in a millisecond.
pub const PER_MS: f64 = capture_stream::RATE_HZ as f64 / 1000.0;

pub struct Feed {
    pub w: World,
    pub format: NativeFormat,
    /// Channel 0 of a frame, by its place. Channel 1 is another sound.
    pub signal: fn(u64) -> f32,
    pub next_frame: u64,
    /// How much earlier than in step with the PC clock each buffer comes.
    pub early_ms: f64,
    /// The start of the capture, for World::since.
    mark: usize,
}

impl Feed {
    /// A linked shack whose input is open and has given nothing yet.
    #[track_caller]
    pub fn new(rate_hz: u32, signal: fn(u64) -> f32) -> Feed {
        let format = NativeFormat {
            rate_hz,
            ..FLOAT_STEREO
        };
        let mut w = World::new(Setup::cat());
        w.input.opens(super::IN, super::sound::Opens::With(format));
        w.link();
        assert!(w.audio_ready(A));
        let mark = w.mark();
        Feed {
            w,
            format,
            signal,
            next_frame: 0,
            early_ms: 0.0,
            mark,
        }
    }

    pub fn frames_of(&self, ms: i64) -> u64 {
        u64::from(self.format.rate_hz) * ms as u64 / 1000
    }

    /// The next frames, the first of which came so long before the call that gives them.
    pub fn next(&mut self, frames: usize, age_ms: f64) -> NativeBuffer {
        let first_frame = self.next_frame;
        self.next_frame += frames as u64;
        let frame = |n: u64| [(self.signal)(n), 0.9];
        let samples = (first_frame..self.next_frame).flat_map(frame);
        NativeBuffer {
            data: samples.flat_map(f32::to_le_bytes).collect(),
            frames,
            first_frame,
            age_ms: Some(age_ms + self.early_ms),
            silent: false,
            discontinuity: false,
        }
    }

    /// The 10 ms that end with the next step, changed so, and that step.
    pub fn step_with(&mut self, change: impl FnOnce(&mut NativeBuffer)) {
        let frames = self.frames_of(STEP_MS) as usize;
        let mut buffer = self.next(frames, STEP_MS as f64);
        change(&mut buffer);
        self.w.input.buffer(buffer);
        self.w.step();
    }

    pub fn run_ms(&mut self, ms: i64) {
        for _ in 0..ms / STEP_MS {
            self.step_with(|_| ());
        }
    }

    /// Time passes whose frames never come.
    pub fn lose_ms(&mut self, ms: i64) {
        self.next_frame += self.frames_of(ms);
        self.w.run_ms(ms);
    }

    pub fn blocks(&self) -> Vec<AudioBlock> {
        self.w.blocks(self.mark, A)
    }

    pub fn samples(&self) -> Vec<f32> {
        samples(&self.blocks())
    }
}

pub fn samples(blocks: &[AudioBlock]) -> Vec<f32> {
    blocks.iter().flat_map(|b| b.samples.clone()).collect()
}

pub fn new_starts(blocks: &[AudioBlock]) -> usize {
    blocks.iter().filter(|b| b.new_start).count()
}

pub fn gaps(blocks: &[AudioBlock]) -> u64 {
    blocks.iter().map(|b| b.gap_samples).sum()
}

/// How far the time of each block is from that of the first one plus the samples between.
pub fn moved_ms(blocks: &[AudioBlock]) -> Vec<f64> {
    let first = blocks[0].first_sample_time_ms;
    let mut place = 0;
    let moved = blocks.iter().map(|b| {
        place += b.gap_samples;
        let due = first + place as f64 / PER_MS;
        place += b.samples.len() as u64;
        b.first_sample_time_ms - due
    });
    moved.collect()
}
