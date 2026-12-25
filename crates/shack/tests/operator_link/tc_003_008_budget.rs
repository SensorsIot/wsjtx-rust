//! TC-003-008: two BrowserPages on one thin link, measured by the link byte log against
//! ThinLinkBudget ('CL-003-10').
//!
//! The shack's side is driven on the test's clock: every step of the clock is a step of the band,
//! and takes at least as much real time. The thin link itself takes real time, as a link does.
//! Each page answers pings by itself, as the BrowserPage's browser does.

use std::thread;
use std::time::Duration;

use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_shack::thin_link_budget::{
    BITS_PER_SECOND, IDLE_BYTES_PER_SECOND, MEASUREMENT_SECONDS, ROUND_TRIP_MS, STATUS_SHOWN_MS,
    THIN_BYTES_PER_SECOND,
};
use wsjt_rust_shack::OperatorLink;
use wsjt_rust_ui::{StationValue, TransmitCondition};

use crate::common::json::Json;
use crate::common::link::{spectrum, TestLink};
use crate::common::uis::{ranked_list, ranked_message, thin_row};
use crate::common::web::{self, Arrived, Socket};
use crate::common::T0;

/// One step of the band, in ms of the clock.
const STEP_MS: i64 = 250;

/// Two BrowserPages over one thin link, their openings over.
fn two_pages(link: &TestLink) -> [Socket; 2] {
    let delay = Duration::from_millis(ROUND_TRIP_MS as u64 / 2);
    let thin = web::thin_link(&link.address(), BITS_PER_SECOND, delay);
    [0, 1].map(|_| {
        let socket = Socket::open(&thin, &link.opening()).expect("the socket opens");
        while *socket.message().at(&["type"]) != Json::text("values.whole") {}
        socket
    })
}

/// Lets the link's threads see a step of the clock, and lets the step take its real time: the thin
/// link carries its bitsPerSecond in real time, so a clock faster than that would narrow the link
/// and hold back the pages' pongs beyond silentMs.
fn step(link: &TestLink) {
    link.clock.step(STEP_MS);
    let real = STEP_MS.max(OperatorLink::RUN_INTERVAL_MS as i64);
    thread::sleep(Duration::from_millis(real as u64));
}

/// Both pages are still open, and all that goes out to them at the time on the clock has: the
/// bytes counted then are those of two pages, whole.
#[track_caller]
fn all_carried(pages: &[Socket; 2]) {
    for page in pages {
        page.messages_settled();
    }
}

/// The bytes of the link byte log of messages that went out after `from`, to `to`.
fn bytes_between(link: &TestLink, from: i64, to: i64) -> usize {
    let lines = link.traffic.0.lock().expect("the lines");
    let within = lines.iter().filter(|l| l.at.0 > from && l.at.0 <= to);
    within.map(|l| l.bytes).sum()
}

/// A busy band at one station: a period of 40 decoded stations every 15 s, a row of the thin
/// waterfall each step, one QSO whose values change each period, the time of the period going on.
fn busy_band(link: &TestLink, until: i64) {
    let mut sent = 0;
    while link.clock.now() < until {
        let now = link.clock.now();
        let period = (now - T0) / 15_000;
        if (now - T0) % 15_000 == 0 {
            let start = T0 + period * 15_000;
            let messages = (0..40)
                .map(|n| ranked_message(n, &format!("CQ K{n}ABC FN42"), start))
                .collect();
            link.uis
                .item(A, ranked_list(start, 40 * period as u32, messages));
            link.uis.value(
                A,
                StationValue::MessageToSend(Some(format!("K1ABC W9XYZ R-{:02}", period % 30))),
            );
            link.uis.value(A, StationValue::OnAir(period % 2 == 0));
            link.uis
                .value(A, StationValue::TransmitCondition(TransmitCondition::On));
        }
        link.uis.item(A, thin_row(sent));
        link.uis.item(B, thin_row(sent));
        sent += 512;
        step(link);
    }
}

/// Both pages at thin on a busy band: at most thinBytesPerSecond over measurementSeconds.
// Proves: TC-003-008-P
// Factor: load=thinBusyBand
#[test]
fn two_pages_at_thin_on_a_busy_band_stay_within_thin_bytes_per_second() {
    let link = TestLink::start();
    let pages = two_pages(&link);
    for page in &pages {
        for station in ["A", "B"] {
            page.send(&spectrum("thin", 1, station));
        }
    }
    // A period of warming up, then the measurement.
    busy_band(&link, T0 + 15_000);
    let from = link.clock.now();
    let until = from + MEASUREMENT_SECONDS * 1000;
    busy_band(&link, until);
    all_carried(&pages);
    let bytes = bytes_between(&link, from, until);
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
    let link = TestLink::start();
    let pages = two_pages(&link);
    let from = link.clock.now();
    let until = from + MEASUREMENT_SECONDS * 1000;
    let mut first_sample = 0;
    while link.clock.now() < until {
        // Receive goes on, but no page asks for rows.
        link.uis.item(A, thin_row(first_sample));
        first_sample += 512;
        step(&link);
    }
    all_carried(&pages);
    let bytes = bytes_between(&link, from, until);
    let budget = IDLE_BYTES_PER_SECOND as usize * MEASUREMENT_SECONDS as usize;
    assert!(
        bytes <= budget,
        "{bytes} bytes over {MEASUREMENT_SECONDS} s"
    );
}

/// On the thin link under the busy band, a value changed is shown within statusShownMs: the time on
/// the clock until the link has sent it to both pages, and the time the thin link takes for all it
/// was given from the change on. Both are counted, not measured, so that the pace of the PC is no
/// part of them.
// Proves: TC-003-008-P
// Factor: valueChanged=true
#[test]
fn a_value_changed_is_shown_within_status_shown_ms() {
    /// How far the clock goes on between two looks.
    const LOOK_MS: i64 = 50;
    let link = TestLink::start();
    let pages = two_pages(&link);
    for page in &pages {
        page.send(&spectrum("thin", 1, "A"));
    }
    busy_band(&link, T0 + 15_000);
    for page in &pages {
        page.messages_settled();
    }
    let from = link.clock.now();
    let sent_before = link.traffic.0.lock().expect("the lines").len();
    link.uis.value(A, StationValue::AutoOn(true));
    let is_it = |arrived: &Arrived| matches!(arrived, Arrived::Text(t) if t.contains("auto_on"));
    let mut waiting: Vec<&Socket> = pages.iter().collect();
    loop {
        waiting.retain(|page| !page.arrived_settled().iter().any(is_it));
        if waiting.is_empty() {
            break;
        }
        let waited = link.clock.now() - from;
        assert!(waited <= STATUS_SHOWN_MS, "not sent after {waited} ms");
        link.clock.step(LOOK_MS);
    }
    let waited = link.clock.now() - from;
    let lines = link.traffic.0.lock().expect("the lines");
    let bytes: usize = lines[sent_before..].iter().map(|line| line.bytes).sum();
    assert!(bytes > 0, "the link byte log has the value");
    let carried = bytes as i64 * 8 * 1000 / BITS_PER_SECOND + ROUND_TRIP_MS / 2;
    assert!(
        waited + carried <= STATUS_SHOWN_MS,
        "sent after {waited} ms, and {bytes} bytes carried in {carried} ms"
    );
}
