//! The connection of the real settings with the shack log, for the tests that run it on them.

use std::rc::Rc;

use wsjt_rust_settings as st;

use super::real::RealSettings;

/// The settings as the shack log reads them (shackLogSettings).
#[derive(Clone)]
pub struct RealSettingsPort(pub Rc<RealSettings>);

impl wsjt_rust_shacklog::SettingsSeam for RealSettingsPort {
    fn callsign(&self) -> String {
        self.0.values(|v| v.callsign.clone())
    }
    fn cabrillo_header(&self) -> st::CabrilloHeader {
        self.0.values(|v| v.cabrillo_header.clone())
    }
    fn udp_targets(&self) -> Vec<st::UDPTarget> {
        self.0.values(|v| v.udp_targets.clone())
    }
    fn tqsl_path(&self) -> Option<String> {
        self.0.values(|v| v.tqsl_path.clone())
    }
    fn lotw_station_locations(&self) -> Vec<st::LoTWStationLocation> {
        self.0.values(|v| v.lotw_station_locations.clone())
    }
    fn selected_contest(&self) -> Option<st::Contest> {
        self.0.values(|v| v.selected_contest.clone())
    }
    fn contest_selected_at(&self) -> Option<String> {
        self.0.values(|v| v.contest_selected_at.clone())
    }
}
