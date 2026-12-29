//! Radio control limits and values shared with the shack and its settings.

pub mod audio_drive {
    /// levelMinDb and levelMaxDb, the range the settings keep commonAudioDrive in too.
    pub use wsjt_rust_settings::audio_drive::{LEVEL_MAX_DB, LEVEL_MIN_DB};
    pub const STEP_DB: i64 = 1;
    /// Longer intervals leave a bad load undetected for longer between readings.
    pub const TUNE_READ_MS: i64 = 1000;
    /// The three meters share a deadline so a slow reading cannot keep PTT waiting
    /// for three full command timeouts.
    pub const METER_READ_MAX_MS: i64 = 400;
}

pub mod level_finding {
    /// A recovery tone must probe the load gently before returning to the operator's level.
    pub const START_DB: i64 = -30;
    pub const SETTLE_MS: i64 = 400;
    /// The same trip point protects a message, a Tune and a level finding, even without ALC.
    pub const SWR_FAULT_X10: i64 = 30;
}

pub mod level_monitor {
    /// From the first sample of a transmission to its first reading, and from a change of its audio
    /// drive to the next one. A change plays after some 0.1 s, and the ALC of an IC-7300 begins to
    /// fall some 0.1 s after that: read earlier, it could look as if it had stopped falling.
    pub const SETTLE_MS: i64 = 500;
    /// From the beginning of a reading in which the ALC still falls to the next one. The ALC of an
    /// IC-7300 takes up to 2.3 s to follow the audio drive down.
    pub const ALC_FALLS_READ_MS: i64 = 250;
    /// The ALC has stopped falling when it is at most this much lower than in the reading before: a
    /// steady one moves by one step of the IC-7300's meter, 0.8 percent, a falling one loses some 8
    /// percent in ALC_FALLS_READ_MS.
    pub const ALC_STEADY_PCT: i64 = 1;
    /// On the IC-7300 at 40 m, 1.7% ALC gave 93% power. Another dB gained only 0.3
    /// percentage points of power at the cost of another 6 to 7 points of ALC.
    pub const ALC_LIMIT_PCT: i64 = 2;
    pub const ALC_HIGH_PCT: i64 = 50;
    /// Leave headroom below the selected power so the controller need not chase the
    /// last few percent into compression.
    pub const TARGET_PCT: i64 = 90;
    /// Less than this share of the band's output power is much less.
    pub const PO_LOW_PCT: i64 = 50;
    /// Up to this output power of a band the meter of an IC-7300 reads it too low to be judged.
    pub const PO_NOT_JUDGED_PCT: i64 = 5;
    /// The ALC an IC-7300 takes off for each dB less, at the least.
    pub const ALC_PCT_PER_DB: i64 = 6;
    /// The step up in a running transmission: it doubles the output power, so that less than half of
    /// the band's does not pass it.
    pub const UP_STEP_DB: i64 = 3;
    pub const SWR_HIGH_X10: i64 = 20;
    /// Count messages so one long transmission cannot trigger a persistent warning alone.
    pub const CONSECUTIVE_TRANSMISSIONS: i64 = 3;
}

pub mod split_rule {
    pub const SHIFT_STEP_HZ: i64 = 500;
    pub const TONE_LOW_HZ: i64 = 1500;
}

pub mod link_times {
    /// WSJT-X's PollingTransceiver::do_post_start uses this interval. A longer one
    /// delays detection of an unexpected key or a dial moved at the radio.
    pub const POLL_MS: i64 = 500;
    /// A hung call must eventually leave the radio unavailable even if the driver
    /// has yet to return control of the port.
    pub const CONNECT_MAX_MS: i64 = 5000;
    /// WSJT-X tries once more and then waits for the operator. The shack tries without end, since
    /// nobody may be there. Try soon after a transient loss, then give a disconnected rig time to return.
    pub const FIRST_RETRY_SECONDS: i64 = 1;
    pub const MAX_RETRY_SECONDS: i64 = 8;
}

pub mod cat_link {
    /// WSJT-X takes its rig offline at the first poll that fails.
    /// An isolated bad read need not cost a QSO. An unanswered write is different
    /// because it may already have changed the radio.
    pub const FAILED_READINGS: i64 = 3;
}

pub mod port_search {
    /// Windows can list a port that has just come before it lets a program open it.
    pub const OPENINGS_MAX: usize = 3;
    pub const REOPEN_MS: i64 = 1000;
}

pub mod radio_link_log {
    pub const FILE_NAME: &str = "radio-link.log";
    pub const ROTATE_BYTES: u64 = 4_194_304;
}

pub mod keying_limits {
    /// Shorter waits can reject a slow switch. Longer waits delay release after a bad key.
    pub const SWITCH_MAX_MS: i64 = 1000;
    /// Some rigs cannot take another CAT command while PTT switches. WSJT-X waits
    /// this long in TransceiverBase::set for the same reason.
    pub const SWITCH_SETTLE_MS: i64 = 100;
    /// A slow answer must leave time for the dial and port before the shack stops waiting.
    pub const CLOSING_RELEASE_MAX_MS: i64 = 250;
}

pub mod radio_mode_limits {
    /// A narrower filter can cut off signals near the top of the audio band.
    pub const RADIO_PASSBAND_HZ: i64 = 3000;
}

pub mod reopen_wait {
    /// Repeated opens on a missing device must leave time for the other stations.
    pub const FIRST_RETRY_MS: i64 = 1000;
    pub const MAX_RETRY_MS: i64 = 8000;
}

pub mod output_limits {
    pub const SAMPLE_RATE_HZ: u32 = 48_000;
    pub const OPEN_MAX_MS: i64 = 1000;
    /// A stalled device could otherwise hold PTT while the operator hears nothing.
    pub const STALL_MS: i64 = 500;
    /// Keep the device running between messages without queuing a long silent lead-in.
    pub const SILENCE_PREFILL_MS: i64 = 20;
}

pub mod stream_intake {
    pub const RATE_HZ: u32 = 48_000;
    pub const CHANNELS: usize = 2;
    pub const REORDER_PACKETS: usize = 5;
    pub const UNKNOWN_GAP_MS: i64 = 200;
}

pub mod session_life {
    pub const STEP_SECONDS: i64 = 5;
    pub const LISTEN_SECONDS: i64 = 3;
    pub const KEEP_ALIVE_SECONDS: i64 = 5;
    pub const ADMITTED_VERSION: &str = "1.4.0.0";
}

pub mod slice_mode {
    pub const SLICE_MODE: &str = "DIGU";
}

pub mod capture_stream {
    pub const RATE_HZ: u32 = 12_000;
    pub const PASSBAND_HIGH_HZ: i64 = 3500;
    pub const PASSBAND_RIPPLE_DB: f64 = 0.1;
    pub const STOPBAND_LOW_HZ: i64 = 5500;
    pub const STOPBAND_DB: i64 = 60;
    pub const QUEUE_MS: i64 = 500;
    pub const GLITCH_TOLERANCE_MS: i64 = 2;
    pub const BLOCK_SAMPLES_MAX: usize = 240;
}

pub mod capture_clock {
    /// A smaller threshold follows timestamp jitter. A larger one lets the samples
    /// drift further from the decoder's period boundary.
    pub const REANCHOR_MS: i64 = 50;
}
