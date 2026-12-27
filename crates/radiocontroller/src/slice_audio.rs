//! The slice audio made of AudioPackets: channel 0 at captureStream::RATE_HZ, with losses given as
//! gaps ('CL-008-02', 'CL-008-19') and tied to the PC clock ('CL-007-11').
//!
//! Output sample n stands at the input frame n * step / phases. Each is a windowed sinc centred at
//! that place, so the conversion shifts nothing in time.

use std::f64::consts::PI;

use wsjt_rust_receive::AudioBlock;

use crate::audio::AudioPacket;
use crate::limits::{capture_clock, capture_stream};

/// The attenuation the filter is made for, in dB: enough below the stopbandDb of the
/// captureStream, and with it a ripple far below its passbandRippleDb.
const FILTER_DB: f64 = 80.0;

/// The slice audio of one stream of packets.
pub(crate) struct SliceAudio {
    rate_hz: u32,
    filter: Filter,
    /// The stream since its last new start.
    run: Option<Run>,
    /// Packets were dropped before the next one.
    loss: bool,
}

/// All frames but `expected_first_frame` count from the first one of the new start, those of the
/// gaps with them.
struct Run {
    /// AudioPacket::first_frame of a packet that goes on from the one before.
    expected_first_frame: u64,
    /// The PC clock time of frame 0.
    tie_ms: f64,
    /// Channel 0 of the frames kept, the first of them `kept_from`, without a gap between them.
    kept: Vec<f32>,
    kept_from: u64,
    /// The frame to take next, and its time by the packet before.
    next_frame: u64,
    next_time_ms: f64,
    /// The output sample to make next, and the one after the last given.
    next_sample: u64,
    given: u64,
    new_start: bool,
}

impl SliceAudio {
    pub(crate) fn new(rate_hz: u32) -> Self {
        SliceAudio {
            rate_hz,
            filter: Filter::new(rate_hz),
            run: None,
            loss: false,
        }
    }

    pub(crate) fn rate_hz(&self) -> u32 {
        self.rate_hz
    }

    /// The next packet makes a new start.
    pub(crate) fn start_anew(&mut self) {
        self.run = None;
    }

    /// Packets were dropped before the next one, nobody knows how many.
    pub(crate) fn packets_lost(&mut self) {
        self.loss = true;
    }

    /// The blocks a packet gives. `now_ms` is the PC clock time at which it is taken.
    pub(crate) fn take(
        &mut self,
        packet: &AudioPacket,
        channels: usize,
        now_ms: f64,
    ) -> Vec<AudioBlock> {
        let frame_ms = 1000.0 / f64::from(self.rate_hz);
        let samples: Vec<f32> = packet
            .samples
            .chunks_exact(channels.max(1))
            .map(|frame| frame[0])
            .collect();
        if samples.is_empty() {
            return Vec::new();
        }
        let run = self.run.get_or_insert_with(|| {
            let time_ms = packet.arrival_time_ms.unwrap_or(now_ms);
            Run {
                expected_first_frame: packet.first_frame,
                tie_ms: time_ms,
                kept: Vec::new(),
                kept_from: 0,
                next_frame: 0,
                next_time_ms: time_ms,
                next_sample: 0,
                given: 0,
                new_start: true,
            }
        });
        // For the first packet of a run every rule finds it in place and time: no gap.
        let loss = std::mem::take(&mut self.loss)
            || packet.discontinuity
            || packet.first_frame < run.expected_first_frame;
        let late_ms = packet
            .arrival_time_ms
            .map_or(0.0, |arrival| arrival - run.next_time_ms);

        let mut blocks = Vec::new();
        let before_gap = run.next_frame;
        if packet.first_frame > run.expected_first_frame {
            run.give(&self.filter, true, &mut blocks);
            let gap = packet.first_frame - run.expected_first_frame;
            run.go_on_at(before_gap.saturating_add(gap), &self.filter);
        } else if loss && late_ms > capture_stream::GLITCH_TOLERANCE_MS as f64 {
            run.give(&self.filter, true, &mut blocks);
            let gap = (late_ms * f64::from(capture_stream::RATE_HZ) / 1000.0).round() as u64;
            // At 44100 Hz the gap is no whole number of frames. The frame is the one at or before
            // its end from which the next output sample is exactly `gap` further on.
            let end = before_gap.saturating_add(self.filter.place(gap).0);
            let (last, _) = self.filter.place(run.next_sample.saturating_add(gap));
            run.go_on_at(end.min(last), &self.filter);
        }
        let expected_time_ms = run.next_time_ms + (run.next_frame - before_gap) as f64 * frame_ms;
        let time_ms = packet.arrival_time_ms.unwrap_or(expected_time_ms);
        if packet.arrival_time_ms.is_some() {
            let moved = time_ms - (run.tie_ms + run.next_frame as f64 * frame_ms);
            if moved.abs() > capture_clock::REANCHOR_MS as f64 {
                run.tie_ms += moved;
            }
        }
        let frames = samples.len() as u64;
        run.expected_first_frame = packet.first_frame.saturating_add(frames);
        run.next_frame += frames;
        run.next_time_ms = time_ms + frames as f64 * frame_ms;
        run.kept.extend(samples);
        run.give(&self.filter, false, &mut blocks);
        blocks
    }
}

