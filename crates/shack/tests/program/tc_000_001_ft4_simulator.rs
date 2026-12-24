//! TC-000-001 'A QSO carried on and logged', the run `operatingMode=ft4`, on the assembled program
//! with the IC-7300 simulator over CAT and the FT-8 Band Simulator in FT4 (the frame in
//! `simulators`). Every other factor stays at its base value: started by the manual selector,
//! completed, no wanted entry.

use wsjt_rust_settings::OperatingMode;

use crate::common::program::log_file;
use crate::simulators::qso_on_the_simulators;

/// The records of an ADIF text after its header: the fields of each, the names in lower case.
pub(super) fn adif_records(text: &str) -> Vec<Vec<(String, String)>> {
    let body = match text.to_ascii_lowercase().find("<eoh>") {
        Some(at) => &text[at + "<eoh>".len()..],
        None => text,
    };
    let mut records = Vec::new();
    let mut fields = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        let tag = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        let mut parts = tag.split(':');
        let name = parts.next().unwrap_or_default().to_ascii_lowercase();
        match parts.next().and_then(|n| n.trim().parse::<usize>().ok()) {
            Some(length) => {
                let value = rest.get(..length).unwrap_or(rest);
                fields.push((name, value.to_owned()));
                rest = &rest[value.len()..];
            }
            None if name == "eor" => records.push(std::mem::take(&mut fields)),
            None => {}
        }
    }
    records
}

pub(super) fn field<'a>(record: &'a [(String, String)], name: &str) -> Option<&'a str> {
    record
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

/// The ADIF mode of a record ('CL-010-04'): its submode in capitals when its mode is MFSK and it
/// has a submode, else its mode in capitals.
fn adif_mode(record: &[(String, String)]) -> Option<String> {
    let mode = field(record, "mode")?;
    match field(record, "submode") {
        Some(submode) if mode.eq_ignore_ascii_case("MFSK") => Some(submode.to_ascii_uppercase()),
        _ => Some(mode.to_ascii_uppercase()),
    }
}

#[test]
fn the_adif_reading_of_the_test_finds_each_record_and_its_mode() {
    let text = "header <ADIF_VER:5>3.1.4 <EOH>\n\
        <call:5>K1ABC <mode:3>FT8 <eor>\n\
        <CALL:5>W9XYZ <MODE:4:S>MFSK <SUBMODE:3>ft4 <EOR>\n\
        <call:5>G4ABC <mode:4>MFSK <EOR>\n";
    let records = adif_records(text);
    assert_eq!(records.len(), 3);
    assert_eq!(field(&records[0], "call"), Some("K1ABC"));
    assert_eq!(adif_mode(&records[0]).as_deref(), Some("FT8"));
    assert_eq!(field(&records[1], "call"), Some("W9XYZ"));
    assert_eq!(adif_mode(&records[1]).as_deref(), Some("FT4"));
    assert_eq!(adif_mode(&records[2]).as_deref(), Some("MFSK"));
    assert!(adif_records("<EOH>").is_empty());
}

// Proves: TC-000-001-P
// Factor: operatingMode=ft4
#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator in FT4; runs in the suite shack-simulator"]
fn an_ft4_qso_started_on_the_simulators_is_carried_on_and_in_the_shack_log() {
    let run = qso_on_the_simulators(Some(OperatingMode::Ft4));
    let text = std::fs::read_to_string(log_file(&run.data_directory)).unwrap_or_else(|e| {
        panic!(
            "the shack log's file after {}: {e}; {}",
            run.call, run.prepare
        )
    });
    let records = adif_records(&text);
    let logged: Vec<_> = records
        .iter()
        .filter(|r| field(r, "call").is_some_and(|c| c.eq_ignore_ascii_case(&run.call)))
        .collect();
    assert_eq!(logged.len(), 1, "one record of {}: {text}", run.call);
    assert_eq!(
        adif_mode(logged[0]).as_deref(),
        Some("FT4"),
        "the QSO logged in FT4: {text}"
    );
}
