//! The recordings of DecodeQuality, and their decoding: each period by a Receive of its own from the
//! shack's start, its values read from the SysmlModel.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};
use wsjt_rust_receive::{APrioriContext, DecodedMessage};

use super::model::{quality, text};
use super::reference;
use super::signal::*;
use super::{qso_with, Bench, World};

/// The first ms of the year 2000 in UTC, the period start of every decoder run of the recordings
/// (CL-007-06).
const START: i64 = 946_684_800_000;

/// The samples of one period decoded from the shack's start.
pub fn decode(
    mode: OperatingMode,
    audio: &[f32],
    set: impl FnOnce(&mut World),
) -> Vec<DecodedMessage> {
    let mut b = Bench::stored(Some(quality("rxOffsetHz") as i64), |w| {
        w.pc_ms = (START - 2000) as f64;
        w.mode = mode;
        w.callsign = String::new();
        w.tx_offset_hz = quality("rxOffsetHz");
        set(w);
    });
    b.start_audio_at(START);
    b.feed(audio);
    assert_eq!(b.periods().len(), 1, "the period is decoded");
    b.messages()
}

/// The knowledge of jt9 without options.
pub fn as_jt9(w: &mut World) {
    w.callsign = "K1ABC".into();
    w.context = APrioriContext {
        qso_active: false,
        ..qso_with("W9XYZ", Some("EN37"), 0)
    };
}

/// A recording as the slice audio of its period; what it lacks is silence.
pub fn recording_audio(mode: OperatingMode, name: &str) -> Vec<f32> {
    let mut audio = wav_audio(&reference::recording(name));
    audio.resize(period_samples(mode), 0.0);
    audio
}

/// The FT8 recordings CL-007-06 names.
pub fn ft8_recordings() -> Vec<String> {
    let sample = sample_recording(Ft4);
    let mut names = reference::recorded("recordings/jt9");
    names.retain(|n| *n != sample);
    assert_eq!(names.len(), 23, "the recordings CL-007-06 names");
    names
}

/// The name of WSJT-X's sample recording of the mode.
fn sample_recording(mode: OperatingMode) -> String {
    let path = text(
        "DecodeQuality",
        match mode {
            Ft8 => "ft8Recording",
            Ft4 => "ft4Recording",
        },
    );
    let file = path.rsplit('/').next().unwrap();
    file.trim_end_matches(".wav").into()
}

/// Works on every item on all processors, and gives the results in the items' order.
pub fn on_all_processors<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(n) else {
                    return;
                };
                let result = work(item);
                results.lock().unwrap().push((n, result));
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|(n, _)| *n);
    results.into_iter().map(|(_, r)| r).collect()
}
