//! WstxQSO: the definitions that cross the ports of Ranking.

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

/// WstxQSO::QSOExchange.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QSOExchange {
    /// exchangeKind.
    pub exchange_kind: QSOExchangeKind,
    /// textValue.
    pub text_value: Option<String>,
    /// numericValue.
    pub numeric_value: Option<i32>,
}

/// WstxQSO::QSOExchangeKind.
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
