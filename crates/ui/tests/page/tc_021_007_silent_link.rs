//! TC-021-007 'A lost socket, its new socket and a new start' (CL-003-04), at the edges of
//! SocketProtocol::silentMs. The real link cannot be made to show them: its messages come at
//! moments of their own. So the socket and the clock are TestFakes; the runs over the real link
//! are in crates/shack/tests/page_link.

use crate::prelude::*;
use crate::tc_039_021_shack_settings::{setting, shack_with};
use wsjt_rust_settings::OperatingMode;

/// How many sockets the page has begun.
fn sockets(page: &mut Page) -> usize {
    number(&page.eval("__wsjtRust.records.sockets.length")) as usize
}

/// Whether the page has closed the socket of this number.
fn has_closed(page: &mut Page, n: usize) -> bool {
    number(&page.eval(&format!("__wsjtRust.records.sockets[{n}].readyState"))) >= 2.0
}

/// The entries of every list of problems.
fn entries(page: &mut Page) -> Vec<String> {
    let found = page.eval("__wsjtRust.all('[data-entry]').map(e => e.dataset.entry)");
    let Json::Array(names) = found else {
        panic!("the entries: {}", found.text());
    };
    names.iter().map(Json::text).collect()
}

/// Lost: every UI is stale and every list of problems shows linkLost alone.
#[track_caller]
fn assert_lost(page: &mut Page) {
    let uis = page.count("[data-ui]");
    assert!(uis > 0);
    assert_eq!(page.count("[data-ui][data-stale]"), uis, "every UI stale");
    let entries = entries(page);
    assert!(!entries.is_empty(), "linkLost shows");
    assert!(entries.iter().all(|e| e == "\"link_lost\""), "{entries:?}");
}

/// Not lost: the page keeps the last of `count` sockets, no UI is stale and no linkLost shows.
#[track_caller]
fn assert_kept(page: &mut Page, count: usize) {
    assert_eq!(sockets(page), count, "no other socket begun");
    assert!(!has_closed(page, count - 1), "the socket is kept");
    assert_eq!(page.count("[data-ui][data-stale]"), 0, "no UI stale");
    assert_eq!(page.count(&entry("link_lost")), 0);
}

/// Given up: the page has closed the socket of this number, its last, and is lost.
#[track_caller]
fn assert_given_up(page: &mut Page, n: usize) {
    assert!(has_closed(page, n), "the page closes the socket");
    assert_eq!(sockets(page), n + 1, "no other attempt yet");
    assert_lost(page);
}

/// The operating mode station A shows, "ft8" in the base values.
fn mode(page: &mut Page) -> Option<String> {
    control_value(page, &a(&act("set_operating_mode")))
}

fn ft4() -> StationValue {
    StationValue::OperatingMode(OperatingMode::Ft4)
}

/// A message comes on the socket of this number.
fn push_to(page: &mut Page, n: usize, message: &Json) {
    page.eval(&format!("__wsjtRust.pushTo({n}, {})", message.text()));
}

/// The values of an opening, whole, come late on the socket of this number, with FT4.
fn late_values(page: &mut Page, n: usize) {
    let shack = shack_base();
    let shack = shack.iter().map(|v| (v.name().as_str(), v.json()));
    push_to(page, n, &values_message(None, shack.collect()));
    let station = base_with(ft4());
    let station = station.iter().map(|v| (v.name().as_str(), v.json()));
    push_to(page, n, &values_message(Some(A), station.collect()));
    push_to(page, n, &bare_message("values.whole"));
    page.settle();
}

/// The page begins its next socket, which opens and brings the base values.
#[track_caller]
fn connects_again(page: &mut Page) {
    let before = sockets(page);
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.give_opening(&Opening::new(shack_base(), station_base(A)));
    assert_kept(page, before + 1);
    assert_eq!(mode(page).as_deref(), Some("ft8"));
}

/// The page as it loads: its first socket is begun and has brought nothing.
fn load() -> Page {
    Page::load(layout::min_width_px(), layout::min_height_px())
}

