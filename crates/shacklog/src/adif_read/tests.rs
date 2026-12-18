use super::*;

const GOOD: &str = "<call:6>DL1ABC <qso_date:8>20240101 <time_on:4>1200 <mode:3>FT8 <eor>\n";

fn import(text: &str) -> Result<AdifFile, ADIFault> {
    read(text.as_bytes(), Checks::Import)
}

fn fault_of(text: &str) -> (ADIFaultKind, Option<usize>, Option<String>) {
    let fault = import(text).unwrap_err();
    (fault.code, fault.record_index, fault.field)
}

#[test]
fn a_file_with_a_header_and_a_record_reads() {
    let file = import(&format!("Log\n<ADIF_VER:5>3.1.4\n<EOH>\n{GOOD}")).unwrap();
    assert_eq!(file.header, [("adif_ver".to_owned(), "3.1.4".to_owned())]);
    assert_eq!(file.records.len(), 1);
    assert_eq!(AdifFile::value(&file.records[0], "call"), Some("DL1ABC"));
}

#[test]
fn a_byte_order_mark_is_skipped() {
    let mut bytes = BYTE_ORDER_MARK.to_vec();
    bytes.extend_from_slice(GOOD.as_bytes());
    assert_eq!(read(&bytes, Checks::Import).unwrap().records.len(), 1);
}

#[test]
fn bytes_not_utf8_have_no_record() {
    let fault = read(b"<call:1>\xff <eor>", Checks::Import).unwrap_err();
    assert_eq!(fault.code, ADIFaultKind::UnsupportedCharacter);
    assert_eq!(fault.record_index, None);
}

#[test]
fn unknown_and_empty_fields_are_left_out() {
    let file = import(
        "<app_lotw_x:3>abc <comment:0> <call:6>DL1ABC <qso_date:8>20240101 \
         <time_on:4>1200 <mode:3>FT8 <eor>",
    )
    .unwrap();
    assert_eq!(file.records[0].len(), 4);
}

#[test]
fn a_control_character_after_an_unknown_field_is_unsupported() {
    for checks in [Checks::Import, Checks::FormOnly] {
        let fault = read(
            "<app_lotw_x:3>abc \u{7} <call:6>DL1ABC <qso_date:8>20240101 \
             <time_on:4>1200 <mode:3>FT8 <eor>"
                .as_bytes(),
            checks,
        )
        .unwrap_err();
        assert_eq!(
            (fault.code, fault.field),
            (ADIFaultKind::UnsupportedCharacter, None)
        );
    }
}

#[test]
fn the_faults_name_their_record_and_field() {
    assert_eq!(
        fault_of(&format!("{GOOD}<call:6>DL1ABC <eor>")),
        (
            ADIFaultKind::MissingRequiredField,
            Some(2),
            Some("qso_date".into())
        )
    );
    assert_eq!(
        fault_of(&format!("{GOOD}<call:60>DL1ABC")),
        (ADIFaultKind::LengthMismatch, Some(2), Some("call".into()))
    );
    assert_eq!(
        fault_of("<call:3>DL1ABC <eor>"),
        (ADIFaultKind::LengthMismatch, Some(1), Some("call".into()))
    );
    assert_eq!(
        fault_of("<call:6>DL1ABC <call:6>DL1ABC <eor>"),
        (ADIFaultKind::Malformed, Some(1), Some("call".into()))
    );
    assert_eq!(
        fault_of("<call:6>DL_ABC <eor>"),
        (ADIFaultKind::InvalidValue, Some(1), Some("call".into()))
    );
    assert_eq!(
        fault_of("<comment:2>é! <eor>"),
        (
            ADIFaultKind::UnsupportedCharacter,
            Some(1),
            Some("comment".into())
        )
    );
    assert_eq!(
        fault_of(GOOD.trim_end().trim_end_matches("<eor>")).0,
        ADIFaultKind::Malformed
    );
    assert_eq!(fault_of("<eor>").0, ADIFaultKind::Malformed);
    assert_eq!(fault_of("<call 6>DL1ABC <eor>").0, ADIFaultKind::Malformed);
    assert_eq!(fault_of("header without its end").1, Some(0));
}

