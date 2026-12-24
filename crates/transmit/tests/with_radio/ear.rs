//! What came out of the far end of the cable the product plays to, and the tones in it.

use std::f64::consts::TAU;
use std::ops::RangeInclusive;

use wsjt_rust_radiocontroller::{
    AudioInputEvent, AudioInputSeam, AudioInputStream, NativeFormat, SampleEncoding, WindowsAudio,
};

pub const RATE_HZ: usize = 48_000;
/// The samples of one symbol of FT8, 160 ms.
pub const SYMBOL: usize = RATE_HZ * 160 / 1000;
/// The distance of two tones of FT8.
pub const TONE_STEP_HZ: f64 = 6.25;

/// The recording end of the cable, read by the product's own stream of an input AudioEndpoint.
pub struct Ear {
    stream: Box<dyn AudioInputStream>,
    format: Option<NativeFormat>,
    /// Channel 0 of every frame so far.
    pub samples: Vec<f32>,
    /// The places in `samples` before which the capture reports a break: a buffer marked as a
    /// discontinuity, or one whose first frame does not follow the frames before it.
    pub breaks: Vec<usize>,
    /// The frame the next buffer begins with when nothing is lost.
    next_frame: Option<u64>,
}

impl Ear {
    pub fn at(audio_endpoint: &str) -> Ear {
        Ear {
            stream: WindowsAudio.open(audio_endpoint),
            format: None,
            samples: Vec::new(),
            breaks: Vec::new(),
            next_frame: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.format.is_some()
    }

    /// A new recording, without the samples and the breaks so far.
    pub fn starts_anew(&mut self) {
        self.samples.clear();
        self.breaks.clear();
    }

    /// The recording so far, of a radio seen to transmit from the sample `keyed_at` on.
    pub fn recording(&self, keyed_at: usize) -> Recording<'_> {
        Recording {
            samples: &self.samples,
            breaks: &self.breaks,
            keyed_at,
        }
    }

    /// Takes what has come since the last call.
    pub fn listen(&mut self) {
        for event in self.stream.events() {
            match event {
                AudioInputEvent::Opened(format) => {
                    let rate_hz = format.rate_hz as usize;
                    assert_eq!(rate_hz, RATE_HZ, "inconclusive: the rate of the cable");
                    self.format = Some(format);
                }
                AudioInputEvent::Buffer(buffer) => {
                    let format = self.format.expect("an open stream");
                    let follows = self.next_frame.map_or(true, |n| n == buffer.first_frame);
                    if buffer.discontinuity || !follows {
                        self.breaks.push(self.samples.len());
                    }
                    self.next_frame = Some(buffer.first_frame + buffer.frames as u64);
                    if buffer.silent {
                        let silence = self.samples.len() + buffer.frames;
                        self.samples.resize(silence, 0.0);
                    } else {
                        self.samples.extend(first_channel(format, &buffer.data));
                    }
                }
                other => panic!("inconclusive: the recording end of the cable: {other:?}"),
            }
        }
    }
}

/// What the ear recorded of one transmission. Each judgement's `Err` holds the message of the
/// failure: where the capture reports a break that counts, what is wrong may be the cable's, and
/// nothing is judged.
pub struct Recording<'a> {
    pub samples: &'a [f32],
    /// As Ear::breaks.
    pub breaks: &'a [usize],
    /// The count of samples when the radio was seen to transmit.
    pub keyed_at: usize,
}

/// How long after the last sample of a sound a break of the capture still counts: one symbol.
const BREAK_AFTER: usize = SYMBOL;

