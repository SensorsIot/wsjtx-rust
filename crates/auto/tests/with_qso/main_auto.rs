//! The tests of the part Auto, with the real QSO below it, those of the QSO that need the
//! RankedLists this Bench gives it, and those of the station that need the real ranking and Auto.
//!
//! They name the types of the QSO's neighbours, so the crate needs the dev-dependencies
//! wsjt-rust-bandpicture, wsjt-rust-shacklog and wsjt-rust-shacktime and a [[test]] entry with this
//! path.

mod bench;
#[path = "../../../receive/tests/shack/convert.rs"]
mod convert;
mod of_ranking;
#[path = "../../../ranking/tests/common/mod.rs"]
mod ranking;
mod tc_010_043_heard_given_up;
mod tc_039_004_top_line;
mod tc_039_069_caller;
mod tc_039_070_offset;
mod tc_039_071_invented_pictures;
mod tc_039_072_invented_double_clicks;
