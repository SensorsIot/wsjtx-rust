use std::net::{Ipv4Addr, SocketAddr, TcpListener};

use socket2::{Domain, Socket, Type};

use super::{as_a_browser_writes, bind};

#[test]
fn an_origin_goes_without_the_port_of_its_scheme() {
    for (origin, scheme, written) in [
        ("http://127.0.0.1:80", "http", "http://127.0.0.1"),
        (
            "https://shack.example:443",
            "https",
            "https://shack.example",
        ),
        ("https://[::1]:443", "https", "https://[::1]"),
        (
            "https://shack.example:80",
            "https",
            "https://shack.example:80",
        ),
        ("http://127.0.0.1:8080", "http", "http://127.0.0.1:8080"),
    ] {
        assert_eq!(as_a_browser_writes(origin, scheme), written);
    }
}

#[test]
fn a_port_held_on_every_address_is_in_use() {
    // Bound and not listening, so that the firewall of the PC asks nothing.
    let other = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
    other
        .bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)).into())
        .unwrap();
    let port = other.local_addr().unwrap().as_socket().unwrap().port();
    let refused = bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::AddrInUse);
}

#[test]
fn a_port_held_on_another_address_alone_is_free() {
    let other = TcpListener::bind("127.0.0.2:0").unwrap();
    let port = other.local_addr().unwrap().port();
    let own = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    assert_eq!(bind(own).unwrap().local_addr().unwrap(), own);
}
