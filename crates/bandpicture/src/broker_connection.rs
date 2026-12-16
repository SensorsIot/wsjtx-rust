//! One TCP connection to a broker, secured with TLS. Nothing here waits for the network.

use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read};
use std::net::{Shutdown, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use mio::net::TcpStream;
use mio::{Events, Interest, Poll, Token};
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore};

use crate::seams::RootCertificate;

/// A TCP connection an address has not taken yet. Dropped, it is given up at once.
pub(crate) struct Opening {
    stream: TcpStream,
    poll: Poll,
}

impl Opening {
    pub(crate) fn begin(address: SocketAddr) -> io::Result<Self> {
        let poll = Poll::new()?;
        let mut stream = TcpStream::connect(address)?;
        poll.registry()
            .register(&mut stream, Token(0), Interest::WRITABLE)?;
        Ok(Opening { stream, poll })
    }

    /// The address has taken the connection; an error when it did not.
    pub(crate) fn is_taken(&mut self) -> io::Result<bool> {
        let mut events = Events::with_capacity(1);
        match self.poll.poll(&mut events, Some(Duration::ZERO)) {
            Err(error) if error.kind() != ErrorKind::Interrupted => return Err(error),
            _ => {}
        }
        if events.is_empty() {
            return Ok(false);
        }
        if let Some(error) = self.stream.take_error()? {
            return Err(error);
        }
        match self.stream.peer_addr() {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == ErrorKind::NotConnected => Ok(false),
            Err(error) => Err(error),
        }
    }
}

/// TLS with these roots and no others, for one attempt.
pub(crate) fn tls_config(accepted_roots: Vec<RootCertificate>) -> Arc<ClientConfig> {
    let mut roots = RootCertStore::empty();
    for root in accepted_roots {
        // A root that is no certificate accepts no chain, as if it were not there.
        let _ = roots.add(CertificateDer::from(root.0));
    }
    Arc::new(
        ClientConfig::builder_with_provider(Arc::new(default_provider()))
            .with_safe_default_protocol_versions()
            .expect("the provider has the cipher suites of the default versions")
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}

pub(crate) struct BrokerConnection {
    stream: TcpStream,
    tls: ClientConnection,
    /// What has come over TLS and is not taken yet.
    pub received: VecDeque<u8>,
}

/// What an exchange with the broker brought.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Exchange {
    /// Something came from the broker.
    pub came: bool,
    /// An answer of the TLS handshake came in full.
    pub handshake_answer: bool,
    /// The broker closed the connection, reading or writing failed, or TLS did.
    pub ended: bool,
}

/// The most reads of one exchange, so that a broker that never stops sending cannot hold the
/// band picture; the rest is read by the next one.
const MAX_READS: usize = 64;

impl BrokerConnection {
    /// Begins the TLS handshake for `host` over a connection that is taken. The error is a host
    /// for which no certificate can be.
    pub(crate) fn secure(
        opening: Opening,
        host: &str,
        config: Arc<ClientConfig>,
    ) -> Result<Self, rustls::Error> {
        let Opening { mut stream, poll } = opening;
        // Reads and writes need no readiness: they are tried, and tried again in the next run.
        let _ = poll.registry().deregister(&mut stream);
        let _ = stream.set_nodelay(true);
        let name = ServerName::try_from(host.to_owned())
            .map_err(|_| rustls::Error::General("the host is no name".to_owned()))?;
        Ok(BrokerConnection {
            stream,
            tls: ClientConnection::new(config, name)?,
            received: VecDeque::new(),
        })
    }

    pub(crate) fn is_secured(&self) -> bool {
        !self.tls.is_handshaking()
    }

    /// Takes `bytes` to send; they leave in the next exchange or at the close.
    pub(crate) fn send(&mut self, bytes: &[u8]) {
        use std::io::Write;
        // Writing into the TLS buffer fails only past its limit of 64 KB, far above the few
        // short packets a session sends; a lost one shows as a missing answer.
        let _ = self.tls.writer().write_all(bytes);
    }

    /// Sends what waits and takes what has come.
    pub(crate) fn exchange(&mut self) -> Exchange {
        let mut exchange = Exchange::default();
        if self.flush().is_err() {
            exchange.ended = true;
        }
        for _ in 0..MAX_READS {
            match self.tls.read_tls(&mut self.stream) {
                Ok(0) => exchange.ended = true,
                Ok(_) => self.take_records(&mut exchange),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => exchange.ended = true,
            }
            if exchange.ended {
                break;
            }
        }
        if self.flush().is_err() {
            exchange.ended = true;
        }
        exchange
    }

    fn take_records(&mut self, exchange: &mut Exchange) {
        exchange.came = true;
        let handshaking = self.tls.is_handshaking();
        let failed = self.tls.process_new_packets().is_err();
        // The client has something to say again once an answer of the broker is complete.
        exchange.handshake_answer |=
            handshaking && (self.tls.wants_write() || !self.tls.is_handshaking());
        let mut plain = [0; 4096];
        loop {
            match self.tls.reader().read(&mut plain) {
                // The broker said that nothing more comes.
                Ok(0) => {
                    exchange.ended = true;
                    break;
                }
                Ok(count) => self.received.extend(&plain[..count]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(_) => {
                    exchange.ended = true;
                    break;
                }
            }
        }
        exchange.ended |= failed;
    }

    /// Writes what TLS has to send, as far as the PC takes it now.
    pub(crate) fn flush(&mut self) -> io::Result<()> {
        while self.tls.wants_write() {
            match self.tls.write_tls(&mut self.stream) {
                Ok(0) => return Err(ErrorKind::WriteZero.into()),
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Sends what waits and closes the connection.
    pub(crate) fn close(mut self) {
        self.tls.send_close_notify();
        let _ = self.flush();
        let _ = self.stream.shutdown(Shutdown::Write);
        // Windows resets a connection closed with something unread, and the broker could then
        // lose the DISCONNECT: what has come already is thrown away first.
        let mut unread = [0; 4096];
        for _ in 0..MAX_READS {
            match self.stream.read(&mut unread) {
                Ok(count) if count > 0 => {}
                _ => break,
            }
        }
    }
}
