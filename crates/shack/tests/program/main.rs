//! The VerificationCases of the shack that need the assembled program (setup A): every part of the
//! product, with TestFakes only at the OutsideThings and at the clock (`common::program`).
//!
//! No test here starts the plain program: each hands ShackProgram::start a list of serial ports
//! that holds one port alone: an invented one beside the TestFakes, and in the tests on the
//! simulators the IC-7300 simulator's, or a made-up one that stands for its address. Those that
//! need a simulator carry `#[ignore]` and say what must be prepared. The LiveTest on the real
//! IC-7300 is the test target `ic7300`.

#[path = "../common/mod.rs"]
mod common;

mod operators_start;
mod page_opened_later;
mod simulators;
/// This test program as another one: a program without a console window, or one that such a program
/// starts.
mod stand_in;
mod tls;

mod tc_000_001_ft4_simulator;
mod tc_000_001_started_and_ended;
mod tc_000_001_wanted_entry;
mod tc_000_002_worked_from_outside;
mod tc_000_003_shack_run;
mod tc_000_004_problem_shown;
mod tc_000_005_radio_link;
mod tc_000_007_auto_works;
mod tc_000_008_highlights;
mod tc_000_008_taking_effect;
mod tc_000_008_wanted_callsign;
mod tc_000_012_shared_setting;
mod tc_000_013_two_logs;
mod tc_000_015_callsign_changed;
mod tc_003_002_lines;
mod tc_005_004_callsign_kept;
mod tc_005_004_start_end;
mod tc_005_006_changes_refused;
mod tc_005_008_simulator;
mod tc_005_014_directory;
mod tc_005_015_taking_over;
mod tc_005_016_second_start;
mod tc_005_017_no_console_window;
mod tc_009_005_band_mode;
mod tc_009_015_emergency_halt;
mod tc_010_026_free_slot;
mod tc_011_008_tqsl_file;
mod tc_022_015_levels_meanwhile;
mod tc_024_015_activity;
mod tc_039_032_strategy;
mod tc_039_033_auto_off;
mod tc_045_001_station_record;
mod tc_045_004_state_kept;
mod tc_103_001_app_windows;
mod tc_103_002_main_window;

use tc_005_017_no_console_window::HOST_ROLES;
