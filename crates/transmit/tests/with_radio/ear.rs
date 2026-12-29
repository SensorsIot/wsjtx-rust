//! What the output AudioEndpoint played, judged sample by sample: one sample lost, added or
//! altered is wrong.

use std::f64::consts::TAU;

pub const RATE_HZ: usize = 48_000;

/// The places of the first and the last sample of the sound in these, none without one.
pub fn sound(samples: &[f32]) -> Option<(usize, usize)> {
    let first = samples.iter().position(|s| *s != 0.0)?;
    let last = samples.iter().rposition(|s| *s != 0.0)?;
    Some((first, last))
}

fn sounding(samples: &[f32]) -> &[f32] {
    sound(samples).map_or(&[], |(first, last)| &samples[first..=last])
}

/// The one sound in what was heard is this waveform at this scale, with each sample once and in
/// its place; else what is wrong. In its first `rise` samples it may be lower: there it comes up from
/// nothing.
pub fn is_waveform(heard: &[f32], waveform: &[f32], scale: f32, rise: usize) -> Result<(), String> {
    let waveform = sounding(waveform);
    let Some((mut first, last)) = sound(heard) else {
        return Err("no sound".into());
    };
    if rise > 0 {
        // What comes up from nothing begins with samples that cannot be told from silence.
        let whole = (last + 1).saturating_sub(waveform.len());
        if first < whole || first > whole + rise {
            let sounds = last + 1 - first;
            return Err(format!("{sounds} samples, expected {}", waveform.len()));
        }
        first = whole;
        if heard[first].abs() > scale / 100.0 {
            return Err(format!("it begins with a jump to {}", heard[first]));
        }
    }
    let heard = &heard[first..=last];
    let is_wrong = |n: usize, h: f32, w: f32| {
        let is_lower = n < rise && h * w >= 0.0 && h.abs() <= w.abs() + 1e-6;
        (h - w).abs() > 1e-6 && !is_lower
    };
    let mut pairs = heard.iter().zip(waveform).enumerate();
    if let Some((n, _)) = pairs.find(|(n, (h, w))| is_wrong(*n, **h, **w * scale)) {
        let expected = waveform[n] * scale;
        return Err(format!("sample {n} is {}, not {expected}", heard[n]));
    }
    match (heard.len(), waveform.len()) {
        (heard, expected) if heard != expected => {
            Err(format!("{heard} samples, expected {expected}"))
        }
        _ => Ok(()),
    }
}

/// The one sound in what was heard is one steady tone of `hz` with this peak, whose phase never
/// jumps; else what is wrong. In such a tone each sample follows from the two before it.
pub fn is_tone(heard: &[f32], hz: f64, peak: f32) -> Result<(), String> {
    let tone = sounding(heard);
    if tone.len() < RATE_HZ / 10 {
        return Err(format!("only {} samples of a sound", tone.len()));
    }
    let turn = 2.0 * (TAU * hz / RATE_HZ as f64).cos();
    let follows = |s: &[f32]| {
        let next = turn * f64::from(s[1]) - f64::from(s[0]);
        (f64::from(s[2]) - next).abs() < 1e-6
    };
    if let Some(n) = tone.windows(3).position(|s| !follows(s)) {
        return Err(format!(
            "sample {} of the tone does not follow from the two before it in a tone of {hz} Hz",
            n + 2
        ));
    }
    let highest = tone.iter().fold(0f32, |most, s| most.max(s.abs()));
    // No sample need lie at the peak itself: one lies within half a step of it.
    let lowest = peak * (TAU * hz / RATE_HZ as f64 / 2.0).cos() as f32;
    if !(lowest - 1e-6..=peak + 1e-6).contains(&highest) {
        return Err(format!("its peak is {highest}, not {peak}"));
    }
    Ok(())
}
