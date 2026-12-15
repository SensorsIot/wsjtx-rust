use super::*;

fn b64(text: &str) -> String {
    base64_encode(text.as_bytes())
}

#[test]
fn a_timer_elapses_once_after_its_seconds_and_the_shorter_one_first() {
    let (elapsed, ends) = std::sync::mpsc::channel();
    let mut timer = OperatingSystemTimer::new(elapsed);
    let begun = Instant::now();
    timer.start_timer(TimerId(1), 2);
    timer.start_timer(TimerId(2), 1);
    drop(timer);
    assert_eq!(ends.recv(), Ok(TimerId(2)));
    assert!(begun.elapsed() >= Duration::from_secs(1));
    assert_eq!(ends.recv(), Ok(TimerId(1)));
    assert!(begun.elapsed() >= Duration::from_secs(2));
    assert!(ends.recv().is_err());
}

/// Each bit of 4096 numbers is set in about half of them: 8 standard deviations are 256.
#[test]
fn each_bit_of_the_random_numbers_is_even() {
    let drawn: Vec<u32> = (0..4096)
        .map(|_| OperatingSystemRandom.random_u32())
        .collect();
    for bit in 0..32 {
        let set = drawn.iter().filter(|n| *n >> bit & 1 == 1).count();
        assert!((1792..=2304).contains(&set), "bit {bit}: {set}");
    }
}

#[test]
fn base64_goes_there_and_back() {
    for text in [
        "",
        "f",
        "fo",
        "foo",
        "foob",
        "fooba",
        "foobar",
        "Lautsprecher (Ü 2)",
    ] {
        assert_eq!(base64_decode(&b64(text)), Some(text.as_bytes().to_vec()));
    }
    assert_eq!(b64("foobar"), "Zm9vYmFy");
    assert_eq!(b64("fo"), "Zm8=");
    for bad in ["Zm8", "Z===", "Zm8=Zm8=", "Zm*=", "-"] {
        assert_eq!(base64_decode(bad), None, "{bad}");
    }
}

#[test]
fn the_command_is_utf16_in_base64() {
    assert_eq!(encoded_command("a"), "YQA=");
}

#[test]
fn a_reading_gives_each_line_with_absent_places() {
    let text = format!(
        "E\tI\t{}\t{}\t{}\t-\nE\tO\t{}\t{}\t-\t{}\r\nEND\n",
        b64("{0.0.1.00000000}.{a}"),
        b64("Microphone (USB Audio CODEC )"),
        b64("{c0}"),
        b64("{0.0.0.00000000}.{b}"),
        b64(""),
        b64("SWD\\MMDEVAPI\\{b}\nUSB\\VID_08BB&PID_2901\\7\nUSB\\VID_0451&PID_2046\\5&1"),
    );
    assert_eq!(
        parse_reading(&text),
        Some(vec![
            ReadAudioEndpoint {
                id: "{0.0.1.00000000}.{a}".into(),
                friendly_name: "Microphone (USB Audio CODEC )".into(),
                direction: AudioDirection::Input,
                container_id: Some("{c0}".into()),
                usb_parent: None,
            },
            ReadAudioEndpoint {
                id: "{0.0.0.00000000}.{b}".into(),
                friendly_name: String::new(),
                direction: AudioDirection::Output,
                container_id: None,
                usb_parent: Some("USB\\VID_0451&PID_2046\\5&1".into()),
            },
        ])
    );
    assert_eq!(parse_reading("END\n"), Some(Vec::new()));
}

#[test]
fn a_reading_fails_without_its_end_an_id_or_a_name() {
    let line = |id: &str, name: &str| format!("E\tO\t{id}\t{name}\t-\t-\n");
    let (id, name) = (b64("x"), b64("Speakers"));
    assert!(parse_reading(&line(&id, &name)).is_none());
    assert!(parse_reading("").is_none());
    for bad in [
        line("-", &name),
        line(&id, "-"),
        line("not base64", &name),
        format!("E\tX\t{id}\t{name}\t-\t-\n"),
        format!("E\tO\t{id}\t{name}\t-\n"),
        format!("F\tO\t{id}\t{name}\t-\t-\n"),
    ] {
        assert!(parse_reading(&format!("{bad}END\n")).is_none(), "{bad}");
    }
}

