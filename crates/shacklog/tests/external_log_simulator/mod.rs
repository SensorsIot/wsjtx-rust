//! The ExternalLog simulator: an external log on the shack's PC in the test's own process, which
//! receives what the shack log's externalLogMessages connection sends over UDP
//! (WsjtRustShackLog::ExternalLogLink, 'CL-040-01'). It records and never judges, builds no message
//! of the protocol and keeps nothing outside the test's process.
//!
//! It binds a port of its own, chosen by the PC (port 0), on which no other socket of the PC
//! receives unless it shares the port on purpose:
//! - `Listening::Unicast`: on 127.0.0.1;
//! - `Listening::MulticastV4`: on the interface's address and joined to the group there, or on
//!   0.0.0.0 and joined where the system chooses;
//! - `Listening::MulticastV6`: on `::` and joined to the group on the interface of that index, or
//!   where the system chooses.
//!
//! A receiving thread records each datagram that arrives, from start to drop: its bytes, its
//! source, and its destination address, arrival interface index and received TTL or hop limit
//! where the PC reports them. On the test's command it sends the bytes the test gives to the
//! source of the last datagram.
//!
//! A start whose bind or join fails returns the PC's error, which names why; so does a send.

#![allow(dead_code, reason = "each test file uses a part of the simulator")]

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// A group of 239.255.0.0/16 (IPv4) to which a test may send.
pub const GROUP_V4: Ipv4Addr = Ipv4Addr::new(239, 255, 77, 77);
/// A group of ff01::/16, interface-local (IPv6).
pub const GROUP_V6_INTERFACE_LOCAL: Ipv6Addr = Ipv6Addr::new(0xff01, 0, 0, 0, 0, 0, 0, 0x77);
/// A group of ff02::/16, link-local (IPv6).
pub const GROUP_V6_LINK_LOCAL: Ipv6Addr = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 0x77);

/// How long the receiving thread waits for a datagram before it looks whether it shall stop.
const POLL: Duration = Duration::from_millis(50);
/// The largest datagram UDP carries.
const LARGEST_DATAGRAM: usize = 65_536;

/// Where the simulator receives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listening {
    /// At 127.0.0.1.
    Unicast,
    /// At an IPv4 group.
    MulticastV4 {
        /// The group.
        group: Ipv4Addr,
        /// The address of the interface it joins on; absent: the system chooses.
        interface: Option<Ipv4Addr>,
    },
    /// At an IPv6 group.
    MulticastV6 {
        /// The group.
        group: Ipv6Addr,
        /// The index of the interface it joins on; absent: the system chooses.
        interface_index: Option<u32>,
    },
}

/// One datagram as it arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedDatagram {
    /// Its bytes.
    pub bytes: Vec<u8>,
    /// The address and port it came from.
    pub source: SocketAddr,
    /// The address it was sent to; absent where the PC does not report it.
    pub destination: Option<IpAddr>,
    /// The index of the interface it arrived on; absent where the PC does not report it.
    pub interface_index: Option<u32>,
    /// The TTL, or for IPv6 the hop limit, it arrived with; absent where the PC does not report
    /// it.
    pub hop_limit: Option<u32>,
}

/// The ExternalLog simulator, receiving from `start` until it is dropped.
pub struct ExternalLogSimulator {
    socket: UdpSocket,
    address: IpAddr,
    port: u16,
    shared: Arc<Shared>,
    receiving: Option<JoinHandle<()>>,
}

struct Shared {
    recorded: Mutex<Recorded>,
    arrived: Condvar,
    stop: AtomicBool,
}

#[derive(Default)]
struct Recorded {
    datagrams: Vec<ReceivedDatagram>,
    errors: Vec<String>,
}

