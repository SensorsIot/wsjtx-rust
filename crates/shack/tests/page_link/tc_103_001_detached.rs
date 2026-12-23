//! TC-103-001 'The app windows on the shack's PC and on another device' ('CL-103-01'), its run
//! `detached`: the page in the PC's browser opens one more window for a detached StationUI. The
//! runs of the shack's PC are in tests/program; `otherPC`, `phone` and `reopened` are manual, as
//! they need another device or a visible desktop.

use wsjt_rust_settings::Json;

use crate::browser::{member, object, string};
use crate::LinkedPage;

/// The windows of the browser that show a page.
fn page_windows(page: &mut LinkedPage) -> usize {
    let targets = page.browser.command("Target.getTargets", object(vec![]));
    let Some(Json::Array(infos)) = member(&targets, "targetInfos") else {
        panic!("the browser's targets: {}", targets.text());
    };
    infos
        .iter()
        .filter(|info| member(info, "type") == Some(&string("page")))
        .count()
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
