//! The values of the SysmlModel that Receive works by.

/// WsjtRustReceive::RxOffsetRange.
pub mod rx_offset_range {
    /// minimumHz.
    pub const MINIMUM_HZ: i64 = 200;
    /// maximumHz.
    pub const MAXIMUM_HZ: i64 = 5000;
}

/// WsjtRustReceive::FreeSlotLimits.
pub mod free_slot_limits {
    /// highestFreeLevelDb.
    pub const HIGHEST_FREE_LEVEL_DB: i32 = 1;
    /// periodsPerParity.
    pub const PERIODS_PER_PARITY: usize = 4;
    /// stepHz.
    pub const STEP_HZ: i64 = 10;
    /// ft8SignalHz.
    pub const FT8_SIGNAL_HZ: i64 = 50;
    /// ft4SignalHz.
    pub const FT4_SIGNAL_HZ: i64 = 90;
}

/// WsjtRustReceive::FreeSlotRange.
pub mod free_slot_range {
    /// ft8LowHz.
    pub const FT8_LOW_HZ: i64 = 300;
    /// ft8HighHz.
    pub const FT8_HIGH_HZ: i64 = 2650;
    /// ft4LowHz.
    pub const FT4_LOW_HZ: i64 = 300;
    /// ft4HighHz.
    pub const FT4_HIGH_HZ: i64 = 2610;
}

/// WsjtRustReceive::DecoderRunSchedule.
pub mod decoder_run_schedule {
    /// ft8FirstSamples.
    pub const FT8_FIRST_SAMPLES: i64 = 141_696;
    /// ft8SecondSamples.
    pub const FT8_SECOND_SAMPLES: i64 = 162_432;
    /// ft8FinalSamples.
    pub const FT8_FINAL_SAMPLES: i64 = 172_800;
    /// ft8FirstLimitMs.
    pub const FT8_FIRST_LIMIT_MS: i64 = 13_400;
    /// ft8SecondLimitMs.
    pub const FT8_SECOND_LIMIT_MS: i64 = 14_300;
    /// firstStallMs.
    pub const FIRST_STALL_MS: i64 = 300_000;
    /// ft8StallMs.
    pub const FT8_STALL_MS: i64 = 10_000;
    /// ft4StallMs.
    pub const FT4_STALL_MS: i64 = 6000;
}

/// WsjtRustReceive::AudioRange.
pub mod audio_range {
    /// lowHz.
    pub const LOW_HZ: i64 = 200;
    /// highHz.
    pub const HIGH_HZ: i64 = 3500;
    /// houndHighHz.
    pub const HOUND_HIGH_HZ: i64 = 1000;
}

/// WsjtRustReceive::TransmitPeriods.
pub mod transmit_periods {
    /// keptPeriods.
    pub const KEPT_PERIODS: usize = 16;
}

/// WsjtRustReceive::ReceiveLevelScale.
pub mod receive_level_scale {
    /// maxDb.
    pub const MAX_DB: i32 = 90;
    /// fullScale.
    pub const FULL_SCALE: i32 = 32_768;
    /// levelSeconds.
    pub const LEVEL_SECONDS: i64 = 1;
}

/// WsjtRustReceive::LevelMarks.
pub mod level_marks {
    /// lowBelowDb.
    pub const LOW_BELOW_DB: i32 = 15;
    /// highAboveDb.
    pub const HIGH_ABOVE_DB: i32 = 85;
}

/// WsjtRustReceive::EstimateLimits.
pub mod estimate_limits {
    /// minSnrDb.
    pub const MIN_SNR_DB: i32 = -20;
    /// maxDTMs.
    pub const MAX_DT_MS: i64 = 3000;
    /// windowSeconds.
    pub const WINDOW_SECONDS: i64 = 120;
    /// sideMarginMs.
    pub const SIDE_MARGIN_MS: i64 = 100;
    /// minStations.
    pub const MIN_STATIONS: usize = 4;
    /// sameSidePct.
    pub const SAME_SIDE_PCT: usize = 80;
}

/// WsjtRustReceive::DecoderWindow.
pub mod decoder_window {
    /// ft8BoundMs.
    pub const FT8_BOUND_MS: i64 = 2500;
    /// ft4BoundMs.
    pub const FT4_BOUND_MS: i64 = 1000;
}

/// WsjtRustReceive::CoarseRule.
pub mod coarse_rule {
    /// undecodedPeriods.
    pub const UNDECODED_PERIODS: usize = 4;
    /// ft8MinPartMs.
    pub const FT8_MIN_PART_MS: i64 = 5500;
    /// ft4MinPartMs.
    pub const FT4_MIN_PART_MS: i64 = 1300;
    /// foundWithinMs.
    pub const FOUND_WITHIN_MS: i64 = 500;
    /// agreeWithinMs.
    pub const AGREE_WITHIN_MS: i64 = 1000;
}

/// WsjtRustReceive::CQOnlyRule.
pub mod cq_only_rule {
    /// afterS.
    pub const AFTER_S: i64 = 300;
}

/// WsjtRustSettings::OperatingModeFigures.
pub mod operating_mode_figures {
    /// ft8PeriodMs.
    pub const FT8_PERIOD_MS: i64 = 15_000;
    /// ft4PeriodMs.
    pub const FT4_PERIOD_MS: i64 = 7500;
    /// ft8NominalStartMs.
    pub const FT8_NOMINAL_START_MS: i64 = 500;
    /// ft4NominalStartMs.
    pub const FT4_NOMINAL_START_MS: i64 = 500;
    /// ft4DecodeSamples.
    pub const FT4_DECODE_SAMPLES: i64 = 72_576;
}

/// WsjtRustBandPicture::ReceptionReportLimits, of which Receive uses the moments at which a period
/// takes the dial frequency ('CL-007-01').
pub mod reception_report_limits {
    /// dialTakenFt8Ms.
    pub const DIAL_TAKEN_FT8_MS: i64 = 9000;
    /// dialTakenFt4Ms.
    pub const DIAL_TAKEN_FT4_MS: i64 = 4500;
}
