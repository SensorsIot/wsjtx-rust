//! The values of WsjtRustTransmit.

pub mod transmit {
    pub const LATEST_START_PCT: i64 = 75;
}

pub mod start_window {
    pub const FT8_AUDIO_DELAY_MS: i64 = 500;
    pub const FT4_AUDIO_DELAY_MS: i64 = 300;
}

pub mod tx_offset_range {
    pub const MINIMUM_HZ: i64 = 200;
    pub const MAXIMUM_HZ: i64 = 5000;
}

pub mod release_limits {
    pub const RELEASE_MARGIN_MS: i64 = 1000;
}

pub mod tune_tone {
    pub const TONE_HZ: i64 = 1500;
    pub const LIMIT_SECONDS: i64 = 90;
}

pub mod message_text_limits {
    pub const MAX_CHARACTERS: usize = 37;
}

pub mod free_text_limits {
    pub const ALPHABET: &str = " 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ+-./?";
    pub const MAX_CHARACTERS: usize = 13;
}

pub mod encode_reference {
    pub const TONE_ZERO_HZ: f64 = 1500.0;
}

pub mod waveform_match {
    pub const MIN_CORRELATION: f64 = 0.9999;
    pub const MAX_DIFFERENCE: f64 = 0.02;
}
