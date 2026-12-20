//! The tests of Transmit on a radio: the real Transmit, RadioController and Hamlib with the IC-7300
//! simulator.
//!
//! They run in the suite `hamlib-simulator`, from a [[test]] entry with this path in
//! crates/hamlib/Cargo.toml, whose crate links Hamlib and has the dev-dependencies they need.
//! What must be prepared stands at `bench::PREPARE`.

mod bench;
#[path = "../common/mod.rs"]
mod common;
mod ear;
mod fakes;
mod tc_006_006_message_on_the_band;
mod tc_111_022_tune_on_the_radio;
#[path = "../../../radiocontroller/tests/common/mod.rs"]
mod world;
