//! The connections of the link: a thread that takes them, a thread for each, and their end.

use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::net::{self, Shutdown, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use mio::net::TcpListener;
use mio::{Events, Interest, Poll, Token, Waker};

use super::connection::{serve, Link};

const LISTENER: Token = Token(0);
const ENDED: Token = Token(1);
/// The most connections at once, each with a thread of its own. A browser holds six and a socket.
const CONNECTIONS_MAX: usize = 256;
/// How long no connection is taken after one that could not be.
const FAILED_WAIT: Duration = Duration::from_millis(20);
/// How long the end waits for the threads of the connections; their connections have ended before.
const END_WAIT: Duration = Duration::from_secs(1);

/// The connections, taken until this is dropped, which ends them all.
pub(crate) struct Connections {
    open: Arc<Open>,
    link: Arc<Link>,
    waker: Waker,
    taking: Option<JoinHandle<()>>,
}

/// The connections that are open, so that the end reaches each.
#[derive(Default)]
struct Open {
    streams: Mutex<Streams>,
    one_ended: Condvar,
}

#[derive(Default)]
struct Streams {
    last: u64,
    by_number: HashMap<u64, TcpStream>,
}

impl Open {
    fn streams(&self) -> MutexGuard<'_, Streams> {
        self.streams.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An open connection; dropped as its thread ends, also by a panic.
struct Entry {
    open: Arc<Open>,
    number: u64,
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.open.streams().by_number.remove(&self.number);
        self.open.one_ended.notify_all();
    }
}

impl Connections {
    pub(crate) fn take(listener: net::TcpListener, link: Arc<Link>) -> io::Result<Self> {
        listener.set_nonblocking(true)?;
        let mut listener = TcpListener::from_std(listener);
        let poll = Poll::new()?;
        poll.registry()
            .register(&mut listener, LISTENER, Interest::READABLE)?;
        let waker = Waker::new(poll.registry(), ENDED)?;
        let open = Arc::<Open>::default();
        let taking = thread::Builder::new()
            .name("operator link".to_owned())
            .spawn({
                let (open, link) = (Arc::clone(&open), Arc::clone(&link));
                move || take_each(poll, &listener, &open, &link)
            })?;
        Ok(Connections {
            open,
            link,
            waker,
            taking: Some(taking),
        })
    }
}

impl Drop for Connections {
    fn drop(&mut self) {
        {
            // With the streams locked, so that none opens after the last was ended.
            let streams = self.open.streams();
            self.link.ended.store(true, Ordering::SeqCst);
            for stream in streams.by_number.values() {
                // A connection its client ended already cannot be ended again.
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
        if self.waker.wake().is_ok() {
            if let Some(taking) = self.taking.take() {
                let _ = taking.join();
            }
        }
        let _all_ended =
            self.open
                .one_ended
                .wait_timeout_while(self.open.streams(), END_WAIT, |streams| {
                    !streams.by_number.is_empty()
                });
    }
}

fn take_each(mut poll: Poll, listener: &TcpListener, open: &Arc<Open>, link: &Arc<Link>) {
    let mut events = Events::with_capacity(2);
    while !link.has_ended() {
        if poll.poll(&mut events, None).is_err() {
            thread::sleep(FAILED_WAIT);
        }
        while !link.has_ended() {
            match listener.accept() {
                Ok((stream, _)) => begin(stream.into(), open, link),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(_) => thread::sleep(FAILED_WAIT),
            }
        }
    }
}

/// Serves the connection on a thread of its own; one that cannot have it is closed.
fn begin(stream: TcpStream, open: &Arc<Open>, link: &Arc<Link>) {
    let Ok(to_end) = stream.try_clone() else {
        return;
    };
    let mut streams = open.streams();
    if link.has_ended() || streams.by_number.len() >= CONNECTIONS_MAX {
        return;
    }
    streams.last += 1;
    let number = streams.last;
    streams.by_number.insert(number, to_end);
    drop(streams);
    let entry = Entry {
        open: Arc::clone(open),
        number,
    };
    let link = Arc::clone(link);
    let _ = thread::Builder::new()
        .name("operator link connection".to_owned())
        .spawn(move || {
            let _entry = entry;
            serve(stream, &link);
        });
}
