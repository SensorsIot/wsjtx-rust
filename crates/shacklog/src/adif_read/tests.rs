use super::*;

const HEADER: &str = "Log\n<adif_ver:5>3.1.8\n<eoh>\n";

#[test]
fn a_log_file_reads_with_its_lengths_in_characters() {
    let file = read(
        format!("{HEADER}<call:6>DL1ABC <comment:5>Grüße <name:0> <app_x:1>y <eor>\n").as_bytes(),
    )
    .unwrap();
    assert_eq!(file.header, [("adif_ver".to_owned(), "3.1.8".to_owned())]);
    assert_eq!(file.records.len(), 1);
    assert_eq!(value(&file.records[0], "call"), Some("DL1ABC"));
    assert_eq!(value(&file.records[0], "comment"), Some("Grüße"));
    assert_eq!(file.records[0].len(), 2);
}

#[test]
fn a_file_in_another_form_is_none() {
    for records in [
        "<comment:7>Grüße <eor>",
        "<comment:9>Grüße <eor>",
        "<comment:4>Grüße <eor>",
        "<comment:99>Grüße <eor>",
        "<call:6>DL1ABC<eor>",
        "<call:6>DL1ABC a comment <eor>",
        "<call:6>DL1ABC <call:6>DL1ABC <eor>",
        "<call:6:S>DL1ABC <eor>",
        "<call 6>DL1ABC <eor>",
        "<call:6>DL1ABC ",
        "<call",
        "<eor>",
        "<eoh>",
    ] {
        assert_eq!(
            read(format!("{HEADER}{records}").as_bytes()),
            None,
            "{records}"
        );
    }
    assert_eq!(read(b"Log <call:6>DL1ABC <eor>"), None);
    assert_eq!(read(b"Log\n<eoh>\n<comment:1>\xfc <eor>"), None);
}
