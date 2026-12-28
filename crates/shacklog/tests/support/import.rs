//! The files another log program gives a log import, and the record the shack log makes of a QSO in
//! them ('CL-010-18'). A test writes what stands after the four of a QSO as its text, so that it
//! shows the tags and the lengths.

use wsjt_rust_ranking::shack_log::ShackLogRecord;

use super::adif::*;

/// The day of the QSOs of the files.
pub const DATE: &str = "20261214";

/// The callsign of the nth QSO of a file.
pub fn call(n: usize) -> String {
    format!("DL{n}XYZ")
}

/// The start of the nth QSO: ten minutes after the one before, so that no two are one QSO.
pub fn time(n: usize) -> String {
    format!("12{}000", n)
}

/// What defines the nth QSO, as fields, and this text after them, without the end tag.
pub fn open_record(n: usize, text: &str) -> String {
    let four = [
        field("call", &call(n)),
        field("qso_date", DATE),
        field("time_on", &time(n)),
        field("mode", "FT8"),
    ];
    format!("{} {text}", four.join(" "))
}

/// The same with its end tag.
pub fn record(n: usize, text: &str) -> String {
    open_record(n, text) + " <eor>\n"
}

/// The file of another log program with these records.
pub fn file(records: &[String]) -> String {
    "A log\n<adif_ver:5>3.1.4\n<programid:9>OTHER LOG\n<eoh>\n".to_string() + &records.concat()
}

/// The record the present callsign log gets of the nth QSO with these fields, under this id.
pub fn added(n: usize, fields: &[(&str, &str)], id: &str) -> ShackLogRecord {
    let mut record = bare_record(&call(n), DATE, &time(n), id);
    record.station_callsign = Some(SHACK_CALL.into());
    for (name, value) in fields {
        set_field(&mut record, name, value);
    }
    record
}
