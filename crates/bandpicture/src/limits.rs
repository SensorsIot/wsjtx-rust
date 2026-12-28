//! The limits and the fixed values of BandPicture and of its two connections to PSK Reporter.

pub mod kept_messages {
    pub const MAXIMUM_KEPT: usize = 2048;
    pub const MINIMUM_KEPT: usize = 1024;
}

pub mod psk_spot_limits {
    pub const HEARD_WINDOW_SECONDS: i64 = 600;
    pub const HEARD_MAX: usize = 256;
    /// maxFieldLength, in characters.
    pub const MAX_FIELD_LENGTH: usize = 16;
}

pub mod feed_session {
    pub const BROKER_HOST: &str = "mqtt.pskreporter.info";
    pub const BROKER_PORT: u16 = 1884;
    pub const STEP_WAIT_SECONDS: i64 = 10;
    pub const KEEP_ALIVE_SECONDS: i64 = 60;
    pub const MAX_PACKET_BYTES: usize = 4096;
    pub const FIRST_RETRY_SECONDS: i64 = 5;
    pub const MAX_RETRY_SECONDS: i64 = 300;
    pub const STABLE_SESSION_SECONDS: i64 = 60;
}

/// WsjtRustBandPicture::ReceptionReport, its fixed values.
pub mod reception_report {
    pub const ANTENNA_INFORMATION: &str = "";
    /// decodingSoftware, without the space and the program's version after it.
    pub const DECODING_SOFTWARE_NAME: &str = "wsjt-rust";
    /// rigInformation while the settings name no radio.
    pub const NO_RIG_INFORMATION: &str = "No CAT control";
}

pub mod reception_report_limits {
    pub const SEND_SECONDS: i64 = 121;
    pub const REPEAT_SECONDS: i64 = 300;
    pub const LIMIT_ABOVE_HZ: i64 = 49_000_000;
    pub const WAITING_MAX: usize = 2048;
    pub const FLUSH_SEND_MOMENTS: u64 = 125;
    pub const TEMPLATE_SEND_MOMENTS: u64 = 3;
    pub const TEMPLATE_SECONDS: i64 = 3600;
    pub const DIAL_SETTLE_FT8_SECONDS: i64 = 12;
    pub const DIAL_SETTLE_FT4_SECONDS: i64 = 6;
    pub const DIAL_TAKEN_FT8_MS: i64 = 9000;
    pub const DIAL_TAKEN_FT4_MS: i64 = 4500;
}

pub mod reception_report_link {
    pub const COLLECTOR_HOST: &str = "report.pskreporter.info";
    pub const COLLECTOR_PORT: u16 = 4739;
    pub const MAX_PAYLOAD_BYTES: usize = 952;
}
