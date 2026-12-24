//! TC-011-002 'An ADIF file taken into the shack log' ('CL-010-18'): how a file is read - its
//! encoding, its tags, the count of a length, headers and records, the programid and LoTW's
//! report, and the files that are refused as notADIF and cutOff. The base run and the other runs
//! stand in tc_011_002_log_import.rs.

mod support;

use support::adif::field;
use support::import::*;
use wsjt_rust_shacklog::ADIFaultKind::*;
use wsjt_rust_shacklog::*;

// ---------------------------------------------------------------------------------------------
// The encoding.

/// One byte that is not UTF-8, far from the letters, makes the whole file Windows-1252: each
/// letter written in UTF-8 reads as two.
// Factor: fileForm=windows1252, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn one_byte_that_is_not_utf_8_makes_the_whole_file_windows_1252() {
    let f = file(&[record(1, "<name:7>Zürich"), record(2, "")]);
    let mut bytes = f.replacen("A log", "A log ?", 1).into_bytes();
    let at = bytes.iter().position(|b| *b == b'?').expect("the mark");
    bytes[at] = 0xE9;
    let taken = taken(bytes, 2);
    assert_eq!(
        taken.records,
        [expected(1, &[("name", "ZÃ¼rich")]), expected(2, &[])]
    );
    assert_eq!(taken.faults, []);
}

/// Byte 81 is a control character in a value, and text like any other outside one.
// Factor: fileForm=windows1252, faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_byte_windows_1252_does_not_define_is_a_control_character() {
    let f = file(&[record(1, "<name:7>Z\u{81}ürich a\u{81}b <comment:3>tnx")]);
    let taken = taken(windows_1252(&f), 1);
    assert_eq!(
        taken.records,
        [expected(1, &[("name", "Zürich"), ("comment", "tnx")])]
    );
    assert_eq!(
        taken.faults,
        [entry(1, UnsupportedCharacter, "name", Some("Zürich"))]
    );
}

// ---------------------------------------------------------------------------------------------
// The count of a length.

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_length_counts_bytes_or_characters_whichever_applies_first() {
    let rows = [
        // 1: bytes; by characters the blank would be the value's too.
        ("<name:7>Zürich", "Zürich"),
        // 2: characters.
        ("<name:6>Zürich", "Zürich"),
        // 3: bytes, a comment after the value.
        ("<name:7>Zürich // QTH", "Zürich"),
        // 4: characters, a comment after the value.
        ("<name:6>Zürich // QTH", "Zürich"),
        // 2 before 3: by bytes "üü" with the comment "b".
        ("<name:4>üü b", "üü b"),
        // 3 before 4: by characters "üü b" with the comment "c".
        ("<name:4>üü b c", "üü"),
        // Nothing stands between the value and the next tag.
        ("<name:8>Zürich", "Zürich "),
        ("<name:003>Bob", "Bob"),
    ];
    for (text, name) in rows {
        assert_one(text, &[("name", name)], &[]);
    }
}

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn what_stands_inside_a_value_is_no_tag() {
    assert_one(
        "<comment:15>tnx <name:3>Bob",
        &[("comment", "tnx <name:3>Bob")],
        &[],
    );
    // Neither is what stands in the value of a field ShackLogRecord does not name.
    assert_one(
        "<app_other:11><name:3>Bob <comment:3>tnx",
        &[("comment", "tnx")],
        &[],
    );
}

/// With a comment after it a value holds no field's tag, by either count.
// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_value_with_a_comment_after_it_swallows_no_field() {
    for text in ["tnx", "tnß"] {
        assert_one(
            &format!("<comment:15>{text} <name:3>Bob more"),
            &[("comment", text), ("name", "Bob")],
            &[(LengthMismatch, "comment", Some(text))],
        );
    }
}

// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_length_that_fits_by_no_count_gives_the_text_up_to_the_next_tag() {
    let rows = [
        // The text goes on directly after the counted value.
        ("<name:3>Bob, Zürich", "Bob, Zürich"),
        ("<name:0>Bob", "Bob"),
        // By bytes it ends inside a character.
        ("<name:2>Zürich", "Zürich"),
        ("<name:9>Zürich", "Zürich"),
        // Beyond the end of the file, and beyond any number a program counts with.
        ("<name:999>Bob", "Bob"),
        ("<name:99999999999999999999999999>Bob", "Bob"),
    ];
    for (text, name) in rows {
        assert_one(
            text,
            &[("name", name)],
            &[(LengthMismatch, "name", Some(name))],
        );
    }
}

/// The length would take in the end of its QSO and all of the next but its own end.
// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn no_value_swallows_an_end_tag_and_the_qso_after_it() {
    let swallowed = format!("tnx <eor>\n{}", four(2));
    let f = file(&[format!(
        "{} <comment:{}>{swallowed} <eor>\n",
        four(1),
        swallowed.len()
    )]);
    let taken = taken(f, 2);
    assert_eq!(
        taken.records,
        [expected(1, &[("comment", "tnx")]), expected(2, &[])]
    );
    assert_eq!(
        taken.faults,
        [entry(1, LengthMismatch, "comment", Some("tnx"))]
    );
}

/// The shack log's own export counts characters alone, and a value of it may hold an end tag.
// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn under_wsjtrust_a_length_counts_characters_and_a_value_may_hold_an_end_tag() {
    let own = "WSJTRUST";
    assert_one_by(own, "<comment:7>a <eor>", &[("comment", "a <eor>")], &[]);
    // By characters the blank belongs to the value.
    assert_one_by(own, "<name:7>Zürich", &[("name", "Zürich ")], &[]);
    assert_one_by(own, "<name:6>Zürich // QTH", &[("name", "Zürich")], &[]);
    // By bytes it would be the name with a comment.
    let whole = "Zürich // QTH";
    assert_one_by(
        own,
        &format!("<name:7>{whole}"),
        &[("name", whole)],
        &[(LengthMismatch, "name", Some(whole))],
    );
}

// Factor: importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn under_another_programid_a_value_holds_no_end_tag() {
    assert_one(
        "<comment:7>a <eor>",
        &[("comment", "a")],
        &[(LengthMismatch, "comment", Some("a"))],
    );
    // What is left after that end tag is a record of its own, without the four.
    let f = file(&[record(1, "<comment:9>a <eor> b")]);
    assert_eq!(unreadable(f), missing_everything(2));
}

/// The CoderChoice of 'CL-010-18' on the letter case of WSJTRUST: in any other a file is read as
/// that of another log program, by bytes first and with no end tag in a value.
// Factor: importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn wsjtrust_in_other_letters_than_capitals_is_another_programid() {
    for programid in ["wsjtrust", "WsjtRust", "WSJTRUSt"] {
        assert_one_by(programid, "<name:7>Zürich", &[("name", "Zürich")], &[]);
        assert_one_by(
            programid,
            "<comment:7>a <eor>",
            &[("comment", "a")],
            &[(LengthMismatch, "comment", Some("a"))],
        );
    }
}

/// The fault of the nth record, in which nothing but text stands.
fn missing_everything(n: usize) -> ADIFault {
    ADIFault {
        call: None,
        qso_date: None,
        ..entry(n, MissingRequiredField, "call", None)
    }
}

// ---------------------------------------------------------------------------------------------
// The tags.

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_tag_has_blanks_round_its_name_either_case_and_a_type_indicator() {
    for tag in ["name :3", " name:3", "  NAME  :3", "Name:3:S", "nAmE:3:m"] {
        assert_one(&format!("<{tag}>Bob"), &[("name", "Bob")], &[]);
    }
    let f = file(&[record(1, ""), record(2, "")]);
    let f = f.replace("<eor>", "<EoR>").replace("<eoh>", "<EOH>");
    assert_eq!(taken(f, 2).records, [expected(1, &[]), expected(2, &[])]);
}

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_stray_less_than_sign_is_text() {
    for between in ["a < b", "a <", "<", "a << b <", "<<"] {
        assert_one(
            &format!("<comment:3>tnx {between} <name:3>Bob"),
            &[("comment", "tnx"), ("name", "Bob")],
            &[],
        );
    }
}

// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_malformed_tag_gives_its_field_the_text_after_it() {
    let tags = [
        "name 3",
        "name:x",
        "name:",
        "name :",
        "name:-3",
        "name: 3",
        "name:3 ",
        "name:3:",
        "name:3:SS",
        "name:3:5",
        "name,x:3",
        "NAME 3",
        " name 3",
    ];
    for tag in tags {
        assert_one(
            &format!("<{tag}> Bob  <comment:3>tnx"),
            &[("name", "Bob"), ("comment", "tnx")],
            &[(Malformed, "name", Some("Bob"))],
        );
    }
    // The field is the whole name, not the shorter one it begins with.
    assert_one(
        "<qsl_rcvd_via x>B",
        &[("qsl_rcvd_via", "B")],
        &[(Malformed, "qsl_rcvd_via", Some("B"))],
    );
}

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn what_names_no_field_of_the_record_is_text() {
    let tags = [
        "name",
        "/name",
        "name_x 3",
        "names:x",
        "name5 3",
        "app_other 3",
        "app_other:x",
        "APP_LoTW_EOF",
        "",
    ];
    for tag in tags {
        assert_one(
            &format!("<{tag}>Bob <comment:3>tnx"),
            &[("comment", "tnx")],
            &[],
        );
    }
}

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_faulty_field_the_record_does_not_name_is_ignored() {
    let long = "a".repeat(log_limits::FIELD_CHARACTERS_MAX + 1);
    let fields = [
        "<my_rig:2>IC-7300".to_string(),
        "<my_rig:x>IC-7300".to_string(),
        "<my_rig:7>IC\u{1}7300".to_string(),
        "<my_rig:1>a <my_rig:1>b".to_string(),
        field("notes", &long),
    ];
    for unnamed in fields {
        assert_one(
            &format!("{unnamed} <comment:3>tnx"),
            &[("comment", "tnx")],
            &[],
        );
    }
}

// Factor: idGiven=upperCaseUUID, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn every_field_the_record_names_is_taken() {
    let text: Vec<String> = OTHER_FIELDS
        .iter()
        .map(|(name, value)| match *name {
            "app_wsjtrust_contact_id" => field(name, &value.to_uppercase()),
            _ => field(name, value),
        })
        .collect();
    assert_one(&text.join(" "), &OTHER_FIELDS, &[]);
    let whole = expected(1, &OTHER_FIELDS);
    let given = support::adif::fields_of(&whole);
    assert_eq!(given.len(), OTHER_FIELDS.len() + 4);
    assert!(given.iter().all(|(_, value)| value.is_some()), "every one");
}

// ---------------------------------------------------------------------------------------------
// Headers and records.

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_file_is_read_with_each_form_of_a_header_and_without_one() {
    let long = "a".repeat(log_limits::FIELD_CHARACTERS_MAX + 1);
    let headers = [
        String::new(),
        "\n".into(),
        "<eoh>".into(),
        "a header without a field\n<eoh>".into(),
        // It begins with a tag.
        "<adif_ver:5>3.1.4 <eoh>".into(),
        // Faulty fields of a header have no entry.
        "<name:9>Bob\n<comment x>tnx <band:3>21m <mode:0>\n<eoh>".into(),
        format!("{} <eoh>", field("comment", &long)),
        // The value of a field of the header holds what looks like a QSO.
        "<notes:14><call:6>DL1XYZ\n<eoh>".into(),
        // Two headers, one behind the other.
        "one <eoh> two <eoh>".into(),
        // Nothing but white space ends no record.
        "<eoh> <eor>\r\n\t<EOR>".into(),
    ];
    for header in headers {
        let f = format!("{header}{}", record(1, "<name:3>Bob"));
        let taken = taken(f, 1);
        assert_eq!(
            taken.records,
            [expected(1, &[("name", "Bob")])],
            "{header:.60}"
        );
        assert_eq!(taken.faults, [], "{header:.60}");
    }
}

