//! TC-044-040 'A radio switched on again is found within seconds' ('CL-044-15').
//!
//! An Open and a reading of the PC's serial ports take the times measured with the product's own
//! Hamlib, the IC-7300 model and a pair of virtual serial ports (com0com): without them every
//! search would be quick.

mod common;

use std::collections::HashSet;

use common::radio::{Does, COM4, X};
use common::{Event, Setup, World};
use wsjt_rust_radiocontroller::HamlibExchange;
use wsjt_rust_settings::SERIAL_RATES;

/// The PC's serial ports. The radio is on COM4, and other devices are on the others.
const PORTS: [&str; 6] = ["COM3", "COM5", COM4, "COM6", "COM7", "COM8"];
/// How long the operator waits at most for a radio that answers again.
const FOUND_WITHIN_MS: i64 = 20_000;
/// The time Hamlib gives the IC-7300 for one answer.
const MODELS_ANSWER_MS: i64 = 1000;
/// A dial answer that needs nearly all of it.
const SLOW_ANSWER_MS: i64 = 900;
/// Much more than a whole search takes: a hang guard.
const HANG_MS: i64 = 1_800_000;

/// A serial port and a rate.
type Place = (String, i64);

fn six_ports() -> Setup {
    Setup {
        serial_ports: PORTS.to_vec(),
        ..Setup::cat()
    }
}

/// Every port at every rate of the model, 4800 to 115200 baud, without the kept place.
fn other_places(kept: &Place) -> HashSet<Place> {
    let rates = SERIAL_RATES.iter().filter(|rate| **rate >= 4800);
    let all = rates.flat_map(|rate| PORTS.map(|port| (port.to_owned(), *rate)));
    all.filter(|place| place != kept).collect()
}

/// The places asked since then, in order.
fn asked(w: &World, mark: usize) -> Vec<Place> {
    let opened = w.exchanges(mark).into_iter();
    let opened = opened.filter_map(|exchange| match exchange {
        HamlibExchange::Open {
            serial_port,
            serial_rate,
            ..
        } => Some((serial_port, serial_rate)),
        _ => None,
    });
    opened.collect()
}

/// The other places asked since then, in order.
fn others(w: &World, mark: usize) -> Vec<Place> {
    let kept = kept(w);
    let mut others = asked(w, mark);
    others.retain(|place| *place != kept);
    others
}

/// The place the settings keep.
#[track_caller]
fn kept(w: &World) -> Place {
    let kept = w.settings.cat_place.as_ref().expect("the kept place");
    (kept.serial_port.clone(), kept.serial_rate)
}

/// The radio was linked, is switched off, and its link is lost. With the moment of the switch.
#[track_caller]
fn link_lost() -> (World, usize) {
    let mut w = World::linked(six_ports());
    assert_eq!(kept(&w), (COM4.to_owned(), 115_200));
    w.as_measured();
    let mark = w.mark();
    w.radio.switch(false);
    w.until("the link missing", 10_000, World::link_missing);
    (w, mark)
}

/// The program is about to start with the place its last run kept.
#[track_caller]
fn before_program_start() -> World {
    let last_run = World::linked(six_ports()).settings.cat_place;
    let w = World::new(six_ports().with(|s| s.cat_place = last_run));
    assert_eq!(kept(&w), (COM4.to_owned(), 115_200));
    w.as_measured();
    w
}

/// Until a question to the kept place has just gone out.
#[track_caller]
fn kept_place_asked(w: &mut World) {
    let (mark, kept) = (w.mark(), kept(w));
    w.until("a question to the kept place", HANG_MS, |w| {
        asked(w, mark).contains(&kept)
    });
}

/// Until so many questions went to other places since `mark`.
#[track_caller]
fn others_asked(w: &mut World, mark: usize, count: usize) {
    w.until("the search at the other places", 3 * HANG_MS, |w| {
        others(w, mark).len() >= count
    });
}

