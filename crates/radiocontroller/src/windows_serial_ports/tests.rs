use super::*;

/// A guard against a hang, long enough for a busy PC.
const LAST_RESORT: Duration = Duration::from_secs(120);

#[test]
fn a_line_gives_every_value_of_its_port() {
    let text = "P\tCOM3\tCP210x (COM3)\t{1A2B3C4D-0000-0000-0000-00000000000F}\t\
                USB\\VID_10C4&PID_EA60\\IC-7300\tUSB\\VID_0424&PID_2514\\5&1\tPCI\\X\n\
                P\tCOM1\t\t{00000000-0000-0000-FFFF-FFFFFFFFFFFF}\tACPI\\PNP0501\\1\n\
                P\tCNCA0\nEND";
    let ports = ports_of(text).expect("a reading");
    assert_eq!(
        ports[0],
        PcSerialPort {
            name: "COM3".to_owned(),
            friendly_name: Some("CP210x (COM3)".to_owned()),
            usb_vendor: Some("10C4".to_owned()),
            usb_product: Some("EA60".to_owned()),
            container: Some("{1a2b3c4d-0000-0000-0000-00000000000f}".to_owned()),
            usb_parent: Some("USB\\VID_0424&PID_2514\\5&1".to_owned()),
        }
    );
    for port in &ports[1..] {
        assert_eq!(port.friendly_name, None);
        assert_eq!(port.usb_vendor, None);
        assert_eq!(port.container, None);
        assert_eq!(port.usb_parent, None);
    }
    assert_eq!(ports[2].name, "CNCA0");
}

#[test]
fn an_interface_of_a_usb_device_is_passed_over_for_its_parent() {
    let nodes = [
        "FTDIBUS\\VID_0403+PID_6001+A\\0000",
        "USB\\VID_0403&PID_6001&MI_00\\6",
        "USB\\VID_0403&PID_6001\\A",
        "USB\\ROOT_HUB30\\4",
    ];
    assert_eq!(usb_number(&nodes, "VID_").as_deref(), Some("0403"));
    assert_eq!(usb_number(&nodes, "PID_").as_deref(), Some("6001"));
    assert_eq!(usb_parent_of(&nodes).as_deref(), Some("USB\\ROOT_HUB30\\4"));
}

#[test]
fn an_output_without_its_end_or_with_another_line_is_no_reading() {
    assert_eq!(ports_of("P\tCOM3\n"), None);
    assert_eq!(ports_of("error\nEND"), None);
    assert_eq!(ports_of("END"), Some(Vec::new()));
}

#[test]
fn the_ports_of_this_pc_are_read() {
    // It names the ports of the registry and opens none.
    let ports = read_within(LAST_RESORT).expect("a reading");
    assert!(ports.iter().all(|p| !p.name.is_empty()));
}

#[test]
fn a_script_that_runs_beyond_its_limit_gives_no_reading() {
    // It ends well before READ_MAX, so that only the limit given can cut it off.
    let script = "Start-Sleep -Seconds 5; 'END'";
    assert_eq!(output_of(script, Duration::from_millis(100)), None);
    let whole = output_of(script, LAST_RESORT).expect("its output");
    assert_eq!(whole.trim(), "END");
}
