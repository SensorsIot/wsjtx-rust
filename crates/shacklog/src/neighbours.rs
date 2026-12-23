//! The definitions of the unbuilt neighbour parts that cross the ports of the shack log.

/// WsjtRustQSO::CompletedQSO: the ADIF fields of a completed QSO, as the QSO gives them, each named
/// as ADIF names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CompletedQSO {
    /// app_wsjtrust_contact_id.
    pub app_wsjtrust_contact_id: String,
    /// call.
    pub call: String,
    /// gridsquare.
    pub gridsquare: Option<String>,
    /// mode.
    pub mode: String,
    /// submode.
    pub submode: Option<String>,
    /// rst_sent.
    pub rst_sent: Option<String>,
    /// rst_rcvd.
    pub rst_rcvd: Option<String>,
    /// qso_date.
    pub qso_date: String,
    /// time_on.
    pub time_on: String,
    /// qso_date_off.
    pub qso_date_off: String,
    /// time_off.
    pub time_off: String,
    /// band.
    pub band: Option<String>,
    /// freq.
    pub freq: Option<String>,
    /// station_callsign.
    pub station_callsign: String,
    /// my_gridsquare.
    pub my_gridsquare: Option<String>,
    /// tx_pwr.
    pub tx_pwr: Option<String>,
    /// comment.
    pub comment: Option<String>,
    /// operator.
    pub operator: Option<String>,
    /// prop_mode.
    pub prop_mode: Option<String>,
    /// stx.
    pub stx: Option<String>,
    /// stx_string.
    pub stx_string: Option<String>,
    /// srx.
    pub srx: Option<String>,
    /// srx_string.
    pub srx_string: Option<String>,
    /// contest_id.
    pub contest_id: Option<String>,
    /// class.
    pub class: Option<String>,
    /// arrl_sect.
    pub arrl_sect: Option<String>,
    /// state.
    pub state: Option<String>,
}

/// WsjtRustQSO::ContestSerialSent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContestSerialSent {
    /// serial.
    pub serial: i64,
}
