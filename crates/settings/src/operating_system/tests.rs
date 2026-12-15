use super::*;

fn b64(text: &str) -> String {
    base64_encode(text.as_bytes())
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
        b64("USB\\VID_0451&PID_2046\\5&1"),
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
    }
}