/// Counted from the last message, whatever came before it; a message that comes whole only after
/// that shows nothing.
// Proves: TC-021-007-E
// Factor: loss=silent
#[test]
fn a_socket_is_kept_just_before_silent_ms_and_given_up_at_it() {
    let mut page = open_base();
    page.advance(silent_ms() - 1);
    assert_kept(&mut page, 1);
    page.station(A, vec![StationValue::RxOffset(1600)]);
    page.advance(silent_ms() - 1);
    assert_kept(&mut page, 1);
    page.advance(1);
    assert_given_up(&mut page, 0);
    late_values(&mut page, 0);
    assert_lost(&mut page);
    assert_eq!(mode(&mut page).as_deref(), Some("ft8"), "the last values");
    connects_again(&mut page);
}

/// The values of the opening take longer than silentMs to come whole after station.status.
// Proves: TC-021-007-E
// Factor: loss=silent
#[test]
fn values_of_the_opening_that_take_longer_than_silent_ms_are_silence() {
    let mut page = load();
    page.eval("__wsjtRust.open()");
    page.advance(silent_ms() - 1);
    page.push(&status_message(crate::server::PAGE_BUILD));
    page.advance(silent_ms() - 1);
    assert_kept(&mut page, 1);
    page.advance(1);
    assert_given_up(&mut page, 0);
    late_values(&mut page, 0);
    assert_lost(&mut page);
    assert_eq!(
        page.count("[data-ui=\"station\"]"),
        0,
        "none of its values shows"
    );
    connects_again(&mut page);
}

// Proves: TC-021-007-P
// Factor: quietShack=true
#[test]
fn heartbeats_alone_keep_the_socket() {
    let mut page = open_base();
    page.advance_with_heartbeats(4 * silent_ms());
    assert_kept(&mut page, 1);
}

/// Each of the shack's other messages, one just before the end of each silentMs.
// Proves: TC-021-007-E
// Factor: quietShack=true
#[test]
fn a_message_of_any_type_keeps_the_socket() {
    let mut page = open_base();
    let tick = object(vec![
        ("v", Json::Number("1".into())),
        ("type", string("station.tick")),
        ("current_time_ms", Json::Number((T0 + 4_000).to_string())),
        ("period_gone_pct", object(Vec::new())),
    ]);
    let subscription = object(vec![
        ("v", Json::Number("1".into())),
        ("type", string("spectrum.subscription")),
        ("id", Json::Number("0".into())),
        ("station", string("A")),
        ("spectrum", string("off")),
    ]);
    let item = item_message(A, &period(T0, three_cqs(T0, 1))[0]);
    let values = values_message(Some(A), vec![("rx_offset", Json::Number("1600".into()))]);
    for message in [bare_message("heartbeat"), tick, subscription, item, values] {
        page.advance(silent_ms() - 1);
        assert_kept(&mut page, 1);
        page.push(&message);
    }
    page.advance(silent_ms() - 1);
    assert_kept(&mut page, 1);
    page.advance(1);
    assert_given_up(&mut page, 0);
}

/// A new socket that opens and brings messages, but no station.status: the time runs from its
/// beginning.
// Proves: TC-021-007-E
// Factor: loss=silentAtOpening
#[test]
fn other_messages_do_not_lengthen_the_time_of_an_attempt() {
    let mut page = open_base();
    page.eval("__wsjtRust.lose()");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    let third = silent_ms() / 3;
    page.advance(third);
    page.push(&bare_message("heartbeat"));
    page.advance(third);
    page.push(&values_message(
        Some(A),
        vec![("rx_offset", Json::Number("1600".into()))],
    ));
    page.advance(silent_ms() - 2 * third - 1);
    page.push(&bare_message("heartbeat"));
    assert!(!has_closed(&mut page, 1), "just before its time");
    assert_eq!(sockets(&mut page), 2, "one attempt at a time");
    page.advance(1);
    assert_given_up(&mut page, 1);
    // Its station.status comes too late.
    push_to(&mut page, 1, &status_message(crate::server::PAGE_BUILD));
    late_values(&mut page, 1);
    assert_lost(&mut page);
    connects_again(&mut page);
}