/// Another place was just asked: until the question after it has gone out, which must go to the kept
/// place in the same search. A later one, after another place or in a retry, is another moment.
#[track_caller]
fn kept_place_asked_next(w: &mut World, moment: &str) {
    let mark = w.mark();
    let search_ended = |w: &World| w.rc.retry_after_ms().is_some();
    w.until("the next question", HANG_MS, |w| {
        !asked(w, mark).is_empty() || search_ended(w)
    });
    assert!(
        !search_ended(w),
        "{moment}: the kept place is asked right after another place, but the search ended \
         without that question"
    );
    assert_eq!(
        asked(w, mark),
        [kept(w)],
        "{moment}: the kept place is asked right after another place, with no other place between"
    );
}

/// The radio answers from now on; a question that went out before stays in vain. Gives the time
/// until its link is there.
#[track_caller]
fn found_after(w: &mut World) -> i64 {
    assert!(w.link_missing(), "the radio is not found while it is off");
    w.radio.switch(true);
    w.until("the radio found", HANG_MS, |w| !w.link_missing())
}

/// The search has found the radio at this place, in one round over the other places.
#[track_caller]
fn found_by_one_search(w: &mut World, mark: usize, at: &Place) {
    w.until("the radio found", HANG_MS, |w| !w.link_missing());
    assert_eq!(kept(w), *at, "the place found is kept");
    let mut once = HashSet::new();
    let again = asked(w, mark).into_iter().find(|place| {
        // The kept place is asked again on purpose, and the link opens the place found.
        *place != (COM4.to_owned(), 115_200) && place != at && !once.insert(place.clone())
    });
    assert_eq!(again, None, "the first search finds the radio");
}

// The operator switches his radio on again while the program searches for it. He must not wait
// minutes for a radio that is on, whatever the search is doing at that moment.
// Proves: TC-044-040
#[test]
fn a_radio_switched_on_again_is_found_within_20_seconds_at_any_moment_of_the_search() {
    let mut found = Vec::new();

    let mut w = before_program_start();
    w.radio.switch(false);
    w.in_service();
    kept_place_asked(&mut w);
    found.push(("the first question at program start", found_after(&mut w)));

    let (mut w, _) = link_lost();
    kept_place_asked(&mut w);
    found.push(("the first question after a lost link", found_after(&mut w)));

    let (mut w, mark) = link_lost();
    let round = other_places(&kept(&w));
    others_asked(&mut w, mark, round.len() / 2);
    kept_place_asked_next(&mut w, "in the middle of a search");
    found.push(("a question in the middle", found_after(&mut w)));

    // The wait before a retry has grown to its longest after the second search.
    let after_two_searches = || {
        let (mut w, mark) = link_lost();
        others_asked(&mut w, mark, 2 * round.len());
        let reached: HashSet<Place> = others(&w, mark).into_iter().collect();
        assert_eq!(reached, round, "the searches reach every other place");
        kept_place_asked_next(&mut w, "at the last question of a search");
        (w, mark)
    };
    let (mut w, _) = after_two_searches();
    found.push(("the last question of a search", found_after(&mut w)));

    let (mut w, mark) = after_two_searches();
    w.until("the wait before the retry", HANG_MS, |w| {
        w.rc.retry_after_ms().is_some()
    });
    assert_eq!(
        others(&w, mark).len(),
        2 * round.len(),
        "the question before was the last of its search: no other place is asked after it"
    );
    kept_place_asked(&mut w);
    found.push(("the question of the retry after it", found_after(&mut w)));

    println!("found after ms: {found:?}");
    assert!(
        found.iter().all(|(_, ms)| *ms <= FOUND_WITHIN_MS),
        "a radio that answers again just after it was asked in vain is found within \
         {FOUND_WITHIN_MS} ms; it took: {found:?}"
    );
}

// The radio is in another USB socket, or it is set to another rate: the repeated questions to the
// kept place must not keep the search from getting there, else it is never found.
// Proves: TC-044-040
#[test]
fn a_radio_at_another_port_or_another_rate_is_found_by_the_first_search() {
    let mut w = before_program_start();
    let elsewhere = ("COM8".to_owned(), 4800);
    w.radio.set(|r| r.answers_at = elsewhere.clone());
    let mark = w.mark();
    w.in_service();
    found_by_one_search(&mut w, mark, &elsewhere);

    let (mut w, mark) = link_lost();
    let other_rate = (COM4.to_owned(), 9600);
    w.radio.set(|r| r.answers_at = other_rate.clone());
    w.radio.switch(true);
    found_by_one_search(&mut w, mark, &other_rate);
}

