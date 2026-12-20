//! The tests of the UIs with their page (WstxUI, CaseLevel 3): the BrowserPage in the PC's browser
//! without a window, over its DevTools protocol, with the TestFake of the operator link a layer above
//! and of the browser's own sounds, windows and downloads. The modules without DOM are tested by
//! node in `tests/modules`.
//!
//! Needs Edge (or the browser WSTX_BROWSER names) on the PC. No serial port, no audio endpoint and no
//! simulator is used.

mod browser;
mod give;
mod page;
mod self_tests;
mod server;
