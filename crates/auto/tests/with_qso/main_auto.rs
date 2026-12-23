//! The tests of the part Auto, with the real QSO below it.
//!
//! They name the types of the QSO's neighbours, so the crate needs the dev-dependencies
//! wsjt-rust-bandpicture, wsjt-rust-shacklog and wsjt-rust-shacktime and a [[test]] entry with this
//! path.

mod bench;
mod of_ranking;
mod tc_039_004_most_valuable;
mod tc_039_010_tx_offset_choice;
mod tc_039_022_moves;
mod tc_039_042_switched_on;
mod tc_039_043_leaving;
mod tc_039_045_cq_when_idle;
mod tc_039_059_status;
mod tc_097_011_busy;
mod tc_097_023_cq_pause;
mod tc_097_024_moved_off;
mod tc_098_022_no_exchange;
