//! A LogImport carried out against the records kept ('CL-010-18'): which records of the file
//! are present, the confirmations they give, and the records they add.

use std::collections::{BTreeMap, HashMap};

use wsjt_rust_ranking::shack_log::ShackLogRecord;

use crate::dates;
use crate::limits::log_limits::CONSOLIDATION_SECONDS;
use crate::record;

/// What a LogImport did with the records of its file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Merged {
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

/// Takes the records of `file` into `kept`. One without an 'app_wsjtrust_contact_id' has an empty
/// one, for which `new_id` draws another when it is added.
pub(crate) fn merge(
    kept: &mut Vec<ShackLogRecord>,
    file: Vec<ShackLogRecord>,
    mut new_id: impl FnMut() -> String,
) -> Merged {
    let mut merged = Merged::default();
    let mut places = Places::default();
    for (index, record) in kept.iter().enumerate() {
        places.add(record, index);
    }
    for mut record in file {
        if let Some(index) = places.of(&record) {
            merged.present += 1;
            if confirm(&mut kept[index], record) {
                merged.confirmed += 1;
            }
        } else {
            if record.app_wsjtrust_contact_id.is_empty() {
                record.app_wsjtrust_contact_id = new_id();
            }
            places.add(&record, kept.len());
            kept.push(record);
            merged.added += 1;
        }
    }
    merged
}

/// Callsign, effective band, ADIF mode and start in ms of a record: two are the same QSO when
/// the first three are the same and the starts at most CONSOLIDATION_SECONDS apart. Two programs
/// seldom note the same second for one QSO. On another band or in another mode the same
/// OtherStation is another QSO, however close the starts.
type Qso = (String, Option<String>, String, i64);

fn qso_of(record: &ShackLogRecord) -> Option<Qso> {
    Some((
        record.call.to_ascii_uppercase(),
        record::effective_band(record.band.as_deref(), record.freq.as_deref()),
        record::adif_mode(&record.mode, record.submode.as_deref()),
        dates::moment_ms(&record.qso_date, &record.time_on)?,
    ))
}

/// Where the first record of each 'app_wsjtrust_contact_id', in lower case, and of each Qso is.
#[derive(Default)]
struct Places {
    by_id: HashMap<String, usize>,
    by_qso: BTreeMap<Qso, usize>,
}

impl Places {
    fn add(&mut self, record: &ShackLogRecord, index: usize) {
        let id = record.app_wsjtrust_contact_id.to_ascii_lowercase();
        self.by_id.entry(id).or_insert(index);
        if let Some(qso) = qso_of(record) {
            self.by_qso.entry(qso).or_insert(index);
        }
    }

    /// The record by which `record` is present.
    fn of(&self, record: &ShackLogRecord) -> Option<usize> {
        let by_id = self.by_id.get(&record.app_wsjtrust_contact_id).copied();
        by_id.or_else(|| self.of_same_qso(record))
    }

    /// The first record that is the same QSO as `record`.
    fn of_same_qso(&self, record: &ShackLogRecord) -> Option<usize> {
        let mut from = qso_of(record)?;
        let mut to = from.clone();
        from.3 -= CONSOLIDATION_SECONDS * 1000;
        to.3 += CONSOLIDATION_SECONDS * 1000;
        self.by_qso.range(from..=to).map(|(_, index)| *index).min()
    }
}

/// A status that confirms: Y or V, in either case.
fn confirms(status: &Option<String>) -> bool {
    status
        .as_ref()
        .is_some_and(|s| s.eq_ignore_ascii_case("Y") || s.eq_ignore_ascii_case("V"))
}

/// Gives `record` each confirmation the file's record has and it lacks; whether it gave one.
fn confirm(record: &mut ShackLogRecord, mut from_file: ShackLogRecord) -> bool {
    let mut given = false;
    for (status, date, via) in CONFIRMATIONS {
        if !confirms(slot(&mut from_file, status)) || confirms(slot(record, status)) {
            continue;
        }
        given = true;
        for name in [Some(status), Some(date), via].into_iter().flatten() {
            if let Some(value) = slot(&mut from_file, name).take() {
                *slot(record, name) = Some(value);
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
