//! The helpers of these tests read right what they are given.

use std::f64::consts::TAU;

use wsjt_rust_radiocontroller::{NativeFormat, SampleEncoding};

use crate::common::audio::{samples_of, vector};
use crate::common::Ft8;
use crate::ear::{
    first_channel, first_chunk_off, first_whole_symbol, share_at, sound, symbols_heard, ChunkOff,
    Recording, CHUNK, LEAST_SHARE, MISS_UNSURE, RATE_HZ, SYMBOL,
};

const TEXT: &str = "CQ HB9BLA JN47";

/// The transmission without its first `missed` samples.
fn on_the_cable(tone_zero_hz: f64, missed: usize) -> (Vec<f32>, Vec<u8>) {
    let tones = vector(Ft8, TEXT).tones;
    let mut samples = vec![0.0; 10_007];
    let sent = samples_of(Ft8, &tones, tone_zero_hz);
    samples.extend(sent[missed..].iter().map(|s| s * 0.1));
    samples.extend([0.0; 5000]);
    (samples, tones)
}

#[test]
fn a_transmission_is_read_symbol_by_symbol_at_its_frequency_alone() {
    let (samples, tones) = on_the_cable(1900.0, 0);
    assert_eq!(symbols_heard(&samples, &tones, 1900.0, 0), 79);
    assert!(symbols_heard(&samples, &tones, 1906.25, 0) < 20);
    assert!(symbols_heard(&samples, &tones, 2400.0, 0) < 20);
    let mut others = tones;
    others.reverse();
    assert!(symbols_heard(&samples, &others, 1900.0, 0) < 40);
}

#[test]
fn a_transmission_without_its_start_is_read_from_its_first_whole_symbol() {
    // 300 ms missed: symbols 0 and 1 are not whole, 77 are.
    let missed = RATE_HZ * 300 / 1000;
    assert_eq!(first_whole_symbol(missed), 2);
    assert_eq!(first_whole_symbol(0), 0);
    assert_eq!(first_whole_symbol(1), 1);
    // The edge: a symbol that begins within MISS_UNSURE after the miss estimated is not judged.
    assert_eq!(first_whole_symbol(2 * SYMBOL - MISS_UNSURE), 2);
    assert_eq!(first_whole_symbol(2 * SYMBOL - MISS_UNSURE + 1), 3);
    let (samples, tones) = on_the_cable(1900.0, missed);
    assert_eq!(symbols_heard(&samples, &tones, 1900.0, missed), 77);
    // Read as if nothing were missed, the symbols are out of step.
    assert!(symbols_heard(&samples, &tones, 1900.0, 0) < 40);
    // A miss estimated 10 ms short or long still finds every symbol from the first judged.
    let ms10 = RATE_HZ / 100;
    let short = missed - ms10;
    assert_eq!(first_whole_symbol(short), 2);
    assert_eq!(symbols_heard(&samples, &tones, 1900.0, short), 77);
    let long = missed + ms10;
    assert_eq!(first_whole_symbol(long), 3);
    assert_eq!(symbols_heard(&samples, &tones, 1900.0, long), 76);
}

#[test]
fn a_symbol_at_the_edge_of_the_miss_is_not_judged() {
    // On the cable symbol 2 lost its first 5 ms; the estimate says 5 ms before its start.
    let ms5 = RATE_HZ / 200;
    let (samples, tones) = on_the_cable(1900.0, 2 * SYMBOL + ms5);
    let estimated = 2 * SYMBOL - ms5;
    assert_eq!(first_whole_symbol(estimated), 3);
    assert_eq!(symbols_heard(&samples, &tones, 1900.0, estimated), 76);
}

