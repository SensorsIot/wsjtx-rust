use std::io::Write;

use flate2::write::GzEncoder;
use flate2::Compression;

use super::*;
use crate::record::tests::record;

fn gzip(content: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(content).unwrap();
    encoder.finish().unwrap()
}

/// A tCONTACT record as TQSL writes it.
fn contact(call: &str, time: &str) -> String {
    format!(
        "<Rec_Type:8>tCONTACT\n<STATION_UID:1>1\n<CALL:{}>{call}\n<BAND:3>20M\n<MODE:3>FT8\n\
         <QSO_DATE:10>2024-01-01\n<QSO_TIME:{}>{time}\n<SIGN_LOTW_V2.0:9:6>ab\nc<eor>\n\n<eor>\n",
        call.len(),
        time.len()
    )
}

/// Whether the content `content` has the QSO with DL1ABC at `time`; absent where it is unreadable.
fn has(content: &[u8], time: &str) -> Option<bool> {
    let file = SignedFile::read(&gzip(content))?;
    Some(file.has(&record("dl1abc", "20240101", time, "id-1")))
}

#[test]
fn a_qso_is_signed_by_its_call_band_and_minute() {
    let station = "<TQSL_IDENT:3>x\ny\n<Rec_Type:5>tCERT\n<CERTIFICATE:4>a\nb<\n<eor>\n\
                   <Rec_Type:8>tSTATION\n<CALL:4>W1AW\n<EMPTY>\n<eor>\n";
    let content = format!("{station}{}", contact("DL1ABC", "12:00:00Z"));
    for (time, expected) in [
        ("1200", true),
        ("120000", true),
        ("120059", true),
        ("1201", false),
    ] {
        assert_eq!(has(content.as_bytes(), time), Some(expected), "{time}");
    }
    let file = SignedFile::read(&gzip(content.as_bytes())).unwrap();
    let mut other = record("DL1ABC", "20240101", "1200", "id-1");
    other.band = Some("40m".into());
    assert!(!file.has(&other));
    other.band = Some("20M".into());
    assert!(file.has(&other));
    (other.band, other.freq) = (None, None);
    assert!(!file.has(&other), "no known band");
    assert!(!file.has(&record("W1AW", "20240101", "1200", "id-1")));
}

#[test]
fn bytes_that_are_no_utf_8_do_not_keep_the_file_from_being_read() {
    let mut content = b"<Rec_Type:8>tSTATION\n<QTH:3>\xfc\xff\xe4\n<eor>\n".to_vec();
    content.extend(contact("DL1ABC", "12:00:00Z").bytes());
    assert_eq!(has(&content, "1200"), Some(true));
}

#[test]
fn a_file_cut_or_without_a_qso_is_not_readable() {
    let whole = contact("DL1ABC", "12:00:00Z");
    assert_eq!(has(whole.as_bytes(), "1200"), Some(true));
    let line_breaks = format!("{whole}\r\n\n");
    assert_eq!(has(line_breaks.as_bytes(), "1200"), Some(true));
    for content in [
        "".to_owned(),
        "<Rec_Type:8>tSTATION\n<eor>\n".to_owned(),
        // Its last value ends as a whole file does.
        whole.replace("\n\n<eor>\n", ""),
        format!("{whole}<CALL:9>DL1"),
        format!("{whole}<CALL"),
        format!("{whole}<CALL:x>DL1ABC<eor>"),
        format!("{whole}rest"),
    ] {
        assert_eq!(has(content.as_bytes(), "1200"), None, "{content}");
    }
}

#[test]
fn every_member_of_the_gzip_counts_and_a_damaged_one_makes_it_unreadable() {
    let first = gzip(contact("K1ABC", "12:00:00Z").as_bytes());
    let second = gzip(contact("DL1ABC", "12:00:00Z").as_bytes());
    let both = [&first[..], &second].concat();
    let file = SignedFile::read(&both).unwrap();
    for call in ["K1ABC", "DL1ABC"] {
        assert!(
            file.has(&record(call, "20240101", "1200", "id-1")),
            "{call}"
        );
    }
    let with_empty = [&first[..], &gzip(b"")].concat();
    assert!(SignedFile::read(&with_empty).is_some());
    for damaged in [
        &both[..both.len() - 1],
        &[&first[..], b"tail"].concat(),
        b"",
        b"<eor>",
    ] {
        assert!(SignedFile::read(damaged).is_none());
    }
}
