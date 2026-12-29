//! What Windows gives the radio, recorded by loopback of its output AudioEndpoint, and whether a tone
//! in it is unbroken and at one level. The recording opens a stream of its own and plays nothing.

use std::f64::consts::{SQRT_2, TAU};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use wasapi::{initialize_mta, DeviceCollection, Direction, SampleType, StreamMode};

const RATE_HZ: usize = 48_000;
const PER_MS: usize = RATE_HZ / 1000;
/// How much sound Windows keeps for the recording, in units of 100 ns: 1 s, far more than its thread
/// comes late.
const BUFFER_HNS: i64 = 10_000_000;

/// A sample of a tone follows from the two before it. This is how far one may lie off, as a part of
/// the tone's amplitude: Windows' own limiter bends a tone near full scale by less. A pause, a lost
/// frame or a repeated period lies off by far more.
const OFF_ITS_COURSE: f64 = 0.05;
/// How far the level may move, half of the least step of the audio drive.
const ONE_LEVEL_DB: f64 = 0.5;
/// The part of a tone over which one level is measured: many periods.
const LEVEL_MS: usize = 50;
/// How much longer or shorter than the tone its sound may be, and what is not judged at either end.
const EDGE_MS: usize = 1;

/// The first channel of what was played, in pieces: a new one begins where Windows says that the
/// recording itself has lost something.
#[derive(Debug)]
pub struct Recording(pub Vec<Vec<f32>>);

pub struct Recorder {
    ends: Arc<AtomicBool>,
    thread: JoinHandle<Result<Recording, String>>,
}

impl Recorder {
    /// Records the output AudioEndpoint of this id from now on, or soon after.
    pub fn starts(output: &str) -> Recorder {
        let ends = Arc::new(AtomicBool::new(false));
        let (until, output) = (Arc::clone(&ends), output.to_owned());
        let thread = thread::spawn(move || record(&output, &until).map_err(|e| e.to_string()));
        Recorder { ends, thread }
    }

    #[track_caller]
    pub fn ends(self) -> Recording {
        self.ends.store(true, SeqCst);
        let recorded = self.thread.join().expect("the recording's thread");
        recorded.unwrap_or_else(|why| panic!("inconclusive: no recording of the output: {why}"))
    }
}

fn record(output: &str, ends: &AtomicBool) -> Result<Recording, Box<dyn std::error::Error>> {
    initialize_mta().ok()?;
    let active = DeviceCollection::new(&Direction::Render)?;
    let mut device = None;
    for index in 0..active.get_nbr_devices()? {
        let there = active.get_device_at_index(index)?;
        if there.get_id()? == output {
            device = Some(there);
        }
    }
    let mut client = device
        .ok_or("no active output has the id")?
        .get_iaudioclient()?;
    let format = client.get_mixformat()?;
    let is_float = matches!(format.get_subformat(), Ok(SampleType::Float));
    let is_float = is_float && format.get_bitspersample() == 32;
    if !is_float || format.get_samplespersec() as usize != RATE_HZ {
        return Err("Windows does not mix it in Float32 at 48 kHz".into());
    }
    let frame_bytes = format.get_blockalign() as usize;
    let mode = StreamMode::PollingShared {
        autoconvert: false,
        buffer_duration_hns: BUFFER_HNS,
    };
    // An output opened to capture gives what it plays.
    client.initialize_client(&format, &Direction::Capture, &mode)?;
    let buffers = client.get_audiocaptureclient()?;
    client.start_stream()?;
    let mut pieces = vec![Vec::new()];
    while !ends.load(SeqCst) {
        while let Some(frames) = buffers.get_next_packet_size()?.filter(|frames| *frames > 0) {
            let mut data = vec![0; frames as usize * frame_bytes];
            let (frames, info) = buffers.read_from_device(&mut data)?;
            if info.flags.data_discontinuity {
                pieces.push(Vec::new());
            }
            let piece = pieces.last_mut().ok_or("a piece")?;
            for frame in data.chunks_exact(frame_bytes).take(frames as usize) {
                let sample = f32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]);
                piece.push(if info.flags.silent { 0.0 } else { sample });
            }
        }
        thread::sleep(Duration::from_millis(5));
    }
    client.stop_stream()?;
    pieces.retain(|piece| !piece.is_empty());
    Ok(Recording(pieces))
}

impl Recording {
    /// The one sound in it is a tone of `hz` and `ms`, unbroken and at one level; that level in dB
    /// relative to full scale, else what is wrong. Where Windows says that the recording has lost
    /// something, the pieces beside it are judged, not the place itself.
    pub fn one_tone(&self, hz: f64, ms: usize) -> Result<f64, String> {
        let samples = self.0.iter().flatten();
        let amplitude = samples.fold(0.0_f64, |most, x| most.max(f64::from(x.abs())));
        if amplitude == 0.0 {
            return Err("nothing was played".into());
        }
        let sounding: Vec<&[f32]> = self.0.iter().filter_map(|p| loud(p, amplitude)).collect();
        let long: usize = sounding.iter().map(|tone| tone.len()).sum();
        let is_whole = long.abs_diff(ms * PER_MS) <= EDGE_MS * PER_MS;
        if !is_whole && sounding.len() == 1 {
            let heard_ms = long as f64 / PER_MS as f64;
            return Err(format!("it sounds for {heard_ms:.1} ms, not {ms}"));
        }
        if long * 10 < ms * PER_MS * 9 {
            let pieces = sounding.len();
            return Err(format!(
                "inconclusive: the recording has lost too much, {long} samples in {pieces} pieces"
            ));
        }
        let mut levels = Vec::new();
        for tone in sounding {
            let edge = EDGE_MS * PER_MS;
            let Some(tone) = tone.get(edge..tone.len().saturating_sub(edge)) else {
                continue;
            };
            if let Some(at) = off_its_course(tone, hz, amplitude) {
                let at_ms = at as f64 / PER_MS as f64;
                return Err(format!("the tone breaks {at_ms:.1} ms after its start"));
            }
            let (parts, _) = tone.as_chunks::<{ LEVEL_MS * PER_MS }>();
            levels.extend(parts.iter().map(|part| level_db(part)));
        }
        let lowest = levels.iter().copied().fold(f64::INFINITY, f64::min);
        let highest = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if highest - lowest > ONE_LEVEL_DB {
            return Err(format!(
                "its level moves from {lowest:.2} to {highest:.2} dB: {levels:.2?}"
            ));
        }
        Ok(highest)
    }
}

/// From the first loud sample to the last.
fn loud(piece: &[f32], amplitude: f64) -> Option<&[f32]> {
    let is_loud = |x: &f32| f64::from(x.abs()) > amplitude / 10.0;
    let first = piece.iter().position(is_loud)?;
    let last = piece.iter().rposition(is_loud)?;
    Some(&piece[first..=last])
}

fn off_its_course(tone: &[f32], hz: f64, amplitude: f64) -> Option<usize> {
    let turn = 2.0 * (TAU * hz / RATE_HZ as f64).cos();
    tone.windows(3).position(|s| {
        let next = turn * f64::from(s[1]) - f64::from(s[0]);
        (f64::from(s[2]) - next).abs() > OFF_ITS_COURSE * amplitude
    })
}

fn level_db(tone: &[f32]) -> f64 {
    let power = tone.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / tone.len() as f64;
    20.0 * (power.sqrt() * SQRT_2).log10()
}
