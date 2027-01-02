//! The values of WsjtRustQSO.

pub mod signal_report_range {
    // WSJT-X checks -50 through +49 when it reads the transmitted report. A decode
    // outside that range must not turn the next reply into a different message type.
    pub const MINIMUM_DB: i32 = -50;
    pub const MAXIMUM_DB: i32 = 49;
}

pub mod dialogue_limits {
    // Keep recent replies through repeats and steps back without copying a whole run
    // into every interrupted QSO.
    pub const MAX_ENTRIES: usize = 16;
}

pub mod busy_other_station_limits {
    // Free text names no sender. A wider window can clear busyWith for a neighbour's
    // message, a narrower one can miss a small frequency drift.
    pub const FREE_TEXT_HZ: i64 = 10;
}

pub mod tu_window {
    // The two intervals in WSJT-X genStdMsgs keep the thanks close to the preceding
    // exchange. A delayed start could otherwise thank an unrelated OtherStation.
    pub const LAST_TRANSMISSION_S: i64 = 15;
    pub const LAST_RR73_S: i64 = 3;
}

pub mod unlogged_qso_limits {
    // Less time loses reports during an interruption. More risks carrying an old
    // exchange into a new QSO with the same OtherStation on this band.
    pub const KEPT_MINUTES: i64 = 30;
}

pub mod hound_limits {
    // WSJT-X stops calling at tHound >= 300 in widgets/mainwindow.cpp. The reply
    // timer in HoundTransmissionPolicy.cpp uses 11000 ms per second of the period.
    pub const CALLING_MS: i64 = 300_000;
    pub const REPLY_PERIODS: i64 = 11;
}

pub mod fox_verification_limits {
    // Match FOXVERIFIER_DEFAULT_TIMEOUT_MSEC in WSJT-X Network/FoxVerifier.hpp.
    // Our deadline covers the whole query including redirects.
    pub const ANSWER_MAX_MS: u64 = 5000;
}

pub mod free_slot_choice_limits {
    // Leave a gap beyond the width of the mode so small drifts do not put the
    // two signals on top of one another.
    pub const CLEARANCE_HZ: i64 = 50;
    // Starting higher leaves fewer places on a crowded band. Starting lower puts
    // more choices near the low end of the audio passband.
    pub const CANDIDATE_LOW_HZ: i64 = 500;
    // Prefer a signal below this edge without discarding higher clear places when
    // they are the only ones left.
    pub const UPPER_EDGE_HZ: i64 = 2400;
}
