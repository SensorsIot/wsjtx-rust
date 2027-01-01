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

mod simulators;

mod tc_000_001_courses;
mod tc_000_001_ft4_simulator;
mod tc_000_005_courses;
mod tc_000_016_courses;
mod tc_000_017_courses;
mod tc_000_018_courses;
mod tc_000_019_courses;
mod tc_000_020_courses;
mod tc_000_022_courses;
mod tc_000_023_courses;
mod tc_000_024_courses;
mod tc_000_025_courses;
mod tc_003_links;
mod tc_005_004_callsign_kept;
mod tc_005_004_start_end;
mod tc_005_008_simulator;
mod tc_005_018_clock;
mod tc_009_015_emergency_halt;
mod tc_009_029_breaks_in_the_journal;
mod tc_010_030_courses;
mod tc_010_031_endings;
mod tc_010_042_late_repeat;
mod tc_010_049_late_message;
mod tc_010_056_courses;
mod tc_010_058_courses;
mod tc_010_061_courses;
mod tc_010_062_courses;
mod tc_010_063_courses;
mod tc_039_062_courses;
mod tc_039_063_courses;
mod tc_039_064_ft4_simulator;
mod tc_039_074_courses;
mod tc_042_010_courses;
mod tc_044_033_very_low_power;
mod tc_044_034_power_changed;
mod tc_044_035_level_finding_at_very_low_power;
mod tc_124_003_wanted_entry;