/// The first attempt of a page that has shown nothing yet, on a socket that never opens.
// Proves: TC-021-007-E
// Factor: loss=silentAtOpening
#[test]
fn the_first_attempt_at_the_load_is_given_up_at_silent_ms() {
    let mut page = load();
    page.advance(silent_ms() - 1);
    assert!(!has_closed(&mut page, 0), "just before its time");
    assert_eq!(sockets(&mut page), 1, "one attempt at a time");
    page.advance(1);
    assert_given_up(&mut page, 0);
    connects_again(&mut page);
}

/// Still lost, with the old values, while the socket of this number, its last, is kept.
#[track_caller]
fn assert_waits(page: &mut Page, n: usize) {
    assert_eq!(sockets(page), n + 1, "no other socket begun");
    assert!(!has_closed(page, n), "the socket is kept");
    assert_lost(page);
    assert_eq!(mode(page).as_deref(), Some("ft8"), "the old value");
}

/// One new socket is lost before its opening is whole. That of the next takes several times silentMs,
/// each message just within silentMs of the one before.
// Proves: TC-021-007-E
// Factor: openingSlow=true
#[test]
fn a_slow_opening_longer_than_silent_ms_keeps_the_socket_and_shows_once_whole() {
    let mut page = open_base();
    page.eval("__wsjtRust.lose()");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.push(&status_message(crate::server::PAGE_BUILD));
    page.station(A, base_with(ft4()));
    page.settle();
    assert_waits(&mut page, 1);
    page.eval("__wsjtRust.lose()");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    let messages: [fn(&mut Page); 4] = [
        |page| page.push(&status_message(crate::server::PAGE_BUILD)),
        |page| page.shack(shack_base()),
        |page| page.station(A, base_with(ft4())),
        |page| page.push(&bare_message("heartbeat")),
    ];
    for message in messages {
        page.advance(silent_ms() - 1);
        assert_waits(&mut page, 2);
        message(&mut page);
        page.settle();
        assert_waits(&mut page, 2);
    }
    page.advance(silent_ms() - 1);
    assert_waits(&mut page, 2);
    page.push(&bare_message("values.whole"));
    page.settle();
    assert_kept(&mut page, 3);
    assert_eq!(mode(&mut page).as_deref(), Some("ft4"), "the new value");
}

/// The time runs from the station.status, which comes late itself.
// Proves: TC-021-007-E
// Factor: loss=silent
#[test]
fn after_a_loss_silence_from_station_status_on_gives_the_new_socket_up() {
    let mut page = open_base();
    page.advance(silent_ms());
    assert_given_up(&mut page, 0);
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.advance(silent_ms() - 1);
    page.push(&status_message(crate::server::PAGE_BUILD));
    page.advance(silent_ms() - 1);
    assert_waits(&mut page, 1);
    page.advance(1);
    assert_given_up(&mut page, 1);
    late_values(&mut page, 1);
    assert_given_up(&mut page, 1);
    assert_eq!(mode(&mut page).as_deref(), Some("ft8"), "the old value");
    connects_again(&mut page);
}