// A radio that needs nearly all the time its model has for an answer: were every question to the
// kept place shortened, it would never be found again there and the OwnStation stayed off the air.
// Proves: TC-044-040
#[test]
fn a_slow_radio_at_its_kept_place_is_found_at_the_latest_after_one_search() {
    let (mut w, mark) = link_lost();
    kept_place_asked(&mut w);
    let slow = Does::AnswersAfter(SLOW_ANSWER_MS);
    w.radio.always(X::ReadFrequency, slow);
    found_after(&mut w);
    found_by_one_search(&mut w, mark, &(COM4.to_owned(), 115_200));
}

// The radio is unplugged: a question to a port that is not there would only cost the search time.
// Proves: TC-044-040
#[test]
fn a_kept_port_that_is_gone_is_not_asked_and_the_search_goes_on_over_the_others() {
    let mut w = World::linked(six_ports());
    let mut round = other_places(&kept(&w));
    round.retain(|(port, _)| port != COM4);
    w.as_measured();
    w.ports.goes(COM4);
    w.port_fails();
    let mark = w.mark();
    // One question more, so that what follows the first search is seen too.
    others_asked(&mut w, mark, round.len() + 1);
    let reached: HashSet<Place> = asked(&w, mark).into_iter().collect();
    assert_eq!(reached, round, "every port that is there, and none else");
}

// Another USB device is plugged in during the search. Its port, asked at all rates in one go, would
// keep the operator waiting about a minute for his radio.
// Proves: TC-044-040
#[test]
fn another_port_that_comes_does_not_delay_the_radio_at_its_kept_place() {
    const NEW: &str = "COM9";
    let in_the_round = || {
        let (mut w, mark) = link_lost();
        others_asked(&mut w, mark, 10);
        kept_place_asked_next(&mut w, "in the round, before the new port comes");
        w.ports.comes(NEW);
        w
    };
    let mut found = Vec::new();

    let mut w = in_the_round();
    found.push(("when the port comes", found_after(&mut w)));

    let mut w = in_the_round();
    let mark = w.mark();
    w.until("the new port asked", HANG_MS, |w| {
        asked(w, mark).iter().any(|(port, _)| port == NEW)
    });
    found.push(("when the new port is asked", found_after(&mut w)));

    println!("found after ms: {found:?}");
    assert!(
        found.iter().all(|(_, ms)| *ms <= FOUND_WITHIN_MS),
        "a radio that answers again is found within {FOUND_WITHIN_MS} ms although another port \
         came; it took: {found:?}"
    );
}

// The radio was found by a repeated question. If its link kept a shorter time for an answer, one
// slow answer after another would end the link in a QSO, and nobody would see why.
// Proves: TC-044-040
#[test]
fn the_link_of_a_radio_found_in_the_search_gives_each_answer_the_models_own_time() {
    let (mut w, mark) = link_lost();
    others_asked(&mut w, mark, 3);
    kept_place_asked_next(&mut w, "in the search before the link");
    found_after(&mut w);

    let mark = w.mark();
    let slow = Does::AnswersAfter(SLOW_ANSWER_MS);
    w.radio.always(X::ReadFrequency, slow);
    w.run_ms(20_000);
    assert!(!w.link_missing(), "slow answers in time keep the link");
    let times = w.since(mark, |_, e| match e {
        Event::Exchange(_, times) => Some(times.answer_max_ms),
        _ => None,
    });
    assert!(times.len() > 10, "the link is polled: {times:?}");
    assert!(
        times.iter().all(|ms| *ms == MODELS_ANSWER_MS),
        "each answer has the model's {MODELS_ANSWER_MS} ms: {times:?}"
    );
}
