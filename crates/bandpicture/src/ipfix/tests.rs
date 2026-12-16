use super::*;

fn receiver() -> Receiver {
    Receiver {
        callsign: "AB".into(),
        grid: "C".into(),
        decoding_software: "D".into(),
        rig_information: "E".into(),
    }
}

fn record(callsign: &str) -> SenderRecord {
    SenderRecord {
        callsign: callsign.into(),
        grid: Some("FN42".into()),
        frequency_hz: 0x01_0203_0405,
        snr_db: -2,
        operating_mode: OperatingMode::Ft8,
        flow_start_seconds: 0x0a0b_0c0d,
    }
}

fn bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<u32> = hex.chars().filter_map(|c| c.to_digit(16)).collect();
    digits.chunks(2).map(|d| (d[0] * 16 + d[1]) as u8).collect()
}

/// By hand from Network/PSKReporterIPFIX.cpp of WSJT-X at 0f7d5928: descriptorSets.
const TEMPLATES: &str = "
    0002 003c 50e3 0007
    8001 ffff 0000768f  8005 0005 0000768f  8006 0001 0000768f
    800a ffff 0000768f  8003 ffff 0000768f  800b 0001 0000768f
    0096 0004
    0003 0034 50e2 0005 0001
    8002 ffff 0000768f  8004 ffff 0000768f  8008 ffff 0000768f
    8009 ffff 0000768f  800d ffff 0000768f
    0000";
/// receiverSet: the callsign, the locator, the software, no antenna, the rig: 14 bytes with the
/// set's header, so two zeros to 16.
const RECEIVER: &str = "50e2 0010  02 4142 01 43 01 44 00 01 45 0000";
/// senderSet of one record: K1ABC, the frequency, -2 dB, FT8, FN42, automatic, its time.
const SENDER: &str =
    "50e3 0020  05 4b31414243 0102030405 fe 03 465438 04 464e3432 01 0a0b0c0d 0000";

#[test]
fn a_report_has_the_bytes_wsjtx_writes() {
    let reports = reports(&receiver(), &[record("K1ABC")], true);
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].senders, 1);
    let sets = bytes(&format!("{TEMPLATES}{RECEIVER}{SENDER}"));
    let mut expected = bytes("000a");
    expected.extend((16 + sets.len() as u16).to_be_bytes());
    expected.extend(bytes("01020304 00000007 deadbeef"));
    expected.extend(sets);
    assert_eq!(datagram(&reports[0], 0x0102_0304, 7, 0xdead_beef), expected);
}

#[test]
fn without_records_the_receiver_goes_alone() {
    let reports = reports(&receiver(), &[], false);
    assert_eq!(
        reports,
        [Report {
            sets: bytes(RECEIVER),
            senders: 0
        }]
    );
}

#[test]
fn reports_are_filled_to_the_last_record_that_fits() {
    let records: Vec<_> = (0..200).map(|n| record(&format!("K{n:03}AB"))).collect();
    let with_templates = reports(&receiver(), &records, true);
    let senders: u32 = with_templates.iter().map(|r| r.senders).sum();
    assert_eq!(senders, 200);
    let record_bytes = sender_record(&records[0]).len();
    for (n, report) in with_templates.iter().enumerate() {
        let length = datagram(report, 0, 0, 0).len();
        assert!(length <= MAX_PAYLOAD_BYTES, "{n}: {length}");
        if n + 1 < with_templates.len() {
            assert!(length + record_bytes > MAX_PAYLOAD_BYTES, "{n}: {length}");
        }
        assert_eq!(report.sets.starts_with(&bytes(TEMPLATES)), n == 0, "{n}");
    }
}

#[test]
fn a_text_is_cut_between_two_characters() {
    for (text, max, expected) in [
        ("abc", 3, &b"\x03abc"[..]),
        ("abcd", 3, b"\x03abc"),
        ("ab\u{e9}", 3, b"\x02ab"),
        ("", 3, b"\x00"),
    ] {
        let mut written = Vec::new();
        push_text(&mut written, text, max);
        assert_eq!(written, expected, "{text}");
    }
}