/// The answer comes late twice: on the socket just given up, and while the next one waits for its own.
// Proves: TC-021-007-E
// Factor: loss=silent, settingsOpen=true
#[test]
fn an_answer_with_a_tabs_values_later_than_silent_ms_shows_nothing_and_the_tab_is_asked_again() {
    let callsign = setting("callsign");
    #[track_caller]
    fn assert_unknown(page: &mut Page, callsign: &str) {
        assert!(page.attr(callsign, "data-unknown").is_some(), "not known");
        assert_eq!(control_value(page, callsign).as_deref(), Some(""));
    }
    let mut page = open_shack(shack_base());
    page.hold_tabs(true);
    open_tab(&mut page, "shack");
    assert_eq!(page.tabs_asked(), ["settings.shack"]);
    let id = page.eval(
        "__wsjtRust.records.sent.map(s => JSON.parse(s.text)) \
         .find(m => m.type === 'settings.shack').id",
    );
    let late = object(vec![
        ("v", Json::Number("1".into())),
        ("type", string("settings.subscription")),
        ("id", id),
        ("section", string("shack")),
        ("values", object(vec![("callsign", string("K1ABC"))])),
    ]);
    page.advance(silent_ms() - 1);
    assert_kept(&mut page, 1);
    page.advance(1);
    assert_given_up(&mut page, 0);
    push_to(&mut page, 0, &late);
    page.settle();
    assert_given_up(&mut page, 0);
    assert_unknown(&mut page, &callsign);

    page.new_socket();
    page.eval("__wsjtRust.open()");
    let shack = shack_with(vec![ShackValue::Callsign("HB9XYZ".into())]);
    page.give_opening(&Opening::new(shack, station_base(A)));
    assert_kept(&mut page, 2);
    assert_eq!(page.tabs_asked(), ["settings.shack", "settings.shack"]);
    push_to(&mut page, 0, &late);
    page.settle();
    assert_unknown(&mut page, &callsign);
    page.answer_tab();
    assert_eq!(
        control_value(&mut page, &callsign).as_deref(),
        Some("HB9XYZ")
    );
    assert!(page.attr(&callsign, "data-unknown").is_none(), "known");
    assert_eq!(page.count("[data-stale]"), 0);
    assert_kept(&mut page, 2);
}

/// When the browser tells the end of a socket the page has given up.
#[derive(Debug, Clone, Copy, PartialEq)]
enum CloseComes {
    AtOnce,
    BeforeTheNextAttempt,
    DuringTheNextAttempt,
    OnceConnectedAgain,
}

/// Whenever its messages and its close come, they change nothing, and only one attempt follows.
// Proves: TC-021-007-N
// Factor: loss=silent
#[test]
fn what_comes_late_of_a_given_up_socket_changes_nothing() {
    let mut page = open_base();
    let cases = [
        CloseComes::AtOnce,
        CloseComes::BeforeTheNextAttempt,
        CloseComes::DuringTheNextAttempt,
        CloseComes::OnceConnectedAgain,
    ];
    for (given_up, comes) in cases.into_iter().enumerate() {
        println!("the close comes {comes:?}");
        let late = comes != CloseComes::AtOnce;
        page.eval(&format!("__wsjtRust.closesLate = {late}"));
        page.advance(silent_ms());
        assert_given_up(&mut page, given_up);
        let comes_late = |page: &mut Page| {
            push_to(page, given_up, &status_message(crate::server::PAGE_BUILD));
            late_values(page, given_up);
            if late {
                page.eval(&format!("__wsjtRust.closed({given_up})"));
                page.settle();
            }
        };
        if matches!(comes, CloseComes::AtOnce | CloseComes::BeforeTheNextAttempt) {
            comes_late(&mut page);
            assert_given_up(&mut page, given_up);
        }
        page.new_socket();
        if comes == CloseComes::DuringTheNextAttempt {
            comes_late(&mut page);
        }
        // The whole time of the attempt: no second one begins beside it.
        page.advance(silent_ms() - 1);
        assert_eq!(sockets(&mut page), given_up + 2, "one attempt");
        assert!(!has_closed(&mut page, given_up + 1), "the attempt is kept");
        assert_lost(&mut page);
        page.eval("__wsjtRust.open()");
        page.give_opening(&Opening::new(shack_base(), station_base(A)));
        if comes == CloseComes::OnceConnectedAgain {
            comes_late(&mut page);
        }
        page.advance_with_heartbeats(2 * silent_ms());
        assert_kept(&mut page, given_up + 2);
        assert_eq!(mode(&mut page).as_deref(), Some("ft8"), "{comes:?}");
    }
}

/// A hidden page or a device asleep holds the timers back: the loss is found when they run again.
// Proves: TC-021-007-P
// Factor: loss=silent
#[test]
fn a_timer_that_runs_late_still_finds_the_silence() {
    let mut page = open_base();
    page.eval(&format!(
        "__wsjtRust.clock.late({})",
        20 * silent_ms() + 123
    ));
    page.settle();
    assert_given_up(&mut page, 0);
    connects_again(&mut page);
}