impl Run {
    /// Leaves out what lies before `frame`, once all of the frames before the gap is given.
    fn go_on_at(&mut self, frame: u64, filter: &Filter) {
        self.kept.clear();
        self.kept_from = frame;
        self.next_frame = frame;
        self.next_sample = self.next_sample.max(filter.first_sample_from(frame));
    }

    /// Makes every output sample whose input is there; with `to_end` also those whose place is
    /// there, with silence for what would follow.
    fn give(&mut self, filter: &Filter, to_end: bool, blocks: &mut Vec<AudioBlock>) {
        let first = self.next_sample;
        let mut samples = Vec::new();
        loop {
            let (frame, phase) = filter.place(self.next_sample);
            let needed = if to_end {
                frame + u64::from(phase > 0)
            } else {
                frame + filter.reach as u64
            };
            if needed >= self.next_frame {
                break;
            }
            samples.push(filter.sample(&self.kept, self.kept_from, frame, phase));
            self.next_sample += 1;
        }
        let (frame, _) = filter.place(self.next_sample);
        let unused = frame
            .saturating_sub(filter.reach as u64)
            .saturating_sub(self.kept_from);
        let unused = usize::try_from(unused).map_or(self.kept.len(), |n| n.min(self.kept.len()));
        self.kept.drain(..unused);
        self.kept_from += unused as u64;

        let mut at = first;
        for part in samples.chunks(capture_stream::BLOCK_SAMPLES_MAX) {
            blocks.push(AudioBlock {
                samples: part.to_vec(),
                first_sample_time_ms: self.tie_ms
                    + at as f64 * 1000.0 / f64::from(capture_stream::RATE_HZ),
                gap_samples: at - self.given,
                new_start: std::mem::take(&mut self.new_start),
            });
            at += part.len() as u64;
            self.given = at;
        }
    }
}

/// The low-pass filter from the packets' rate to captureStream::RATE_HZ.
struct Filter {
    /// An output sample stands `step / phases` input frames after the one before.
    step: u64,
    phases: u64,
    /// How many frames on each side of its place an output sample takes.
    reach: usize,
    /// For each phase the factors of the frames from `-reach` to `reach` around the place.
    factors: Vec<Vec<f32>>,
}

impl Filter {
    fn new(rate_hz: u32) -> Self {
        let divisor = u64::from(greatest_common_divisor(rate_hz, capture_stream::RATE_HZ));
        let step = u64::from(rate_hz) / divisor;
        let phases = u64::from(capture_stream::RATE_HZ) / divisor;
        let rate = f64::from(rate_hz);
        let pass = capture_stream::PASSBAND_HIGH_HZ as f64 / rate;
        let stop = capture_stream::STOPBAND_LOW_HZ as f64 / rate;
        // Kaiser's formulas for the length and the shape of the window.
        let taps = (FILTER_DB - 8.0) / (2.285 * 2.0 * PI * (stop - pass));
        let reach = (taps / 2.0).ceil() as usize + 1;
        let shape = 0.1102 * (FILTER_DB - 8.7);
        let cutoff = (pass + stop) / 2.0;
        let factor = |t: f64| {
            let window = 1.0 - (t / (reach as f64 + 1.0)).powi(2);
            2.0 * cutoff * sinc(2.0 * cutoff * t) * bessel_i0(shape * window.max(0.0).sqrt())
        };
        let factors = (0..phases)
            .map(|phase| {
                let place = phase as f64 / phases as f64;
                let row: Vec<f64> = (0..=2 * reach)
                    .map(|k| factor(k as f64 - reach as f64 - place))
                    .collect();
                // Each phase has the gain 1 at 0 Hz.
                let sum: f64 = row.iter().sum();
                row.into_iter().map(|f| (f / sum) as f32).collect()
            })
            .collect();
        Filter {
            step,
            phases,
            reach,
            factors,
        }
    }

    /// The frame at or before the place of an output sample, and its phase after that frame.
    fn place(&self, sample: u64) -> (u64, u64) {
        let at = u128::from(sample) * u128::from(self.step);
        let phases = u128::from(self.phases);
        (
            u64::try_from(at / phases).unwrap_or(u64::MAX / 2),
            (at % phases) as u64,
        )
    }

    /// The first output sample at or after the place of a frame.
    fn first_sample_from(&self, frame: u64) -> u64 {
        let at = u128::from(frame) * u128::from(self.phases);
        u64::try_from(at.div_ceil(u128::from(self.step))).unwrap_or(u64::MAX / 2)
    }

    fn sample(&self, kept: &[f32], kept_from: u64, frame: u64, phase: u64) -> f32 {
        let row = &self.factors[phase as usize];
        // The frame of row[0] is frame - reach; what lies outside the frames kept is silence.
        let before = (kept_from + self.reach as u64).saturating_sub(frame) as usize;
        let from = (frame + before as u64 - self.reach as u64 - kept_from) as usize;
        row.iter()
            .skip(before)
            .zip(kept.iter().skip(from))
            .map(|(f, x)| f * x)
            .sum()
    }
}

fn greatest_common_divisor(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        greatest_common_divisor(b, a % b)
    }
}

fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// The modified Bessel function of the first kind and order 0, by its series.
fn bessel_i0(x: f64) -> f64 {
    let quarter = x * x / 4.0;
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-15 {
        term *= quarter / (k * k);
        sum += term;
        k += 1.0;
    }
    sum
}