impl ExternalLogSimulator {
    /// Binds, joins the group where there is one, and starts receiving.
    pub fn start(listening: Listening) -> io::Result<Self> {
        let (socket, address) = match listening {
            Listening::Unicast => {
                let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
                (socket, IpAddr::V4(Ipv4Addr::LOCALHOST))
            }
            Listening::MulticastV4 { group, interface } => {
                let interface = interface.unwrap_or(Ipv4Addr::UNSPECIFIED);
                let socket = UdpSocket::bind((interface, 0))?;
                socket.join_multicast_v4(&group, &interface)?;
                (socket, IpAddr::V4(group))
            }
            Listening::MulticastV6 {
                group,
                interface_index,
            } => {
                let socket = UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0))?;
                socket.join_multicast_v6(&group, interface_index.unwrap_or(0))?;
                (socket, IpAddr::V6(group))
            }
        };
        let port = socket.local_addr()?.port();
        socket.set_read_timeout(Some(POLL))?;
        let receiver = ancillary::Receiver::new(socket.try_clone()?)?;
        let shared = Arc::new(Shared {
            recorded: Mutex::new(Recorded::default()),
            arrived: Condvar::new(),
            stop: AtomicBool::new(false),
        });
        let thread_shared = Arc::clone(&shared);
        let receiving = thread::Builder::new()
            .name("external-log-simulator".to_owned())
            .spawn(move || receive_until_stopped(&receiver, &thread_shared))?;
        Ok(ExternalLogSimulator {
            socket,
            address,
            port,
            shared,
            receiving: Some(receiving),
        })
    }

    /// The address a UDPTarget names to reach it: 127.0.0.1 or the group.
    pub fn address(&self) -> IpAddr {
        self.address
    }

    /// The port a UDPTarget names to reach it.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Every datagram recorded until now, in the order they arrived.
    pub fn received(&self) -> Vec<ReceivedDatagram> {
        self.recorded().datagrams.clone()
    }

    /// Every datagram recorded, once `count` have arrived or `within` has passed, whichever is
    /// first.
    pub fn wait_for(&self, count: usize, within: Duration) -> Vec<ReceivedDatagram> {
        let until = Instant::now() + within;
        let mut recorded = self.recorded();
        while recorded.datagrams.len() < count {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            recorded = match self.shared.arrived.wait_timeout(recorded, left) {
                Ok((guard, _)) => guard,
                Err(poisoned) => poisoned.into_inner().0,
            };
        }
        recorded.datagrams.clone()
    }

    /// The errors of the receiving thread until now, each with the PC's words; empty while it
    /// had none.
    pub fn receive_errors(&self) -> Vec<String> {
        self.recorded().errors.clone()
    }

    /// Sends `bytes` as one datagram to the source of the last datagram recorded. An error of
    /// the kind NotFound: none was recorded yet.
    pub fn send_to_last_source(&self, bytes: &[u8]) -> io::Result<()> {
        let source = self
            .recorded()
            .datagrams
            .last()
            .map(|datagram| datagram.source)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no datagram recorded yet"))?;
        self.socket.send_to(bytes, source).map(|_| ())
    }

    fn recorded(&self) -> MutexGuard<'_, Recorded> {
        self.shared
            .recorded
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Drop for ExternalLogSimulator {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(receiving) = self.receiving.take() {
            let _ = receiving.join();
        }
    }
}

fn receive_until_stopped(receiver: &ancillary::Receiver, shared: &Shared) {
    while !shared.stop.load(Ordering::Relaxed) {
        let outcome = receiver.receive();
        let mut recorded = shared
            .recorded
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match outcome {
            Ok(Some(datagram)) => recorded.datagrams.push(datagram),
            Ok(None) => continue,
            Err(error) => {
                recorded.errors.push(error.to_string());
                drop(recorded);
                thread::sleep(POLL);
                continue;
            }
        }
        shared.arrived.notify_all();
    }
}

/// The index of the PC's loopback interface for IPv6, found at the run.
pub fn loopback_v6_index() -> io::Result<u32> {
    ancillary::loopback_index()
}

/// The receipt of a datagram with what the PC reports beside it.
#[cfg(windows)]
mod ancillary {
    use std::ffi::c_void;
    use std::io;
    use std::mem::size_of;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
    use std::os::windows::io::AsRawSocket;
    use std::ptr::null_mut;

