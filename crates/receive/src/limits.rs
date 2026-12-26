//! The values of the SysmlModel that Receive works by.

pub mod rx_offset_range {
    pub const MINIMUM_HZ: i64 = 200;
    pub const MAXIMUM_HZ: i64 = 5000;
}

pub mod free_slot_limits {
    pub const HIGHEST_FREE_LEVEL_DB: i32 = 1;
    pub const PERIODS_PER_PARITY: usize = 4;
    pub const STEP_HZ: i64 = 10;
    pub const FT8_SIGNAL_HZ: i64 = 50;
    pub const FT4_SIGNAL_HZ: i64 = 90;
}

pub mod free_slot_range {
    pub const FT8_LOW_HZ: i64 = 300;
    pub const FT8_HIGH_HZ: i64 = 2650;
    pub const FT4_LOW_HZ: i64 = 300;
    pub const FT4_HIGH_HZ: i64 = 2610;
}

pub mod decoder_run_schedule {
    pub const FT8_FIRST_SAMPLES: i64 = 141_696;
    pub const FT8_SECOND_SAMPLES: i64 = 162_432;
    pub const FT8_FINAL_SAMPLES: i64 = 172_800;
    pub const FT8_FIRST_LIMIT_MS: i64 = 13_400;
    pub const FT8_SECOND_LIMIT_MS: i64 = 14_300;
    pub const FIRST_STALL_MS: i64 = 300_000;
    pub const FT8_STALL_MS: i64 = 10_000;
    pub const FT4_STALL_MS: i64 = 6000;
}

pub mod audio_range {
    pub const LOW_HZ: i64 = 200;
    pub const HIGH_HZ: i64 = 3500;
    pub const HOUND_HIGH_HZ: i64 = 1000;
}

pub mod transmit_periods {
    pub const KEPT_PERIODS: usize = 16;
}

pub mod receive_level_scale {
    pub const MAX_DB: i32 = 90;
    pub const FULL_SCALE: i32 = 32_768;
    pub const LEVEL_SECONDS: i64 = 1;
}

pub mod level_marks {
    pub const LOW_BELOW_DB: i32 = 15;
    pub const HIGH_ABOVE_DB: i32 = 85;
}

pub mod estimate_limits {
    pub const MIN_SNR_DB: i32 = -20;
    pub const MAX_DT_MS: i64 = 3000;
    pub const WINDOW_SECONDS: i64 = 120;
    pub const SIDE_MARGIN_MS: i64 = 100;
    pub const MIN_STATIONS: usize = 4;
    pub const SAME_SIDE_PCT: usize = 80;
}

pub mod decoder_window {
    pub const FT8_BOUND_MS: i64 = 2500;
    pub const FT4_BOUND_MS: i64 = 1000;
}

pub mod coarse_rule {
    pub const UNDECODED_PERIODS: usize = 4;
    pub const FT8_MIN_PART_MS: i64 = 5500;
    pub const FT4_MIN_PART_MS: i64 = 1300;
    pub const FOUND_WITHIN_MS: i64 = 500;
    pub const AGREE_WITHIN_MS: i64 = 1000;
}

pub mod cq_only_rule {
    pub const AFTER_S: i64 = 300;
}

pub mod operating_mode_figures {
    pub const FT8_PERIOD_MS: i64 = 15_000;
    pub const FT4_PERIOD_MS: i64 = 7500;
    pub const FT8_NOMINAL_START_MS: i64 = 500;
    pub const FT4_NOMINAL_START_MS: i64 = 500;
    pub const FT4_DECODE_SAMPLES: i64 = 72_576;
}

/// WsjtRustBandPicture::ReceptionReportLimits, of which Receive uses the moments at which a period
/// takes the dial frequency ('CL-007-01').
pub mod reception_report_limits {
    pub const DIAL_TAKEN_FT8_MS: i64 = 9000;
    pub const DIAL_TAKEN_FT4_MS: i64 = 4500;
}
