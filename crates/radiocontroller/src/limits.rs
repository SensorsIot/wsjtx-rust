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
    /// From the first sample of a transmission to its first reading: the sound reaches the radio
    /// some 0.1 s after it is written, and the meters follow it.
    pub const SETTLE_MS: i64 = 500;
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
    /// The most the audio drive goes up from one transmission to the next. The power meter of an
    /// IC-7300 reads far too low at a small output power: believed, it would drive the radio far
    /// into the ALC. From the ALC limit, this much more gives some 18 percent ALC.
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
    /// A radio that does not tell its attenuator or its preamp is asked so often for it on a link.
    /// Each question it leaves without an answer holds up a key that falls due meanwhile.
    pub const FAILED_QUESTIONS: i64 = 3;
    /// How often the attenuator and the preamp are asked for. Two such times and one answer that does
    /// not come stay within the five seconds of 'CL-008-22'.
    pub const QUESTION_MS: i64 = 2000;
}

pub mod port_search {
    /// Windows can list a port that has just come before it lets a program open it.
    pub const OPENINGS_MAX: usize = 3;
    pub const REOPEN_MS: i64 = 1000;
    /// A search asks the kept place again with the model's time for an answer divided by this. With
    /// the whole time, a radio switched on again would be found after some 25 s in place of 20.
    pub const KEPT_AGAIN_DIVISOR: i64 = 2;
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
    /// How long a transmission that starts later than its first sample rises. It is the rise of
    /// FT4; that of FT8 is 20 ms, so none starts harder than one in time.
    pub const LATE_RISE_MS: i64 = 48;
    /// From the last frame played until the sound has left the radio: WSJT-X's own wait, ptt0Timer
    /// of MainWindow::stopTx (tail_ms in decisionFor of Audio/TxPlaybackDiagnostics.cpp). WSJT-X
    /// starts it by the clock, some 0.5 s (FT8) or 0.7 s (FT4) after the last sample. Here it starts
    /// with the last frame played, which the AudioEndpoint tells: the PTT is on only as long as
    /// the radio needs.
    pub const LEAVES_RADIO_MS: i64 = 200;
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
    pub const STOPBAND_LOW_HZ: i64 = 5500;
    pub const QUEUE_MS: i64 = 500;
    pub const GLITCH_TOLERANCE_MS: i64 = 2;
    pub const BLOCK_SAMPLES_MAX: usize = 240;
}

pub mod capture_clock {
    /// A smaller threshold follows timestamp jitter. A larger one lets the samples
    /// drift further from the decoder's period boundary.
    pub const REANCHOR_MS: i64 = 50;
}
