//! The files other log programs give a log import, and what the shack log makes of them
//! ('CL-010-18'). Every file is written out as its bytes, so that a test shows the tags, the
//! lengths and the text between them as they stand in it.

use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

use super::adif::*;
use super::{Bench, UiItem};

/// The day of the QSOs of the files.
pub const DATE: &str = "20261214";

/// The callsign of the nth QSO of a file.
pub fn call(n: usize) -> String {
    format!("DL{n}XYZ")
}

/// The start of the nth QSO: ten minutes after the one before, so that no two are one QSO.
pub fn time(n: usize) -> String {
    format!("{:02}{:02}00", 12 + n / 6, n % 6 * 10)
}

/// The four of the nth QSO, as fields.
pub fn four(n: usize) -> String {
    four_where(n, "", "")
}

/// The four of the nth QSO, one of them written as `text` in place of its field.
pub fn four_where(n: usize, name: &str, text: &str) -> String {
    let fields = [
        ("call", call(n)),
        ("qso_date", DATE.to_string()),
        ("time_on", time(n)),
        ("mode", "FT8".to_string()),
    ];
    let written = fields.iter().map(|(field_name, value)| {
        if *field_name == name {
            text.to_string()
        } else {
            field(field_name, value)
        }
    });
    written.collect::<Vec<_>>().join(" ")
}

/// The nth QSO with this text after its four.
pub fn record(n: usize, text: &str) -> String {
    format!("{} {text} <eor>\n", four(n))
}

/// A file whose header names this programid.
pub fn file_by(programid: &str, records: &[String]) -> String {
    format!(
        "A log\n<adif_ver:5>3.1.4\n{}\n<eoh>\n{}",
        field("programid", programid),
        records.concat()
    )
}

/// A file of another log program than LoTW and the shack log.
pub fn file(records: &[String]) -> String {
    file_by("OTHER LOG", records)
}

/// The record the shack log adds of the nth QSO with these fields beside its four; its
/// 'app_wsjtrust_contact_id' empty unless given, its 'station_callsign' that of the present
/// callsign log unless given.
pub fn expected(n: usize, fields: &[(&str, &str)]) -> ShackLogRecord {
    let mut record = bare_record(&call(n), DATE, &time(n), "");
    record.station_callsign = Some(SHACK_CALL.into());
    for (name, value) in fields {
        set_field(&mut record, name, value);
    }
    record
}

/// The entry of a fault of the nth QSO, which is the nth record of its file.
pub fn entry(n: usize, code: ADIFaultKind, field: &str, taken: Option<&str>) -> ADIFault {
    ADIFault {
        code,
        record_index: n,
        field: field.into(),
        call: Some(call(n)),
        qso_date: Some(DATE.into()),
        taken_value: taken.map(String::from),
    }
}

/// What an import into an empty shack log gave.
#[derive(Debug)]
pub struct Taken {
    /// The records, each 'app_wsjtrust_contact_id' the shack log gave checked and emptied.
    pub records: Vec<ShackLogRecord>,
    pub faults: Vec<ADIFault>,
}

/// The one ImportResult, whose counts of values are those of its entries, and whose added and
/// present are together the number of the records of its file.
#[track_caller]
pub fn result_of(answer: &[UiItem], in_file: usize) -> ImportResult {
    let [UiItem::Result(result)] = answer else {
        panic!("one ImportResult: {}", shown(answer));
    };
    assert_eq!(result.added + result.present, in_file, "no QSO is left out");
    let counts = &result.callsign_log_counts;
    assert_eq!(
        (
            counts.iter().map(|c| c.added).sum::<usize>(),
            counts.iter().map(|c| c.present).sum::<usize>(),
        ),
        (result.added, result.present),
        "the counts of the callsign logs together"
    );
    let corrected = |f: &&ADIFault| f.taken_value.is_some();
    let count = result.faults.iter().filter(corrected).count();
    assert_eq!(result.values_corrected, count);
    assert_eq!(result.values_left_out, result.faults.len() - count);
    result.clone()
}

