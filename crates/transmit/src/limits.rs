//! The values of WstxTransmit.

/// WstxTransmit::Transmit.
pub mod transmit {
    /// latestStartPct.
    pub const LATEST_START_PCT: i64 = 75;
}

/// WstxTransmit::StartWindow.
pub mod start_window {
    /// ft8AudioDelayMs.
    pub const FT8_AUDIO_DELAY_MS: i64 = 500;
    /// ft4AudioDelayMs.
    pub const FT4_AUDIO_DELAY_MS: i64 = 300;
}

/// WstxTransmit::TxOffsetRange.
pub mod tx_offset_range {
    /// minimumHz.
    pub const MINIMUM_HZ: i64 = 200;
    /// maximumHz.
    pub const MAXIMUM_HZ: i64 = 5000;
}

/// WstxTransmit::ReleaseLimits.
pub mod release_limits {
    /// releaseMarginMs.
    pub const RELEASE_MARGIN_MS: i64 = 1000;
    /// releaseBoundFT8Ms.
    pub const RELEASE_BOUND_FT8_MS: i64 = 14_500;
    /// releaseBoundFT4Ms.
    pub const RELEASE_BOUND_FT4_MS: i64 = 7000;
}

/// WstxTransmit::TuneTone.
pub mod tune_tone {
    /// toneHz.
    pub const TONE_HZ: i64 = 1500;
    /// limitSeconds.
    pub const LIMIT_SECONDS: i64 = 90;
}

/// WstxTransmit::MessageTextLimits.
pub mod message_text_limits {
    /// maxCharacters.
    pub const MAX_CHARACTERS: usize = 37;
}

/// WstxTransmit::FreeTextLimits.
pub mod free_text_limits {
    /// alphabet.
    pub const ALPHABET: &str = " 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ+-./?";
    /// maxCharacters.
    pub const MAX_CHARACTERS: usize = 13;
}

/// WstxTransmit::EncodeReference.
pub mod encode_reference {
    /// toneZeroHz.
    pub const TONE_ZERO_HZ: f64 = 1500.0;
}

/// WstxTransmit::WaveformMatch.
pub mod waveform_match {
    /// minCorrelation.
    pub const MIN_CORRELATION: f64 = 0.9999;
    /// maxDifference.
    pub const MAX_DIFFERENCE: f64 = 0.02;
}