impl Recording<'_> {
    /// The first and the last sample of the sound. No sound, and one before the radio was seen to
    /// transmit, are the product's, with or without a break.
    pub fn sound(&self) -> Result<(usize, usize), String> {
        let (first, last) = sound(self.samples).ok_or("no sound on the cable")?;
        if first < self.keyed_at {
            return Err("sound on the cable before the radio reported that it transmits".into());
        }
        Ok((first, last))
    }

    /// The sound lasts for one of these lengths in ms.
    pub fn lasts(&self, ms: RangeInclusive<i64>) -> Result<(), String> {
        let (first, last) = self.sound()?;
        let length = ((last - first) * 1000 / RATE_HZ) as i64;
        if ms.contains(&length) {
            return Ok(());
        }
        let wrong = format!("the sound lasts {length} ms, expected {ms:?} ms");
        Err(self.unless_broken(last, wrong))
    }

    /// Each whole symbol of the FT8 transmission is heard; the arguments as symbols_heard.
    pub fn holds_symbols(
        &self,
        tones: &[u8],
        tone_zero_hz: f64,
        missed: usize,
    ) -> Result<(), String> {
        let (_, last) = self.sound()?;
        let whole = tones.len().saturating_sub(first_whole_symbol(missed));
        if whole == 0 {
            return Err(format!("no whole symbol played: {missed} samples missed"));
        }
        let heard = symbols_heard(self.samples, tones, tone_zero_hz, missed);
        if heard == whole {
            return Ok(());
        }
        let wrong = format!("{heard} of the {whole} whole symbols heard");
        Err(self.unless_broken(last, wrong))
    }

    /// The message of what is wrong with a sound that ends at `last`.
    fn unless_broken(&self, last: usize, wrong: String) -> String {
        let counts = self.keyed_at..=last + BREAK_AFTER;
        match self.breaks.iter().find(|b| counts.contains(b)) {
            Some(place) => format!(
                "inconclusive: the capture reports a break at sample {place}, {} ms after the key; \
                 {wrong}",
                (place - self.keyed_at) * 1000 / RATE_HZ
            ),
            None => wrong,
        }
    }
}

