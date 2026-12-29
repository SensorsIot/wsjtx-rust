//! TC-044-039 'A serial port that comes back is asked next' ('CL-044-15').

mod common;

use common::radio::COM4;
use common::{Setup, World};
use wsjt_rust_radiocontroller::HamlibExchange;

/// Two serial ports with other devices on them, which give no answer. They stand before the radio's
/// port in the list, so that a search in the order of the list comes to that port last.
const OTHERS: [&str; 2] = ["COM5", "COM6"];

/// The serial ports asked since then, each with its rate, in order.
fn asked(w: &World, mark: usize) -> Vec<(String, i64)> {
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

/// The search is at the other ports: it has asked them twice since now.
#[track_caller]
fn search_goes_on(w: &mut World) {
    let mark = w.mark();
    w.until("the search at the other ports", 60_000, |w| {
        let asked = asked(w, mark);
        let others = asked.iter().filter(|(p, _)| OTHERS.contains(&p.as_str()));
        others.count() == 2
    });
}

/// The radio's port comes back in the middle of the search: the next question goes to it at the kept
/// rate, and the radio is found.
#[track_caller]
fn comes_back_and_is_asked_next(w: &mut World, what: &str) {
    let kept = w.settings.cat_place.clone().expect("the kept place");
    let mark = w.mark();
    w.ports.comes(COM4);
    w.until("the radio found", 10_000, |w| !w.link_missing());
    assert_eq!(
        asked(w, mark),
        [(COM4.to_owned(), kept.serial_rate)],
        "the radio's port is asked next and nothing else: {what}"
    );
    w.until_ready();
}

// The radio was unplugged and is plugged in again while the program searches: with the other ports
// asked first, the operator waits minutes for a radio that is there.
// Proves: TC-044-039
#[test]
fn the_radios_port_that_comes_back_in_a_search_is_asked_next_also_after_it_had_failed() {
    let mut w = World::linked(Setup {
        serial_ports: vec![OTHERS[0], OTHERS[1], COM4],
        ..Setup::cat()
    });
    let kept = w.settings.cat_place.clone().expect("the place kept");
    assert_eq!(kept.serial_port, COM4);

    w.ports.goes(COM4);
    w.port_fails();
    search_goes_on(&mut w);
    comes_back_and_is_asked_next(&mut w, "it was gone when the search began");

    // The PC lists the port of the unplugged radio for a while, and it cannot be opened.
    let mark = w.mark();
    w.radio.set(|r| r.fails_to_open = vec![COM4.into()]);
    w.port_fails();
    search_goes_on(&mut w);
    let failed = asked(&w, mark).iter().any(|(port, _)| port == COM4);
    assert!(failed, "the radio's port was asked and failed");
    w.ports.goes(COM4);
    search_goes_on(&mut w);
    w.radio.set(|r| r.fails_to_open.clear());
    comes_back_and_is_asked_next(&mut w, "it had failed before it went");
}