/// An answer without the bytes of its file.
fn shown(answer: &[UiItem]) -> String {
    let one = |item: &UiItem| match item {
        UiItem::Refused(refused) => format!("refused: {:?}", refused.reason),
        UiItem::Result(r) => format!("result: {} added, {} present", r.added, r.present),
        other => format!("{other:?}"),
    };
    answer.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// The file of `in_file` QSOs is taken into an empty shack log, and a restart gives the records
/// again.
#[track_caller]
pub fn taken(file: impl AsRef<[u8]>, in_file: usize) -> Taken {
    taken_as(SHACK_CALL, file, in_file)
}

/// The same with this callsign in the settings.
#[track_caller]
pub fn taken_as(callsign: &str, file: impl AsRef<[u8]>, in_file: usize) -> Taken {
    let file = file.as_ref();
    let mut b = Bench::unstarted();
    b.set_callsign(callsign);
    b.start();
    let result = result_of(&b.import(file), in_file);
    assert_eq!(result.log_import.file, file, "the answer holds its request");
    let kept = b.records();
    b.restart();
    assert_eq!(b.records(), kept, "kept from this run to the next");
    let given = String::from_utf8_lossy(file).to_lowercase();
    let records = kept.into_iter().map(|mut r| {
        let id = &mut r.app_wsjtrust_contact_id;
        assert!(is_lower_case_uuid(id), "{id}");
        if !given.contains(id.as_str()) {
            id.clear();
        }
        r
    });
    Taken {
        records: records.collect(),
        faults: result.faults,
    }
}

/// A file of one QSO with this text after its four is taken, with these fields beside the four
/// and these entries.
#[track_caller]
pub fn assert_one_by(
    programid: &str,
    text: &str,
    fields: &[(&str, &str)],
    entries: &[(ADIFaultKind, &str, Option<&str>)],
) {
    let taken = taken(file_by(programid, &[record(1, text)]), 1);
    assert_eq!(taken.records, [expected(1, fields)], "{text:.80}");
    let entries: Vec<ADIFault> = entries
        .iter()
        .map(|(code, name, value)| entry(1, *code, name, *value))
        .collect();
    assert_eq!(taken.faults, entries, "{text:.80}");
}

/// The same in a file of another log program.
#[track_caller]
pub fn assert_one(
    text: &str,
    fields: &[(&str, &str)],
    entries: &[(ADIFaultKind, &str, Option<&str>)],
) {
    assert_one_by("OTHER LOG", text, fields, entries);
}

/// The reason for which the file is refused whole: nothing of it is kept and nothing written.
#[track_caller]
pub fn refusal(file: impl AsRef<[u8]>) -> ImportRefusalReason {
    let file = file.as_ref();
    let mut b = Bench::keeping(&[qso(1)]);
    let (before, writes) = (b.records(), b.store.writes());
    let answer = b.import(file);
    let [UiItem::Refused(refused)] = answer.as_slice() else {
        panic!("one ImportRefused: {}", shown(&answer));
    };
    assert_eq!(
        refused.log_import.file, file,
        "the answer holds its request"
    );
    assert!(refused.callsign_log_counts.is_empty(), "no log is written");
    assert_eq!(b.records(), before, "nothing of it is kept");
    assert_eq!(b.store.writes(), writes, "nothing is written");
    refused.reason.clone()
}

/// The fault for which the file is refused as qsoUnreadable.
#[track_caller]
pub fn unreadable(file: impl AsRef<[u8]>) -> ADIFault {
    match refusal(file) {
        ImportRefusalReason::QsoUnreadable(fault) => fault,
        other => panic!("refused as qsoUnreadable: {other:?}"),
    }
}

/// The text in Windows-1252: its letters of Latin-1, the few of the block 80 to 9F the tests use,
/// and U+0081 for the byte 81, which that encoding does not define.
pub fn windows_1252(text: &str) -> Vec<u8> {
    let byte = |c: char| match c {
        '€' => 0x80,
        '’' => 0x92,
        'œ' => 0x9C,
        '\u{81}' => 0x81,
        c if c.is_ascii() || ('\u{a0}'..='\u{ff}').contains(&c) => c as u8,
        c => panic!("{c} is not among the characters of the tests"),
    };
    text.chars().map(byte).collect()
}

/// Every field of ShackLogRecord beside the four, with a value it can take.
pub const OTHER_FIELDS: [(&str, &str); 36] = [
    ("gridsquare", "JO62"),
    ("submode", "FT4"),
    ("rst_sent", "-10"),
    ("rst_rcvd", "-12"),
    ("qso_date_off", "20261215"),
    ("time_off", "121545"),
    ("band", "20m"),
    ("freq", "14.0755"),
    ("station_callsign", "HB9BLA"),
    ("my_gridsquare", "JN47PN"),
    ("tx_pwr", "50"),
    ("comment", "tnx"),
    ("name", "Bob"),
    ("operator", "HB9XYZ"),
    ("prop_mode", "ES"),
    ("sat_name", "AO-7"),
    ("sat_mode", "B"),
    ("freq_rx", "14.0765"),
    ("stx", "1"),
    ("stx_string", "1 JN47"),
    ("srx", "2"),
    ("contest_id", "ARRL-DIGI"),
    ("srx_string", "2 JO62"),
    ("class", "2A"),
    ("arrl_sect", "EMA"),
    ("state", "MA"),
    ("lotw_qsl_sent", "R"),
    ("lotw_qslsdate", "20261216"),
    ("lotw_qsl_rcvd", "Y"),
    ("lotw_qslrdate", "20261217"),
    ("qsl_rcvd", "V"),
    ("qslrdate", "20261218"),
    ("qsl_rcvd_via", "B"),
    ("eqsl_qsl_rcvd", "R"),
    ("eqsl_qslrdate", "20261219"),
    (
        "app_wsjtrust_contact_id",
        "abcdef01-2345-4678-89ab-cdef01234567",
    ),
];
