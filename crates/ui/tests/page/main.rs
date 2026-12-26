//! The tests of the UIs with their page (WsjtRustUI, CaseLevel 3): the BrowserPage in the PC's
//! browser without a window, over its DevTools protocol, with the TestFake of the operator link a
//! layer above and of the browser's own sounds, windows and downloads. The modules without DOM are
//! tested by node in `tests/modules`.
//!
//! Needs Edge (or the browser WSJT_RUST_BROWSER names) on the PC. No serial port, no audio endpoint and no
//! simulator is used.

mod browser;
mod fit;
mod give;
mod page;
mod port;
mod prelude;
mod self_tests;
mod server;
mod spectrum;

mod tc_007_002_screen;
mod tc_007_003_buttons;
mod tc_007_006_row;
mod tc_007_009_keys;
mod tc_010_003_waterfall;
mod tc_010_006_colours;
mod tc_010_008_offsets;
mod tc_010_009_period_bar;
mod tc_010_021_frame;
mod tc_010_022_shack_controls;
mod tc_010_023_radio;
mod tc_010_024_station_settings;
mod tc_010_027_new_settings;
mod tc_017_001_help;
mod tc_021_007_silent_link;
mod tc_024_006_special_activity;
mod tc_037_002_problems;
mod tc_037_004_row_acts;
mod tc_039_006_strategy_line;
mod tc_039_021_shack_settings;
mod tc_039_021_tabs;
mod tc_042_007_alerts;
mod tc_050_005_lines;
mod tc_050_010_rx_frequency;
mod tc_055_006_order;
mod tc_057_001_at_once;
mod tc_057_004_periods;
mod tc_073_001_request;
mod tc_081_006_auto;
mod tc_097_020_editor;
mod tc_111_023_tx_line;
