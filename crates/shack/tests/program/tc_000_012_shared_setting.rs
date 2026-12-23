//! TC-000-012 'One setting of the shack at every station' ('FR-033'), on the assembled program
//! with TestFakes at the OutsideThings and the test's clock.
//!
//! The two stations are those of the stand-in FlexRadio at FlexSessionSeam: it proves the stations,
//! not the FlexRadio's link, and nothing is transmitted on it; what a station would send is its
//! messageToSend.

use wsjt_rust_settings::SettingChange;
use wsjt_rust_settings::StationLetter::{A, B};

use crate::common::program::{taken, RadioSetup, Start, TestProgram, CALLSIGN, GRID};
use crate::common::TestFolder;

// Proves: TC-000-012-P
#[test]
fn a_grid_locator_changed_in_the_shack_ui_is_in_the_next_cq_of_each_station() {
    const NEW_GRID: &str = "JN47";
    assert_ne!(NEW_GRID, GRID);
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Flex(2)));
    let answer = program.save(vec![SettingChange::GridLocator(NEW_GRID.into())]);
    assert!(taken(&answer), "{answer:?}");
    for letter in [A, B] {
        program.calls_cq(letter);
        let cq = program.message_to_send(letter);
        assert_eq!(cq, Some(format!("CQ {CALLSIGN} {NEW_GRID}")), "{letter:?}");
    }
}
