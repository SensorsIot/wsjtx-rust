use super::ADIFaultKind::{
    InvalidValue, LengthMismatch, Malformed, MissingRequiredField, RepeatedField,
};
use super::*;

/// The four of a QSO.
const FOUR: &str = "<call:6>DL1ABC <qso_date:8>20240101 <time_on:4>1200 <mode:3>FT8 ";

fn taken(text: &str) -> ImportFile {
    read(text.as_bytes()).unwrap_or_else(|reason| panic!("{reason:?}: {text}"))
}

/// The entries of a file as code, record, field and value taken.
fn entries(file: &ImportFile) -> Vec<(ADIFaultKind, usize, &str, Option<&str>)> {
    file.faults
        .iter()
        .map(|f| {
            let taken_value = f.taken_value.as_deref();
            (f.code, f.record_index, f.field.as_str(), taken_value)
        })
        .collect()
}

fn unreadable(text: &str) -> ADIFault {
    match read(text.as_bytes()) {
        Err(ImportRefusalReason::QsoUnreadable(fault)) => fault,
        other => panic!("{other:?}: {text}"),
    }
}

#[test]
fn a_record_has_the_fields_named_and_no_other() {
    let file = taken(&format!(
        "Log <eoh>{FOUR}and a comment <app_x:99>y <name:5>Jürg <comment:0><eor> <APP_LoTW_EOF>"
    ));
    assert_eq!(file.faults, []);
    let record = &file.records[0];
    assert_eq!(
        (record.call.as_str(), record.mode.as_str()),
        ("DL1ABC", "FT8")
    );
    assert_eq!(record.name.as_deref(), Some("Jürg"));
    assert_eq!(record.comment, None);
    assert_eq!(record.lotw_qsl_sent, "N");
    assert_eq!(record.app_wsjtrust_contact_id, "");
}

#[test]
fn a_file_without_its_ends_is_refused() {
    let refusal = |text: String| read(text.as_bytes()).unwrap_err();
    for text in ["", "text", FOUR, "<eor", "<call>"] {
        assert_eq!(refusal(text.into()), ImportRefusalReason::NotADIF, "{text}");
    }
    for text in [
        format!("{FOUR}<eor>{FOUR}"),
        format!("{FOUR}<eor><app_x:1>y"),
        format!("{FOUR}<eor><call 6>"),
        format!("{FOUR}<eor> text <"),
        format!("{FOUR}<eoh>"),
        format!("<eoh>{FOUR}<eoh>{FOUR}<eor>"),
        format!("<mode 3>FT8<eoh>{FOUR}<eor>"),
        format!("<call:6>DL_ABC <eor>{FOUR}"),
    ] {
        assert_eq!(refusal(text.clone()), ImportRefusalReason::CutOff, "{text}");
    }
    for text in [
        format!("{FOUR}<eor> text > <b>"),
        format!("<call:0><eoh>{FOUR}<eor>"),
    ] {
        assert_eq!(taken(&text).records.len(), 1, "{text}");
    }
    assert_eq!(taken("Log <eoh>\n<eor> <EOR>"), ImportFile::default());
}

#[test]
fn a_qso_whose_four_do_not_read_once_is_named() {
    let no_date = "<call:6>DL1ABC <time_on:4>1200 <mode:3>FT8 ";
    for (record, code, field) in [
        (format!("{no_date}<eor>"), MissingRequiredField, "qso_date"),
        (
            format!("{no_date}<qso_date:0><eor>"),
            MissingRequiredField,
            "qso_date",
        ),
        (
            format!("{no_date}<qso_date:3>202 <eor>"),
            InvalidValue,
            "qso_date",
        ),
        (
            format!("{no_date}<qso_date:9>202 <eor>"),
            LengthMismatch,
            "qso_date",
        ),
        (
            format!("{no_date}<qso_date>202 <eor>"),
            MissingRequiredField,
            "qso_date",
        ),
        (
            format!("{no_date}<qso_date:>202 <eor>"),
            Malformed,
            "qso_date",
        ),
        (format!("{FOUR}<mode:3>FT8 <eor>"), RepeatedField, "mode"),
        (format!("{FOUR}{FOUR}<eor>"), RepeatedField, "call"),
        (
            format!("{FOUR}<call:1>_ <mode:3>FT8 <eor>"),
            InvalidValue,
            "call",
        ),
        ("text <eor>".into(), MissingRequiredField, "call"),
    ] {
        let fault = unreadable(&format!("{FOUR}<eor>{record}{no_date}<eor>"));
        assert_eq!(
            (fault.code, fault.record_index, fault.field.as_str()),
            (code, 2, field),
            "{record}"
        );
        assert_eq!(fault.taken_value, None);
    }
}

