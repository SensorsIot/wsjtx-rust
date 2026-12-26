use std::sync::atomic::AtomicUsize;

use super::{decoded, Route, SocketPlace};
use crate::limits::socket_protocol::SOCKETS_MAX;
use crate::operator_link::page_files::PageFiles;

#[test]
fn a_segment_is_read_without_its_percent_encoding() {
    for (segment, text) in [
        ("A", Some("A")),
        ("%41", Some("A")),
        ("%c3%A4%2F", Some("ä/")),
        ("%", None),
        ("%4", None),
        ("%+4", None),
        ("%ff", None),
    ] {
        assert_eq!(decoded(segment).as_deref(), text, "{segment}");
    }
}

#[test]
fn a_path_is_a_route_only_where_it_is_exactly_one() {
    let files = PageFiles::new().unwrap();
    for (path, methods) in [
        ("/", "GET, HEAD"),
        ("/ws", "GET"),
        ("/shack/radio_list", "GET, HEAD"),
        ("/shack/save_shack", "POST"),
        ("/stations/A/halt_qso", "POST"),
        ("/stations/Z/halt_qso", "POST"),
    ] {
        assert_eq!(Route::find(path, &files).unwrap().methods(), methods);
    }
    for path in [
        "//",
        "/ws/",
        "/WS",
        "/index",
        "/mcp/",
        "/shack",
        "/shack/",
        "/shack/halt_qso",
        "/shack/save_shack/",
        "/stations/halt_qso",
        "/stations//halt_qso",
        "/stations/A/set_audio_drive",
        "/stations/A/b/halt_qso",
        "*",
        "shack/save_shack",
    ] {
        assert!(Route::find(path, &files).is_none(), "{path}");
    }
}

#[test]
fn a_place_is_free_again_when_its_socket_ends() {
    let sockets = AtomicUsize::new(0);
    let mut places: Vec<_> = (0..SOCKETS_MAX)
        .map(|_| SocketPlace::take(&sockets).unwrap())
        .collect();
    assert!(SocketPlace::take(&sockets).is_none());
    places.pop();
    assert!(SocketPlace::take(&sockets).is_some());
}
