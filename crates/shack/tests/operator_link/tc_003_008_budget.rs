//! TC-003-008: two BrowserPages on one thin link, measured by the link byte log against
//! ThinLinkBudget ('CL-003-10').
//!
//! The band, the shack's side and the thin link all go by the test's clock, and it goes on only once
//! each of them has done all that is due: how busy the PC is changes no measure. Each page answers
//! pings by itself, as the BrowserPage's browser does.
//!
//! Bytes alone do not show that the link keeps up with a busy band: a slow link lowers them, as at
//! thin only the latest row waits, and the send buffers hide the rest. So the run thinBusyBand also
//! judges when what a period gives has arrived, and the same load is refused on half the width.

use std::collections::HashSet;
use std::thread::{self, ThreadId};
use std::time::Duration;

use wsjt_rust_receive::operating_mode_figures::FT8_PERIOD_MS;
use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_shack::thin_link_budget::{
    BITS_PER_SECOND, IDLE_BYTES_PER_SECOND, MEASUREMENT_SECONDS, ROUND_TRIP_MS, STATUS_SHOWN_MS,
    THIN_BYTES_PER_SECOND,
};
use wsjt_rust_ui::{StationItem, StationValue, TransmitCondition};

use crate::common::json::Json;
use crate::common::link::{spectrum, TestLink};
use crate::common::uis::{ranked_list, ranked_message, thin_row};
use crate::common::web::{Arrived, Socket, ThinLink};
use crate::common::{wait_until, HANGS, T0};

/// One step of the band, in ms of the clock.
const STEP_MS: i64 = 250;

/// One step of the clock while a value is on its way to the pages: how exactly that is measured.
const FINE_STEP_MS: i64 = 25;

/// The stations decoded in each period of a busy band: inside the budget at the link's width, and
/// too many for half of it.
const BUSY_STATIONS: u32 = 40;

/// Why the link does not keep up.
#[derive(Debug, PartialEq, Eq)]
enum NotKeptUp {
    /// The shack ended the socket of a page, by this time after T0.
    SocketEnded { by_ms: i64 },
    /// The page did not have all that the period gave before the next one began.
    Late { page: usize, period_ms: i64 },
}

/// What a page has of a period: when its RankedList and its message to send arrived whole, in ms
/// after the period began.
#[derive(Clone, Copy, Default)]
struct Arrivals {
    ranked_list: Option<i64>,
    message_to_send: Option<i64>,
}

/// A shack with two BrowserPages over one thin link.
struct ThinPages {
    link: TestLink,
    thin: ThinLink,
    pages: Vec<Socket>,
    /// The threads that read the clock before the first page.
    others: HashSet<ThreadId>,
    /// The first sample of the next row of the thin waterfall.
    next_row: u64,
}

impl ThinPages {
    /// Both pages on a link of the budget's width, their openings over.
    #[track_caller]
    fn open() -> Self {
        Self::open_at(BITS_PER_SECOND)
    }

    /// The same on a link of this width.
    #[track_caller]
    fn open_at(bits_per_second: i64) -> Self {
        let link = TestLink::start();
        let mut opened = ThinPages {
            thin: ThinLink::new(&link.address(), bits_per_second, ROUND_TRIP_MS / 2),
            pages: Vec::new(),
            others: link.clock.readers(),
            next_row: 0,
            link,
        };
        for page in 0..2 {
            let (address, opening) = (opened.thin.address(), opened.link.opening());
            let socket = Socket::open_while(&address, &opening, || opened.go_on());
            opened.pages.push(socket);
            let whole = Json::text("values.whole");
            while !opened.texts(page).iter().any(|text| {
                let mut message = Json::read(text);
                *message.at(&["type"]) == whole
            }) {
                opened.go_on();
            }
        }
        opened
    }

