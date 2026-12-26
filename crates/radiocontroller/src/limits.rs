//! The values of WsjtRustRadioController.

pub mod audio_drive {
    /// levelMinDb and levelMaxDb, the range the settings keep commonAudioDrive in too.
    pub use wsjt_rust_settings::audio_drive::{LEVEL_MAX_DB, LEVEL_MIN_DB};
    pub const STEP_DB: i64 = 1;
    pub const PLAYBACK_SCALE: f64 = 0.5;
    pub const TUNE_READ_MS: i64 = 1000;
    pub const METER_READ_MAX_MS: i64 = 400;
}

pub mod level_finding {
    pub const START_DB: i64 = -30;
    pub const SETTLE_MS: i64 = 400;
    pub const SWR_FAULT_X10: i64 = 30;
}

pub mod level_monitor {
    pub const METER_MIN_REMAINING_MS: i64 = 2000;
    pub const ALC_LIMIT_PCT: i64 = 2;
    pub const ALC_HIGH_PCT: i64 = 50;
    pub const TARGET_PCT: i64 = 90;
    pub const PO_LOW_PCT: i64 = 50;
    pub const SWR_HIGH_X10: i64 = 20;
    pub const CONSECUTIVE_READINGS: i64 = 3;
}

pub mod split_rule {
    pub const SHIFT_STEP_HZ: i64 = 500;
    pub const TONE_LOW_HZ: i64 = 1500;
}

pub mod link_times {
    pub const POLL_MS: i64 = 500;
    pub const CONNECT_MAX_MS: i64 = 5000;
    pub const FIRST_RETRY_SECONDS: i64 = 1;
    pub const MAX_RETRY_SECONDS: i64 = 8;
}

pub mod cat_link {
    pub const FAILED_READINGS: i64 = 3;
}

pub mod radio_link_log {
    pub const FILE_NAME: &str = "radio-link.log";
    pub const ROTATE_BYTES: u64 = 4_194_304;
}

pub mod keying_limits {
    pub const SWITCH_MAX_MS: i64 = 1000;
    pub const SWITCH_SETTLE_MS: i64 = 100;
    pub const CLOSING_RELEASE_MAX_MS: i64 = 250;
}

pub mod radio_mode_limits {
    pub const RADIO_PASSBAND_HZ: i64 = 3000;
}

pub mod reopen_wait {
    pub const FIRST_RETRY_MS: i64 = 1000;
    pub const MAX_RETRY_MS: i64 = 8000;
}

pub mod output_limits {
    pub const SAMPLE_RATE_HZ: u32 = 48_000;
    pub const OPEN_MAX_MS: i64 = 1000;
    pub const STALL_MS: i64 = 500;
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
    pub const REANCHOR_MS: i64 = 50;
}
