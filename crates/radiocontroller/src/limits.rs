//! The values of WstxRadioController.

/// WstxRadioController::TxLevel.
pub mod tx_level {
    /// levelMinDb and levelMaxDb, the range the settings keep commonTxLevel in too.
    pub use wstx_settings::tx_level::{LEVEL_MAX_DB, LEVEL_MIN_DB};
    /// stepDb.
    pub const STEP_DB: i64 = 1;
    /// playbackScale.
    pub const PLAYBACK_SCALE: f64 = 0.5;
    /// tuneReadMs.
    pub const TUNE_READ_MS: i64 = 1000;
    /// meterReadMaxMs.
    pub const METER_READ_MAX_MS: i64 = 400;
}

/// WstxRadioController::LevelFinding.
pub mod level_finding {
    /// startDb.
    pub const START_DB: i64 = -30;
    /// settleMs.
    pub const SETTLE_MS: i64 = 400;
    /// swrFaultX10.
    pub const SWR_FAULT_X10: i64 = 30;
}

/// WstxRadioController::LevelMonitor.
pub mod level_monitor {
    /// meterMinRemainingMs.
    pub const METER_MIN_REMAINING_MS: i64 = 2000;
    /// alcLimitPct.
    pub const ALC_LIMIT_PCT: i64 = 8;
    /// alcHighPct.
    pub const ALC_HIGH_PCT: i64 = 50;
    /// stepUpBelowPct.
    pub const STEP_UP_BELOW_PCT: i64 = 80;
    /// poLowPct.
    pub const PO_LOW_PCT: i64 = 50;
    /// swrHighX10.
    pub const SWR_HIGH_X10: i64 = 20;
    /// consecutiveReadings.
    pub const CONSECUTIVE_READINGS: i64 = 3;
}

/// WstxRadioController::SplitRule.
pub mod split_rule {
    /// shiftStepHz.
    pub const SHIFT_STEP_HZ: i64 = 500;
    /// toneLowHz.
    pub const TONE_LOW_HZ: i64 = 1500;
}

/// WstxRadioController::LinkTimes.
pub mod link_times {
    /// pollMs.
    pub const POLL_MS: i64 = 500;
    /// connectMaxMs.
    pub const CONNECT_MAX_MS: i64 = 5000;
    /// firstRetrySeconds.
    pub const FIRST_RETRY_SECONDS: i64 = 1;
    /// maxRetrySeconds.
    pub const MAX_RETRY_SECONDS: i64 = 8;
}

/// WstxRadioController::KeyingLimits.
pub mod keying_limits {
    /// switchMaxMs.
    pub const SWITCH_MAX_MS: i64 = 1000;
    /// switchSettleMs.
    pub const SWITCH_SETTLE_MS: i64 = 100;
    /// closingReleaseMaxMs.
    pub const CLOSING_RELEASE_MAX_MS: i64 = 250;
}

/// WstxRadioController::ReopenWait.
pub mod reopen_wait {
    /// firstRetryMs.
    pub const FIRST_RETRY_MS: i64 = 1000;
    /// maxRetryMs.
    pub const MAX_RETRY_MS: i64 = 8000;
}

/// WstxRadioController::OutputLimits.
pub mod output_limits {
    /// sampleRateHz.
    pub const SAMPLE_RATE_HZ: u32 = 48_000;
    /// openMaxMs.
    pub const OPEN_MAX_MS: i64 = 1000;
    /// stallMs.
    pub const STALL_MS: i64 = 500;
    /// silencePrefillMs.
    pub const SILENCE_PREFILL_MS: i64 = 20;
}

/// WstxRadioController::StreamIntake.
pub mod stream_intake {
    /// rateHz.
    pub const RATE_HZ: u32 = 48_000;
    /// channels.
    pub const CHANNELS: usize = 2;
    /// reorderPackets.
    pub const REORDER_PACKETS: usize = 5;
    /// unknownGapMs.
    pub const UNKNOWN_GAP_MS: i64 = 200;
}

/// WstxRadioController::SessionLife.
pub mod session_life {
    /// stepSeconds.
    pub const STEP_SECONDS: i64 = 5;
    /// listenSeconds.
    pub const LISTEN_SECONDS: i64 = 3;
    /// keepAliveSeconds.
    pub const KEEP_ALIVE_SECONDS: i64 = 5;
    /// admittedVersion.
    pub const ADMITTED_VERSION: &str = "1.4.0.0";
}

/// WstxRadioController::SliceMode.
pub mod slice_mode {
    /// sliceMode.
    pub const SLICE_MODE: &str = "DIGU";
}

/// WstxRadioController::CaptureStream.
pub mod capture_stream {
    /// rateHz.
    pub const RATE_HZ: u32 = 12_000;
    /// passbandHighHz.
    pub const PASSBAND_HIGH_HZ: i64 = 3500;
    /// passbandRippleDb.
    pub const PASSBAND_RIPPLE_DB: f64 = 0.1;
    /// stopbandLowHz.
    pub const STOPBAND_LOW_HZ: i64 = 5500;
    /// stopbandDb.
    pub const STOPBAND_DB: i64 = 60;
    /// queueMs.
    pub const QUEUE_MS: i64 = 500;
    /// glitchToleranceMs.
    pub const GLITCH_TOLERANCE_MS: i64 = 2;
    /// blockSamplesMax.
    pub const BLOCK_SAMPLES_MAX: usize = 240;
}

/// WstxRadioController::InputLimits.
pub mod input_limits {
    /// maxNativePacketFrames.
    pub const MAX_NATIVE_PACKET_FRAMES: usize = 8192;
}

/// WstxRadioController::CaptureClock.
pub mod capture_clock {
    /// reanchorMs.
    pub const REANCHOR_MS: i64 = 50;
    /// rateKnownSeconds.
    pub const RATE_KNOWN_SECONDS: i64 = 60;
    /// driftWarnPpm.
    pub const DRIFT_WARN_PPM: i64 = 1000;
}