    /// Goes on while something is still to come: by the clock where the link carries something,
    /// else a thread has yet to give it.
    #[track_caller]
    fn go_on(&mut self) {
        self.settle().expect("the socket stays open");
        if self.thin.carries() > 0 {
            self.link.clock.step(STEP_MS);
        } else {
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// Returns once all that is due at the time on the clock is done: a whole round of the link,
    /// the pages and the shack's sockets brings nothing more. It fails where the shack has ended a
    /// socket.
    #[track_caller]
    fn settle(&mut self) -> Result<(), NotKeptUp> {
        let now = self.link.clock.now();
        loop {
            let messages = self.messages();
            let mut did = self.thin.run(now);
            for (at, page) in self.pages.iter().enumerate() {
                wait_until("the page works off what it is given", || {
                    page.worked_off() == self.thin.given_to_page(at)
                });
            }
            did |= self.wait_looked(now);
            if self.shack_ended_one() {
                return Err(NotKeptUp::SocketEnded { by_ms: now - T0 });
            }
            if !did && self.messages() == messages {
                return Ok(());
            }
        }
    }

    /// The threads of the shack's sockets.
    fn socket_threads(&self) -> HashSet<ThreadId> {
        &self.link.clock.readers() - &self.others
    }

    /// Whether the shack has ended a socket. Behind a full link its end is not seen on the link: it
    /// is known by its thread, which has ended.
    fn shack_ended_one(&self) -> bool {
        let clock = &self.link.clock;
        let ended = |thread: &ThreadId| clock.reader_has_ended(*thread);
        self.thin.shack_ended_one() || self.socket_threads().iter().any(ended)
    }

    /// Waits until the thread of each of the shack's sockets has seen what is there now and sends
    /// nothing more for it, or the link has had more to do, which is the answer.
    ///
    /// Each turn of a socket takes what has come, looks at the clock for a pong among it and before
    /// each message, and once more to find none; then it takes the changes. So a look for a pong,
    /// one before the changes and one for them pass at most without a message, and a message is
    /// logged before the next look.
    #[track_caller]
    fn wait_looked(&mut self, now: i64) -> bool {
        const LOOKS: u64 = 4;
        let clock = self.link.clock.clone();
        let threads = self.socket_threads();
        let looks_now = || -> Vec<u64> { threads.iter().map(|t| clock.reads_now(*t)).collect() };
        let (mut from, mut messages) = (looks_now(), self.messages());
        let mut did = false;
        wait_until("the next look of each of the shack's sockets", || {
            let (looks, sent) = (looks_now(), self.messages());
            if sent != messages {
                (from, messages) = (looks.clone(), sent);
            }
            did = self.thin.run(now);
            // The thread of a socket that has ended looks no more.
            did || self.shack_ended_one() || looks.iter().zip(&from).all(|(l, f)| *l >= f + LOOKS)
        });
        did
    }

    /// The clock goes on by a step once all that is due before it is done.
    #[track_caller]
    fn step(&mut self, ms: i64) -> Result<(), NotKeptUp> {
        self.settle()?;
        self.link.clock.step(ms);
        Ok(())
    }

    /// The text messages that have arrived at the page; its socket is still open.
    #[track_caller]
    fn texts(&self, page: usize) -> Vec<String> {
        let mut texts = Vec::new();
        for arrived in self.pages[page].arrived() {
            match arrived {
                Arrived::Text(text) => texts.push(text),
                Arrived::Ping => {}
                other => panic!("the socket stays open: {other:?}"),
            }
        }
        texts
    }

    /// Goes on until the link carries nothing more; both pages are still open.
    #[track_caller]
    fn all_carried(&mut self) {
        let from = self.link.clock.now();
        self.settle().expect("the socket stays open");
        while self.thin.carries() > 0 {
            let took = Duration::from_millis((self.link.clock.now() - from) as u64);
            assert!(took < HANGS, "the link never comes to rest");
            self.step(STEP_MS).expect("the socket stays open");
            self.settle().expect("the socket stays open");
        }
        for page in 0..self.pages.len() {
            self.texts(page);
        }
    }

    /// How many messages went out, by the link byte log.
    fn messages(&self) -> usize {
        self.link.traffic.0.lock().expect("the lines").len()
    }

    /// The bytes of the link byte log of messages that went out from `from` on, before `to`.
    fn bytes_between(&self, from: i64, to: i64) -> usize {
        let lines = self.link.traffic.0.lock().expect("the lines");
        let within = lines.iter().filter(|l| l.at.0 >= from && l.at.0 < to);
        within.map(|l| l.bytes).sum()
    }

    /// Both pages ask the thin waterfall of these stations.
    #[track_caller]
    fn at_thin(&self, stations: &[&str]) {
        for page in &self.pages {
            for station in stations {
                page.send(&spectrum("thin", 1, station));
            }
        }
    }

    /// A period of a busy band at one station: the RankedMessage of each of this many decoded
    /// stations by itself and after them its RankedList, as ranking gives them, the changed values
    /// of one QSO as it begins, and a row of the thin waterfall each step. What each page had of
    /// it, to a step of the clock, before the next one began.
    #[track_caller]
    fn busy_period(&mut self, stations: u32) -> Result<Vec<Arrivals>, NotKeptUp> {
        let begins = self.link.clock.now();
        let period = (begins - T0) / FT8_PERIOD_MS;
        let start = T0 + period * FT8_PERIOD_MS;
        let first_number = stations * period as u32;
        let messages: Vec<_> = (0..stations)
            .map(|n| ranked_message(first_number + n, &format!("CQ K{n}ABC FN42"), start))
            .collect();
        let message = format!("K1ABC W9XYZ R-{:02}", period % 30);
        let uis = &self.link.uis;
        for ranked in &messages {
            uis.item(A, StationItem::RankedMessage(Box::new(ranked.clone())));
        }
        uis.item(A, ranked_list(start, first_number, messages));
        uis.value(A, StationValue::MessageToSend(Some(message.clone())));
        uis.value(A, StationValue::OnAir(period % 2 == 0));
        uis.value(A, StationValue::TransmitCondition(TransmitCondition::On));
        let mut arrivals = vec![Arrivals::default(); self.pages.len()];
        while self.link.clock.now() < begins + FT8_PERIOD_MS {
            self.link.uis.item(A, thin_row(self.next_row));
            self.link.uis.item(B, thin_row(self.next_row));
            self.next_row += 512;
            self.step(STEP_MS)?;
            self.settle()?;
            let took = self.link.clock.now() - begins;
            for (page, arrivals) in arrivals.iter_mut().enumerate() {
                for text in self.texts(page) {
                    let mut text = Json::read(&text);
                    if is_ranked_list_of(&mut text, start) {
                        arrivals.ranked_list = Some(took);
                    }
                    if gives_message_to_send(&mut text, &message) {
                        arrivals.message_to_send = Some(took);
                    }
                }
            }
        }
        Ok(arrivals)
    }

    /// The judgement of the run thinBusyBand, after a period of warming up: the link keeps up when
    /// each page has the RankedList and the message to send of each period of the measurement whole
    /// before the next period begins. What is measured, or why it does not keep up.
    #[track_caller]
    fn keeps_up(&mut self, stations: u32) -> Result<Measured, NotKeptUp> {
        self.at_thin(&["A", "B"]);
        self.busy_period(stations)?;
        let from = self.link.clock.now();
        let mut latest_ms = 0;
        for _ in 0..MEASUREMENT_SECONDS * 1000 / FT8_PERIOD_MS {
            let period_ms = self.link.clock.now() - T0;
            for (page, arrivals) in self.busy_period(stations)?.iter().enumerate() {
                let (Some(list), Some(message)) = (arrivals.ranked_list, arrivals.message_to_send)
                else {
                    return Err(NotKeptUp::Late { page, period_ms });
                };
                latest_ms = latest_ms.max(list).max(message);
            }
        }
        let until = self.link.clock.now();
        assert_eq!(until - from, MEASUREMENT_SECONDS * 1000, "whole periods");
        Ok(Measured {
            bytes: self.bytes_between(from, until),
            latest_ms,
        })
    }
}

/// What a link that keeps up was measured at.
#[derive(Debug, PartialEq, Eq)]
struct Measured {
    /// The bytes of the link byte log over measurementSeconds.
    bytes: usize,
    /// The latest arrival of what a period gave, after that period began.
    latest_ms: i64,
}

/// Whether the message is the RankedList of the period that starts then.
fn is_ranked_list_of(message: &mut Json, period_start_ms: i64) -> bool {
    if message.members().get("name") != Some(&Json::text("ranked_list")) {
        return false;
    }
    let start = message.at(&["item", "period_decoded", "period_start_ms"]);
    *start == Json::Number(period_start_ms.to_string())
}

/// Whether the message gives this message to send.
fn gives_message_to_send(message: &mut Json, content: &str) -> bool {
    let Some(Json::Object(values)) = message.members().get("values") else {
        return false;
    };
    values.get("message_to_send") == Some(&Json::text(content))
}

/// Both pages at thin on a busy band: at most thinBytesPerSecond over measurementSeconds, and the
/// link keeps up.
// Proves: TC-003-008-P
// Factor: load=thinBusyBand
#[test]
fn two_pages_at_thin_on_a_busy_band_stay_within_thin_bytes_per_second_and_are_kept_up_to_date() {
    let mut shown = ThinPages::open();
    let measured = shown.keeps_up(BUSY_STATIONS);
    println!("{BUSY_STATIONS} stations at {BITS_PER_SECOND} bit/s: {measured:?}");
    let measured = measured.expect("the link keeps up");
    let budget = THIN_BYTES_PER_SECOND as usize * MEASUREMENT_SECONDS as usize;
    let bytes = measured.bytes;
    assert!(
        bytes <= budget,
        "{bytes} bytes over {MEASUREMENT_SECONDS} s"
    );
    assert!(bytes > 0, "the band was carried");
    shown.all_carried();
}

/// The judgement of the run above can fail: a link of half the width does not keep up with the same
/// load.
#[test]
fn half_the_width_does_not_keep_up_with_the_busy_band() {
    let half = BITS_PER_SECOND / 2;
    let mut shown = ThinPages::open_at(half);
    let measured = shown.keeps_up(BUSY_STATIONS);
    println!("{BUSY_STATIONS} stations at {half} bit/s: {measured:?}");
    measured.expect_err("half the width is refused");
}

/// A socket the shack ends is a refusal of the judgement, not its panic: here that of a page that
/// answers no ping, after silentMs.
#[test]
fn a_socket_the_shack_ends_is_told_as_not_kept_up() {
    let mut shown = ThinPages::open();
    shown.pages[0].answer_pings(false);
    let measured = shown.keeps_up(BUSY_STATIONS);
    let ended = matches!(measured, Err(NotKeptUp::SocketEnded { .. }));
    assert!(ended, "{measured:?}");
}

/// Both pages at off with the operator idle: at most idleBytesPerSecond.
// Proves: TC-003-008-P
// Factor: load=offIdle
#[test]
fn two_idle_pages_at_off_stay_within_idle_bytes_per_second() {
    let mut shown = ThinPages::open();
    let from = shown.link.clock.now();
    let until = from + MEASUREMENT_SECONDS * 1000;
    let mut first_sample = 0;
    while shown.link.clock.now() < until {
        // Receive goes on, but no page asks for rows.
        shown.link.uis.item(A, thin_row(first_sample));
        first_sample += 512;
        shown.step(STEP_MS).expect("the socket stays open");
    }
    shown.all_carried();
    let bytes = shown.bytes_between(from, until);
    let budget = IDLE_BYTES_PER_SECOND as usize * MEASUREMENT_SECONDS as usize;
    assert!(
        bytes <= budget,
        "{bytes} bytes over {MEASUREMENT_SECONDS} s"
    );
    assert!(bytes > 0, "the pages were kept up to date");
}

/// On the thin link, once what the busy band gave is carried, a value changed is shown within
/// statusShownMs of the clock.
// Proves: TC-003-008-P
// Factor: valueChanged=true
#[test]
fn a_value_changed_is_shown_within_status_shown_ms() {
    let mut shown = ThinPages::open();
    shown.at_thin(&["A"]);
    let busy = shown.busy_period(BUSY_STATIONS);
    busy.expect("the socket stays open");
    shown.all_carried();
    let from = shown.link.clock.now();
    shown.link.uis.value(A, StationValue::AutoOn(true));
    let mut waiting = vec![0, 1];
    loop {
        shown.settle().expect("the socket stays open");
        waiting.retain(|page| !shown.texts(*page).iter().any(|t| t.contains("auto_on")));
        let took = shown.link.clock.now() - from;
        assert!(took <= STATUS_SHOWN_MS, "{took} ms, pages {waiting:?}");
        if waiting.is_empty() {
            return;
        }
        shown.link.clock.step(FINE_STEP_MS);
    }
}
