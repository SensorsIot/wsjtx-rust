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
    pub const ECLIPSE_HOURS: i64 = 6;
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

pub const ECLIPSE_MOMENTS: [&str; 26] = [
    "2023-06-10T21:30:00Z",
    "2023-06-15T18:00:00Z",
    "2023-07-01T18:00:00Z",
    "2023-07-15T18:00:00Z",
    "2023-08-01T18:00:00Z",
    "2023-08-15T18:00:00Z",
    "2023-09-01T18:00:00Z",
    "2023-09-15T18:00:00Z",
    "2023-10-01T18:00:00Z",
    "2023-10-14T18:00:40Z",
    "2024-04-08T18:18:29Z",
    "2024-10-02T18:46:13Z",
    "2025-03-29T10:48:36Z",
    "2025-09-21T19:43:04Z",
    "2026-02-17T12:13:05Z",
    "2026-08-12T17:47:05Z",
    "2027-02-06T16:00:47Z",
    "2027-08-02T10:04:49Z",
    "2028-01-26T15:08:58Z",
    "2028-07-22T02:56:39Z",
    "2029-01-14T17:13:47Z",
    "2029-06-12T04:06:13Z",
    "2029-07-11T15:37:18Z",
    "2029-12-05T15:03:57Z",
    "2030-06-01T06:29:13Z",
    "2030-11-25T06:51:37Z",
];
