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
        failure: Some(LoTWUploadFailure {
            cause: LoTWUploadCause::TqslFailed { exit_code: -3 },
            not_sent: 2,
        }),
    }
}

#[test]
fn a_rendered_file_reads_back_as_it_was() {
    let kept = kept();
    assert_eq!(parse(render(&kept).as_bytes()).unwrap(), kept);
}

#[test]
fn each_cause_of_a_failure_reads_back() {
    for cause in [
        LoTWUploadCause::FileNotWritten,
        LoTWUploadCause::TqslNotFound,
        LoTWUploadCause::TqslSkippedQSOs,
        LoTWUploadCause::TimeLimit,
    ] {
        let kept = Kept {
            failure: Some(LoTWUploadFailure { cause, not_sent: 0 }),
            ..Kept::default()
        };
        assert_eq!(parse(render(&kept).as_bytes()).unwrap(), kept);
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
