//! The values of WsjtRustQSO.

pub mod signal_report_range {
    pub const MINIMUM_DB: i32 = -50;
    pub const MAXIMUM_DB: i32 = 49;
}

pub mod dialogue_limits {
    pub const MAX_ENTRIES: usize = 16;
}

pub mod busy_other_station_limits {
    pub const FREE_TEXT_HZ: i64 = 10;
}

pub mod tu_window {
    pub const LAST_TRANSMISSION_S: i64 = 15;
    pub const LAST_RR73_S: i64 = 3;
}

pub mod unlogged_qso_limits {
    pub const KEPT_MINUTES: i64 = 30;
}

pub mod hound_limits {
    pub const CALLING_MS: i64 = 300_000;
    pub const REPLY_PERIODS: i64 = 11;
}

pub mod fox_verification_limits {
    pub const ANSWER_MAX_MS: u64 = 5000;
}

pub mod free_slot_choice_limits {
    pub const CLEARANCE_HZ: i64 = 50;
    pub const CANDIDATE_LOW_HZ: i64 = 500;
    pub const UPPER_EDGE_HZ: i64 = 2400;
}
