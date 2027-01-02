//! The limits and the fixed values of BandPicture and of its two connections to PSK Reporter.

pub mod kept_messages {
    pub const MAXIMUM_KEPT: usize = 2048;
    pub const MINIMUM_KEPT: usize = 1024;
}

pub mod psk_spot_limits {
    /// A longer window risks acting on old propagation. A shorter one loses evidence
    /// from receivers that report only occasionally.
    pub const HEARD_WINDOW_SECONDS: i64 = 600;
    /// Bounds the number of receivers held for a busy OtherStation at the cost of losing
    /// the oldest evidence when every receiver still has a recent spot.
    pub const HEARD_MAX: usize = 256;
    /// maxFieldLength, in characters.
    pub const MAX_FIELD_LENGTH: usize = 16;
}

pub mod feed_session {
    pub const BROKER_HOST: &str = "mqtt.pskreporter.info";
    pub const BROKER_PORT: u16 = 1884;
    /// A slow handshake gets a fresh allowance after each answer, so a silent peer
    /// cannot hold a connection attempt open indefinitely.
    pub const STEP_WAIT_SECONDS: i64 = 10;
    pub const KEEP_ALIVE_SECONDS: i64 = 60;
    /// Bound the MQTT Remaining Length before waiting for the body of an oversized packet.
    pub const MAX_PACKET_BYTES: usize = 4096;
    /// Back off after a failure so a broker outage does not turn into a flood of attempts.
    pub const FIRST_RETRY_SECONDS: i64 = 5;
    /// Caps the delay before a recovered broker can be tried again.
    pub const MAX_RETRY_SECONDS: i64 = 300;
    /// A connection that keeps dropping just after it opens should not reset the backoff.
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
    /// WSJT-X's PSKReporter.cpp adds one second to its minimum reporting interval.
    pub const SEND_SECONDS: i64 = 121;
    /// As in WSJT-X, let an OtherStation reappear on the map without reporting every decode.
    pub const REPEAT_SECONDS: i64 = 300;
    /// WSJT-X's addRemoteStation exempts reports above this frequency from the repeat limit.
    pub const LIMIT_ABOVE_HZ: i64 = 49_000_000;
    /// As in PSKReporter.cpp, bound the backlog at the cost of the oldest unsent spot.
    pub const WAITING_MAX: usize = 2048;
    /// WSJT-X counts flushes in send intervals, including those with no new spots.
    pub const FLUSH_SEND_MOMENTS: u64 = 125;
    /// UDP has no session. A restarted collector needs the templates again even
    /// if one datagram is lost (PSKReporter.cpp, descriptor timer).
    pub const TEMPLATE_SEND_MOMENTS: u64 = 3;
    pub const TEMPLATE_SECONDS: i64 = 3600;
    /// WSJT-X's okToPost waits four fifths of a period so a decode from before
    /// retuning is not attributed to the new DialFrequency.
    pub const DIAL_SETTLE_FT8_SECONDS: i64 = 12;
    pub const DIAL_SETTLE_FT4_SECONDS: i64 = 6;
    pub const DIAL_TAKEN_FT8_MS: i64 = 9000;
    pub const DIAL_TAKEN_FT4_MS: i64 = 4500;
}

pub mod reception_report_link {
    pub const COLLECTOR_HOST: &str = "report.pskreporter.info";
    pub const COLLECTOR_PORT: u16 = 4739;
    /// WSJT-X's 1000-byte packet budget less the IPv6 and UDP headers (40 and 8 bytes).
    pub const MAX_PAYLOAD_BYTES: usize = 952;
}
