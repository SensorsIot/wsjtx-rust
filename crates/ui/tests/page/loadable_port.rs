//! A free port of 127.0.0.1 from which a browser loads a page: the PC gives any free port, and a
//! browser refuses some of them (net::ERR_UNSAFE_PORT).

use std::io;
use std::net::TcpListener;

/// The ports from 1024 on that Chromium refuses (kRestrictedPorts in net/base/port_util.cc).
const REFUSED: [u16; 19] = [
    1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668, 6669,
    6679, 6697, 10080,
];

/// Whether a browser loads a page from this port.
pub fn is_loadable(port: u16) -> bool {
    !REFUSED.contains(&port)
}

/// Listens on a free port of 127.0.0.1 that a browser loads from.
pub fn listener() -> io::Result<TcpListener> {
    // A refused one is kept until the end, so that the PC gives another.
    let mut refused = Vec::new();
    loop {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        if is_loadable(listener.local_addr()?.port()) {
            return Ok(listener);
        }
        refused.push(listener);
    }
}
