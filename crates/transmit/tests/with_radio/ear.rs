//! What came out of the far end of the cable the product plays to, and the tones in it.

use std::f64::consts::TAU;

use wstx_radiocontroller::{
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
}

impl Ear {
    pub fn at(audio_endpoint: &str) -> Ear {
        Ear {
            stream: WindowsAudio.open(audio_endpoint),
            format: None,
            samples: Vec::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.format.is_some()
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

/// The folder a live run may write its recordings to, when the variable names one.
pub const LIVE_FOLDER: &str = "WSTX_TEST_LIVE_FOLDER";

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
