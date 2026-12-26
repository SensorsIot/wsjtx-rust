//! The socket of one BrowserPage while it is open: what it sends is read, what its feed gives goes
//! out, and it ends by itself where it takes nothing or answers nothing.

use std::collections::VecDeque;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use super::answers::{message, NOT_FOUND};
use super::connection::{Link, ToTell};
use super::http::HttpWire;
use super::page_feed::{Next, PageFeed, Shown};
use super::websocket::{close_frame, ping_frame, pong_frame, text_frame, FrameReader, FromPage};
use super::{TrafficLine, UisSeam};
use crate::limits::socket_protocol::OUTPUT_MS;
use crate::socket::{ClientMessage, ClientRequest, ServerMessage};

/// How long the socket waits for a change before it looks at its connection again.
const LOOK_INTERVAL: Duration = Duration::from_millis(15);
/// The send buffer of its connection, half a second of WsjtRustShack::ThinLinkBudget's link and
/// more.
const SEND_BUFFER_BYTES: usize = 16 * 1024;

/// Runs the socket until it ends. `browser_page` is its number in this run; `to_tell` is let go once
/// the shack has ended and the page has been told so where the shack closed.
pub(crate) fn run(http: HttpWire, link: &Link, browser_page: u64, to_tell: ToTell<'_>) {
    let mut to_tell = Some(to_tell);
    let HttpWire { mut wire, mut came } = http;
    if wire.stop_waiting(SEND_BUFFER_BYTES).is_err() {
        return;
    }
    let (sender, changes) = channel();
    let shown = link.seams.uis.follow(sender);
    let mut feed = PageFeed::new(
        env!("CARGO_PKG_VERSION"),
        link.files.build(),
        shown.iter().flat_map(|change| Shown::of(change)).collect(),
    );
    let mut frames = FrameReader::default();
    let mut pong = None;
    // The close message to send, and whether it is on its way.
    let mut close: Option<Option<u16>> = None;
    let mut closing = false;
    let mut waits_since = link.now();
    // The changes given that the feed has not taken yet.
    let mut given = VecDeque::new();
    // Since when a message is going out.
    let mut going_since = None;
    // Whether the connection holds output: only then are rows of a station at detail dropped.
    let mut slow;

    while !link.has_ended() {
        // Read before the changes are taken: the UIs gave their last one before the shack ended.
        let shack_ended = link.shack_has_ended();
        if shack_ended {
            feed.shack_ended();
        }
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
            // Read before the flush: time that passes once a message is out is silence of the page.
            let now = link.now();
            let Ok(flushed) = wire.flush() else {
                return;
            };
            slow = !flushed.all;
            if !flushed.all {
                // A message can be more than a thin link takes in outputMs; it goes on as long as
                // the page takes some of it.
                if flushed.some {
                    waits_since = now;
                }
                if now - waits_since >= OUTPUT_MS {
                    return;
                }
                break;
            }
            waits_since = now;
            if let Some(since) = going_since.take() {
                feed.went_out(since, now);
            }
            if closing {
                // The page wants no more, and the closing can wait for it.
                drop(to_tell.take());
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
            going_since = Some(now);
            if pings {
                wire.queue(&ping_frame());
            }
        }

        if given.is_empty() {
            match changes.recv_timeout(LOOK_INTERVAL) {
                Ok(change) => {
                    given.push_back(change);
                    // Changes that belong together, such as a setting and the revision that counts
                    // it, are taken together, so that they go in one message.
                    let take = &mut || given.extend(changes.try_iter());
                    link.seams.uis.between_changes(take);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => thread::sleep(LOOK_INTERVAL),
            }
        }
        if shack_ended {
            given.extend(changes.try_iter());
        }
        while let Some(change) = given.pop_front() {
            if !feed.passes_over(&change) {
                Shown::of(&change).for_each(|shown| feed.change(shown));
            }
            // A socket that takes its output gets each detailed row: what follows waits until these
            // have gone. At the shack's end none holds up that it closes.
            if !slow && !shack_ended && feed.detail_rows_full() {
                break;
            }
        }
        if shack_ended && !feed.owes_closing() {
            to_tell = None;
        }
    }
}

fn take_text(text: &str, feed: &mut PageFeed, uis: &dyn UisSeam) {
    match ClientMessage::read(text) {
        Err(refusal) => feed.reply(refusal),
        Ok(ClientMessage { id, request }) => match request {
            ClientRequest::Spectrum(station, _) if !uis.has_station(station) => {
                feed.reply(ServerMessage::Refusal {
                    id: Some(id),
                    code: NOT_FOUND,
                    message: message(NOT_FOUND),
                });
            }
            ClientRequest::Spectrum(station, spectrum) => feed.subscribe(id, station, spectrum),
            ClientRequest::Settings(section) => feed.open_tab(id, section),
        },
    }
}