/// A break of the capture counts from the key to one symbol after the sound; only there does it
/// make a wrong recording one that judges nothing.
#[test]
fn a_wrong_transmission_is_a_fail_unless_a_break_of_the_capture_counts() {
    let (samples, tones) = on_the_cable(1900.0, 0);
    let mut others = tones.clone();
    others.reverse();
    let (first, last) = sound(&samples).expect("the transmission");
    let keyed_at = first - 100;
    let ms = ((last - first) * 1000 / RATE_HZ) as i64;
    let judged = |right: bool, breaks: &[usize]| {
        let recording = Recording {
            samples: &samples,
            breaks,
            keyed_at,
        };
        let (tones, ms) = match right {
            true => (&tones, ms..=ms),
            false => (&others, ms + 1..=ms + 10),
        };
        [
            recording.lasts(ms),
            recording.holds_symbols(tones, 1900.0, 0),
        ]
    };
    let counted = [keyed_at, first + 5 * SYMBOL, last + SYMBOL];
    let outside = [0, keyed_at - 1, last + SYMBOL + 1];
    for place in counted {
        assert_eq!(judged(true, &[place]), [Ok(()), Ok(())], "{place}");
        for judged in judged(false, &[outside[0], place]) {
            let why = judged.expect_err("wrong");
            let named = format!("inconclusive: the capture reports a break at sample {place},");
            assert!(why.starts_with(&named), "{place}: {why}");
        }
    }
    assert_eq!(judged(true, &outside), [Ok(()), Ok(())]);
    for breaks in [&outside[..], &[]] {
        let [length, symbols] = judged(false, breaks).map(|j| j.expect_err("wrong"));
        assert!(length.starts_with("the sound lasts "), "{length}");
        assert!(
            symbols.ends_with("of the 79 whole symbols heard"),
            "{symbols}"
        );
    }
}

#[test]
fn sound_before_the_key_and_no_sound_are_fails_with_a_break_too() {
    let (samples, tones) = on_the_cable(1900.0, 0);
    let (first, _) = sound(&samples).expect("the transmission");
    let silence = vec![0.0; samples.len()];
    for (samples, keyed_at) in [(&samples, first + 1), (&silence, 0)] {
        let recording = Recording {
            samples,
            breaks: &[first + 2],
            keyed_at,
        };
        for judged in [
            recording.lasts(0..=20_000),
            recording.holds_symbols(&tones, 1900.0, 0),
        ] {
            let why = judged.expect_err("wrong");
            assert!(!why.contains("inconclusive"), "{why}");
        }
    }
}

#[test]
fn a_tone_alone_has_all_the_power_and_silence_is_no_sound() {
    let tone = |hz: f64| move |n: usize| (n as f64 * hz / RATE_HZ as f64 * TAU).sin() as f32;
    let samples: Vec<f32> = (0..4800).map(tone(1600.0)).collect();
    assert!(share_at(&samples, 1600.0) > 0.99);
    assert!(share_at(&samples, 1620.0) < 0.1);
    assert_eq!(sound(&[0.0; 100]), None);
    assert_eq!(sound(&[0.0, 0.5, 0.0, 0.5, 0.0]), Some((1, 3)));
}

/// The start of the tone on the cable of the tests below, and its length.
const LEAD: usize = 10_007;
const TONE: usize = 2 * RATE_HZ;

/// A recording of a 2 s tone at 1600 Hz after LEAD samples of silence, whose `n`th sample of the
/// tone is `at(n)`: the sample of the tone that plays there, if one does, with its frequency and
/// amplitude.
fn recording(at: impl Fn(usize) -> Option<(usize, f64, f64)>) -> (Vec<f32>, (usize, usize)) {
    let mut samples = vec![0.0; LEAD];
    samples.extend((0..TONE).map(|n| match at(n) {
        Some((m, hz, amplitude)) => {
            (amplitude * (m as f64 * hz / RATE_HZ as f64 * TAU).sin()) as f32
        }
        None => 0.0,
    }));
    samples.extend([0.0; 5000]);
    let ends = sound(&samples).expect("a tone");
    (samples, ends)
}

/// A sample of the tone inside its chunk 8, which begins at its sample 1 + 9 CHUNK.
const MID: usize = 1 + 9 * CHUNK + CHUNK / 4;

fn steady(n: usize) -> Option<(usize, f64, f64)> {
    Some((n, 1600.0, 0.3))
}

/// The tone that skips `skip` samples at sample `at` of it.
fn spliced(at: usize, skip: usize) -> impl Fn(usize) -> Option<(usize, f64, f64)> {
    move |n| steady(if n < at { n } else { n + skip })
}

