//! The serial ports of the PC as Windows itself gives them, by another way than the product's: the
//! ExpectedValues of the reading of the ports.

use wsjt_rust_radiocontroller::PcSerialPort;

/// In one order and one letter case: Windows spells an id in two ways.
pub fn in_order(mut ports: Vec<PcSerialPort>) -> Vec<PcSerialPort> {
    for port in &mut ports {
        for id in [
            &mut port.usb_vendor,
            &mut port.usb_product,
            &mut port.usb_parent,
        ] {
            *id = id.as_ref().map(|id| id.to_ascii_uppercase());
        }
    }
    ports.sort_by(|a, b| a.name.cmp(&b.name));
    ports
}
