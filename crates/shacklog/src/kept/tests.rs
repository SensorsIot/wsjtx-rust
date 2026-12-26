use super::*;
use crate::record::tests::record;

fn kept() -> Kept {
    let mut first = record("DL1ABC", "20240101", "1200", "id-1");
    first.comment = Some("<eor> inside, Grüße".into());
    Kept {
        records: vec![first, record("K1XYZ", "20240101", "1201", "id-2")],
        selections: vec![ContestSelection {
            contest_id: "ARRL-FD".into(),
            logged_contest_id: "".into(),
            selected_at: "2024-01-01T00:00:00Z".into(),
        }],
        next_contest_serial: Some(17),
        not_signed: HashSet::from(["id-2".to_owned()]),
        failure: Some(UploadFailure {
            cause: LoTWUploadCause::TqslFailed { exit_code: -3 },
            not_sent: 2,
        }),
    }
}

/// What the text of a file of the present form holds.
fn present(text: &str) -> Kept {
    let read = parse(text.as_bytes()).unwrap();
    assert_eq!(read.earlier_form, None);
    read.kept
}

#[test]
fn a_rendered_file_reads_back_as_it_was() {
    let kept = kept();
    assert_eq!(present(&render(&kept)), kept);
}

#[test]
fn each_cause_of_a_failure_reads_back() {
    for cause in [
        LoTWUploadCause::FileNotWritten,
        LoTWUploadCause::TqslNotFound,
        LoTWUploadCause::SignedFileUnreadable,
        LoTWUploadCause::TimeLimit,
    ] {
        let kept = Kept {
            failure: Some(UploadFailure { cause, not_sent: 0 }),
            ..Kept::default()
        };
        assert_eq!(present(&render(&kept)), kept);
    }
}

#[test]
fn a_file_not_as_kept_is_none() {
    assert!(parse(b"").is_none());
    assert!(parse(b"something else\n<eoh>\n").is_none());
    let whole = render(&kept());
    for serial in ["00", "-1", "1x"] {
        let faulty = whole.replace("serial:2>17", &format!("serial:2>{serial}"));
        assert_ne!(faulty, whole);
        assert!(parse(faulty.as_bytes()).is_none(), "{serial}");
    }
    let twice = Kept {
        records: vec![
            record("DL1ABC", "20240101", "1200", "id-1"),
            record("K1XYZ", "20240101", "1201", "id-1"),
        ],
        ..Kept::default()
    };
    assert!(parse(render(&twice).as_bytes()).is_none());
}

#[test]
fn a_form_number_is_an_integer_from_1_to_the_present_one() {
    let kept = kept();
    let whole = render(&kept);
    let number = "<app_wsjtrust_form_number:1>4\n";
    assert!(whole.contains(number), "{whole}");
    let with = |header: &str| parse(whole.replace(number, header).as_bytes());
    let of = |value: &str| with(&format!("{}\n", field(FORM, value)));
    for (read, earlier_form) in [
        (with(""), Some(1)),
        (of("1"), Some(1)),
        (of("2"), Some(2)),
        (of("3"), Some(3)),
        (of("4"), None),
    ] {
        let mut kept = kept.clone();
        if earlier_form.is_some() {
            kept.not_signed.clear();
        }
        assert_eq!(read, Some(KeptInForm { kept, earlier_form }));
    }
    for value in ["", "0", "-1", "5", "4.0", "x", "99999999999999999999"] {
        assert_eq!(of(value), None, "{value}");
    }
    assert_eq!(with(&number.repeat(2)), None, "twice");
}

#[test]
fn a_failure_of_an_earlier_form_goes_with_its_cause_or_without_a_record_not_yet_sent() {
    let failure_of = |text: &str, form: &str| {
        let text = text.replace("form_number:1>4", &format!("form_number:1>{form}"));
        parse(text.as_bytes()).map(|read| read.kept.failure)
    };
    let whole = render(&kept());
    let skipped = whole.replace(":10>tqslFailed", ":15>tqslSkippedQSOs");
    assert_ne!(skipped, whole);
    assert_eq!(failure_of(&skipped, "3"), Some(None));
    assert_eq!(
        failure_of(&skipped, "4"),
        None,
        "the present form has no such cause"
    );
    assert_eq!(failure_of(&whole, "3"), Some(kept().failure));

    let mut all_sent = kept();
    all_sent.records[0].lotw_qsl_sent = "y".into();
    all_sent.records[1].lotw_qsl_rcvd = Some("v".into());
    assert_eq!(failure_of(&render(&all_sent), "3"), Some(None));
}
