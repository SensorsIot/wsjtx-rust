//! The bytes of one connection, with TLS or without it.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls::{ServerConfig, ServerConnection, Stream};

/// How long a connection stays without a byte from its client, or with one the client does not take,
/// while it is no socket.
const QUIET_MAX: Duration = Duration::from_secs(120);
/// How long one wait for a byte lasts. Windows does not end a wait that has begun when the connection
/// is shut down by another thread, as the end of the shack does it; the next wait ends at once.
const WAIT_STEP: Duration = Duration::from_millis(100);
/// How long what a client still sends is read and thrown away after the last answer. Windows resets
/// a connection closed with something unread, and the client could then lose that answer.
const LINGER_MAX: Duration = Duration::from_secs(3);
/// The most reads without a wait, so that a client that never stops sending holds nothing up.
const MAX_READS: usize = 16;
/// The most bytes of one write that does not wait. Windows takes a write whole once its send buffer
/// has room, however large the write is, and then nothing until most of it has gone: a client that
/// takes a long message slowly would seem to take nothing.
const PIECE_BYTES: usize = 1024;

/// One connection. `read` and `write` wait for the client; after `stop_waiting` only `take`,
/// `queue` and `flush` are used, and none of them waits.
pub(crate) struct Wire {
    tcp: TcpStream,
    tls: Option<Box<ServerConnection>>,
    queued: Vec<u8>,
    sent: usize,
}

/// The connection as it is read with a wait, in steps of WAIT_STEP. The steps only look: Windows can
/// lose what comes just as a read that takes it runs out of time.
struct Waiting<'a>(&'a mut TcpStream);

impl Read for Waiting<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let begun = Instant::now();
        loop {
            match self.0.peek(&mut [0]) {
                Ok(_) => return self.0.read(into),
                Err(error) if ran_out(&error) && begun.elapsed() < QUIET_MAX => {}
                Err(error) => return Err(error),
            }
        }
    }
}

impl Write for Waiting<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// The connection as it is written without a wait, in pieces of PIECE_BYTES.
struct Pieces<'a>(&'a mut TcpStream);

impl Write for Pieces<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(&bytes[..bytes.len().min(PIECE_BYTES)])
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// Whether a wait ended because its time ran out.
fn ran_out(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)
}

/// How far the queued bytes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Flushed {
    /// All of them have been taken.
    pub(crate) all: bool,
    /// Some were taken by this call.
    pub(crate) some: bool,
}

impl Wire {
    pub(crate) fn new(tcp: TcpStream, tls: Option<Arc<ServerConfig>>) -> io::Result<Self> {
        tcp.set_nonblocking(false)?;
        tcp.set_read_timeout(Some(WAIT_STEP))?;
        tcp.set_write_timeout(Some(QUIET_MAX))?;
        tcp.set_nodelay(true)?;
        let tls = tls
            .map(ServerConnection::new)
            .transpose()
            .map_err(io::Error::other)?
            .map(Box::new);
        Ok(Wire {
            tcp,
            tls,
            queued: Vec::new(),
            sent: 0,
        })
    }

    /// Waits for bytes; 0 where the client sends no more.
    pub(crate) fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        loop {
            let read = match &mut self.tls {
                Some(tls) => Stream::new(&mut **tls, &mut Waiting(&mut self.tcp)).read(into),
                None => Waiting(&mut self.tcp).read(into),
            };
            match read {
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                read => return read,
            }
        }
    }

    /// Waits until the bytes are on their way.
    pub(crate) fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        match &mut self.tls {
            Some(tls) => {
                let mut tcp = Waiting(&mut self.tcp);
                let mut stream = Stream::new(&mut **tls, &mut tcp);
                stream.write_all(bytes)?;
                stream.flush()
            }
            None => self.tcp.write_all(bytes),
        }
    }

    /// From here on nothing waits. The send buffer is small, so that what waits for a slow link
    /// waits here, where the latest takes the place of what is out of date.
    pub(crate) fn stop_waiting(&mut self, send_buffer_bytes: usize) -> io::Result<()> {
        socket2::SockRef::from(&self.tcp).set_send_buffer_size(send_buffer_bytes)?;
        self.tcp.set_nonblocking(true)
    }

    /// Takes what has come into `into`; false where the connection has ended.
    pub(crate) fn take(&mut self, into: &mut Vec<u8>) -> bool {
        let mut plain = [0; 4096];
        for _ in 0..MAX_READS {
            let read = match &mut self.tls {
                Some(tls) => match tls.read_tls(&mut self.tcp) {
                    Ok(count) => {
                        if tls.process_new_packets().is_err() {
                            return false;
                        }
                        loop {
                            match tls.reader().read(&mut plain) {
                                Ok(0) => return false,
                                Ok(count) => into.extend_from_slice(&plain[..count]),
                                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                                Err(_) => return false,
                            }
                        }
                        Ok(count)
                    }
                    Err(error) => Err(error),
                },
                None => self.tcp.read(&mut plain).map(|count| {
                    into.extend_from_slice(&plain[..count]);
                    count
                }),
            };
            match read {
                Ok(0) => return false,
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => return true,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        }
        true
    }

    /// Puts the bytes after those that wait to go.
    pub(crate) fn queue(&mut self, bytes: &[u8]) {
        if self.sent == self.queued.len() {
            self.queued.clear();
            self.sent = 0;
        }
        self.queued.extend_from_slice(bytes);
    }

    /// Sends of the queued bytes what the connection takes now.
    pub(crate) fn flush(&mut self) -> io::Result<Flushed> {
        let mut some = false;
        let all = loop {
            let sent = match &mut self.tls {
                Some(tls) if tls.wants_write() => tls.write_tls(&mut Pieces(&mut self.tcp)),
                _ if self.sent == self.queued.len() => break true,
                Some(tls) => {
                    let taken = tls.writer().write(&self.queued[self.sent..]);
                    if let Ok(count) = taken {
                        self.sent += count;
                    }
                    taken
                }
                None => {
                    let sent = Pieces(&mut self.tcp).write(&self.queued[self.sent..]);
                    if let Ok(count) = sent {
                        self.sent += count;
                    }
                    sent
                }
            };
            match sent {
                Ok(0) => return Err(ErrorKind::WriteZero.into()),
                Ok(_) => some = true,
                Err(error) if error.kind() == ErrorKind::WouldBlock => break false,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        };
        Ok(Flushed { all, some })
    }

    /// Ends the connection so that the client gets what was written.
    pub(crate) fn close(mut self) {
        let begun = Instant::now();
        let wait = self.tcp.set_nonblocking(false).is_ok();
        if let Some(tls) = &mut self.tls {
            tls.send_close_notify();
            while tls.wants_write() {
                if tls.write_tls(&mut self.tcp).is_err() {
                    return;
                }
            }
        }
        if self.tcp.shutdown(Shutdown::Write).is_err() || !wait {
            return;
        }
        let mut unread = [0; 4096];
        while begun.elapsed() < LINGER_MAX {
            match self.tcp.read(&mut unread) {
                Ok(count) if count > 0 => {}
                Err(error) if ran_out(&error) => {}
                _ => return,
            }
        }
    }
}
