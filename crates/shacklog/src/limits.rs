//! The limits of the shack log and the fixed values of its connection to the external logs.

/// WsjtRustShackLog::LogLimits.
pub mod log_limits {
    /// fileWaitSeconds, of the time that has passed.
    pub const FILE_WAIT_SECONDS: i64 = 5;
    /// fieldCharactersMax, in characters.
    pub const FIELD_CHARACTERS_MAX: usize = 1024;
    /// consolidationSeconds.
    pub const CONSOLIDATION_SECONDS: i64 = 120;
    /// lotwUploadMaxSeconds, of the time that has passed.
    pub const LOTW_UPLOAD_MAX_SECONDS: i64 = 45;
    /// lotwFirstPartQSOsMax.
    pub const LOTW_FIRST_PART_QSOS_MAX: usize = 100;
    /// lotwPartQSOsMax.
    pub const LOTW_PART_QSOS_MAX: usize = 1000;
    /// lotwNotSignedShownMax.
    pub const LOTW_NOT_SIGNED_SHOWN_MAX: usize = 100;
}

/// WsjtRustShackLog::LogFile.
pub mod log_file {
    /// fileName.
    pub const FILE_NAME: &str = "wsjt-rust-shacklog-<callsign>.adi";
    /// fileNameWithoutCallsign.
    pub const FILE_NAME_WITHOUT_CALLSIGN: &str = "wsjt-rust-shacklog.adi";
}

/// WsjtRustShackLog::ProtocolValues.
pub mod protocol_values {
    /// firstSchema.
    pub const FIRST_SCHEMA: u32 = 2;
    /// schemaMax.
    pub const SCHEMA_MAX: u32 = 3;
    /// pulseSeconds, of the time that has passed.
    pub const PULSE_SECONDS: i64 = 15;
    /// instanceName.
    pub const INSTANCE_NAME: &str = "wsjt-rust";
    /// udpTargetsMax.
    pub const UDP_TARGETS_MAX: usize = 16;
    /// decodeHoldShare, a share of a period, of the time that has passed.
    pub const DECODE_HOLD_SHARE: f64 = 0.6;
}
