//! The definitions of Receive, the QSO and the settings that cross the ports of BandPicture.

/// WsjtRustReceive::PeriodDecoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PeriodDecoded {
    /// periodStartMs.
    pub period_start_ms: i64,
    /// firstNumber.
    pub first_number: u32,
    /// nextNumber.
    pub next_number: u32,
    /// complete.
    pub complete: bool,
    /// transmitPeriod.
    pub transmit_period: bool,
    /// decodedLate.
    pub decoded_late: bool,
}

/// WsjtRustReceive::NewSource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NewSource;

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

/// WsjtRustQSO::QSOExchange.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QSOExchange {
    /// exchangeKind.
    pub exchange_kind: QSOExchangeKind,
    /// textValue.
    pub text_value: Option<String>,
    /// numericValue.
    pub numeric_value: Option<i32>,
}

/// WsjtRustQSO::QSOExchangeKind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QSOExchangeKind {
    /// blank.
    Blank,
    /// grid.
    Grid,
    /// report.
    Report,
    /// rogerOr73.
    RogerOr73,
    /// stateOrProvince.
    StateOrProvince,
    /// serial.
    Serial,
}

/// WsjtRustSettings::OperatingMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatingMode {
    /// ft8.
    Ft8,
    /// ft4.
    Ft4,
}
