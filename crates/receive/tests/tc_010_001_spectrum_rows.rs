//! TC-010-001: the spectrum rows and the detailed spectrum rows of the slice audio (CL-006-03).
//!
//! The expected levels are computed here from the words of CL-006-03 (common/spectrum.rs). A level
//! that lies within EDGE of a rounding edge may be rounded either way.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::signal::*;
use common::spectrum::{flattened, round, Rows, LEVELS, ROW, TRANSFORM};
use common::*;
use wsjt_rust_receive::OperatingMode::{Ft4, Ft8};
use wsjt_rust_receive::{DetailedSpectrumRow, SpectrumRow};

/// What single precision leaves of a level in dB.
const EDGE: f64 = 0.01;

/// The detailed rows of this much audio without a break.
fn firsts(from: usize, samples: usize) -> Vec<usize> {
    (from.div_ceil(ROW)..)
        .map(|n| n * ROW)
        .take_while(|first| first + TRANSFORM <= from + samples)
        .collect()
}

fn given(rows: &[DetailedSpectrumRow]) -> Vec<usize> {
    rows.iter().map(|r| r.first_sample as usize).collect()
}

fn near_an_edge(level: f64, within: f64) -> bool {
    let halves = level + 0.5;
    (halves - halves.round()).abs() < within
}

/// Each level given is the expected one, rounded and limited.
#[track_caller]
fn assert_levels(given: &[u8], expected: &[f64]) {
    for (k, (given, expected)) in given.iter().zip(expected).enumerate() {
        let rounded = |x: f64| round(x).clamp(0, 120) as u8;
        assert!(
            (rounded(expected - EDGE)..=rounded(expected + EDGE)).contains(given),
            "level {k} is {given} for {expected}"
        );
    }
}

// Proves: TC-010-001-P
#[test]
fn rows_are_flattened_as_the_wide_graph_flattens_them() {
    let mut b = Bench::at_t0(|w| w.flatten = true);
    let audio = noise(samples_of_ms(10_000), 1);
    b.feed(&audio);
    let rows = b.detailed_rows();
    assert_eq!(given(&rows), firsts(0, audio.len()));
    let reference = Rows::new();
    let mut compared = 0;
    for row in &rows {
        // A level that could be rounded either way would move the whole fit.
        let exact = reference.exact(&audio, row.first_sample as usize);
        if exact.iter().any(|l| near_an_edge(*l, 0.0005)) {
            continue;
        }
        compared += 1;
        let levels = reference.levels(&audio, row.first_sample as usize);
        assert_levels(&row.levels, &flattened(&levels));
    }
    assert!(compared > 0, "no row of this noise is off the edges");
}

// Factor: flatten=false
// Proves: TC-010-001-P
#[test]
fn rows_give_the_level_of_each_bin_in_their_order() {
    let mut b = Bench::at_t0(|_| ());
    let audio = noise(samples_of_ms(5000), 2);
    b.feed(&audio);
    let rows = b.detailed_rows();
    assert_eq!(given(&rows), firsts(0, audio.len()));
    let reference = Rows::new();
    for row in &rows {
        assert!(!row.transmit_period);
        let first = row.first_sample as usize;
        assert_levels(&row.levels, &reference.exact(&audio, first));
    }
    let seconds: Vec<u64> = b.rows().iter().map(|r| r.first_sample).collect();
    let whole: Vec<u64> = (0..).map(|n| n * RATE as u64).take(seconds.len()).collect();
    assert_eq!(seconds, whole);
    assert!((4..=5).contains(&seconds.len()), "{seconds:?}");
}

// Factor: flatten=false, a steady sine on a bin, one between two bins, and a constant value, the
// bin at 0 Hz; from the requirement
// Proves: TC-010-001-E
#[test]
fn steady_sine_on_a_bin_reads_its_level_in_both_rows() {
    const SECOND: usize = RATE;
    let bin_hz = RATE as f64 / TRANSFORM as f64;
    let reference = Rows::new();
    let rows_of = |audio: &[f32]| {
        let mut b = Bench::at_t0(|_| ());
        b.feed(audio);
        for row in b.detailed_rows() {
            let expected = reference.exact(audio, row.first_sample as usize);
            for (k, (level, expected)) in row.levels.iter().zip(expected).enumerate() {
                // 80 dB and more below the sine, single precision leaves no exact level.
                if expected < 20.0 {
                    assert!(*level <= 21, "level {k} is {level} for {expected}");
                } else {
                    assert_levels(&[*level], &[expected]);
                }
            }
        }
        (b.detailed_rows()[0].clone(), b.rows()[0].clone())
    };
    let sine = |hz: f64| {
        let mut mix = Mix::silence(3 * SECOND);
        mix.add_sine(hz, 0.1);
        mix.audio()
    };

    // 0.1 of full scale is -20 dBFS.
    let (detailed, row): (DetailedSpectrumRow, SpectrumRow) = rows_of(&sine(1500.0));
    assert_eq!((detailed.levels[512], row.levels[64]), (100, 100));
    assert_eq!(1500.0 / bin_hz, 512.0);

    let (between, _) = rows_of(&sine(1500.0 + bin_hz / 2.0));
    assert_eq!(between.levels[512], between.levels[513]);
    assert!(between.levels[512] < 100);

    // A sine's mirror image is left out, and the bin at 0 Hz has none: twice the value.
    let (detailed, row) = rows_of(&vec![0.05; 3 * SECOND]);
    assert_eq!((detailed.levels[0], row.levels[0]), (100, 100));
}