/// The number of a record counts through the whole file, over its headers.
// Factor: faultyField=corrected, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn joined_files_are_one_file_and_their_records_are_counted_on() {
    let f = format!(
        "{} {}",
        file(&[record(1, ""), record(2, "")]),
        file(&[record(3, "<band:4>20 m")])
    );
    let taken = taken(f, 3);
    assert_eq!(
        taken.records,
        [
            expected(1, &[]),
            expected(2, &[]),
            expected(3, &[("band", "20m")])
        ]
    );
    assert_eq!(taken.faults, [entry(3, InvalidValue, "band", Some("20m"))]);
}

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn text_outside_values_is_a_comment_whatever_characters_it_has() {
    let f = file(&[
        format!("stray \u{1}\u{a0}é {}", record(1, "")),
        format!("\u{a0}\n{}", record(2, "")),
    ]);
    for end in ["", "bye", "<APP_LoTW_EOF>\n", "<call> a < b > c", "\u{1a}"] {
        let taken = taken(format!("{f}{end}"), 2);
        assert_eq!(taken.records, [expected(1, &[]), expected(2, &[])], "{end}");
        assert_eq!(taken.faults, [], "{end}");
    }
}

// Factor: importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_file_without_a_record_is_taken_with_every_count_0() {
    for f in [
        "<eoh>",
        "a header\n<eoh>\n",
        "<eor>",
        "a\n<eoh>\n<eor>\n <eor>",
    ] {
        let mut b = support::Bench::keeping(&[support::adif::qso(1)]);
        let result = result_of(&b.import(f.as_bytes()), 0);
        assert_eq!((result.confirmed, result.faults), (0, Vec::new()), "{f}");
        assert_eq!(b.records().len(), 1, "{f}");
    }
}

// Factor: faultyField=qsoUnreadable, importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn an_end_tag_after_text_alone_ends_a_record_without_a_qso() {
    let f = file(&[record(1, ""), "stray <eor>\n".into(), record(3, "")]);
    assert_eq!(unreadable(f), missing_everything(2));
}

// ---------------------------------------------------------------------------------------------
// The programid and LoTW's report.

/// The fields a record without a value of 'lotw_qsl_sent' and with 'qsl_rcvd' Y and its date gets
/// in LoTW's report, and in any other file.
const CONFIRMED: &str = "<qsl_rcvd:1>Y <qslrdate:8>20261215";
const BY_LOTW: [(&str, &str); 3] = [
    ("lotw_qsl_sent", "Y"),
    ("lotw_qsl_rcvd", "Y"),
    ("lotw_qslrdate", "20261215"),
];
const BY_CARD: [(&str, &str); 3] = [
    ("lotw_qsl_sent", "N"),
    ("qsl_rcvd", "Y"),
    ("qslrdate", "20261215"),
];

/// Each record of the file, in its order, is read as one of LoTW's report or not.
#[track_caller]
fn assert_read_by_lotw(f: &str, by_lotw: &[bool]) {
    let taken = taken(f, by_lotw.len());
    let expected: Vec<_> = by_lotw
        .iter()
        .enumerate()
        .map(|(at, lotw)| expected(at + 1, if *lotw { &BY_LOTW } else { &BY_CARD }))
        .collect();
    assert_eq!(taken.records, expected, "{f}");
    assert_eq!(taken.faults, [], "{f}");
}