    use windows_sys::core::GUID;
    use windows_sys::Win32::NetworkManagement::IpHelper::if_nametoindex;
    use windows_sys::Win32::Networking::WinSock::{
        setsockopt, WSAGetLastError, WSAIoctl, WSAPoll, AF_INET, AF_INET6, IPPROTO_IP,
        IPPROTO_IPV6, IPV6_HOPLIMIT, IPV6_PKTINFO, IP_PKTINFO, IP_RECVTTL, IP_TTL, LPFN_WSARECVMSG,
        POLLRDNORM, SIO_GET_EXTENSION_FUNCTION_POINTER, SOCKET, SOCKET_ERROR, WSABUF, WSAETIMEDOUT,
        WSAID_WSARECVMSG, WSAMSG, WSAPOLLFD,
    };

    use super::{ReceivedDatagram, LARGEST_DATAGRAM, POLL};

    /// The name Windows gives its loopback interface.
    const LOOPBACK_NAME: &[u8] = b"loopback_0\0";
    /// The alignment of the control messages (WSA_CMSGHDR_ALIGN, WSA_CMSGDATA_ALIGN).
    const ALIGN: usize = size_of::<usize>();
    /// The size of a control message's header (WSACMSGHDR).
    const HEADER: usize = size_of::<usize>() + 8;
    /// Room for the control messages of one datagram, in words for their alignment.
    const CONTROL_WORDS: usize = 64;

    pub struct Receiver {
        socket: UdpSocket,
        receive_message: unsafe extern "system" fn(
            SOCKET,
            *mut WSAMSG,
            *mut u32,
            *mut windows_sys::Win32::System::IO::OVERLAPPED,
            windows_sys::Win32::Networking::WinSock::LPWSAOVERLAPPED_COMPLETION_ROUTINE,
        ) -> i32,
    }

