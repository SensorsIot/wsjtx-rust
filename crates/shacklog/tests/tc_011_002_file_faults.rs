//! TC-011-002 'An ADIF file taken into the shack log' ('CL-010-18'): the faults of a value, their
//! corrections and the values nearest to them that have no reading, the limits for a file, a field
//! given more than once, and the four that define a QSO. The base run and the other runs stand in
//! tc_011_002_log_import.rs.

mod support;

use support::adif::{field, uuid};
use support::import::*;
use wsjt_rust_shacklog::ADIFaultKind::{self, *};
use wsjt_rust_shacklog::*;

const FIELD_MAX: usize = log_limits::FIELD_CHARACTERS_MAX;

/// The value of the field, written with its own length, is corrected to this one for this fault.
#[track_caller]
fn assert_corrected(name: &str, value: &str, code: ADIFaultKind, to: &str) {
    let text = field(name, value);
    assert_one(&text, &[(name, to)], &[(code, name, Some(to))]);
}

/// The value of the field, written with its own length, has no reading: it is left out alone.
#[track_caller]
fn assert_left_out(name: &str, value: &str, code: ADIFaultKind) {
    assert_one(&field(name, value), &[], &[(code, name, None)]);
}

/// The value of the field is kept as it reads, without an entry.
#[track_caller]
fn assert_kept(name: &str, value: &str) {
    assert_one(&field(name, value), &[(name, value)], &[]);
}

// ---------------------------------------------------------------------------------------------
// No QSO is left out.

/// Every field beside the four, malformed with a value it can take, then without one: `taken`
/// holds that the file's QSOs are all added.
// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-P
#[test]
fn a_fault_in_any_field_beside_the_four_leaves_its_qso_and_the_next_in_the_file() {
    for (name, value) in OTHER_FIELDS {
        let f = [
            record(1, &format!("<{name} 5>{value}")),
            record(2, &format!("<{name}:x> ")),
            record(3, "<rst_sent:3>-10"),
        ];
        let taken = taken(file(&f), 3);
        assert_eq!(
            taken.records,
            [
                expected(1, &[(name, value)]),
                expected(2, &[]),
                expected(3, &[("rst_sent", "-10")]),
            ],
            "{name}"
        );
        assert_eq!(
            taken.faults,
            [
                entry(1, Malformed, name, Some(value)),
                entry(2, Malformed, name, None),
            ],
            "{name}"
        );
    }
}

// Factor: faultyField=valueLeftOut, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn the_entries_stand_in_the_order_of_the_file() {
    let f = [
        record(1, "<tx_pwr:1>0 <band:4>20 m"),
        record(2, "<band:3>21m <gridsquare:3>JN4 <comment:2>tnx"),
    ];
    assert_eq!(
        taken(file(&f), 2).faults,
        [
            entry(1, InvalidValue, "tx_pwr", None),
            entry(1, InvalidValue, "band", Some("20m")),
            entry(2, InvalidValue, "band", None),
            entry(2, InvalidValue, "gridsquare", None),
            entry(2, LengthMismatch, "comment", Some("tnx")),
        ]
    );
}

// ---------------------------------------------------------------------------------------------
// The faults and their corrections, each beside the value nearest to it that has no reading.

// Factor: faultyField=valueLeftOut, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_malformed_tag_and_a_wrong_length_name_a_value_that_has_no_reading() {
    assert_one(
        "<band 3>20m",
        &[("band", "20m")],
        &[(Malformed, "band", Some("20m"))],
    );
    assert_one("<band 3>21m", &[], &[(Malformed, "band", None)]);
    assert_one(
        "<band:9>20m",
        &[("band", "20m")],
        &[(LengthMismatch, "band", Some("20m"))],
    );
    assert_one("<band:9>21m", &[], &[(LengthMismatch, "band", None)]);
}

/// The limit counts characters, not bytes.
// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_value_over_the_limit_becomes_its_first_characters_and_one_at_it_is_taken() {
    for letter in ["a", "é"] {
        let at_limit = letter.repeat(FIELD_MAX);
        assert_kept("comment", &at_limit);
        assert_corrected("comment", &format!("{at_limit}b"), FieldTooLong, &at_limit);
    }
    assert_left_out("band", &"2".repeat(FIELD_MAX + 1), FieldTooLong);
}

// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn control_characters_become_a_blank_or_go() {
    let rows = [
        ("a\r\nb", "a b"),
        ("a\tb", "a b"),
        ("a\rb", "a b"),
        ("a\nb", "a b"),
        ("a\u{1}b", "ab"),
        ("a\u{0}b", "ab"),
        ("a\u{7f}b", "ab"),
        ("a\u{85}b", "ab"),
    ];
    for (value, to) in rows {
        assert_corrected("comment", value, UnsupportedCharacter, to);
    }
    assert_left_out("comment", "\u{1}", UnsupportedCharacter);
    assert_left_out("band", "2\u{1}1m", UnsupportedCharacter);
    // A no-break space is no control character.
    assert_kept("comment", "a\u{a0}b");
}

/// The CoderChoice of 'CL-010-18' on several of them one after the other.
// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn each_of_several_tabs_or_line_ends_becomes_one_blank() {
    let rows = [
        ("a\t\tb", "a  b"),
        ("a\n\nb", "a  b"),
        ("a\r\rb", "a  b"),
        ("a\r\n\r\nb", "a  b"),
        ("a\t\r\nb", "a  b"),
        // Only a line feed directly after the carriage return is one line end with it.
        ("a\n\rb", "a  b"),
        ("a\r\r\nb", "a  b"),
        ("a\t\t\tb", "a   b"),
    ];
    for (value, to) in rows {
        assert_corrected("comment", value, UnsupportedCharacter, to);
    }
}

// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn values_outside_the_limits_are_corrected_where_one_reading_is_clear() {
    let rows = [
        ("band", " 20m ", "20m"),
        ("gridsquare", " JN47", "JN47"),
        ("submode", "FT4 ", "FT4"),
        ("operator", " HB9BLA ", "HB9BLA"),
        ("lotw_qsl_rcvd", " Y", "Y"),
        ("qso_date_off", "2026-12-15", "20261215"),
        ("lotw_qslsdate", "2026/12/15", "20261215"),
        ("qslrdate", "2026.12.15", "20261215"),
        ("eqsl_qslrdate", " 2026-12-15 ", "20261215"),
        ("time_off", "12:15", "1215"),
        ("time_off", "12:15:45", "121545"),
        ("band", "20 m", "20m"),
        ("band", "1.25 cm", "1.25cm"),
        ("gridsquare", "JN47PN12AB", "JN47PN12"),
        ("my_gridsquare", "jn47pn12a", "jn47pn12"),
        ("freq", "14.074 MHz", "14.074"),
        ("freq", "14.074mhz", "14.074"),
        ("freq_rx", "14,074", "14.074"),
        ("freq_rx", " 14,0745 MHZ ", "14.0745"),
        ("tx_pwr", "100 W", "100"),
        ("tx_pwr", "100w", "100"),
        ("tx_pwr", "5,5", "5.5"),
        ("tx_pwr", "5,25 W", "5.25"),
    ];
    for (name, value, to) in rows {
        assert_corrected(name, value, InvalidValue, to);
    }
}

// Factor: faultyField=valueLeftOut, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn values_nearest_to_a_correction_without_a_clear_reading_are_left_out() {
    let rows = [
        ("qso_date_off", "14.12.2026"),
        ("qso_date_off", "2026-1-14"),
        ("qso_date_off", "2026-12/14"),
        ("qso_date_off", "2026 12 14"),
        ("qso_date_off", "2026-02-30"),
        ("qso_date_off", "1929-12-31"),
        ("time_off", "12:1"),
        ("time_off", "12.15"),
        ("time_off", "24:00"),
        ("time_off", "12:15:60"),
        ("band", "20 x"),
        ("band", "20-m"),
        ("gridsquare", "JN47PN1"),
        ("gridsquare", "JN47PNX2AB"),
        ("freq", "14.074 kHz"),
        ("freq", "14.074,5"),
        ("freq", "14,074,5"),
        ("freq", "0,0"),
        ("tx_pwr", "1,500"),
        ("tx_pwr", "1,"),
        ("tx_pwr", "1.5,5"),
        ("tx_pwr", "100 kW"),
        ("lotw_qsl_rcvd", "Yes"),
    ];
    for (name, value) in rows {
        assert_left_out(name, value, InvalidValue);
    }
    // Three digits after the comma of a frequency are no thousands.
    assert_corrected("freq", "14,074", InvalidValue, "14.074");
}

