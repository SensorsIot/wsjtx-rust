//! TC-021-007: the BrowserPage loses its socket, shows what it has as stale with linkLost alone,
//! opens a new socket by itself and shows only the new one's; after a new start of the program it
//! equals a freshly loaded page ('CL-003-04').
//!
//! The value that changes while the socket is lost is the transmitter's meters, which the
//! ShackUI's bar always shows.

use std::time::{Duration, Instant};

use wsjt_rust_settings::Json;
use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_shack::socket_protocol::{HEARTBEAT_MS, SILENT_MS, TICK_THIN_MS};
use wsjt_rust_ui::StationValue;

use crate::common::{wait_until, HANGS};
use crate::{
    attached, listen, meters, open_page, shows, swr_text, wait, LinkedPage, CHANGED_SWR, FIRST_SWR,
    SHACK_TIME_SHOWN,
};

const STALE: &str = "document.querySelectorAll('[data-ui][data-stale]').length";
const UIS: &str = "document.querySelectorAll('[data-ui]').length";

/// Lost: every UI it shows is stale, every list of problems shows linkLost alone, the values stay.
fn assert_lost(page: &mut LinkedPage) {
    page.wait(
        "every UI stale",
        &format!("{STALE} > 0 && {STALE} === {UIS}"),
    );
    let entries = page.entries();
    assert!(!entries.is_empty());
    assert!(entries.split(',').all(|e| e == "link_lost"), "{entries}");
    assert_eq!(
        page.eval(&shows("meters", &swr_text(FIRST_SWR))),
        Json::Bool(true)
    );
}

/// Back: no stale mark, no linkLost, and the new socket's meters.
fn assert_back(page: &mut LinkedPage, swr_times_ten: i64) {
    page.wait("the new values", &shows("meters", &swr_text(swr_times_ten)));
    page.wait("no stale mark", &format!("{STALE} === 0"));
    assert!(!page.entries().contains("link_lost"));
}

// Proves: TC-021-007-P
// Factor: back=firstAttempt
#[test]
fn a_lost_socket_is_stale_with_link_lost_and_the_new_one_shows_its_own() {
    let mut page = LinkedPage::open();
    page.link
        .uis
        .value(B, StationValue::Band(Some("40m".into())));
    page.wait(
        "station B",
        "document.querySelector('[data-ui=\"station\"][data-station=\"B\"]') !== null",
    );
    page.relay.refuse_next(usize::MAX);
    page.relay.cut_all();
    assert_lost(&mut page);
    // While it is lost the shack goes on: a value changes and B is gone.
    page.link.uis.shack_value(meters(CHANGED_SWR));
    page.link.uis.shack_value(attached(&["A"]));
    page.link.uis.remove_station(B);
    let openings = page.relay.socket_openings();
    page.relay.refuse_next(0);
    assert_back(&mut page, CHANGED_SWR);
    page.wait(
        "B is none of the shack's",
        "document.querySelector('[data-ui=\"station\"][data-station=\"B\"]') === null",
    );
    assert!(page.relay.socket_openings() > openings);
    let asked = page.relay.subprotocols();
    assert!(asked.len() > openings, "{asked:?}");
    assert!(asked.iter().all(|s| s == "wsjt-rust.v1"), "{asked:?}");
}

/// The network goes silent and closes nothing, while the shack goes on sending: the page finds the
/// loss by itself, and comes back by itself once bytes pass again.
// Proves: TC-021-007-P
// Factor: loss=silent
#[test]
fn a_socket_gone_silent_is_lost_and_the_page_comes_back_once_bytes_pass() {
    let mut page = LinkedPage::open();
    page.mark();
    let openings = page.relay.socket_openings();
    page.relay.hold();
    page.link.uis.shack_value(meters(CHANGED_SWR));
    page.silence_passes();
    assert_lost(&mut page);
    page.relay.release();
    assert_back(&mut page, CHANGED_SWR);
    assert!(page.relay.socket_openings() > openings, "a new socket");
    assert!(page.marked(), "no reload");
}