// Factor: flatten=false, silence and a value beyond the highest level; from the requirement
// Proves: TC-010-001-E
#[test]
fn levels_are_limited_to_0_and_120() {
    for (value, level) in [(0.0, 0), (0.99, 120)] {
        let mut b = Bench::at_t0(|_| ());
        b.feed(&vec![value; samples_of_ms(3000)]);
        let detailed = &b.detailed_rows()[0];
        assert_eq!(detailed.levels[0], level);
        assert_eq!(b.rows()[0].levels[0], level);
        if value == 0.0 {
            assert_eq!(detailed.levels, [0; LEVELS]);
            assert_eq!(b.rows()[0].levels, [0; 128]);
        }
    }
}

// Factor: flatten=false, around the last sample a row needs; from the requirement
// Proves: TC-010-001-E
#[test]
fn detailed_row_is_given_with_the_last_sample_of_its_transform() {
    let mut b = Bench::at_t0(|_| ());
    b.feed_silence(TRANSFORM - 1);
    assert_eq!(given(&b.detailed_rows()), []);
    b.feed_silence(1);
    assert_eq!(given(&b.detailed_rows()), [0]);
    b.feed_silence(ROW - 1);
    assert_eq!(given(&b.detailed_rows()), [0]);
    b.feed_silence(1);
    assert_eq!(given(&b.detailed_rows()), [0, ROW]);
}

// Factor: audioBreak=true, by each break
// Factor: audioBreak=true, the audio is lost and comes back, and the count of the samples runs on;
// from the requirement
// Proves: TC-010-001-N
#[test]
fn no_row_spans_a_break_and_the_count_of_the_samples_runs_on() {
    type Break = fn(&mut Bench);
    const GAP: usize = 5000;
    let breaks: [(&str, Break, usize); 5] = [
        ("new start", |b| b.begin_new_start(), 0),
        ("gap", |b| b.miss(GAP), GAP),
        ("change of the mode", |b| b.mode(Ft4), 0),
        ("set back", |b| b.move_pc_clock(-30_000), 0),
        (
            "loss of the audio",
            |b| {
                b.lose_audio();
                b.wait(3000);
                b.start_audio();
            },
            0,
        ),
    ];
    let (before, after) = (samples_of_ms(3300), samples_of_ms(3300));
    let one = noise(before, 3);
    let two = noise(after, 4);
    let reference = Rows::new();
    for (name, make, gap) in breaks {
        let mut b = Bench::at_t0(|_| ());
        b.feed(&one);
        make(&mut b);
        b.feed(&two);

        let resumed = before + gap;
        let expected = [firsts(0, before), firsts(resumed, after)].concat();
        let rows = b.detailed_rows();
        assert_eq!(given(&rows), expected, "{name}");
        let audio = [one.clone(), vec![0.0; gap], two.clone()].concat();
        for row in &rows {
            let first = row.first_sample as usize;
            assert_levels(&row.levels, &reference.exact(&audio, first));
        }

        let seconds: Vec<usize> = b.rows().iter().map(|r| r.first_sample as usize).collect();
        for first in &seconds {
            let whole = first + RATE <= before || *first >= resumed;
            assert!(first % RATE == 0 && whole, "{name}: the row at {first}");
        }
        let first_after = resumed.div_ceil(RATE) * RATE;
        assert!(
            seconds.contains(&0) && seconds.contains(&first_after),
            "{name}: {seconds:?}"
        );
    }
}

// Factor: flatten=false, the middle sample of a row just before, at and after a period start on the
// shack time; from the requirement
// Proves: TC-010-001-E
#[test]
fn detailed_row_belongs_to_the_period_of_its_middle_sample() {
    // The middle sample comes 100 ms after the first.
    for (mode, correction) in [(Ft8, 0), (Ft4, 0), (Ft8, 1700)] {
        let period = period_ms(mode);
        for (starts_before_ms, start) in [(101, T0), (100, T0 + period), (99, T0 + period)] {
            let mut b = Bench::with(|w| {
                w.mode = mode;
                w.clock_correction_ms = correction;
            });
            b.start_audio_at(T0 + period - starts_before_ms);
            b.feed_silence(TRANSFORM);
            let rows = b.detailed_rows();
            assert_eq!(
                (rows.len(), rows[0].period_start_ms),
                (1, start),
                "{mode:?}, {starts_before_ms} ms before the period start"
            );
        }
    }
}
