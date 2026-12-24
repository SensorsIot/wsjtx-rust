//! The choice of a port of 127.0.0.1 from which the browser loads a page, for every server of the
//! tests that a browser opens; the shack's tests use it too.

use std::net::TcpListener;

use crate::browser::HELPER;

/// The ports a page is not loaded from (ERR_UNSAFE_PORT): kRestrictedPorts of Chromium's
/// net/base/port_util.cc. Windows gives some of them as free ports.
const REFUSED_PORTS: &[u16] = &[
    0, 1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101,
    102, 103, 104, 109, 110, 111, 113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427,
    465, 512, 513, 514, 515, 526, 530, 531, 532, 540, 548, 554, 556, 563, 587, 601, 636, 989, 990,
    993, 995, 1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667,
    6668, 6669, 6679, 6697, 10080,
];

/// How many ports are tried for one server.
const PORT_ATTEMPTS: usize = 64;

/// Whether the browser refuses to load a page from this port.
fn refused(port: u16) -> bool {
    REFUSED_PORTS.contains(&port)
}

/// The first listener `take` gives whose port the browser accepts, with that port.
pub fn accepted<L>(mut take: impl FnMut() -> (L, u16)) -> (L, u16) {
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
pub fn listen() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .unwrap_or_else(|error| panic!("{HELPER} a free port for its server: {error}"));
    let port = listener
        .local_addr()
        .unwrap_or_else(|error| panic!("{HELPER} the port of its server: {error}"))
        .port();
    (listener, port)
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
            1, 25, 1719, 1720, 1723, 2049, 4190, 5060, 5061, 6000, 6665, 6666, 6667, 6668, 6669,
            6679, 6697, 10080,
        ] {
            assert!(refused(port), "{port}");
        }
        for port in [80, 443, 1024, 2048, 2050, 8080, 18001] {
            assert!(!refused(port), "{port}");
        }
    }
}
