//! The definitions of the unbuilt neighbour parts that cross the ports of the shack log.

/// WsjtRustQSO::CompletedQSO: the ADIF fields of a completed QSO, as the QSO gives them, each named
/// as ADIF names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CompletedQSO {
    pub app_wsjtrust_contact_id: String,
    pub call: String,
    pub gridsquare: Option<String>,
    pub mode: String,
    pub submode: Option<String>,
    pub rst_sent: Option<String>,
    pub rst_rcvd: Option<String>,
    pub qso_date: String,
    pub time_on: String,
    pub qso_date_off: String,
    pub time_off: String,
    pub band: Option<String>,
    pub freq: Option<String>,
    pub station_callsign: String,
    pub my_gridsquare: Option<String>,
    pub tx_pwr: Option<String>,
    pub comment: Option<String>,
    pub operator: Option<String>,
    pub prop_mode: Option<String>,
    pub stx: Option<String>,
    pub stx_string: Option<String>,
    pub srx: Option<String>,
    pub srx_string: Option<String>,
    pub contest_id: Option<String>,
    pub class: Option<String>,
    pub arrl_sect: Option<String>,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContestSerialSent {
    pub serial: i64,
}
