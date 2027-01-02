//! The tests of the UIs with their page (WsjtRustUI): the BrowserPage in the PC's
//! browser without a window, over its DevTools protocol, with the TestFake of the operator link a
//! layer above and of the browser's own sounds, windows and downloads.
//!
//! Needs Edge (or the browser WSJT_RUST_BROWSER names) on the PC. No serial port, no audio endpoint and no
//! simulator is used.

mod browser;
mod give;
mod links;
mod page;
mod port;
mod prelude;
mod server;

mod one_receive_period;
mod station_status;
mod tc_007_002_screen;
mod tc_010_021_frame;
mod tc_010_046_newest_message;
mod tc_010_047_scroll_stays;
mod tc_010_048_heard_marks;
mod tc_010_057_attenuator_and_preamp;
mod tc_010_059_problems;
mod tc_010_060_callsigns;
mod tc_050_013_change_of_band;
mod tc_073_004_quick_changes;
mod tc_097_033_criteria_in_order;