/// Of each two neighbouring faults the first names the value, and the correction of the second is
/// made on what that of the first gave.
// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn of_two_neighbouring_faults_the_first_names_the_value_and_both_are_corrected() {
    let long = "a".repeat(FIELD_MAX + 1);
    let cut = &long[..FIELD_MAX];
    for (tag, code) in [("comment x", Malformed), ("comment:9", LengthMismatch)] {
        assert_one(
            &format!("<{tag}>{long}"),
            &[("comment", cut)],
            &[(code, "comment", Some(cut))],
        );
    }
    // Cut first: the control character counts among the characters kept.
    assert_corrected(
        "comment",
        &format!("a\u{1}{}", &long[2..]),
        FieldTooLong,
        &cut[1..],
    );
    assert_corrected("band", "2\u{1}0 m", UnsupportedCharacter, "20m");
    assert_corrected(
        "qso_date_off",
        "2026-12-15\r\n",
        UnsupportedCharacter,
        "20261215",
    );
    // The third fault after the first.
    assert_one(
        "<freq:2>14,074 MHz",
        &[("freq", "14.074")],
        &[(LengthMismatch, "freq", Some("14.074"))],
    );
}

// ---------------------------------------------------------------------------------------------
// The limits for a file.

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn values_at_the_limits_for_a_file_are_kept_as_they_read() {
    let longest_call = "A1/".repeat(10) + "zz";
    let longest_mode = "M".repeat(32);
    let longest_report = "5".repeat(16);
    let rows: Vec<(&str, &str)> = vec![
        ("operator", "A"),
        ("operator", &longest_call),
        ("operator", "hb9bla/p"),
        ("gridsquare", "JN"),
        ("gridsquare", "jn47"),
        ("gridsquare", "JN47pn"),
        ("my_gridsquare", "RR99XX99"),
        ("my_gridsquare", "aa00aa00"),
        ("submode", "OLIVIA 8/250"),
        ("submode", &longest_mode),
        ("rst_sent", &longest_report),
        ("rst_rcvd", "+5 dB"),
        ("qso_date_off", "19300101"),
        ("qso_date_off", "20240229"),
        ("time_off", "0000"),
        ("time_off", "2359"),
        ("time_off", "235959"),
        ("band", "20M"),
        ("band", "2190m"),
        ("band", "submm"),
        ("prop_mode", "es"),
        ("prop_mode", "TEP"),
        ("freq", "14"),
        ("freq", "0.1375"),
        ("freq_rx", "0.0001"),
        ("tx_pwr", "0.01"),
        ("lotw_qsl_sent", "q"),
        ("lotw_qsl_sent", "I"),
        ("lotw_qsl_rcvd", "R"),
        ("qsl_rcvd", "i"),
        ("eqsl_qsl_rcvd", "v"),
        ("qsl_rcvd_via", "d"),
        ("qsl_rcvd_via", "E"),
    ];
    for (name, value) in rows {
        assert_kept(name, value);
    }
    // The callsign that names the log: read in the log it names.
    for value in ["A", &longest_call] {
        let own = [("station_callsign", value)];
        let file = file(&[record(1, &field(own[0].0, value))]);
        let taken = taken_as(&value.to_uppercase(), file, 1);
        assert_eq!(taken.records, [expected(1, &own)]);
        assert_eq!(taken.faults, []);
    }
}

