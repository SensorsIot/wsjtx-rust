//! The definitions of the neighbour parts that cross the ports of ShackSettings or bound its
//! rules.

/// WstxQSO::QSO::Activity.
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

/// WstxRadioController::HamlibRig.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HamlibRig {
    /// manufacturer.
    pub manufacturer: String,
    /// modelName.
    pub model_name: String,
    /// onSerialPort.
    pub on_serial_port: bool,
}

/// WstxRadioController::SplitOperation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitOperation {
    /// noSplit.
    NoSplit,
    /// rig.
    Rig,
    /// fakeIt.
    FakeIt,
}

/// WstxRadioController::BandLevel.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BandLevel {
    /// band.
    pub band: String,
    /// driveDb.
    pub drive_db: i64,
    /// powerPct: the band's output power the drive belongs to; absent for a band without an output
    /// power, and in the levels of a Tune tone.
    pub power_pct: Option<i64>,
}

/// WstxRadioController::BandPower.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BandPower {
    /// band.
    pub band: String,
    /// powerPct.
    pub power_pct: i64,
}

/// WstxRadioController::TxLevel: the range of keptCommonTxLevel.
pub mod tx_level {
    /// levelMinDb.
    pub const LEVEL_MIN_DB: i64 = -40;
    /// levelMaxDb.
    pub const LEVEL_MAX_DB: i64 = 0;
}

/// WstxShackLog::LogLimits: the length of qsoComment.
pub mod log_limits {
    /// fieldCharactersMax.
    pub const FIELD_CHARACTERS_MAX: usize = 1024;
}

/// WstxShackLog::ProtocolValues: the count of udpTargets.
pub mod protocol_values {
    /// udpTargetsMax.
    pub const UDP_TARGETS_MAX: usize = 16;
}

/// WstxUI::DisplayLevels: the step of DisplaySettings::speed.
pub mod display_levels {
    /// speedStep.
    pub const SPEED_STEP: f64 = 0.5;
}
