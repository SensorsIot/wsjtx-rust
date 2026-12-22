//! The BrowserPage and its files as built into the program ('CL-003-16').
//!
//! They are the files of `page/` as they stand there: no tool turns them into others. A new file is
//! one row of PAGE_FILES.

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

/// The BrowserPage itself, which the link serves at `/` with the program's build in BUILD_PLACE.
pub const INDEX: PageFile = page_file!("index.html", HTML);

/// The text of INDEX that stands for the program's build (WsjtRustShack::ClientBuild) in data-build
/// of its body. The build is made of the files before it is filled in.
pub const BUILD_PLACE: &str = "{{client_build}}";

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