// Factor: faultyField=valueLeftOut, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn values_just_outside_the_limits_for_a_file_are_left_out() {
    let long_call = "A".repeat(33);
    let long_mode = "M".repeat(33);
    let long_report = "5".repeat(17);
    let rows: Vec<(&str, &str)> = vec![
        ("station_callsign", &long_call),
        ("station_callsign", "HB9_BLA"),
        ("operator", "HB9É"),
        ("gridsquare", "J"),
        ("gridsquare", "JN4"),
        ("gridsquare", "SN47"),
        ("gridsquare", "JNA7"),
        ("my_gridsquare", "JN47P"),
        ("my_gridsquare", "JN47YA"),
        ("my_gridsquare", "JN47PNAB"),
        ("submode", &long_mode),
        ("submode", "OLIVIÄ"),
        ("rst_sent", &long_report),
        ("rst_rcvd", &long_report),
        ("qso_date_off", "19291231"),
        ("qso_date_off", "20230229"),
        ("qso_date_off", "20261301"),
        ("lotw_qslsdate", "2026121"),
        ("lotw_qslrdate", "202612150"),
        ("time_off", "2400"),
        ("time_off", "1260"),
        ("time_off", "121560"),
        ("time_off", "121"),
        ("time_off", "12150"),
        ("band", "21m"),
        ("band", "20"),
        ("prop_mode", "XYZ"),
        ("freq", "0"),
        ("freq", "-14.074"),
        ("freq", "1e3"),
        ("freq", "14.07.4"),
        ("freq_rx", "0.000"),
        ("tx_pwr", "0"),
        ("tx_pwr", "QRP"),
        ("lotw_qsl_sent", "V"),
        ("lotw_qsl_rcvd", "Q"),
        ("qsl_rcvd", "YY"),
        ("eqsl_qsl_rcvd", "1"),
        ("qsl_rcvd_via", "X"),
        ("app_wsjtrust_contact_id", "not-a-uuid"),
        (
            "app_wsjtrust_contact_id",
            "abcdef01-2345-4678-89ab-cdef0123456",
        ),
    ];
    for (name, value) in rows {
        assert_left_out(name, value, InvalidValue);
    }
}

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn fields_without_a_limit_take_any_value_with_the_white_space_around_it() {
    let free = [
        "comment",
        "name",
        "stx",
        "stx_string",
        "srx",
        "srx_string",
        "contest_id",
        "class",
        "arrl_sect",
        "state",
        "sat_name",
        "sat_mode",
    ];
    for name in free {
        for value in [
            "  Zoë < 日本 > ",
            "1234567890123456789012345678901234567890",
        ] {
            assert_kept(name, value);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// A field given more than once.

// Factor: faultyField=valueLeftOut, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn of_a_field_given_more_than_once_the_first_value_with_a_reading_is_taken() {
    let twenty = [("band", "20m")];
    // They differ.
    assert_one(
        "<band:3>20m <band:3>40m",
        &twenty,
        &[(RepeatedField, "band", None)],
    );
    // They differ once the second is corrected.
    assert_one(
        "<band:3>20m <band:4>40 m",
        &twenty,
        &[(RepeatedField, "band", None)],
    );
    // Only the second has a reading.
    assert_one(
        "<band:3>21m <band:3>20m",
        &twenty,
        &[(InvalidValue, "band", None)],
    );
    assert_one(
        "<band:3>21m <band:4>20 m",
        &twenty,
        &[
            (InvalidValue, "band", None),
            (InvalidValue, "band", Some("20m")),
        ],
    );
    // The second has none.
    assert_one(
        "<band:3>20m <band:9>21m",
        &twenty,
        &[(LengthMismatch, "band", None)],
    );
    // Neither has one.
    assert_one(
        "<band:3>21m <band x>22m",
        &[],
        &[(InvalidValue, "band", None), (Malformed, "band", None)],
    );
    // Three, the last another once more.
    assert_one(
        "<band:3>20m <band:3>21m <band:3>40m",
        &twenty,
        &[(InvalidValue, "band", None), (RepeatedField, "band", None)],
    );
}

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn values_of_one_field_that_read_the_same_have_no_entry_of_a_repeated_field() {
    let twenty = [("band", "20m")];
    assert_one("<band:3>20m <band:3>20m", &twenty, &[]);
    assert_one("<band:3>20m <band:4>20 m", &twenty, &[]);
    assert_one(
        "<band:4>20 m <band:3>20m",
        &twenty,
        &[(InvalidValue, "band", Some("20m"))],
    );
}

/// The CoderChoice of 'CL-010-18' on when two values read differently.
// Factor: faultyField=valueLeftOut, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn values_of_one_field_that_differ_in_letter_case_alone_read_differently() {
    let rows = [
        ("<band:3>20M <band:3>20m", "20M"),
        ("<band:3>20m <band:3>20M", "20m"),
        // The second differs once it is corrected.
        ("<band:3>20M <band:4>20 m", "20M"),
    ];
    for (text, band) in rows {
        assert_one(text, &[("band", band)], &[(RepeatedField, "band", None)]);
    }
}

// Factor: idGiven=upperCaseUUID, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn an_id_given_again_in_the_other_letter_case_reads_the_same() {
    let name = "app_wsjtrust_contact_id";
    let lower = "abcdef01-2345-4678-89ab-cdef01234567";
    let upper = lower.to_uppercase();
    for (first, second) in [(lower, upper.as_str()), (upper.as_str(), lower)] {
        let text = format!("{} {}", field(name, first), field(name, second));
        assert_one(&text, &[(name, lower)], &[]);
    }
}

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn an_empty_value_counts_as_none() {
    assert_one("<band:0>", &[], &[]);
    // Empty by its length, with a comment after it.
    assert_one("<band:0> unknown", &[], &[]);
    assert_one("<lotw_qsl_sent:0>", &[("lotw_qsl_sent", "N")], &[]);
    for text in ["<band:0> <band:3>20m", "<band:3>20m <band:0>"] {
        assert_one(text, &[("band", "20m")], &[]);
    }
}

