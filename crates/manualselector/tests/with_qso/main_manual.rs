//! The tests of the part ManualSelector, with the real QSO below it.
//!
//! They name the types of the QSO's neighbours, so the crate needs the dev-dependencies
//! wstx-bandpicture, wstx-receive, wstx-settings, wstx-shacklog and wstx-shacktime and a [[test]]
//! entry with this path.

mod bench;
#[path = "../../../auto/tests/with_qso/of_ranking.rs"]
mod of_ranking;
mod tc_010_020_operators_start;