    impl Receiver {
        /// Asks the PC to report the destination, the interface and the TTL or hop limit of
        /// each datagram. The TTL or hop limit is left out where the PC does not offer it.
        #[allow(
            unsafe_code,
            reason = "std does not give what Winsock reports beside a datagram"
        )]
        pub fn new(socket: UdpSocket) -> io::Result<Self> {
            let raw = socket.as_raw_socket() as SOCKET;
            if socket.local_addr()?.is_ipv6() {
                switch_on(raw, IPPROTO_IPV6, IPV6_PKTINFO)?;
                let _ = switch_on(raw, IPPROTO_IPV6, IPV6_HOPLIMIT);
            } else {
                switch_on(raw, IPPROTO_IP, IP_PKTINFO)?;
                let _ = switch_on(raw, IPPROTO_IP, IP_RECVTTL);
            }
            let mut function: LPFN_WSARECVMSG = None;
            let mut returned = 0u32;
            // SAFETY: the in buffer is a GUID and the out buffer a function pointer of the size
            // given; the call is synchronous (no OVERLAPPED).
            let result = unsafe {
                WSAIoctl(
                    raw,
                    SIO_GET_EXTENSION_FUNCTION_POINTER,
                    &WSAID_WSARECVMSG as *const GUID as *const c_void,
                    size_of::<GUID>() as u32,
                    &mut function as *mut LPFN_WSARECVMSG as *mut c_void,
                    size_of::<LPFN_WSARECVMSG>() as u32,
                    &mut returned,
                    null_mut(),
                    None,
                )
            };
            if result == SOCKET_ERROR {
                return Err(last_error());
            }
            let receive_message = function.ok_or_else(|| {
                io::Error::new(io::ErrorKind::Unsupported, "the PC gives no WSARecvMsg")
            })?;
            Ok(Receiver {
                socket,
                receive_message,
            })
        }

        /// The next datagram; none when `POLL` passes first. It receives only what is already
        /// there: a receive that Windows ends at the socket's read timeout can lose the datagram
        /// that arrives at that moment, without an error.
        #[allow(
            unsafe_code,
            reason = "std does not give what Winsock reports beside a datagram"
        )]
        pub fn receive(&self) -> io::Result<Option<ReceivedDatagram>> {
            let raw = self.socket.as_raw_socket() as SOCKET;
            let mut waiting = WSAPOLLFD {
                fd: raw,
                events: POLLRDNORM,
                revents: 0,
            };
            // SAFETY: the array has the one entry given and outlives the call.
            match unsafe { WSAPoll(&mut waiting, 1, POLL.as_millis() as i32) } {
                0 => return Ok(None),
                SOCKET_ERROR => return Err(last_error()),
                _ => {}
            }
            let mut bytes = vec![0u8; LARGEST_DATAGRAM];
            let mut name = [0u64; 16];
            let mut control = [0u64; CONTROL_WORDS];
            let mut data = WSABUF {
                len: bytes.len() as u32,
                buf: bytes.as_mut_ptr(),
            };
            let mut message = WSAMSG {
                name: name.as_mut_ptr() as *mut _,
                namelen: size_of::<[u64; 16]>() as i32,
                lpBuffers: &mut data,
                dwBufferCount: 1,
                Control: WSABUF {
                    len: size_of::<[u64; CONTROL_WORDS]>() as u32,
                    buf: control.as_mut_ptr() as *mut u8,
                },
                dwFlags: 0,
            };
            let mut received = 0u32;
            // SAFETY: every pointer of `message` points into a buffer of this frame of the
            // length given, which outlives the synchronous call (no OVERLAPPED).
            let result = unsafe {
                (self.receive_message)(raw, &mut message, &mut received, null_mut(), None)
            };
            if result == SOCKET_ERROR {
                // SAFETY: reads the calling thread's last Winsock error.
                let code = unsafe { WSAGetLastError() };
                if code == WSAETIMEDOUT {
                    return Ok(None);
                }
                return Err(io::Error::from_raw_os_error(code));
            }
            bytes.truncate(received as usize);
            let name: Vec<u8> = name.iter().flat_map(|word| word.to_ne_bytes()).collect();
            let control: Vec<u8> = control.iter().flat_map(|word| word.to_ne_bytes()).collect();
            let used = (message.Control.len as usize).min(control.len());
            let (destination, interface_index, hop_limit) = beside(&control[..used]);
            Ok(Some(ReceivedDatagram {
                bytes,
                source: source_of(&name)?,
                destination,
                interface_index,
                hop_limit,
            }))
        }
    }

    /// Switches a socket option of the value 1 on.
    #[allow(
        unsafe_code,
        reason = "std does not give what Winsock reports beside a datagram"
    )]
    fn switch_on(raw: SOCKET, level: i32, option: i32) -> io::Result<()> {
        let on: u32 = 1;
        // SAFETY: the value is a DWORD of the length given.
        let result = unsafe {
            setsockopt(
                raw,
                level,
                option,
                &on as *const u32 as *const u8,
                size_of::<u32>() as i32,
            )
        };
        if result == SOCKET_ERROR {
            return Err(last_error());
        }
        Ok(())
    }

    #[allow(
        unsafe_code,
        reason = "std does not give what Winsock reports beside a datagram"
    )]
    fn last_error() -> io::Error {
        // SAFETY: reads the calling thread's last Winsock error.
        io::Error::from_raw_os_error(unsafe { WSAGetLastError() })
    }

    /// The source in a SOCKADDR_STORAGE.
    fn source_of(name: &[u8]) -> io::Result<SocketAddr> {
        let family = u16::from_ne_bytes([name[0], name[1]]);
        let port = u16::from_be_bytes([name[2], name[3]]);
        if family == AF_INET {
            let address = Ipv4Addr::new(name[4], name[5], name[6], name[7]);
            return Ok(SocketAddr::new(IpAddr::V4(address), port));
        }
        if family == AF_INET6 {
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&name[8..24]);
            let scope = u32::from_ne_bytes([name[24], name[25], name[26], name[27]]);
            let address = std::net::SocketAddrV6::new(Ipv6Addr::from(octets), port, 0, scope);
            return Ok(SocketAddr::V6(address));
        }
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("a source of the address family {family}"),
        ))
    }

    /// The destination, the arrival interface and the TTL or hop limit the control messages
    /// report.
    fn beside(control: &[u8]) -> (Option<IpAddr>, Option<u32>, Option<u32>) {
        let (mut destination, mut interface_index, mut hop_limit) = (None, None, None);
        let data_offset = aligned(HEADER);
        let mut at = 0;
        while at + HEADER <= control.len() {
            let mut length = [0u8; size_of::<usize>()];
            length.copy_from_slice(&control[at..at + size_of::<usize>()]);
            let length = usize::from_ne_bytes(length);
            let word = |offset: usize| {
                let mut value = [0u8; 4];
                value.copy_from_slice(&control[offset..offset + 4]);
                value
            };
            let level = i32::from_ne_bytes(word(at + size_of::<usize>()));
            let kind = i32::from_ne_bytes(word(at + size_of::<usize>() + 4));
            if length < data_offset || at + length > control.len() {
                break;
            }
            let data = &control[at + data_offset..at + length];
            match (level, kind) {
                (IPPROTO_IP, IP_PKTINFO) if data.len() >= 8 => {
                    destination = Some(IpAddr::V4(Ipv4Addr::new(
                        data[0], data[1], data[2], data[3],
                    )));
                    interface_index =
                        Some(u32::from_ne_bytes([data[4], data[5], data[6], data[7]]));
                }
                (IPPROTO_IPV6, IPV6_PKTINFO) if data.len() >= 20 => {
                    let mut octets = [0u8; 16];
                    octets.copy_from_slice(&data[..16]);
                    destination = Some(IpAddr::V6(Ipv6Addr::from(octets)));
                    interface_index =
                        Some(u32::from_ne_bytes([data[16], data[17], data[18], data[19]]));
                }
                (IPPROTO_IP, IP_TTL | IP_RECVTTL) | (IPPROTO_IPV6, IPV6_HOPLIMIT)
                    if data.len() >= 4 =>
                {
                    hop_limit = Some(u32::from_ne_bytes([data[0], data[1], data[2], data[3]]));
                }
                _ => {}
            }
            at += aligned(length);
        }
        (destination, interface_index, hop_limit)
    }

    fn aligned(length: usize) -> usize {
        (length + ALIGN - 1) & !(ALIGN - 1)
    }

    #[allow(unsafe_code, reason = "std does not give the index of an interface")]
    pub fn loopback_index() -> io::Result<u32> {
        // SAFETY: the name is a NUL-terminated ANSI string.
        let index = unsafe { if_nametoindex(LOOPBACK_NAME.as_ptr()) };
        if index == 0 {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "the PC has no interface loopback_0",
            ));
        }
        Ok(index)
    }
}

/// The receipt of a datagram where the PC reports nothing beside it to std.
#[cfg(not(windows))]
mod ancillary {
    use std::io;
    use std::net::UdpSocket;

    use super::{ReceivedDatagram, LARGEST_DATAGRAM};

    pub struct Receiver {
        socket: UdpSocket,
    }

    impl Receiver {
        pub fn new(socket: UdpSocket) -> io::Result<Self> {
            Ok(Receiver { socket })
        }

        pub fn receive(&self) -> io::Result<Option<ReceivedDatagram>> {
            let mut bytes = vec![0u8; LARGEST_DATAGRAM];
            match self.socket.recv_from(&mut bytes) {
                Ok((length, source)) => {
                    bytes.truncate(length);
                    Ok(Some(ReceivedDatagram {
                        bytes,
                        source,
                        destination: None,
                        interface_index: None,
                        hop_limit: None,
                    }))
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    Ok(None)
                }
                Err(error) => Err(error),
            }
        }
    }

    pub fn loopback_index() -> io::Result<u32> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "the loopback interface's index is found on Windows only",
        ))
    }
}
