//! The values of WsjtRustTransmit.

pub mod transmit {
    pub const LATEST_START_PCT: i64 = 75;
}

// WSJT-X Modulator::startAt counts from the period boundary. FT4 includes its leading
// ramp here, so the decoder's nominal sync time would put the whole frame late.
pub mod start_window {
    pub const FT8_AUDIO_DELAY_MS: i64 = 500;
    pub const FT4_AUDIO_DELAY_MS: i64 = 300;
}

// WSJT-X's Tx frequency field takes 200 to 5000 Hz. This range is narrower, so that another station
// with this program reads what is sent ('CL-010-52'). Receive finds no signal near 5000 Hz. At
// 200 Hz it loses many of FT4: as in WSJT-X, its search drops a signal it estimates below 200 Hz,
// and the estimate is off by about 1 Hz.
pub mod tx_offset_range {
    pub const MINIMUM_HZ: i64 = 210;
    pub const MAXIMUM_HZ: i64 = 3450;
}

pub mod release_limits {
    // Allow the output to drain after the nominal last sample, but bound the time the
    // transmitter can be held if the start or end notification never arrives.
    pub const RELEASE_MARGIN_MS: i64 = 1000;
}

pub mod tune_tone {
    // WSJT-X MainWindow::transmit uses the Tx frequency minus XIT for Tune. Unless the
    // operator specifies an offset, use the middle of the passband for Tune and level
    // finding so a message near a filter edge does not set the test frequency.
    pub const TONE_HZ: i64 = 1500;
    // WSJT-X Configuration lets the operator change or disable TuneWatchdog. Keep its
    // default compulsory so an unattended tone cannot hold the transmitter indefinitely.
    pub const LIMIT_SECONDS: i64 = 90;
}

pub mod encode_reference {
    pub const TONE_ZERO_HZ: f64 = 1500.0;
}

pub mod waveform_match {
    pub const MIN_CORRELATION: f64 = 0.9999;
    pub const MAX_DIFFERENCE: f64 = 0.02;
}
