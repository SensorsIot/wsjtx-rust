//! A fresh receiver for each recording so no callsigns or earlier decodes carry over.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use wsjt_rust_receive::OperatingMode;
use wsjt_rust_receive::{APrioriContext, DecodedMessage};

use super::reference;
use super::signal::*;
use super::{qso_with, Bench, World};

/// Start at midnight UTC on 2000-01-01 for reproducible period boundaries.
const START: i64 = 946_684_800_000;

/// The offset at which jt9 made the reference outputs.
const OFFSET_HZ: i64 = 1500;
pub const FT4_SAMPLE: &str = "000000_000002";
pub const FT8_SAMPLE: &str = "210703_133430";

/// The samples of one period decoded from the shack's start.
pub fn decode(
    mode: OperatingMode,
    audio: &[f32],
    set: impl FnOnce(&mut World),
) -> Vec<DecodedMessage> {
    let mut b = Bench::stored(Some(OFFSET_HZ), |w| {
        w.pc_ms = (START - 2000) as f64;
        w.mode = mode;
        w.callsign = String::new();
        w.tx_offset_hz = OFFSET_HZ as f64;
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

/// The 22 ft8_lib recordings and the WSJT-X FT8 sample.
pub fn ft8_recordings() -> Vec<String> {
    let mut names = reference::recorded("recordings/jt9");
    names.retain(|n| n != FT4_SAMPLE);
    assert_eq!(names.len(), 23, "the FT8 reference set");
    names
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
