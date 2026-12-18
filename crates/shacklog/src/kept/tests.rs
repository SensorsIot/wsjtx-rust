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
        failure: Some(LoTWUploadFailure {
            cause: LoTWUploadCause::TqslFailed { exit_code: -3 },
            not_sent: 2,
        }),
    }
}

fn rendered(kept: &Kept) -> String {
    render(&kept.records, &kept.selections, kept.failure.as_ref())
}

#[test]
fn a_rendered_file_reads_back_as_it_was() {
    let kept = kept();
    let read = parse(rendered(&kept).as_bytes()).unwrap();
    assert!(!read.torn);
    assert_eq!(read.kept, kept);
}

#[test]
fn each_cause_of_a_failure_reads_back() {
    for cause in [
        LoTWUploadCause::FileNotWritten,
        LoTWUploadCause::TqslNotFound,
        LoTWUploadCause::TimeLimit,
    ] {
        let kept = Kept {
            failure: Some(LoTWUploadFailure { cause, not_sent: 0 }),
            ..Kept::default()
        };
        assert_eq!(parse(rendered(&kept).as_bytes()).unwrap().kept, kept);
    }
}

#[test]
fn a_torn_last_line_is_left_out() {
    let kept = kept();
    let mut text = rendered(&kept);
    let line = record::record_line(&record("G4AAA", "20240101", "1202", "id-3"));
    text.push_str(&line[..line.len() - 3]);
    let read = parse(text.as_bytes()).unwrap();
    assert!(read.torn);
    assert_eq!(read.kept, kept);
}

#[test]
fn a_file_not_as_kept_is_none() {
    assert!(parse(b"").is_none());
    assert!(parse(b"something else\n<eoh>\n").is_none());
    let twice = Kept {
        records: vec![
            record("DL1ABC", "20240101", "1200", "id-1"),
            record("K1XYZ", "20240101", "1201", "id-1"),
        ],
        ..Kept::default()
    };
    assert!(parse(rendered(&twice).as_bytes()).is_none());
}
