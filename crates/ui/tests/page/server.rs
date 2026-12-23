//! The files of the BrowserPage served on a free port of 127.0.0.1, as built into the program: the
//! BrowserPage itself without main.mjs, so that the test starts it with its TestFakes, and the
//! TestFake of the operator link and of the browser at /test_fakes.js.
//!
//! It serves files only: the socket and the acts of the page go to the TestFake inside the page.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use wsjt_rust_ui::{BUILD_PLACE, INDEX, PAGE_FILES};

use crate::browser::{HANGS, HELPER};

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

/// Whether the server holds the BrowserPage back, and the signal that it no longer does.
#[derive(Default)]
struct Hold {
    held: Mutex<bool>,
    released: Condvar,
}

impl Hold {
    /// Waits until the BrowserPage is no longer held back.
    fn wait(&self) {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let (_held, waited) = self
            .released
            .wait_timeout_while(held, HANGS, |held| *held)
            .unwrap_or_else(PoisonError::into_inner);
        if waited.timed_out() {
            eprintln!("{HELPER} the release of the page held back: not after {HANGS:?}");
        }
    }
}

/// The server; it ends with the test's process.
pub struct Server {
    pub port: u16,
    hold: Arc<Hold>,
}

impl Server {
    pub fn start() -> Self {
        Self::with(Hold::default())
    }

    /// A server that gives the BrowserPage up to its script alone, and the rest at `release`.
    pub fn holding() -> Self {
        Self::with(Hold {
            held: Mutex::new(true),
            released: Condvar::new(),
        })
    }

    fn with(hold: Hold) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .unwrap_or_else(|error| panic!("{HELPER} a free port for its server: {error}"));
        let port = listener
            .local_addr()
            .unwrap_or_else(|error| panic!("{HELPER} the port of its server: {error}"))
            .port();
        let hold = Arc::new(hold);
        let given = hold.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let hold = given.clone();
                thread::spawn(move || serve(stream, &hold));
            }
        });
        Server { port, hold }
    }

    /// The BrowserPage held back is given whole.
    pub fn release(&self) {
        let mut held = self
            .hold
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *held = false;
        self.hold.released.notify_all();
    }

    /// The address of the BrowserPage.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }
}

fn serve(mut stream: TcpStream, hold: &Hold) {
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
        // Of a page held back the part before its script goes out alone.
        let script = FAKES.as_bytes();
        let at = match body.windows(script.len()).position(|part| part == script) {
            Some(at) if name.is_empty() => at,
            _ => 0,
        };
        let (first, rest) = body.split_at(at);
        if stream.write_all(head.as_bytes()).is_err() || stream.write_all(first).is_err() {
            return;
        }
        if name.is_empty() {
            hold.wait();
        }
        if stream.write_all(rest).is_err() {
            return;
        }
    }
}
