//! The BrowserPage and its files as built into the program ('CL-003-16').
//!
//! They are the files of `page/` as they stand there: no tool turns them into others. A new file is
//! one row of PAGE_FILES.

use wsjt_rust_settings::{Json, OperatingMode, ToJson};

/// A file of the BrowserPage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PageFile {
    /// Its name; the link serves it at `/<name>`.
    pub name: &'static str,
    /// Its content type.
    pub content_type: &'static str,
    /// Its bytes.
    pub bytes: &'static [u8],
}

const HTML: &str = "text/html; charset=utf-8";
const STYLE: &str = "text/css; charset=utf-8";
const SCRIPT: &str = "text/javascript; charset=utf-8";
const MANIFEST: &str = "application/manifest+json";
const ICON: &str = "image/png";

macro_rules! page_file {
    ($name:literal, $content_type:expr) => {
        PageFile {
            name: $name,
            content_type: $content_type,
            bytes: include_bytes!(concat!("../page/", $name)),
        }
    };
}

/// The BrowserPage itself, as its file stands; `browser_page` gives it as it is served.
pub const INDEX: PageFile = page_file!("index.html", HTML);

/// The text of INDEX that stands for the program's build (WsjtRustShack::ClientBuild) in data-build
/// of its body. The build is made of the files before it is filled in.
pub const BUILD_PLACE: &str = "{{client_build}}";

/// The text of INDEX that stands for the properties of the OperatingModes, in data-operating-modes
/// of its body.
const OPERATING_MODES_PLACE: &str = "{{operating_modes}}";

/// The BrowserPage, which the link serves at `/` with the program's build in BUILD_PLACE.
pub fn browser_page() -> String {
    String::from_utf8_lossy(INDEX.bytes).replace(OPERATING_MODES_PLACE, &operating_modes())
}

/// What the page needs of each OperatingMode, as a JSON object by its name on the link.
fn operating_modes() -> String {
    let modes = OperatingMode::ALL.into_iter().filter_map(|mode| {
        let Json::String(name) = mode.to_json() else {
            return None;
        };
        let properties = mode.properties();
        let needed = [
            ("period_ms", properties.period_ms.to_string()),
            ("bandwidth_hz", properties.bandwidth_hz.to_string()),
        ];
        let needed = needed.map(|(key, number)| (key.to_owned(), Json::Number(number)));
        Some((name, Json::Object(needed.into())))
    });
    Json::Object(modes.collect()).text()
}

/// Every other file of the BrowserPage.
pub const PAGE_FILES: &[PageFile] = &[
    page_file!("manifest.webmanifest", MANIFEST),
    page_file!("page.css", STYLE),
    page_file!("main.mjs", SCRIPT),
    page_file!("page.mjs", SCRIPT),
    page_file!("dom.mjs", SCRIPT),
    page_file!("asking.mjs", SCRIPT),
    page_file!("lists.mjs", SCRIPT),
    page_file!("licence.mjs", SCRIPT),
    page_file!("link.mjs", SCRIPT),
    page_file!("shack_ui.mjs", SCRIPT),
    page_file!("station_ui.mjs", SCRIPT),
    page_file!("waterfall.mjs", SCRIPT),
    page_file!("words.mjs", SCRIPT),
    page_file!("icon_192.png", ICON),
    page_file!("icon_512.png", ICON),
];
