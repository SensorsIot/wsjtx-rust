//! The socket of one BrowserPage while it is open: what it sends is read, what its feed gives goes
//! out, and it ends by itself where it takes nothing or answers nothing.

use std::sync::mpsc::{channel, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use super::answers::{message, NOT_FOUND};
use super::connection::Link;
use super::http::HttpWire;
use super::page_feed::{Next, PageFeed, Shown};
use super::websocket::{close_frame, ping_frame, pong_frame, text_frame, FrameReader, FromPage};
use super::{TrafficLine, UisSeam};
use crate::limits::socket_protocol::OUTPUT_MS;
use crate::socket::{ClientMessage, ServerMessage};

/// How long the socket waits for a change before it looks at its connection again.
const LOOK_INTERVAL: Duration = Duration::from_millis(15);
/// The send buffer of its connection, half a second of WsjtRustShack::ThinLinkBudget's link and
/// more.
const SEND_BUFFER_BYTES: usize = 16 * 1024;

/// Runs the socket until it ends. `browser_page` is its number in this run.
pub(crate) fn run(http: HttpWire, link: &Link, browser_page: u64) {
    let HttpWire { mut wire, mut came } = http;
    if wire.stop_waiting(SEND_BUFFER_BYTES).is_err() {
        return;
    }
    let (sender, changes) = channel();
    let shown = link.seams.uis.follow(sender);
    let mut feed = PageFeed::new(
        env!("CARGO_PKG_VERSION"),
        link.files.build(),
        shown.iter().map(|change| Shown::from(&**change)).collect(),
    );
    let mut frames = FrameReader::default();
    let mut pong = None;
    // The close message to send, and whether it is on its way.
    let mut close: Option<Option<u16>> = None;
    let mut closing = false;
    let mut waits_since = link.now();
    // Whether the connection holds output: only then are rows of a station at detail dropped.
    let mut slow;

    while !link.has_ended() {
        let is_there = wire.take(&mut came);
        while close.is_none() {
            match frames.next(&mut came) {
                Ok(None) => break,
                Ok(Some(FromPage::Text(text))) => take_text(&text, &mut feed, &*link.seams.uis),
                // Of several pings the latest alone needs its answer (RFC 6455 section 5.5.3).
                Ok(Some(FromPage::Ping(payload))) => pong = Some(payload),
                Ok(Some(FromPage::Pong)) => feed.ping_answered(link.now()),
                Ok(Some(FromPage::Close(code))) => close = Some(code),
                Err(code) => close = Some(Some(code)),
            }
        }
        if !is_there {
            return;
        }

        loop {
            let Ok(flushed) = wire.flush() else {
                return;
            };
            let now = link.now();
            slow = !flushed.all;
            if !flushed.all {
                // The opening can be more than a thin link takes in outputMs; it goes on as long as
                // the page takes some of it.
                if flushed.some && feed.is_opening() {
                    waits_since = now;
                }
                if now - waits_since >= OUTPUT_MS {
                    return;
                }
                break;
            }
            waits_since = now;
            if closing {
                wire.close();
                return;
            }
            if let Some(code) = close {
                wire.queue(&close_frame(code));
                closing = true;
                continue;
            }
            if let Some(payload) = pong.take() {
                wire.queue(&pong_frame(&payload));
                continue;
            }
            let (message, pings) = match feed.next(now, || link.shack_time().0) {
                None => break,
                Some(Next::Silent) => return,
                Some(Next::Message(message)) => (message, false),
                Some(Next::Heartbeat) => (ServerMessage::Heartbeat, true),
            };
            let text = message.text();
            link.log(|at| TrafficLine {
                at,
                browser_page,
                bytes: text.len(),
            });
            wire.queue(&text_frame(&text));
            if pings {
                wire.queue(&ping_frame());
            }
        }

        match changes.recv_timeout(LOOK_INTERVAL) {
            Ok(change) => {
                for change in std::iter::once(change).chain(changes.try_iter()) {
                    if !feed.passes_over(&change) {
                        feed.change(Shown::from(&*change));
                    }
                    // A socket that takes its output gets each detailed row: what follows waits
                    // in the channel until these have gone.
                    if !slow && feed.detail_rows_full() {
                        break;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => thread::sleep(LOOK_INTERVAL),
        }
    }
}

fn take_text(text: &str, feed: &mut PageFeed, uis: &dyn UisSeam) {
    match ClientMessage::read(text) {
        Err(refusal) => feed.reply(refusal),
        Ok(ClientMessage { id, station, .. }) if !uis.has_station(station) => {
            feed.reply(ServerMessage::Refusal {
                id: Some(id),
                code: NOT_FOUND,
                message: message(NOT_FOUND),
            });
        }
        Ok(ClientMessage {
            spectrum,
            id,
            station,
        }) => feed.subscribe(id, station, spectrum),
    }
}