#[test]
fn a_value_beyond_the_field_limit_is_too_long() {
    let comment = "x".repeat(FIELD_CHARACTERS_MAX + 1);
    assert_eq!(
        fault_of(&format!("<comment:{}>{comment} <eor>", comment.len())).0,
        ADIFaultKind::FieldTooLong
    );
    let name = "x".repeat(FIELD_NAME_MAX + 1);
    assert_eq!(
        fault_of(&format!("<{name}:1>x <eor>")),
        (ADIFaultKind::FieldTooLong, Some(1), None)
    );
}

#[test]
fn text_between_an_end_and_the_next_tag_is_malformed_at_the_next_record() {
    let malformed = |index| (ADIFaultKind::Malformed, Some(index), None);
    assert_eq!(fault_of(&format!("Log <eoh> x {GOOD}")), malformed(1));
    assert_eq!(fault_of(&format!("{GOOD}{GOOD}x")), malformed(3));
    assert_eq!(fault_of(&format!("{GOOD}\u{a0}{GOOD}")), malformed(2));
    assert_eq!(
        fault_of(&format!("Log <eoh>\u{7}{GOOD}")),
        (ADIFaultKind::UnsupportedCharacter, Some(1), None)
    );
    // A missing <eoh> is at 0, a missing <eor> at the record that lacks it.
    assert_eq!(fault_of("Log <call:6>DL1ABC <eor>"), malformed(0));
    assert_eq!(
        fault_of(&format!("{GOOD}<call:6>DL1ABC <qso_date:8>20240101")),
        malformed(2)
    );
}

#[test]
fn white_space_is_blank_tab_cr_and_lf_only() {
    assert!(import(&format!("Log<eoh> \t\r\n{GOOD} \t\r\n")).is_ok());
    // A no-break space after a named value is text after it; after an unnamed one it is left
    // out with that field.
    assert_eq!(
        fault_of("<call:6>DL1ABC\u{a0}<eor>"),
        (ADIFaultKind::LengthMismatch, Some(1), Some("call".into()))
    );
    assert!(import(&format!("<app_x:1>y\u{a0}{GOOD}")).is_ok());
}

#[test]
fn a_control_character_after_a_value_comes_before_the_faults_of_the_value() {
    for value in ["<call:6>DL_ABC x\u{7}", "<call:6>DL1ABC \u{1b}"] {
        assert_eq!(
            fault_of(&format!("{value} <eor>")),
            (ADIFaultKind::UnsupportedCharacter, Some(1), None)
        );
    }
}

#[test]
fn plain_text_after_an_unknown_field_is_left_out_with_it() {
    let file = import(&format!("<app_x:1>y and more {GOOD}")).unwrap();
    assert_eq!(file.records[0].len(), 4);
}

#[test]
fn the_kept_form_takes_any_characters_of_a_value() {
    let file = read(
        "<call:6>DL1ABC <comment:5>Grüße <eor>".as_bytes(),
        Checks::FormOnly,
    )
    .unwrap();
    assert_eq!(AdifFile::value(&file.records[0], "comment"), Some("Grüße"));
}

#[test]
fn the_limits_of_a_file_hold_their_enumerations() {
    assert!(within_file_limits("gridsquare", "jo22ab12"));
    assert!(!within_file_limits("gridsquare", "JS22"));
    assert!(within_file_limits("lotw_qsl_sent", "y"));
    assert!(!within_file_limits("qsl_rcvd_via", "X"));
    assert!(within_file_limits("qso_date", "19300101"));
    assert!(!within_file_limits("qso_date", "19291231"));
    assert!(is_uuid("0123ABCD-0123-4567-89ab-0123456789AB"));
    assert!(!is_uuid("0123ABCD-0123-4567-89ab-0123456789A"));
}