/// Two active outputs in the audio registry, `{a}` and `{b}`; Plug and Play answers for `{a}`
/// twice and for `{b}` not at all, and reports `{b}` with the error `ERROR_ID`.
#[cfg(windows)]
const PC_WITH_A_NODE_UNANSWERED: &str = r#"
function Get-ChildItem([string]$LiteralPath) {
    if ($LiteralPath -like '*\Render') {
        '{a}', '{b}' | ForEach-Object { [pscustomobject]@{ PSChildName = $_; PSPath = $_ } }
    }
}
function Get-ItemProperty([string]$LiteralPath, [string]$Name) { [pscustomobject]@{ DeviceState = 1 } }
function Get-PnpDeviceProperty {
    [CmdletBinding()] param([string[]]$InstanceId, [string[]]$KeyName, [int]$ThrottleLimit)
    $a, $b = $InstanceId
    foreach ($i in 1, 2) {
        [pscustomobject]@{ InstanceId = $a; KeyName = 'DEVPKEY_Device_FriendlyName'; Data = 'Speakers' }
    }
    if ('ERROR_ID') { Write-Error 'the node' -ErrorId 'ERROR_ID' -TargetObject $b }
}
"#;

#[cfg(windows)]
#[test]
fn an_active_endpoint_is_left_out_only_when_its_node_is_not_found() {
    let read = |error_id: &str| {
        let pc = PC_WITH_A_NODE_UNANSWERED.replace("ERROR_ID", error_id);
        run_script(&(pc + READ_SCRIPT), Duration::from_secs(60))
    };
    let ids = |reading: Vec<ReadAudioEndpoint>| -> Vec<String> {
        reading.into_iter().map(|e| e.id).collect()
    };
    assert_eq!(
        read("CmdletizationQuery_NotFound_DeviceID").map(ids),
        Ok(vec!["{0.0.0.00000000}.{a}".to_owned()])
    );
    for unanswered in ["", "HRESULT 0x80041001"] {
        let error = read(unanswered).unwrap_err();
        assert!(error.contains("no answer for"), "{unanswered}: {error}");
    }
}

#[test]
fn the_container_is_in_lower_case_and_absent_for_the_two_null_ones() {
    let own = "{0abcdef0-1111-2222-3333-444444444444}";
    assert_eq!(container_of(&own.to_uppercase()).as_deref(), Some(own));
    for null in NULL_CONTAINERS {
        assert_eq!(container_of(&null.to_uppercase()), None);
    }
}

#[test]
fn the_usb_parent_stands_above_the_nearest_usb_device_that_is_no_interface() {
    for (nodes, parent) in [
        (
            "SWD\\MMDEVAPI\\{a}\nFTDIBUS\\PORT\nusb\\vid_1&pid_2&mi_01\\7\nusb\\vid_1&pid_2\\6\nUSB\\Hub\\5\nUSB\\ROOT_HUB30\\4\nPCI\\XHCI\\3",
            Some("USB\\Hub\\5"),
        ),
        (
            "USB\\VID_4\\1\nUSB\\ROOT_HUB30\\4\nPCI\\XHCI\\3",
            Some("USB\\ROOT_HUB30\\4"),
        ),
        ("SWD\\MMDEVAPI\\{a}\nHDAUDIO\\FUNC\\1\nPCI\\HDA\\1", None),
        ("SWD\\MMDEVAPI\\{a}\nUSB\\VID_3\\1", None),
        ("USB\\VID_1&MI_00\\1", None),
        ("", None),
    ] {
        assert_eq!(usb_parent_of(nodes).as_deref(), parent, "{nodes}");
    }
}

#[cfg(windows)]
#[test]
fn the_script_reads_this_pc_with_its_places() {
    let reading = run_script(READ_SCRIPT, Duration::from_secs(60));
    assert!(reading.is_ok(), "{reading:?}");
    // Plug and Play asked for several nodes at once leaves others out from run to run.
    for _ in 0..4 {
        assert_eq!(run_script(READ_SCRIPT, Duration::from_secs(60)), reading);
    }
    for endpoint in reading.unwrap() {
        assert!(!endpoint.id.is_empty());
        if let Some(usb) = &endpoint.usb_parent {
            assert!(usb.starts_with("USB\\"), "{usb}");
        }
        let container = endpoint.container_id.unwrap_or_else(|| "{x}".into());
        assert!(
            container.starts_with('{') && !container.starts_with("{{"),
            "{container}"
        );
        assert_ne!(container, "{00000000-0000-0000-ffff-ffffffffffff}");
        assert_ne!(container, "{00000000-0000-0000-0000-000000000000}");
    }
}
