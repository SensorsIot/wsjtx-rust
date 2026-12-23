//! WsjtRustShackLog: the definitions that cross Ranking::workedBeforePort.

/// WsjtRustShackLog::ShackLogRecord.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShackLogRecord {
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
    pub qso_date_off: Option<String>,
    /// time_off.
    pub time_off: Option<String>,
    /// band.
    pub band: Option<String>,
    /// freq.
    pub freq: Option<String>,
    /// station_callsign.
    pub station_callsign: Option<String>,
    /// my_gridsquare.
    pub my_gridsquare: Option<String>,
    /// tx_pwr.
    pub tx_pwr: Option<String>,
    /// comment.
    pub comment: Option<String>,
    /// name.
    pub name: Option<String>,
    /// operator.
    pub operator: Option<String>,
    /// prop_mode.
    pub prop_mode: Option<String>,
    /// sat_name.
    pub sat_name: Option<String>,
    /// sat_mode.
    pub sat_mode: Option<String>,
    /// freq_rx.
    pub freq_rx: Option<String>,
    /// stx.
    pub stx: Option<String>,
    /// stx_string.
    pub stx_string: Option<String>,
    /// srx.
    pub srx: Option<String>,
    /// contest_id.
    pub contest_id: Option<String>,
    /// srx_string.
    pub srx_string: Option<String>,
    /// class.
    pub class: Option<String>,
    /// arrl_sect.
    pub arrl_sect: Option<String>,
    /// state.
    pub state: Option<String>,
    /// lotw_qsl_sent.
    pub lotw_qsl_sent: String,
    /// lotw_qslsdate.
    pub lotw_qslsdate: Option<String>,
    /// lotw_qsl_rcvd.
    pub lotw_qsl_rcvd: Option<String>,
    /// lotw_qslrdate.
    pub lotw_qslrdate: Option<String>,
    /// qsl_rcvd.
    pub qsl_rcvd: Option<String>,
    /// qslrdate.
    pub qslrdate: Option<String>,
    /// qsl_rcvd_via.
    pub qsl_rcvd_via: Option<String>,
    /// eqsl_qsl_rcvd.
    pub eqsl_qsl_rcvd: Option<String>,
    /// eqsl_qslrdate.
    pub eqsl_qslrdate: Option<String>,
    /// app_wsjtrust_contact_id.
    pub app_wsjtrust_contact_id: String,
}
