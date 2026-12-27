//! The tests of Transmit on a radio: the real Transmit, RadioController and Hamlib with the IC-7300
//! simulator.
//!
//! They run in the suite `hamlib-simulator`, from a [[test]] entry with this path in
//! crates/hamlib/Cargo.toml, whose crate links Hamlib and has the dev-dependencies they need.
//! What must be prepared stands at `bench`. In a TestRun on the real IC-7300 (`real`,
//! crates/hamlib/tests/common/real.rs) every test of Transmit skips: the audio is played to a
//! TestFake at AudioOutputSeam and reaches no radio.

mod bench;
#[allow(
    dead_code,
    reason = "these tests use its look at the simulator and its way to the port alone"
)]
#[path = "../../../hamlib/tests/common/civ.rs"]
mod civ;
#[path = "../common/mod.rs"]
mod common;
mod ear;
mod fakes;
#[path = "../../../hamlib/tests/common/real.rs"]
mod real;
mod tc_006_006_message_on_the_band;
mod tc_111_022_tune_on_the_radio;
#[path = "../../../radiocontroller/tests/common/mod.rs"]
mod world;
