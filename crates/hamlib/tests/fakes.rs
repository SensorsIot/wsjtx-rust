//! The own tests of what the tests with the simulator and the cables measure with.

mod common;

use common::{cables, civ};

#[test]
fn the_frames_of_the_tests_own_ci_v_are_right() {
    civ::frames_are_read_and_written();
}

#[test]
fn the_measures_of_a_tone_are_right() {
    cables::a_tone_in_silence_is_measured();
}