// Factor: fileForm=lotwReport, importContent=newRecords
// Proves: TC-011-002-P
#[test]
fn a_new_record_of_lotws_report_is_sent_to_lotw_and_confirmed_by_it() {
    for programid in ["LoTW", "LOTW", "lotw"] {
        assert_read_by_lotw(&file_by(programid, &[record(1, CONFIRMED)]), &[true]);
    }
    for programid in ["OTHER LOG", "LoTW2", "WSJTRUST", ""] {
        assert_read_by_lotw(&file_by(programid, &[record(1, CONFIRMED)]), &[false]);
    }
}

// Factor: fileForm=lotwReport, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_status_of_the_upload_that_lotws_report_gives_is_kept_and_a_faulty_one_becomes_y() {
    for (status, kept) in [("N", "N"), ("R", "R"), ("", "Y")] {
        let text = field("lotw_qsl_sent", status);
        assert_one_by("LoTW", &text, &[("lotw_qsl_sent", kept)], &[]);
    }
    let faulty = [(InvalidValue, "lotw_qsl_sent", None)];
    let text = "<lotw_qsl_sent:1>X";
    assert_one_by("LoTW", text, &[("lotw_qsl_sent", "Y")], &faulty);
    assert_one(text, &[("lotw_qsl_sent", "N")], &faulty);
}

/// In LoTW's report the two names are one field, and an entry has the name of ShackLogRecord.
// Factor: fileForm=lotwReport, faultyField=valueLeftOut, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn qsl_rcvd_and_lotw_qsl_rcvd_are_one_field_of_lotws_report_alone() {
    let sent = ("lotw_qsl_sent", "Y");
    let differ = "<qsl_rcvd:1>Y <lotw_qsl_rcvd:1>N";
    assert_one_by(
        "LoTW",
        differ,
        &[sent, ("lotw_qsl_rcvd", "Y")],
        &[(RepeatedField, "lotw_qsl_rcvd", None)],
    );
    let dates = "<lotw_qslrdate:8>20261215 <qslrdate:8>20261216";
    assert_one_by(
        "LoTW",
        dates,
        &[sent, ("lotw_qslrdate", "20261215")],
        &[(RepeatedField, "lotw_qslrdate", None)],
    );
    let same = "<qsl_rcvd:1>Y <lotw_qsl_rcvd:1>Y";
    assert_one_by("LoTW", same, &[sent, ("lotw_qsl_rcvd", "Y")], &[]);
    assert_one_by(
        "LoTW",
        "<qsl_rcvd:1>X <qslrdate:10>2026-12-15",
        &[sent, ("lotw_qslrdate", "20261215")],
        &[
            (InvalidValue, "lotw_qsl_rcvd", None),
            (InvalidValue, "lotw_qslrdate", Some("20261215")),
        ],
    );
    assert_one(differ, &[("qsl_rcvd", "Y"), ("lotw_qsl_rcvd", "N")], &[]);
}

// Factor: fileForm=lotwReport, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_programid_counts_for_the_records_up_to_the_next_header() {
    let part = |programid: &str, n: usize| file_by(programid, &[record(n, CONFIRMED)]);
    let without = |n: usize| format!("A log <eoh>\n{}", record(n, CONFIRMED));
    let joined = [part("LoTW", 1), part("OTHER LOG", 2), without(3)].concat();
    assert_read_by_lotw(&joined, &[true, false, false]);
    let joined = [part("OTHER LOG", 1), part("LoTW", 2)].concat();
    assert_read_by_lotw(&joined, &[false, true]);
    let joined = [part("LoTW", 1), without(2)].concat();
    assert_read_by_lotw(&joined, &[true, false]);
}

