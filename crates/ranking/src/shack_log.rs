//! WsjtRustShackLog: the definitions that cross Ranking::workedBeforePort, and the station logged
//! last.

use crate::settings::OperatingMode;

/// The other station of the last QSO in the present callsign log ('CL-010-51').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StationLoggedLast {
    pub callsign: String,
    pub band: String,
    pub operating_mode: OperatingMode,
    /// The first four characters of the grid locator he is logged last for; None: he is it for
    /// every one.
    pub grid_locator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShackLogRecord {
    pub call: String,
    pub gridsquare: Option<String>,
    pub mode: String,
    pub submode: Option<String>,
    pub rst_sent: Option<String>,
    pub rst_rcvd: Option<String>,
    pub qso_date: String,
    pub time_on: String,
    pub qso_date_off: Option<String>,
    pub time_off: Option<String>,
    pub band: Option<String>,
    pub freq: Option<String>,
    pub station_callsign: Option<String>,
    pub my_gridsquare: Option<String>,
    pub tx_pwr: Option<String>,
    pub comment: Option<String>,
    pub name: Option<String>,
    pub operator: Option<String>,
    pub prop_mode: Option<String>,
    pub sat_name: Option<String>,
    pub sat_mode: Option<String>,
    pub freq_rx: Option<String>,
    pub stx: Option<String>,
    pub stx_string: Option<String>,
    pub srx: Option<String>,
    pub contest_id: Option<String>,
    pub srx_string: Option<String>,
    pub class: Option<String>,
    pub arrl_sect: Option<String>,
    pub state: Option<String>,
    pub lotw_qsl_sent: String,
    pub lotw_qslsdate: Option<String>,
    pub lotw_qsl_rcvd: Option<String>,
    pub lotw_qslrdate: Option<String>,
    pub qsl_rcvd: Option<String>,
    pub qslrdate: Option<String>,
    pub qsl_rcvd_via: Option<String>,
    pub eqsl_qsl_rcvd: Option<String>,
    pub eqsl_qslrdate: Option<String>,
    pub app_wsjtrust_contact_id: String,
}