/// The attempt after the loss is taken and brings nothing: the page gives it up and begins another
/// while the first is still held, so not because of anything it learned of the first.
// Proves: TC-021-007-P
// Factor: loss=silentAtOpening
#[test]
fn an_attempt_that_brings_no_station_status_is_given_up_for_another() {
    let mut page = LinkedPage::open();
    page.stop_clock();
    page.mark();
    let openings = page.relay.socket_openings();
    page.relay.hold();
    page.relay.cut_all();
    assert_lost(&mut page);
    page.link.uis.shack_value(meters(CHANGED_SWR));
    let relay = page.relay.clone();
    wait_until("the attempt that is held", || {
        relay.socket_openings() == openings + 1
    });
    page.silence_passes();
    wait_until("the attempt after it", || {
        relay.socket_openings() == openings + 2
    });
    assert_lost(&mut page);
    page.relay.release();
    assert_back(&mut page, CHANGED_SWR);
    assert_eq!(
        page.relay.socket_openings(),
        openings + 2,
        "back by the attempt after the one given up"
    );
    assert!(page.marked(), "no reload");
}

/// Nothing changes in the shack for longer than silentMs: what it sends by itself has the page begin
/// its wait anew in each heartbeatMs, which keeps the socket. Then the socket is lost and comes back
/// as in the base run.
// Proves: TC-021-007-P
// Factor: quietShack=true
#[test]
fn a_quiet_shack_loses_no_socket() {
    let mut page = LinkedPage::open();
    let openings = page.relay.socket_openings();
    page.stop_clock();
    let from = page.clock.now();
    while page.clock.now() - from < SILENT_MS + HEARTBEAT_MS {
        let begun = page.silences_begun().text();
        page.clock.step(HEARTBEAT_MS);
        let again = format!("wsjtRustTestSilence.begun() > {begun}");
        page.wait("a message in each heartbeatMs", &again);
        assert_eq!(page.eval(STALE), Json::Number("0".into()), "never stale");
    }
    assert_eq!(page.relay.socket_openings(), openings, "the same socket");
    page.relay.refuse_next(usize::MAX);
    page.relay.cut_all();
    assert_lost(&mut page);
    page.link.uis.shack_value(meters(CHANGED_SWR));
    page.relay.refuse_next(0);
    assert_back(&mut page, CHANGED_SWR);
}

/// One attempt at a time, as long as it is open: back after three refused.
// Proves: TC-021-007-P
// Factor: back=afterThree
#[test]
fn the_page_tries_again_until_a_socket_opens() {
    let mut page = LinkedPage::open();
    page.stop_clock();
    let before = page.relay.socket_openings();
    page.relay.refuse_next(3);
    page.relay.cut_all();
    assert_lost(&mut page);
    page.link.uis.shack_value(meters(CHANGED_SWR));
    assert_back(&mut page, CHANGED_SWR);
    // The three refused never reached the link; the fourth did, and only one socket is open.
    assert_eq!(page.relay.socket_openings(), before + 1);
}

/// After a new start of the program the page equals a freshly loaded one, without a reload.
// Proves: TC-021-007-P
// Factor: newStart=true
#[test]
fn after_a_new_start_the_page_equals_a_freshly_loaded_one() {
    let mut page = LinkedPage::open();
    page.link
        .uis
        .value(A, StationValue::Band(Some("20m".into())));
    page.mark();
    page.relay.refuse_next(usize::MAX);
    page.relay.cut_all();
    let mut old = std::mem::replace(
        &mut page.link,
        listen(&page.folder, &page.origin, &page.clock),
    );
    old.end();
    page.relay.retarget(&page.link.address());
    // The new start knows other values and nothing of A's band.
    page.link.uis.shack_value(meters(CHANGED_SWR));
    page.relay.refuse_next(0);
    assert_back(&mut page, CHANGED_SWR);
    assert!(page.marked(), "no reload");
    let mut fresh = open_page(&format!("{}/", page.origin));
    wait(&mut fresh, "the fresh page", SHACK_TIME_SHOWN);
    wait(
        &mut fresh,
        "the fresh page's meters",
        &shows("meters", &swr_text(CHANGED_SWR)),
    );
    // Both at one shack time: the clock stands, and each has the station.tick of its last step.
    page.stop_clock();
    page.clock.step(TICK_THIN_MS);
    let time = shows("current_time_ms", &time_text(page.clock.now()));
    page.wait("the last shack time", &time);
    wait(&mut fresh, "the fresh page's last shack time", &time);
    let all = "document.body.innerText + '|' + [...document.querySelectorAll('[data-value]')]\
         .map(e => e.dataset.value + '=' + e.textContent).join('|')";
    assert_eq!(page.eval(all), fresh.eval(all));
}

