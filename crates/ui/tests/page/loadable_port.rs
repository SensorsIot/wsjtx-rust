//! A free port of 127.0.0.1 from which a browser loads a page, for every test with a page.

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
pub const PORT_ATTEMPTS: usize = 64;

/// Whether the browser refuses to load a page from this port.
pub fn refused(port: u16) -> bool {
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
fn listen() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .unwrap_or_else(|error| panic!("{HELPER} a free port for its server: {error}"));
    let port = listener
        .local_addr()
        .unwrap_or_else(|error| panic!("{HELPER} the port of its server: {error}"))
        .port();
    (listener, port)
}

/// A listener on a free port of 127.0.0.1 that the browser accepts, with that port.
pub fn listener() -> (TcpListener, u16) {
    accepted(listen)
}
