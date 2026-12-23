//! TC-044-027: where the radio is attached to the PC, from the ports of its search ('CL-044-24').

mod common;

use common::radio::COM4;
use common::sound::port;
use common::{cat_choice, Setup, World};
use wsjt_rust_settings::RadioPlace;

fn place(model_name: &str, com: &str) -> RadioPlace {
    let port = port(com);
    RadioPlace {
        container: port.container,
        usb_parent: port.usb_parent,
        model: Some(cat_choice(model_name).model),
    }
}

fn setup() -> Setup {
    let mut setup = Setup::cat();
    setup.serial_ports = vec!["COM5", COM4];
    setup
}

// Proves: TC-044-027-P
#[test]
fn the_place_is_that_of_the_port_the_radio_answered_on() {
    let mut w = World::new(setup());
    assert_eq!(w.rc.radio_place(), None);
    w.link();
    assert_eq!(w.rc.radio_place(), Some(&place("IC-7300", COM4)));
}

// Factor: radioOnPort=notFound
// Proves: TC-044-027-P
#[test]
fn a_radio_not_found_has_no_place() {
    let mut w = World::linked(setup());
    w.radio.set(|r| r.answers_at = None);
    w.name_radio(Some(cat_choice("IC-705")));
    w.until("the end of the search", 60_000, |w| {
        w.rc.radio_found().is_none() && w.rc.retry_after_ms().is_some()
    });
    assert_eq!(w.rc.radio_place(), None);
}

// Factor: radioOnPort=flexRadio
// Proves: TC-044-027-P
#[test]
fn a_flex_radio_has_no_place() {
    let w = World::linked(Setup::flex(1));
    assert!(w.rc.radio_found().is_some());
    assert_eq!(w.rc.radio_place(), None);
}