/// A record whose id cannot be read gets a new one, which `assert_left_out` has checked.
// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn an_id_with_white_space_around_it_is_the_id() {
    assert_corrected(
        "app_wsjtrust_contact_id",
        &format!(" {} ", uuid(5)),
        InvalidValue,
        &uuid(5),
    );
}

// ---------------------------------------------------------------------------------------------
// The four that define a QSO.

/// Each of the four with a value that cannot be read, and that value.
const UNREADABLE: [(&str, &str); 4] = [
    ("call", "DL1_XYZ"),
    ("qso_date", "20260230"),
    ("time_on", "2400"),
    ("mode", "FTÉ"),
];

/// A file whose second QSO has this text in place of one of its four.
fn second_where(name: &str, text: &str) -> String {
    file(&[
        record(1, ""),
        format!("{} <eor>\n", four_where(2, name, text)),
        record(3, ""),
    ])
}

/// The fault of the second QSO in one of its four. Its call and date are those of the QSO, but
/// where that is the one that cannot be read: then `given`, what the file gives of it.
fn fault_of(code: ADIFaultKind, name: &str, given: Option<&str>) -> ADIFault {
    let mut fault = entry(2, code, name, None);
    match name {
        "call" => fault.call = given.map(String::from),
        "qso_date" => fault.qso_date = given.map(String::from),
        _ => {}
    }
    fault
}

// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn one_of_the_four_is_corrected_as_any_other_field() {
    let rows = [
        ("call", "<call:8> DL2XYZ ", InvalidValue, call(2)),
        ("call", "<call 6>DL2XYZ", Malformed, call(2)),
        ("call", "<call:9>DL2XYZ", LengthMismatch, call(2)),
        ("call", "<call:7>DL2\u{1}XYZ", UnsupportedCharacter, call(2)),
        (
            "qso_date",
            "<qso_date:10>2026-12-14",
            InvalidValue,
            DATE.into(),
        ),
        ("time_on", "<time_on:8>12:20:00", InvalidValue, time(2)),
        ("mode", "<mode:4> FT8", InvalidValue, "FT8".into()),
    ];
    for (name, text, code, to) in rows {
        let taken = taken(second_where(name, text), 3);
        let as_ever = [1, 2, 3].map(|n| expected(n, &[]));
        assert_eq!(taken.records, as_ever, "{text}");
        assert_eq!(taken.faults, [entry(2, code, name, Some(&to))], "{text}");
    }
}

// Factor: faultyField=qsoUnreadable, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn a_qso_without_one_of_the_four_refuses_the_file() {
    for (name, value) in UNREADABLE {
        for empty in [String::new(), field(name, "")] {
            assert_eq!(
                unreadable(second_where(name, &empty)),
                fault_of(MissingRequiredField, name, None),
                "{name} missing: '{empty}'"
            );
        }
        assert_eq!(
            unreadable(second_where(name, &field(name, value))),
            fault_of(InvalidValue, name, Some(value)),
            "{name} unreadable"
        );
    }
}

/// Also with the same value, so that two QSOs run together never become one.
// Factor: faultyField=qsoUnreadable, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn one_of_the_four_given_twice_refuses_the_file() {
    let good = [
        ("call", call(2), call(7)),
        ("qso_date", DATE.into(), "20261215".into()),
        ("time_on", time(2), time(7)),
        ("mode", "FT8".into(), "CW".into()),
    ];
    for (name, value, other) in good {
        let one = field(name, &value);
        for second in [&value, &other] {
            let twice = format!("{one} {}", field(name, second));
            assert_eq!(
                unreadable(second_where(name, &twice)),
                fault_of(RepeatedField, name, Some(&value)),
                "{twice}"
            );
        }
        // An empty one beside it counts as none.
        let beside_empty = format!("{} {one}", field(name, ""));
        assert_eq!(taken(second_where(name, &beside_empty), 3).faults, []);
    }
}

