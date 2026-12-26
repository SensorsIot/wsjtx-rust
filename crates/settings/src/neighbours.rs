//! The definitions of the neighbour parts that cross the ports of ShackSettings or bound its
//! rules.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Activity {
    None,
    NaVhf,
    EuVhf,
    WwDigi,
    ArrlDigi,
    FieldDay,
    Rtty,
    Hound,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HamlibRig {
    pub manufacturer: String,
    pub model_name: String,
    pub on_serial_port: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitOperation {
    NoSplit,
    Rig,
    FakeIt,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BandLevel {
    pub band: String,
    pub drive_db: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BandPower {
    pub band: String,
    pub power_pct: i64,
}

/// WsjtRustRadioController::AudioDrive: the range of keptCommonAudioDrive.
pub mod audio_drive {
    pub const LEVEL_MIN_DB: i64 = -40;
    pub const LEVEL_MAX_DB: i64 = 0;
}

/// WsjtRustShackLog::LogLimits: the length of qsoComment.
pub mod log_limits {
    pub const FIELD_CHARACTERS_MAX: usize = 1024;
}

/// WsjtRustShackLog::ProtocolValues: the count of udpTargets.
pub mod protocol_values {
    pub const UDP_TARGETS_MAX: usize = 16;
}

/// WsjtRustUI::DisplayLevels: the step of DisplaySettings::speed.
pub mod display_levels {
    pub const SPEED_STEP: f64 = 0.5;
}
