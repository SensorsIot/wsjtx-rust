//! TC-000-001 'A QSO carried on and logged', the course stationCalled, on the assembled program with
//! the IC-7300 simulator over CAT and the FT-8 Band Simulator in FT4 (the frame in `simulators`).

use wsjt_rust_settings::OperatingMode;

use crate::common::adif::{adif_mode, adif_records, field};
use crate::common::program::log_file;
use crate::simulators::qso_on_the_simulators;

// Proves: TC-000-001
#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator in FT4; runs in the suite shack-simulator"]
fn an_ft4_qso_started_on_the_simulators_is_carried_on_and_in_the_shack_log() {
    let run = qso_on_the_simulators(Some(OperatingMode::Ft4));
    let text = std::fs::read_to_string(log_file(&run.data_directory))
        .unwrap_or_else(|e| panic!("the shack log's file after {}: {e}", run.call));
    let records = adif_records(&text);
    let logged: Vec<_> = records
        .iter()
        .filter(|r| field(r, "call").is_some_and(|c| c.eq_ignore_ascii_case(&run.call)))
        .collect();
    assert_eq!(logged.len(), 1, "one record of {}: {text}", run.call);
    assert_eq!(
        adif_mode(logged[0]).as_deref(),
        Some("FT4"),
        "the QSO logged in FT4: {text}"
    );
}