#[test]
fn an_entry_names_the_call_and_the_date_as_read_or_as_given() {
    let fault = unreadable("<call:7> DL1ABC <qso_date:4>2024 <eor>");
    assert_eq!(fault.call.as_deref(), Some("DL1ABC"));
    assert_eq!(fault.qso_date.as_deref(), Some("2024"));
    let long = "Ä".repeat(33);
    let fault = unreadable(&format!("<call:33>{long} <eor>"));
    assert_eq!(fault.call, Some("Ä".repeat(32)));
    assert_eq!(fault.qso_date, None);
}

#[test]
fn of_another_field_the_first_value_with_a_reading_is_taken() {
    let file = taken(&format!(
        "{FOUR}<band:3>21m <band:4>20 m <band:3>20m <band:3>40m <band:0><band 3>x <eor>"
    ));
    assert_eq!(file.records[0].band.as_deref(), Some("20m"));
    assert_eq!(
        entries(&file),
        [
            (InvalidValue, 1, "band", None),
            (InvalidValue, 1, "band", Some("20m")),
            (RepeatedField, 1, "band", None),
            (Malformed, 1, "band", None),
        ]
    );
}

#[test]
fn the_report_of_lotw_names_its_own_confirmation() {
    let record = format!("{FOUR}<qsl_rcvd:1>Y <qslrdate:8>20240201 <eor>");
    let file = taken(&format!(
        "<programid:4>lotw <programid:1>x <eoh>{record}<eoh>{record}<programid:4>LoTW<eoh>\
         {FOUR}<lotw_qsl_sent:1>N <qsl_rcvd:1>Y <lotw_qsl_rcvd:1>N <eor>{FOUR}<lotw_qsl_sent:1>X <eor>"
    ));
    let [first, second, third, fourth] = &file.records[..] else {
        panic!("four records")
    };
    assert_eq!(first.lotw_qsl_rcvd.as_deref(), Some("Y"));
    assert_eq!(first.lotw_qslrdate.as_deref(), Some("20240201"));
    assert_eq!((&first.qsl_rcvd, &first.qslrdate), (&None, &None));
    assert_eq!(first.lotw_qsl_sent, "Y");
    assert_eq!(second.lotw_qsl_rcvd, None);
    assert_eq!(second.qsl_rcvd.as_deref(), Some("Y"));
    assert_eq!(second.lotw_qsl_sent, "N");
    assert_eq!(third.lotw_qsl_sent, "N");
    assert_eq!(fourth.lotw_qsl_sent, "Y");
    assert_eq!(
        entries(&file),
        [
            (RepeatedField, 3, "lotw_qsl_rcvd", None),
            (InvalidValue, 4, "lotw_qsl_sent", None)
        ]
    );
}

#[test]
fn a_value_with_an_end_tag_is_whole_in_the_own_export_alone() {
    let text = |id: &str| {
        format!(
            "<programid:{}>{id} <eoh>{FOUR}<comment:9>a <eor> b <eor>",
            id.len()
        )
    };
    let own = taken(&text("WSJTRUST"));
    assert_eq!(own.records[0].comment.as_deref(), Some("a <eor> b"));
    assert_eq!(own.faults, []);
    let fault = unreadable(&text("WSJT-X"));
    assert_eq!((fault.code, fault.record_index), (MissingRequiredField, 2));
}

/// Whatever a file holds, its reading ends, and each record taken has its four.
#[test]
fn pieces_of_a_file_in_any_order_are_read_or_refused() {
    const PIECES: [&str; 16] = [
        "<call:6>",
        "DL1ABC",
        "<qso_date:8>20240101",
        "<time_on:4>1200",
        "<mode:3>FT8",
        " ",
        "<eor>",
        "<eoh>",
        "<",
        ">",
        "ü",
        "<name:3>",
        "<call 6>",
        "<programid:8>WSJTRUST",
        "<comment:30>",
        "\u{7}",
    ];
    let mut state = 507_u32;
    for _ in 0..20_000 {
        let mut bytes = Vec::new();
        for _ in 0..24 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let piece = PIECES[(state >> 28) as usize];
            bytes.extend_from_slice(piece.as_bytes());
            if state >> 16 & 0x3ff == 0 {
                bytes.push(0xfc);
            }
        }
        if let Ok(file) = read(&bytes) {
            for record in &file.records {
                assert!(!record.call.is_empty() && record.qso_date.len() == 8);
            }
        }
    }
}
