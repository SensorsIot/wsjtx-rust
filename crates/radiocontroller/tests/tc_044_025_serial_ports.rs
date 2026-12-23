//! TC-044-025 at the CodeSeam of the serial ports: what the PC cannot be made to give
//! ('CL-044-22'). Its base runs on the PC itself, in the crate wsjt-rust-hamlib.

mod common;

use common::radio::{COM4, X};
use common::sound::port;
use common::{Event, Setup, World};
use wsjt_rust_radiocontroller::{HamlibExchange, SerialPortEntry, SerialPortsUnreadable};

fn names(w: &World) -> Vec<(&str, i64)> {
    let ports = w.rc.serial_ports().iter();
    ports.map(|p| (p.name.as_str(), p.number)).collect()
}

// Proves: TC-044-025-P
#[test]
fn the_ports_stand_in_the_order_of_their_numbers_with_what_the_pc_gives() {
    let mut w = World::new(Setup::cat());
    w.ports.are(&["COM10", COM4, "COM9"]);
    w.ports.list.borrow_mut().as_mut().expect("ports")[2].usb_vendor = None;
    let mark = w.mark();
    w.in_service();
    w.until("the radio found", 5000, |w| w.rc.radio_found().is_some());
    assert_eq!(names(&w), [(COM4, 4), ("COM9", 9), ("COM10", 10)]);
    let given = port(COM4);
    let com4 = SerialPortEntry {
        name: given.name,
        number: 4,
        friendly_name: given.friendly_name,
        usb_vendor: given.usb_vendor,
        usb_product: given.usb_product,
        container: given.container,
        usb_parent: given.usb_parent,
    };
    assert_eq!(w.rc.serial_ports()[0], com4);
    assert_eq!(w.rc.serial_ports()[1].usb_vendor, None);
    let first = w.since(mark, |_, e| match e {
        Event::PortsRead => Some(true),
        Event::Exchange(..) => Some(false),
        _ => None,
    });
    assert!(first[0], "read before any port is opened");
}

// Factor: leftOut=notCOMn
// Proves: TC-044-025-N
#[test]
fn a_port_whose_name_is_not_comn_is_left_out() {
    let mut w = World::new(Setup::cat());
    let others = ["CNCA0", "COM", "COM4A", "LPT1", "COM1x2"];
    w.ports.are(&[&others[..], &[COM4]].concat());
    let mark = w.mark();
    w.in_service();
    w.run_ms(3000);
    assert_eq!(names(&w), [(COM4, 4)]);
    let opened = w.exchanges(mark);
    let opened = opened.iter().filter_map(|x| match x {
        HamlibExchange::Open { serial_port, .. } => Some(serial_port.as_str()),
        _ => None,
    });
    assert!(opened.into_iter().all(|p| p == COM4));
}

// Factor: leftOut=notCOMn
// Proves: TC-044-025-E
#[test]
fn the_numbers_go_from_1_to_256() {
    let mut w = World::new(Setup::cat());
    w.ports.are(&["COM257", "COM256", "COM1", "COM0"]);
    w.in_service();
    w.run_ms(100);
    assert_eq!(names(&w), [("COM1", 1), ("COM256", 256)]);
}

// Factor: unreadable=true
// Proves: TC-044-025-P
#[test]
fn ports_that_cannot_be_read_give_none_and_no_radio_is_found() {
    let mut w = World::new(Setup::cat());
    *w.ports.list.borrow_mut() = Err(SerialPortsUnreadable);
    let mark = w.mark();
    w.in_service();
    w.run_ms(5000);
    assert_eq!(w.rc.serial_ports(), []);
    assert_eq!(w.count(mark, X::Open), 0);
    assert_eq!(w.rc.radio_found(), None);
    assert_eq!(w.halt_causes(mark), []);
}
