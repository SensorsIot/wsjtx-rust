use super::*;

fn port(name: &str) -> PcSerialPort {
    PcSerialPort {
        name: name.to_owned(),
        friendly_name: None,
        usb_vendor: None,
        usb_product: None,
        container: None,
        usb_parent: None,
    }
}

#[test]
fn the_ports_named_comn_stand_in_the_order_of_their_numbers() {
    let names = [
        "COM10",
        "COM3",
        "CNCA0",
        "COM0",
        "COM256",
        "COM257",
        "COM",
        "COM03",
        "COM+4",
        "com5",
        "COM99999999999999999999",
    ];
    let entries = entries(names.into_iter().map(port).collect());
    let shown: Vec<(&str, i64)> = entries
        .iter()
        .map(|e| (e.name.as_str(), e.number))
        .collect();
    assert_eq!(shown, [("COM3", 3), ("COM10", 10), ("COM256", 256)]);
}