/// Channel 0 of these frames on full scale 1.
pub fn first_channel(format: NativeFormat, data: &[u8]) -> Vec<f32> {
    let (bytes, sample): (usize, fn(&[u8]) -> f32) = match format.encoding {
        SampleEncoding::Float32 => (4, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        SampleEncoding::Pcm16 => (2, |b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0),
        other => panic!("inconclusive: the cable gives {other:?}"),
    };
    let frames = data.chunks_exact(bytes * usize::from(format.channels));
    frames.map(sample).collect()
}

/// The part of the power of these samples that lies at `hz`: 1 for that tone alone.
pub fn share_at(samples: &[f32], hz: f64) -> f64 {
    let (mut cos, mut sin, mut power) = (0.0, 0.0, 0.0);
    // No signal of the tests is above 3 kHz, so every eighth sample holds it.
    let kept = samples.iter().enumerate().step_by(8);
    let mut count = 0.0;
    for (n, sample) in kept {
        let (s, x) = (f64::from(*sample), n as f64 * hz / RATE_HZ as f64 * TAU);
        cos += s * x.cos();
        sin += s * x.sin();
        power += s * s;
        count += 1.0;
    }
    if power == 0.0 {
        return 0.0;
    }
    2.0 * (cos * cos + sin * sin) / (count * power)
}

/// The frequency between 100 Hz and 3 kHz, in steps of 10 Hz, that holds the largest share of the
/// power of these samples, with that share.
pub fn strongest_hz(samples: &[f32]) -> (f64, f64) {
    (10..=300)
        .map(|n| f64::from(n) * 10.0)
        .map(|hz| (hz, share_at(samples, hz)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("a frequency")
}

/// The level of these samples in dB against that of `reference`: their mean powers compared.
pub fn level_db(samples: &[f32], reference: &[f32]) -> f64 {
    let power = |s: &[f32]| {
        let sum: f64 = s.iter().map(|x| f64::from(*x) * f64::from(*x)).sum();
        sum / s.len().max(1) as f64
    };
    10.0 * (power(samples) / power(reference)).log10()
}

/// How much of a steady tone at `hz` whose mean power is `tone_power` these samples hold: 1 for
/// that tone. Their power at `hz` is taken in two parts, before and after the one sample that makes
/// it largest, each part with its own phase, and no part counts for more than its own power. A tone
/// whose phase jumps once, as where the cable skips a few samples, holds all of it; silence,
/// another frequency or a lower level hold less.
pub fn tone_share(samples: &[f32], hz: f64, tone_power: f64) -> f64 {
    if samples.is_empty() || tone_power.is_nan() || tone_power <= 0.0 {
        return 0.0;
    }
    let step = hz / RATE_HZ as f64 * TAU;
    let mut sums = Vec::with_capacity(samples.len() + 1);
    sums.push((0.0, 0.0, 0.0));
    for (n, sample) in samples.iter().enumerate() {
        let (s, x) = (f64::from(*sample), n as f64 * step);
        let (cos, sin, power) = sums[n];
        sums.push((cos + s * x.cos(), sin + s * x.sin(), power + s * s));
    }
    let part = |a: usize, b: usize| {
        if a == b {
            return 0.0;
        }
        let (cos, sin) = (sums[b].0 - sums[a].0, sums[b].1 - sums[a].1);
        let power = sums[b].2 - sums[a].2;
        (2.0 * (cos * cos + sin * sin) / (b - a) as f64).min(power)
    };
    let n = samples.len();
    let held = (0..=n).map(|k| part(0, k) + part(k, n)).fold(0.0, f64::max);
    held / (n as f64 * tone_power)
}

/// The mean power of these samples.
pub fn mean_power(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|x| f64::from(*x) * f64::from(*x)).sum();
    sum / samples.len().max(1) as f64
}

/// The length of a chunk in which a tone is judged, a tenth of a second.
pub const CHUNK: usize = RATE_HZ / 10;
/// The tone_share a chunk of a steady tone holds at least.
pub const LEAST_SHARE: f64 = 0.98;

/// A chunk of a tone that does not hold LEAST_SHARE of it.
#[derive(Debug)]
pub struct ChunkOff {
    /// Its place among the chunks, from 0.
    pub index: usize,
    /// How many chunks were judged.
    pub chunks: usize,
    /// Its first sample in the recording.
    pub start: usize,
    /// Its tone_share.
    pub share: f64,
    /// How many chunks are below LEAST_SHARE.
    pub below: usize,
    /// Its strongest frequency and the share of its power there.
    pub strongest_hz: (f64, f64),
    /// Its level in dB against the tone's.
    pub level_db: f64,
    /// The capture reports a break inside it or at one of its ends.
    pub capture_broke: bool,
}

/// The first chunk of the tone in samples[first..last], without a chunk at either end, that does
/// not hold LEAST_SHARE of a steady tone at `hz` of the mean power of those chunks; none when every
/// chunk does. `breaks` are the places before which the capture reports a break.
pub fn first_chunk_off(
    samples: &[f32],
    (first, last): (usize, usize),
    hz: f64,
    breaks: &[usize],
) -> Option<ChunkOff> {
    let judged = samples.get(first + CHUNK..last.saturating_sub(CHUNK))?;
    let tone_power = mean_power(judged);
    let chunks: Vec<&[f32]> = judged.chunks_exact(CHUNK).collect();
    let shares: Vec<f64> = chunks
        .iter()
        .map(|c| tone_share(c, hz, tone_power))
        .collect();
    let off = |s: &&f64| s.is_nan() || **s <= LEAST_SHARE;
    let index = shares.iter().position(|s| off(&s))?;
    let start = first + CHUNK + index * CHUNK;
    Some(ChunkOff {
        index,
        chunks: chunks.len(),
        start,
        share: shares[index],
        below: shares.iter().filter(off).count(),
        strongest_hz: strongest_hz(chunks[index]),
        level_db: level_db(chunks[index], &samples[first..last]),
        capture_broke: breaks.iter().any(|b| (start..=start + CHUNK).contains(b)),
    })
}

/// The folder a live run may write its recordings to, when the variable names one.
pub const LIVE_FOLDER: &str = "WSJT_RUST_TEST_LIVE_FOLDER";

/// Writes these samples as a WAV file of 32-bit floats at RATE_HZ, named `name`, into the folder
/// LIVE_FOLDER names; the path written, or why none was.
pub fn keep_recording(name: &str, samples: &[f32]) -> String {
    let Some(folder) = std::env::var_os(LIVE_FOLDER).filter(|v| !v.is_empty()) else {
        return format!("not written: {LIVE_FOLDER} is not set");
    };
    let path = std::path::Path::new(&folder).join(format!("{name}.wav"));
    let data = samples.len() as u32 * 4;
    let rate = RATE_HZ as u32;
    let mut bytes = Vec::with_capacity(44 + samples.len() * 4);
    bytes.extend(b"RIFF");
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend([3, 0, 1, 0]);
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * 4).to_le_bytes());
    bytes.extend([4, 0, 32, 0]);
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    for x in samples {
        bytes.extend(x.to_le_bytes());
    }
    match std::fs::write(&path, bytes) {
        Ok(()) => path.display().to_string(),
        Err(e) => format!("not written: {}: {e}", path.display()),
    }
}

