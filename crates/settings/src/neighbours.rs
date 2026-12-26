//! The definitions of the neighbour parts that cross the ports of ShackSettings or bound its
//! rules.

/// WsjtRustQSO::QSO::Activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Activity {
    /// none.
    None,
    /// naVHF.
    NaVhf,
    /// euVHF.
    EuVhf,
    /// wwDigi.
    WwDigi,
    /// arrlDigi.
    ArrlDigi,
    /// fieldDay.
    FieldDay,
    /// rtty.
    Rtty,
    /// hound.
    Hound,
}

/// WsjtRustRadioController::HamlibRig.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HamlibRig {
    /// manufacturer.
    pub manufacturer: String,
    /// modelName.
    pub model_name: String,
    /// onSerialPort.
    pub on_serial_port: bool,
}

/// WsjtRustRadioController::SplitOperation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitOperation {
    /// noSplit.
    NoSplit,
    /// rig.
    Rig,
    /// fakeIt.
    FakeIt,
}

/// WsjtRustRadioController::BandLevel.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BandLevel {
    /// band.
    pub band: String,
    /// driveDb.
    pub drive_db: i64,
}

/// WsjtRustRadioController::BandPower.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BandPower {
    /// band.
    pub band: String,
    /// powerPct.
    pub power_pct: i64,
}

/// WsjtRustRadioController::AudioDrive: the range of keptCommonAudioDrive.
pub mod audio_drive {
    /// levelMinDb.
    pub const LEVEL_MIN_DB: i64 = -40;
    /// levelMaxDb.
    pub const LEVEL_MAX_DB: i64 = 0;
}

/// WsjtRustShackLog::LogLimits: the length of qsoComment.
pub mod log_limits {
    /// fieldCharactersMax.
    pub const FIELD_CHARACTERS_MAX: usize = 1024;
}

/// WsjtRustShackLog::ProtocolValues: the count of udpTargets.
pub mod protocol_values {
    /// udpTargetsMax.
    pub const UDP_TARGETS_MAX: usize = 16;
}

/// WsjtRustUI::DisplayLevels: the step of DisplaySettings::speed.
pub mod display_levels {
    /// speedStep.
    pub const SPEED_STEP: f64 = 0.5;
}
