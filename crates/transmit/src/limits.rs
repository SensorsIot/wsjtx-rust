//! The values of WsjtRustTransmit.

/// WsjtRustTransmit::Transmit.
pub mod transmit {
    /// latestStartPct.
    pub const LATEST_START_PCT: i64 = 75;
}

/// WsjtRustTransmit::StartWindow.
pub mod start_window {
    /// ft8AudioDelayMs.
    pub const FT8_AUDIO_DELAY_MS: i64 = 500;
    /// ft4AudioDelayMs.
    pub const FT4_AUDIO_DELAY_MS: i64 = 300;
}

/// WsjtRustTransmit::TxOffsetRange.
pub mod tx_offset_range {
    /// minimumHz.
    pub const MINIMUM_HZ: i64 = 200;
    /// maximumHz.
    pub const MAXIMUM_HZ: i64 = 5000;
}

/// WsjtRustTransmit::ReleaseLimits.
pub mod release_limits {
    /// releaseMarginMs.
    pub const RELEASE_MARGIN_MS: i64 = 1000;
}

/// WsjtRustTransmit::TuneTone.
pub mod tune_tone {
    /// toneHz.
    pub const TONE_HZ: i64 = 1500;
    /// limitSeconds.
    pub const LIMIT_SECONDS: i64 = 90;
}

/// WsjtRustTransmit::MessageTextLimits.
pub mod message_text_limits {
    /// maxCharacters.
    pub const MAX_CHARACTERS: usize = 37;
}

/// WsjtRustTransmit::FreeTextLimits.
pub mod free_text_limits {
    /// alphabet.
    pub const ALPHABET: &str = " 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ+-./?";
    /// maxCharacters.
    pub const MAX_CHARACTERS: usize = 13;
}

/// WsjtRustTransmit::EncodeReference.
pub mod encode_reference {
    /// toneZeroHz.
    pub const TONE_ZERO_HZ: f64 = 1500.0;
}

/// WsjtRustTransmit::WaveformMatch.
pub mod waveform_match {
    /// minCorrelation.
    pub const MIN_CORRELATION: f64 = 0.9999;
    /// maxDifference.
    pub const MAX_DIFFERENCE: f64 = 0.02;
}
