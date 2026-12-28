//! The files of the BrowserPage served on a free port of 127.0.0.1, as built into the program: the
//! BrowserPage itself without main.mjs, so that the test starts it with its TestFakes, and the
//! TestFake of the operator link and of the browser at /test_fakes.js.
//!
//! It serves files only: the socket and the acts of the page go to the TestFake inside the page.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::thread;

use wsjt_rust_ui::{BUILD_PLACE, INDEX, PAGE_FILES};

use crate::browser::HELPER;
use crate::port::{accepted, listen};

/// The build the BrowserPage of the tests carries in data-build.
pub const PAGE_BUILD: &str = "0123456789abcdef";

/// The script of INDEX that starts the page, which the tests leave out.
const MAIN: &str = "<script type=\"module\" src=\"/main.mjs\"></script>";

/// The script the tests load in its place.
const FAKES: &str = "<script src=\"/test_fakes.js\"></script>";

/// The TestFakes of the operator link and of the browser, loaded before the page starts.
pub const TEST_FAKES: &str = include_str!("test_fakes.js");

/// The BrowserPage as the tests load it.
pub fn test_index() -> String {
    let index = std::str::from_utf8(INDEX.bytes).expect("the BrowserPage is text");
    assert!(
        index.contains(MAIN),
        "the BrowserPage starts by main.mjs alone"
    );
    assert!(
        index.contains(BUILD_PLACE),
        "the BrowserPage has its build's place"
    );
    index.replace(MAIN, FAKES).replace(BUILD_PLACE, PAGE_BUILD)
}

/// The server; it ends with the test's process.
pub struct Server {
    pub port: u16,
}

impl Server {
    pub fn start() -> Self {
        let (listener, port) = accepted(listen);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                thread::spawn(move || serve(stream));
            }
        });
        Server { port }
    }

    /// The address of the BrowserPage.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }
}

fn serve(mut stream: TcpStream) {
    let reading = stream
        .try_clone()
        .unwrap_or_else(|error| panic!("{HELPER} a connection of its server: {error}"));
    let mut reader = BufReader::new(reading);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let path = line.split_whitespace().nth(1).unwrap_or("/").to_owned();
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).unwrap_or(0) == 0 || header.trim().is_empty() {
                break;
            }
        }
        let name = path.trim_start_matches('/');
        let (status, content_type, body): (&str, &str, Vec<u8>) = match name {
            "" => ("200 OK", INDEX.content_type, test_index().into_bytes()),
            "test_fakes.js" => ("200 OK", "text/javascript", TEST_FAKES.as_bytes().to_vec()),
            _ => match PAGE_FILES.iter().find(|file| file.name == name) {
                Some(file) => ("200 OK", file.content_type, file.bytes.to_vec()),
                None => ("404 Not Found", "text/plain", b"not found".to_vec()),
            },
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\n\r\n",
            body.len()
        );
        if stream.write_all(head.as_bytes()).is_err() || stream.write_all(&body).is_err() {
            return;
        }
    }
}
