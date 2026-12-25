//! TC-103-001 'The app windows on the shack's PC and on another device' ('CL-103-01'), its run
//! `detached`: the page in the PC's browser opens one more window for a detached StationUI. The
//! runs of the shack's PC are in tests/program/tc_103_001_app_windows.rs; `otherPC`, `phone` and
//! `reopened` are manual, each with its reason at the end of that file.

use crate::LinkedPage;

/// The windows of the page's own browser context that show a page. The tabs of the tests beside it
/// are in the same browser.
fn page_windows(page: &mut LinkedPage) -> usize {
    let own = page.browser.context().to_owned();
    page.browser.page_windows(&own)
}

// Proves: TC-103-001-P
// Factor: detached=true
#[test]
fn a_detached_station_ui_opens_one_more_window() {
    let mut page = LinkedPage::open();
    let before = page_windows(&mut page);
    page.eval(
        "document.querySelector('[data-control=\"detach\"][data-station=\"A\"]').click(); true",
    );
    let start = std::time::Instant::now();
    while page_windows(&mut page) != before + 1 {
        assert!(start.elapsed() < crate::common::HANGS, "one more window");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
