//! A log import carried out against the records kept ('CL-010-18'): which records of the file
//! are present, the confirmations they give, and the records they add.

use wstx_ranking::shack_log::ShackLogRecord;

use crate::adif_read::AdifFile;
use crate::dates;
use crate::limits::log_limits::CONSOLIDATION_SECONDS;
use crate::record;

/// The records after a log import, and what it did.
pub(crate) struct Merged {
    pub(crate) records: Vec<ShackLogRecord>,
    pub(crate) added: usize,
    pub(crate) present: usize,
    pub(crate) confirmed: usize,
}

impl Merged {
    /// Whether the import changes what is kept.
    pub(crate) fn changes_anything(&self) -> bool {
        self.added > 0 || self.confirmed > 0
    }
}

/// The confirmations a record can have: its status, its date and its via.
const CONFIRMATIONS: [(&str, &str, Option<&str>); 3] = [
    ("lotw_qsl_rcvd", "lotw_qslrdate", None),
    ("qsl_rcvd", "qslrdate", Some("qsl_rcvd_via")),
    ("eqsl_qsl_rcvd", "eqsl_qslrdate", None),
];

/// The records of `kept` with the records of `file` taken in; `new_id` draws the
/// 'app_wstxrust_contact_id' of a record that has none.
pub(crate) fn merge(
    kept: &[ShackLogRecord],
    file: &AdifFile,
    mut new_id: impl FnMut() -> String,
) -> Merged {
    let mut merged = Merged {
        records: kept.to_vec(),
        added: 0,
        present: 0,
        confirmed: 0,
    };
    for fields in &file.records {
        let value = |name: &str| AdifFile::value(fields, name).map(str::to_owned);
        let id = value("app_wstxrust_contact_id").map(|id| id.to_ascii_lowercase());
        let by_id = id.as_deref().and_then(|id| {
            merged
                .records
                .iter()
                .position(|r| r.app_wstxrust_contact_id.eq_ignore_ascii_case(id))
        });
        let present = by_id.or_else(|| {
            merged
                .records
                .iter()
                .position(|r| same_qso(r, &|name: &str| value(name)))
        });
        match present {
            Some(index) => {
                merged.present += 1;
                if confirm(&mut merged.records[index], fields) {
                    merged.confirmed += 1;
                }
            }
            None => {
                let id = id.unwrap_or_else(&mut new_id);
                let record = record::from_values(|name| match name {
                    "app_wstxrust_contact_id" => Some(id.clone()),
                    "lotw_qsl_sent" => value(name).or_else(|| Some("N".to_owned())),
                    _ => value(name),
                });
                // A file without a fault has call, mode, 'qso_date' and 'time_on' in each record.
                if let Some(record) = record {
                    merged.records.push(record);
                    merged.added += 1;
                }
            }
        }
    }
    merged
}

/// Whether the record of the file whose fields `value` gives is the same QSO as `record`: the
/// same callsign in either case, effective band and ADIF mode, and starts at most
/// consolidationSeconds apart.
fn same_qso(record: &ShackLogRecord, value: &dyn Fn(&str) -> Option<String>) -> bool {
    let (Some(call), Some(mode), Some(date), Some(time)) = (
        value("call"),
        value("mode"),
        value("qso_date"),
        value("time_on"),
    ) else {
        return false;
    };
    let starts = (
        dates::moment_ms(&record.qso_date, &record.time_on),
        dates::moment_ms(&date, &time),
    );
    let (Some(start), Some(file_start)) = starts else {
        return false;
    };
    record.call.eq_ignore_ascii_case(&call)
        && record::effective_band(record.band.as_deref(), record.freq.as_deref())
            == record::effective_band(value("band").as_deref(), value("freq").as_deref())
        && record::adif_mode(&record.mode, record.submode.as_deref())
            == record::adif_mode(&mode, value("submode").as_deref())
        && (start - file_start).abs() <= CONSOLIDATION_SECONDS * 1000
}

/// A status that confirms: Y or V, in either case.
fn confirms(status: Option<&str>) -> bool {
    status.is_some_and(|s| s.eq_ignore_ascii_case("Y") || s.eq_ignore_ascii_case("V"))
}

/// Gives `record` each confirmation the file's record has and it lacks; whether it gave one.
fn confirm(record: &mut ShackLogRecord, fields: &[(String, String)]) -> bool {
    let mut given = false;
    for (status, date, via) in CONFIRMATIONS {
        let file_status = AdifFile::value(fields, status);
        if !confirms(file_status) || confirms(slot(record, status).as_deref()) {
            continue;
        }
        given = true;
        *slot(record, status) = file_status.map(str::to_owned);
        if let Some(file_date) = AdifFile::value(fields, date) {
            *slot(record, date) = Some(file_date.to_owned());
        }
        if let Some(via) = via {
            if let Some(file_via) = AdifFile::value(fields, via) {
                *slot(record, via) = Some(file_via.to_owned());
            }
        }
    }
    given
}

/// The QSL field `name` of a record.
fn slot<'a>(record: &'a mut ShackLogRecord, name: &str) -> &'a mut Option<String> {
    match name {
        "lotw_qsl_rcvd" => &mut record.lotw_qsl_rcvd,
        "lotw_qslrdate" => &mut record.lotw_qslrdate,
        "qsl_rcvd" => &mut record.qsl_rcvd,
        "qslrdate" => &mut record.qslrdate,
        "qsl_rcvd_via" => &mut record.qsl_rcvd_via,
        "eqsl_qsl_rcvd" => &mut record.eqsl_qsl_rcvd,
        _ => &mut record.eqsl_qslrdate,
    }
}

/// A UUID of version 4 drawn from four random numbers, in lower case.
pub(crate) fn uuid_v4(random: [u32; 4]) -> String {
    let mut bytes = [0u8; 16];
    for (chunk, word) in bytes.chunks_mut(4).zip(random) {
        chunk.copy_from_slice(&word.to_be_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

#[cfg(test)]
mod tests;
