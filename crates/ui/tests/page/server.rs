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

/// Whether the server holds the BrowserPage back, and the signal of its release.
#[derive(Default)]
struct Hold {
    held: Mutex<bool>,
    released: Condvar,
}

impl Hold {
    /// Waits until the BrowserPage is released.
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

/// The ports a page is not loaded from (ERR_UNSAFE_PORT): kRestrictedPorts of Chromium's
/// net/base/port_util.cc, main branch, read 2026-10-31. Windows gives some of them as free ports.
const REFUSED_PORTS: &[u16] = &[
    0, 1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101,
    102, 103, 104, 109, 110, 111, 113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427,
    465, 512, 513, 514, 515, 526, 530, 531, 532, 540, 548, 554, 556, 563, 587, 601, 636, 989, 990,
    993, 995, 1719, 1720, 1723, 2049, 3659, 4045, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668,
    6669, 6697, 10080,
];

/// How many ports are tried for one server.
const PORT_ATTEMPTS: usize = 64;

/// Whether the browser refuses to load a page from this port.
fn refused(port: u16) -> bool {
    REFUSED_PORTS.contains(&port)
}

/// The first listener `take` gives whose port the browser accepts, with that port.
fn accepted<L>(mut take: impl FnMut() -> (L, u16)) -> (L, u16) {
    // The refused listeners stay open until the choice, so that no port is given twice.
    let mut held = Vec::new();
    for _ in 0..PORT_ATTEMPTS {
        let (listener, port) = take();
        if !refused(port) {
            return (listener, port);
        }
        held.push((listener, port));
    }
    let ports: Vec<u16> = held.iter().map(|(_, port)| *port).collect();
    panic!("{HELPER} a port the browser accepts: refused in {PORT_ATTEMPTS} attempts: {ports:?}");
}

/// A listener on a free port of 127.0.0.1, with that port.
fn listen() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .unwrap_or_else(|error| panic!("{HELPER} a free port for its server: {error}"));
    let port = listener
        .local_addr()
        .unwrap_or_else(|error| panic!("{HELPER} the port of its server: {error}"))
        .port();
    (listener, port)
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
        let (listener, port) = accepted(listen);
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

/// The self-tests of the choice of the port. They need no browser and no socket.
mod tests {
    use std::cell::Cell;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    use super::{accepted, refused, HELPER, PORT_ATTEMPTS};

    /// A listener that counts itself as open until it is dropped.
    struct Open<'a>(&'a Cell<usize>);

    impl<'a> Open<'a> {
        fn new(open: &'a Cell<usize>) -> Self {
            open.set(open.get() + 1);
            Open(open)
        }
    }

    impl Drop for Open<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() - 1);
        }
    }

    #[test]
    fn the_first_port_the_browser_accepts_is_taken_with_its_listener() {
        let mut given = [("a", 2049), ("b", 6000), ("c", 8080), ("d", 8081)].into_iter();
        assert_eq!(accepted(|| given.next().expect("a port")), ("c", 8080));
        assert_eq!(given.next(), Some(("d", 8081)), "no port is taken after it");
    }

    #[test]
    fn a_good_port_at_the_last_attempt_is_taken() {
        let mut attempts = 0;
        let (_, port) = accepted(|| {
            attempts += 1;
            ((), if attempts < PORT_ATTEMPTS { 2049 } else { 8080 })
        });
        assert_eq!((attempts, port), (PORT_ATTEMPTS, 8080));
    }

    #[test]
    fn refused_ports_alone_fail_at_the_limit_and_are_named() {
        const REFUSED: [u16; 3] = [2049, 5060, 6000];
        let mut attempts = 0;
        let failed = catch_unwind(AssertUnwindSafe(|| {
            accepted(|| {
                attempts += 1;
                // A good port after the limit ends a choice that goes past it.
                let past = attempts > PORT_ATTEMPTS;
                ((), if past { 8080 } else { REFUSED[attempts % 3] })
            })
        }));
        let message = failed.expect_err("no port is accepted");
        let message = message.downcast_ref::<String>().expect("a text");
        assert_eq!(attempts, PORT_ATTEMPTS);
        assert!(message.starts_with(HELPER), "{message}");
        for port in REFUSED {
            assert!(message.contains(&port.to_string()), "{port}: {message}");
        }
    }

    #[test]
    fn the_refused_listeners_stay_open_until_the_choice() {
        let open = Cell::new(0);
        let mut ports = [2049, 5060, 6000, 8080].into_iter();
        let mut open_before = Vec::new();
        let _chosen = accepted(|| {
            open_before.push(open.get());
            (Open::new(&open), ports.next().expect("a port"))
        });
        assert_eq!(open_before, [0, 1, 2, 3], "open before each attempt");
        assert_eq!(open.get(), 1, "the chosen listener alone stays open");
    }

    /// Values of kRestrictedPorts in Chromium's net/base/port_util.cc, and ports outside it.
    #[test]
    fn the_ports_of_chromiums_list_are_refused_and_ordinary_ports_are_not() {
        for port in [
            1, 25, 1719, 1720, 1723, 2049, 5060, 5061, 6000, 6665, 6666, 6667, 6668, 6669, 6697,
            10080,
        ] {
            assert!(refused(port), "{port}");
        }
        for port in [80, 443, 1024, 2048, 2050, 8080, 18001] {
            assert!(!refused(port), "{port}");
        }
    }
}