/// The first and the last sample of the sound in these, none without one.
pub fn sound(samples: &[f32]) -> Option<(usize, usize)> {
    let peak = samples.iter().fold(0f32, |peak, s| peak.max(s.abs()));
    if peak < 1e-3 {
        return None;
    }
    let loud = |s: &f32| s.abs() > peak / 10.0;
    let first = samples.iter().position(loud)?;
    let last = samples.iter().rposition(loud)?;
    Some((first, last))
}

/// The steps in which the reading looks for the start of the symbols, 5 ms.
const SEARCH_STEP: usize = RATE_HZ / 200;
/// How far a miss estimated by the test may be from the one on the cable: the reading looks for
/// the symbols that far before and after where the estimate puts them.
pub const MISS_UNSURE: usize = 4 * SEARCH_STEP;

/// The first symbol that played whole of a transmission whose first `missed` samples did not play,
/// where that estimate may be MISS_UNSURE off: a symbol that begins within it of the miss may have
/// lost its start, so it is not judged. None missed is sure: the key came before the waveform.
pub fn first_whole_symbol(missed: usize) -> usize {
    match missed {
        0 => 0,
        _ => (missed + MISS_UNSURE).div_ceil(SYMBOL),
    }
}

/// How many symbols of the one FT8 transmission in these samples are the tones expected, with tone
/// 0 at this frequency, counted from its first whole symbol when its first `missed` samples did
/// not play. Each symbol's tone is the strongest of those two below tone 0 to two above tone 7, so
/// that a transmission one tone off has none.
pub fn symbols_heard(samples: &[f32], tones: &[u8], tone_zero_hz: f64, missed: usize) -> usize {
    let (first, _) = sound(samples).expect("a sound on the cable");
    let whole = first_whole_symbol(missed);
    let first = first + whole * SYMBOL - missed;
    let tones = tones.get(whole..).unwrap_or_default();
    let (step, reach) = (SEARCH_STEP as i64, (MISS_UNSURE / SEARCH_STEP) as i64);
    let starts = (-reach..=reach).filter_map(|n| usize::try_from(first as i64 + n * step).ok());
    let heard = starts.map(|start| {
        let symbols = samples.get(start..).unwrap_or_default();
        let symbols = symbols.chunks_exact(SYMBOL).zip(tones);
        symbols
            .filter(|(symbol, tone)| strongest(symbol, tone_zero_hz) == i32::from(**tone))
            .count()
    });
    heard.max().expect("a start")
}

fn strongest(symbol: &[f32], tone_zero_hz: f64) -> i32 {
    let share = |tone: i32| share_at(symbol, tone_zero_hz + f64::from(tone) * TONE_STEP_HZ);
    (-2..10)
        .max_by(|a, b| share(*a).total_cmp(&share(*b)))
        .expect("a tone")
}