/// Of two values the first without a reading names the fault, wherever it stands.
// Factor: faultyField=qsoUnreadable, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn a_value_of_the_four_without_a_reading_is_named_before_the_repeated_field() {
    let (good, bad) = (field("time_on", &time(2)), field("time_on", "2400"));
    for text in [
        format!("{good} {bad}"),
        format!("{bad} {good}"),
        format!("{bad} <time_on x>99"),
    ] {
        assert_eq!(
            unreadable(second_where("time_on", &text)),
            fault_of(InvalidValue, "time_on", None),
            "{text}"
        );
    }
    let malformed_first = format!("<time_on x>99 {bad}");
    assert_eq!(
        unreadable(second_where("time_on", &malformed_first)),
        fault_of(Malformed, "time_on", None)
    );
}

// Factor: faultyField=qsoUnreadable, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn a_lost_end_tag_never_makes_one_qso_of_two() {
    for (second, what) in [(2, "another QSO"), (1, "the same four")] {
        let f = file(&[format!("{}\n{}", four(1), record(second, ""))]);
        assert_eq!(
            unreadable(f),
            entry(1, RepeatedField, "call", None),
            "{what}"
        );
    }
}

/// The four are named in their order, not in that of the file, and the first record in the file
/// comes before one with an earlier of the four.
// Factor: faultyField=qsoUnreadable, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn of_several_faults_the_first_record_and_in_it_the_first_of_the_four_is_named() {
    let order = ["call", "qso_date", "time_on", "mode"];
    for (at, name) in order.iter().enumerate() {
        // From this one of the four on each is unreadable, written in the order turned round.
        let mut text: Vec<String> = Vec::new();
        for (later, (field_name, value)) in UNREADABLE.iter().enumerate() {
            let good = [call(1), DATE.into(), time(1), "FT8".into()][later].clone();
            let value = if later < at { good } else { value.to_string() };
            text.insert(0, field(field_name, &value));
        }
        let first = format!("{} <eor>\n", text.join(" "));
        let second = format!("{} <eor>\n", four_where(2, "call", ""));
        let fault = unreadable(file(&[first, second]));
        assert_eq!(
            (fault.record_index, fault.field.as_str(), fault.code),
            (1, *name, InvalidValue)
        );
    }
}

/// Before the fault of the four stand a value left out and one corrected: the refusal names
/// neither.
// Factor: faultyField=qsoUnreadable, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn the_refusal_names_the_qso_as_its_call_and_date_read() {
    let second = format!(
        "<band:3>21m <call:7>DL2XYZ\t<qso_date:10>2026-12-14 {} <eor>\n",
        field("time_on", &time(2))
    );
    assert_eq!(
        unreadable(file(&[record(1, "<tx_pwr:1>0"), second])),
        fault_of(MissingRequiredField, "mode", None)
    );
}

// Factor: faultyField=qsoUnreadable, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_call_or_a_date_that_cannot_be_read_is_given_with_at_most_32_characters() {
    let long_call = "A".repeat(33);
    assert_eq!(
        unreadable(second_where("call", &field("call", &long_call))),
        fault_of(InvalidValue, "call", Some(&long_call[..32]))
    );
    let long_date = "é".repeat(33);
    assert_eq!(
        unreadable(second_where("qso_date", &field("qso_date", &long_date))),
        fault_of(InvalidValue, "qso_date", Some(&"é".repeat(32)))
    );
}

/// The faults of the four that no correction repairs.
// Factor: faultyField=qsoUnreadable, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn each_fault_of_the_four_that_stays_refuses_the_file() {
    let too_long = field("mode", &"M".repeat(FIELD_MAX + 1));
    let rows = [
        ("<mode x>FTÉ", Malformed),
        ("<mode:x>", Malformed),
        ("<mode:2>FTÉ", LengthMismatch),
        (too_long.as_str(), FieldTooLong),
        ("<mode:1>\u{1}", UnsupportedCharacter),
    ];
    for (text, code) in rows {
        assert_eq!(
            unreadable(second_where("mode", text)),
            fault_of(code, "mode", None),
            "{text:.40}"
        );
    }
}