// Factor: fileForm=lotwReport, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn the_first_programid_of_a_header_counts_also_an_empty_or_a_faulty_one() {
    let headers = [
        ("<programid:4>LoTW <programid:5>OTHER", true),
        ("<programid:5>OTHER <programid:4>LoTW", false),
        ("<programid:0> <programid:4>LoTW", false),
        ("<programid:2>OTHER <programid:4>LoTW", false),
    ];
    for (header, lotw) in headers {
        let f = format!("{header}\n<eoh>\n{}", record(1, CONFIRMED));
        assert_read_by_lotw(&f, &[lotw]);
    }
}

/// The CoderChoice of 'CL-010-18' on a faulty programid: corrections 1 to 3 give its value; white
/// space that a count gives stays.
// Factor: fileForm=lotwReport, importContent=newRecords
// Proves: TC-011-002-E
#[test]
fn a_faulty_programid_has_the_value_its_corrections_give_it() {
    let headers = [
        ("<programid:3>LoTW", true),
        ("<programid:5>Lo\u{1}TW", true),
        ("<programid:5> LoTW", false),
        ("<programid:5>LoTW ", false),
    ];
    for (header, lotw) in headers {
        let f = format!("{header}<eoh>\n{}", record(1, CONFIRMED));
        assert_read_by_lotw(&f, &[lotw]);
    }
}

// Factor: importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn a_programid_outside_a_header_makes_no_report_of_lotw() {
    let in_record = record(1, &format!("<programid:4>LoTW {CONFIRMED}"));
    let after = record(2, CONFIRMED);
    assert_read_by_lotw(&file(&[in_record, after]), &[false, false]);
    // A file without "<eoh>" has no header.
    let f = format!("<programid:4>LoTW {}", record(1, CONFIRMED));
    assert_read_by_lotw(&f, &[false]);
}

// ---------------------------------------------------------------------------------------------
// The files refused whole.

// Factor: importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn a_file_with_neither_end_tag_is_no_adif() {
    let files = [
        String::new(),
        "\u{feff}".into(),
        " \r\n".into(),
        "a letter to a friend".into(),
        "<eoh".into(),
        "<eorx> <eo r>".into(),
        // A field's tag alone makes no ADIF file, and its last QSO is not what is named.
        four(1),
    ];
    for f in files {
        assert_eq!(refusal(&f), ImportRefusalReason::NotADIF, "{f}");
    }
}

// Factor: importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn a_file_whose_end_lacks_an_end_tag_is_cut_off() {
    let whole = file(&[record(1, ""), record(2, "")]);
    let ends = [
        four(3),
        "<comment:3>tnx".into(),
        "<app_other:1>x".into(),
        "<call 6>DL3XYZ".into(),
        "<call:0>".into(),
        "<".into(),
        "a < b".into(),
        "<eor".into(),
        "<call:6".into(),
    ];
    for end in ends {
        assert_eq!(
            refusal(format!("{whole}{end}")),
            ImportRefusalReason::CutOff,
            "{end}"
        );
    }
    // The same without any record: the header alone has its end.
    assert_eq!(
        refusal(format!("a <eoh> {}", four(1))),
        ImportRefusalReason::CutOff
    );
}

// Factor: importContent=newRecords
// Proves: TC-011-002-N
#[test]
fn a_qso_before_the_end_of_a_header_is_cut_off() {
    let four_fields = [
        "<call:6>DL1XYZ",
        "<QSO_DATE:8>20261214",
        "<time_on:4>1200",
        "<mode:3>FT8",
        // A faulty value of one of the four is one that is not empty too.
        "<mode:9>FT8",
        "<call 6>DL1XYZ",
    ];
    for field in four_fields {
        let first = format!("a header {field}\n<eoh>\n{}", record(1, ""));
        assert_eq!(refusal(first), ImportRefusalReason::CutOff, "{field}");
        // The last QSO of the first of two joined files has lost its end.
        let joined = format!(
            "{} {field}\n{}",
            file(&[record(1, "")]),
            file(&[record(2, "")])
        );
        assert_eq!(refusal(joined), ImportRefusalReason::CutOff, "{field}");
    }
}