/// The time of day in UTC as the bar shows it, in whole seconds.
fn time_text(time_of_day_ms: i64) -> String {
    let seconds = time_of_day_ms / 1000 % 86_400;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours:02}:{minutes:02}:{:02}", seconds % 60)
}

/// The stations of the `spectrum.` requests among these messages, each once, as JSON texts.
fn asked(sent: &[String]) -> Vec<String> {
    let mut stations: Vec<String> = sent
        .iter()
        .filter(|m| m.contains("\"spectrum."))
        .map(|m| {
            let mut json = crate::common::json::Json::read(m);
            json.at(&["station"]).write()
        })
        .collect();
    stations.sort();
    stations.dedup();
    stations
}

/// The stations whose StationUI the page shows, a hidden tab's not among them, as JSON texts.
fn shown_stations(page: &mut LinkedPage) -> Vec<String> {
    let script = "[...document.querySelectorAll('[data-ui=\"station\"]')]\
         .filter(e => !e.closest('[hidden]')).map(e => JSON.stringify(e.dataset.station)).join(',')";
    match page.eval(script) {
        Json::String(text) if text.is_empty() => Vec::new(),
        Json::String(text) => text.split(',').map(Into::into).collect(),
        other => panic!("{other:?}"),
    }
}

/// The messages the page has sent from the one numbered `from` on, once they hold a `spectrum.`
/// request for each of these stations. The relay notes a message in a thread of its own, so the
/// page can show a station before its request is noted. An Edge that has ended or does not answer
/// fails the wait as the helper.
#[track_caller]
fn sent_once_asked(
    page: &mut LinkedPage,
    socket: &str,
    from: usize,
    stations: &[String],
) -> Vec<String> {
    let start = Instant::now();
    loop {
        let sent = page.relay.sent().split_off(from);
        let noted = asked(&sent);
        if stations.iter().all(|s| noted.contains(s)) {
            return sent;
        }
        // The relay does not tell that Edge is gone; a script without an answer does.
        page.eval("true");
        assert!(
            start.elapsed() < HANGS,
            "no spectrum request for each station of {stations:?} at {socket} within {HANGS:?}; \
             the page sent there: {sent:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// At each new socket the page asks again the detail of each StationUI it shows.
// Proves: TC-021-007-P
// Factor: detailAsked=true
#[test]
fn the_detail_of_each_station_is_asked_again_on_the_new_socket() {
    let mut page = LinkedPage::open();
    page.wait(
        "station A",
        "document.querySelector('[data-ui=\"station\"][data-station=\"A\"]') !== null",
    );
    let shown = shown_stations(&mut page);
    let sent = sent_once_asked(&mut page, "the first socket", 0, &shown);
    let first = asked(&sent);
    assert!(!first.is_empty(), "the first socket asks a detail");
    let before = sent.len();
    page.relay.cut_all();
    page.link.uis.shack_value(meters(CHANGED_SWR));
    page.wait("the new values", &shows("meters", &swr_text(CHANGED_SWR)));
    page.wait("no stale mark", &format!("{STALE} === 0"));
    let again = asked(&sent_once_asked(
        &mut page,
        "the new socket",
        before,
        &first,
    ));
    assert_eq!(again, first, "each station shown asked again");
}
