//! The CodeSeam to the network of a FlexRadio: the carrier of the FlexRadioAPI and of the DAX
//! receive streams.
//!
//! The fillers carry bytes; what they say is the part's. Each socket is served on a thread of its
//! own and no operation waits. A socket is closed when it is dropped.

use std::net::SocketAddr;

/// A socket could not be opened or is lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LinkFailed;

/// One datagram received.
#[derive(Debug, Clone, PartialEq)]
pub struct Datagram {
    /// Where it came from.
    pub from: SocketAddr,
    /// Its bytes.
    pub bytes: Vec<u8>,
    /// How long before the call that gives it it came.
    pub age_ms: f64,
}

/// The network of the PC towards a FlexRadio: the FlexRadioAPI and the DAX, the carriers of the
/// connections cat (CatLink) and receiveAudio (SliceAudioLink).
pub trait FlexRadioSeam {
    /// Opens a UDP socket at the local address, for the discovery or for the streams; port 0 lets
    /// the PC choose one.
    fn open_datagrams(
        &mut self,
        local_address: SocketAddr,
    ) -> Result<Box<dyn FlexRadioDatagrams>, LinkFailed>;
    /// Begins a TCP connection to the radio.
    fn connect(&mut self, radio_address: SocketAddr) -> Box<dyn FlexRadioConnection>;
}

/// One UDP socket.
pub trait FlexRadioDatagrams {
    /// The local port it has.
    fn local_port(&self) -> u16;
    /// The datagrams received since the last call, in order.
    fn received(&mut self) -> Result<Vec<Datagram>, LinkFailed>;
    /// Sends one datagram.
    fn send(&mut self, to: SocketAddr, bytes: &[u8]);
}

/// How a TCP connection stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectionState {
    /// It is being opened.
    Opening,
    /// It is open.
    Open,
    /// It could not be opened or is lost.
    Lost,
}

/// One TCP connection.
pub trait FlexRadioConnection {
    /// How it stands.
    fn state(&mut self) -> ConnectionState;
    /// The bytes received since the last call.
    fn received(&mut self) -> Vec<u8>;
    /// Sends the bytes after those sent before.
    fn send(&mut self, bytes: &[u8]);
}

/// The filler of FlexRadioSeam. Until FlexSession uses the network it opens no socket: a UDP socket
/// cannot be opened, and a connection is lost.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemFlexRadio;

impl FlexRadioSeam for OperatingSystemFlexRadio {
    fn open_datagrams(
        &mut self,
        _local_address: SocketAddr,
    ) -> Result<Box<dyn FlexRadioDatagrams>, LinkFailed> {
        Err(LinkFailed)
    }

    fn connect(&mut self, _radio_address: SocketAddr) -> Box<dyn FlexRadioConnection> {
        Box::new(NoConnection)
    }
}

struct NoConnection;

impl FlexRadioConnection for NoConnection {
    fn state(&mut self) -> ConnectionState {
        ConnectionState::Lost
    }

    fn received(&mut self) -> Vec<u8> {
        Vec::new()
    }

    fn send(&mut self, _bytes: &[u8]) {}
}
