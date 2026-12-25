//! TC-003-008: two BrowserPages on one thin link, measured by the link byte log against
//! ThinLinkBudget ('CL-003-10').
//!
//! The band, the shack's side and the thin link all go by the test's clock, and it goes on only once
//! each of them has done all that is due: how busy the PC is changes no measure. Each page answers
//! pings by itself, as the BrowserPage's browser does.

use std::collections::HashSet;
use std::thread::{self, ThreadId};
use std::time::Duration;

use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_shack::thin_link_budget::{
    BITS_PER_SECOND, IDLE_BYTES_PER_SECOND, MEASUREMENT_SECONDS, ROUND_TRIP_MS, STATUS_SHOWN_MS,
    THIN_BYTES_PER_SECOND,
};
use wsjt_rust_ui::{StationValue, TransmitCondition};

use crate::common::json::Json;
use crate::common::link::{spectrum, TestLink};
use crate::common::uis::{ranked_list, ranked_message, thin_row};
use crate::common::web::{Arrived, Socket, ThinLink};
use crate::common::{wait_until, HANGS, T0};

/// One step of the band, in ms of the clock.
const STEP_MS: i64 = 250;

/// One step of the clock while a value is on its way to the pages: how exactly that is measured.
const FINE_STEP_MS: i64 = 25;

/// A shack with two BrowserPages over one thin link.
struct ThinPages {
    link: TestLink,
    thin: ThinLink,
    pages: Vec<Socket>,
    /// The threads that read the clock before the first page.
    others: HashSet<ThreadId>,
}

impl ThinPages {
    /// Both pages, their openings over.
    #[track_caller]
    fn open() -> Self {
        let link = TestLink::start();
        let mut opened = ThinPages {
            thin: ThinLink::new(&link.address(), BITS_PER_SECOND, ROUND_TRIP_MS / 2),
            pages: Vec::new(),
            others: link.clock.readers(),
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
        self.settle();
        if self.thin.carries() > 0 {
            self.link.clock.step(STEP_MS);
        } else {
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// Returns once all that is due at the time on the clock is done: a whole round of the link,
    /// the pages and the shack's sockets brings nothing more.
    #[track_caller]
    fn settle(&mut self) {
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
            assert!(
                !self.thin.shack_ended_one(),
                "the socket stays open: the shack ended it by {} ms",
                now - T0
            );
            if !did && self.messages() == messages {
                return;
            }
        }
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
        let threads = &clock.readers() - &self.others;
        let looks_now = || -> Vec<u64> { threads.iter().map(|t| clock.reads_now(*t)).collect() };
        let (mut from, mut messages) = (looks_now(), self.messages());
        let mut did = false;
        // Behind a full link the end of a socket is not seen: it is known by the looks that stop.
        let looks_on = "the socket stays open: the next look of each of the shack's sockets";
        wait_until(looks_on, || {
            let (looks, sent) = (looks_now(), self.messages());
            if sent != messages {
                (from, messages) = (looks.clone(), sent);
            }
            did = self.thin.run(now);
            // The thread of a socket that has ended looks no more.
            did || self.thin.shack_ended_one()
                || looks.iter().zip(&from).all(|(l, f)| *l >= f + LOOKS)
        });
        did
    }

    /// The clock goes on by a step once all that is due before it is done.
    #[track_caller]
    fn step(&mut self, ms: i64) {
        self.settle();
        self.link.clock.step(ms);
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
        self.settle();
        while self.thin.carries() > 0 {
            let took = Duration::from_millis((self.link.clock.now() - from) as u64);
            assert!(took < HANGS, "the link never comes to rest");
            self.step(STEP_MS);
            self.settle();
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

    /// A busy band at one station, for whole periods: a period of 40 decoded stations every 15 s, a
    /// row of the thin waterfall each step, one QSO whose values change each period.
    #[track_caller]
    fn busy_band(&mut self, seconds: i64) {
        let begins = self.link.clock.now();
        let mut sent = 0;
        while self.link.clock.now() < begins + seconds * 1000 {
            let now = self.link.clock.now();
            let uis = &self.link.uis;
            if (now - begins) % 15_000 == 0 {
                let period = (now - T0) / 15_000;
                let start = T0 + period * 15_000;
                let messages = (0..40)
                    .map(|n| ranked_message(n, &format!("CQ K{n}ABC FN42"), start))
                    .collect();
                uis.item(A, ranked_list(start, 40 * period as u32, messages));
                let message = format!("K1ABC W9XYZ R-{:02}", period % 30);
                uis.value(A, StationValue::MessageToSend(Some(message)));
                uis.value(A, StationValue::OnAir(period % 2 == 0));
                uis.value(A, StationValue::TransmitCondition(TransmitCondition::On));
            }
            uis.item(A, thin_row(sent));
            uis.item(B, thin_row(sent));
            sent += 512;
            self.step(STEP_MS);
        }
    }
}

/// Both pages at thin on a busy band: at most thinBytesPerSecond over measurementSeconds.
// Proves: TC-003-008-P
// Factor: load=thinBusyBand
#[test]
fn two_pages_at_thin_on_a_busy_band_stay_within_thin_bytes_per_second() {
    let mut shown = ThinPages::open();
    for page in &shown.pages {
        for station in ["A", "B"] {
            page.send(&spectrum("thin", 1, station));
        }
    }
    // A period of warming up, then the measurement.
    shown.busy_band(15);
    let from = shown.link.clock.now();
    shown.busy_band(MEASUREMENT_SECONDS);
    let until = shown.link.clock.now();
    shown.all_carried();
    let bytes = shown.bytes_between(from, until);
    let budget = THIN_BYTES_PER_SECOND as usize * MEASUREMENT_SECONDS as usize;
    assert!(
        bytes <= budget,
        "{bytes} bytes over {MEASUREMENT_SECONDS} s"
    );
    assert!(bytes > 0, "the band was carried");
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
        shown.step(STEP_MS);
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
    for page in &shown.pages {
        page.send(&spectrum("thin", 1, "A"));
    }
    shown.busy_band(15);
    shown.all_carried();
    let from = shown.link.clock.now();
    shown.link.uis.value(A, StationValue::AutoOn(true));
    let mut waiting = vec![0, 1];
    loop {
        shown.settle();
        waiting.retain(|page| !shown.texts(*page).iter().any(|t| t.contains("auto_on")));
        let took = shown.link.clock.now() - from;
        assert!(took <= STATUS_SHOWN_MS, "{took} ms, pages {waiting:?}");
        if waiting.is_empty() {
            return;
        }
        shown.link.clock.step(FINE_STEP_MS);
    }
}
