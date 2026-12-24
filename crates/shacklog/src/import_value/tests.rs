use super::ADIFaultKind::{FieldTooLong, InvalidValue, LengthMismatch, UnsupportedCharacter};
use super::*;

/// The reading of a value whose tag has no fault, and its first fault.
fn judged(name: &str, text: &str) -> (Option<String>, Option<ADIFaultKind>) {
    let judged = judge(name, text, None);
    (judged.reading, judged.fault)
}

#[test]
fn a_value_within_the_limits_reads_as_it_stands() {
    let longest = "x".repeat(FIELD_CHARACTERS_MAX);
    for (name, value) in [
        ("call", "hb9/DL1ABC/p"),
        ("gridsquare", "jo22ab12"),
        ("mode", "OLIVIA 8/250"),
        ("rst_sent", "-0123456789 äöü."),
        ("qso_date", "19300101"),
        ("time_on", "2359"),
        ("time_off", "235959"),
        ("band", "20M"),
        ("prop_mode", "tr"),
        ("freq", "14.074"),
        ("tx_pwr", "0.5"),
        ("lotw_qsl_sent", "y"),
        ("qsl_rcvd", "V"),
        ("qsl_rcvd_via", "d"),
        ("comment", " Grüße  "),
        ("comment", longest.as_str()),
    ] {
        assert_eq!(
            judged(name, value),
            (Some(value.to_owned()), None),
            "{name}"
        );
    }
    assert_eq!(
        judged(
            "app_wsjtrust_contact_id",
            "0123ABCD-0123-4567-89ab-0123456789AB"
        ),
        (
            Some("0123abcd-0123-4567-89ab-0123456789ab".to_owned()),
            None
        )
    );
}

#[test]
fn an_invalid_value_is_corrected_by_its_field() {
    for (name, value, reading) in [
        ("call", " DL1ABC ", "DL1ABC"),
        ("mode", "FT8 ", "FT8"),
        ("rst_sent", "  -0123456789abcde", "-0123456789abcde"),
        ("qso_date", "2024-01-31", "20240131"),
        ("qso_date_off", "2024/01/31", "20240131"),
        ("qslrdate", " 2024.01.31", "20240131"),
        ("time_on", "12:34", "1234"),
        ("time_off", "12:34:56", "123456"),
        ("band", "20 \tm", "20m"),
        ("my_gridsquare", "JO22ab12cd", "JO22ab12"),
        ("freq", "14.074 mhz", "14.074"),
        ("freq_rx", "14,074MHz", "14.074"),
        ("freq", "14,0745", "14.0745"),
        ("tx_pwr", "100 W", "100"),
        ("tx_pwr", "0,5w", "0.5"),
        ("tx_pwr", "1,25", "1.25"),
    ] {
        assert_eq!(
            judged(name, value),
            (
                Some(reading.to_owned()),
                Some(if value.contains('\t') {
                    UnsupportedCharacter
                } else {
                    InvalidValue
                })
            ),
            "{name} {value}"
        );
    }
}

#[test]
fn a_value_no_correction_reaches_has_no_reading() {
    for (name, value) in [
        ("call", "DL_ABC"),
        ("call", "DL1ÄBC"),
        ("call", "123456789012345678901234567890123"),
        ("gridsquare", "JS22"),
        ("gridsquare", "JO2"),
        ("gridsquare", "ZZ22ab12cd"),
        ("mode", "MÖDE"),
        ("rst_sent", "12345678901234567"),
        ("qso_date", "19291231"),
        ("qso_date", "2023-02-29"),
        ("qso_date", "2024-01/31"),
        ("qso_date", "31.01.2024"),
        ("time_on", "2460"),
        ("time_on", "12:3"),
        ("band", "21m"),
        ("prop_mode", "XX"),
        ("freq", "0"),
        ("freq", "1,234.5"),
        ("freq", "1,2,3"),
        ("freq", "14074 kHz"),
        ("tx_pwr", "1,000"),
        ("tx_pwr", "5,"),
        ("tx_pwr", "W"),
        ("qsl_rcvd_via", "X"),
        (
            "app_wsjtrust_contact_id",
            "0123ABCD-0123-4567-89ab-0123456789A",
        ),
    ] {
        assert_eq!(
            judged(name, value),
            (None, Some(InvalidValue)),
            "{name} {value}"
        );
    }
}

#[test]
fn the_first_fault_names_a_value_corrected_for_several() {
    let long = format!(
        "{}\r\n{}",
        "x".repeat(FIELD_CHARACTERS_MAX - 2),
        "y".repeat(9)
    );
    assert_eq!(
        judged("comment", &long),
        (
            Some(format!("{} ", "x".repeat(FIELD_CHARACTERS_MAX - 2))),
            Some(FieldTooLong)
        )
    );
    assert_eq!(
        judged("comment", "a\r\nb\tc\u{7}d\re"),
        (Some("a b cd e".to_owned()), Some(UnsupportedCharacter))
    );
    assert_eq!(
        judged("name", "\u{7}\u{9d}"),
        (None, Some(UnsupportedCharacter))
    );
    assert_eq!(
        judged("qso_date", "2024-01-31\r\n"),
        (Some("20240131".to_owned()), Some(UnsupportedCharacter))
    );
    assert_eq!(
        judge("band", "20 m", Some(LengthMismatch)),
        Judged {
            reading: Some("20m".to_owned()),
            fault: Some(LengthMismatch)
        }
    );
    assert_eq!(judge("name", "", Some(LengthMismatch)).reading, None);
}