fn judged(at: impl Fn(usize) -> Option<(usize, f64, f64)>, breaks: &[usize]) -> Option<ChunkOff> {
    let (samples, ends) = recording(at);
    first_chunk_off(&samples, ends, 1600.0, breaks)
}

#[test]
fn a_steady_tone_holds_every_chunk_also_where_the_cable_skips_samples() {
    assert!(judged(steady, &[]).is_none());
    // The splice recorded on the cable: 12 samples, 588.6 ms after the tone began.
    let at = RATE_HZ * 5886 / 10_000;
    assert!(judged(spliced(at, 12), &[]).is_none());
    // Every phase jump: a skip of 15 samples turns a 1600 Hz tone by half a period.
    assert!(judged(spliced(at, 15), &[]).is_none());
    // The tone is heard from its sample 1, and its chunk 6 begins at sample 1 + 7 CHUNK: a jump
    // after its first sample, in its middle and before its last sample.
    let chunk_6 = 1 + 7 * CHUNK;
    for at in [chunk_6 + 1, chunk_6 + CHUNK / 2, chunk_6 + CHUNK - 1] {
        assert!(judged(spliced(at, 12), &[]).is_none(), "{at}");
    }
}

#[test]
fn a_gap_of_silence_another_frequency_or_a_lower_level_fails_its_chunk() {
    let mid = MID;
    let ms = RATE_HZ / 1000;
    let gap =
        |len: usize| move |n: usize| (!(mid..mid + len).contains(&n)).then_some((n, 1600.0, 0.3));
    let in_chunk = |off: &ChunkOff| (off.start..off.start + CHUNK).contains(&(LEAD + mid));
    // A gap of more than 2 % of a chunk, 2 ms, fails it.
    for len in [3 * ms, 20 * ms, CHUNK] {
        let off = judged(gap(len), &[]).expect("the gap");
        assert!(in_chunk(&off), "{len}: {off:?}");
        assert!(off.share < LEAST_SHARE, "{len}: {off:?}");
        assert!(off.level_db < -0.1, "{len}: {off:?}");
        assert!(!off.capture_broke);
    }
    for hz in [2100.0, 1610.0, 1590.0] {
        let off = judged(|n| Some((n, hz, 0.3)), &[]).expect("another frequency");
        assert_eq!((off.index, off.below), (0, off.chunks), "{hz}");
        assert!((off.strongest_hz.0 - hz).abs() <= 10.0, "{hz}: {off:?}");
    }
    // 0.6 dB lower for a tenth of a second, three quarters of it in chunk 8.
    let amplitude = |n: usize| {
        if (mid..mid + CHUNK).contains(&n) {
            0.28
        } else {
            0.3
        }
    };
    let off = judged(|n| Some((n, 1600.0, amplitude(n))), &[]).expect("the lower level");
    assert!(in_chunk(&off) && off.level_db < -0.3, "{off:?}");
}

#[test]
fn a_chunk_off_where_the_capture_reports_a_break_is_marked() {
    let mid = MID;
    let gap = |n: usize| (!(mid..mid + 960).contains(&n)).then_some((n, 1600.0, 0.3));
    let start = judged(gap, &[]).expect("the gap").start;
    let broke = |at: &[usize]| judged(gap, at).expect("the gap").capture_broke;
    assert!(broke(&[LEAD + mid]));
    assert!(broke(&[start]));
    assert!(broke(&[start + CHUNK]));
    assert!(!broke(&[start - 1, start + CHUNK + 1]));
    assert!(!broke(&[]));
}

#[test]
fn the_first_channel_is_read_in_both_encodings() {
    let mut format = NativeFormat {
        rate_hz: 48_000,
        channels: 2,
        encoding: SampleEncoding::Float32,
    };
    let data: Vec<u8> = [0.5f32, -1.0, 0.25, 1.0]
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    assert_eq!(first_channel(format, &data), [0.5, 0.25]);
    format.encoding = SampleEncoding::Pcm16;
    let data: Vec<u8> = [16_384i16, 0, -32_768, 0]
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    assert_eq!(first_channel(format, &data), [0.5, -1.0]);
}
