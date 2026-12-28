//! The signed file of a run of TQSL (WsjtRustCarriers::TQSL, signedFile): which QSOs TQSL signed.
//!
//! Its values are bytes and are stepped over by their length: a certificate or a signature in it can
//! hold line breaks, and nothing says that a value is UTF-8.

use std::collections::HashSet;
use std::io::Read;

use flate2::read::MultiGzDecoder;
use wsjt_rust_ranking::shack_log::ShackLogRecord;

use crate::dates;
use crate::record::effective_band;

/// The Rec_Type of a QSO's record.
const CONTACT: &str = "tCONTACT";

/// What makes a QSO of the signed file that of a record: the call in capitals, the band in lower
/// case, and the start in minutes. The seconds do not count, since a preference of TQSL writes 00
/// for them, nor does the mode, which can be LoTW's own name.
type SignedQSO = (String, String, i64);

/// The QSOs of a signed file.
#[derive(Debug)]
pub(crate) struct SignedFile {
    qsos: HashSet<SignedQSO>,
}

impl SignedFile {
    /// The signed file of these bytes; absent where it is not readable.
    pub(crate) fn read(bytes: &[u8]) -> Option<Self> {
        let mut content = Vec::new();
        MultiGzDecoder::new(bytes).read_to_end(&mut content).ok()?;
        let contacts: Vec<Fields> = records(&content)?
            .into_iter()
            .filter(|fields| value(fields, "REC_TYPE").is_some_and(|t| is_contact(&t)))
            .collect();
        if contacts.is_empty() {
            return None;
        }
        Some(SignedFile {
            qsos: contacts.iter().filter_map(qso_of_contact).collect(),
        })
    }

    /// Whether TQSL signed `record`, or one alike in all that is compared.
    pub(crate) fn has(&self, record: &ShackLogRecord) -> bool {
        qso_of_record(record).is_some_and(|qso| self.qsos.contains(&qso))
    }
}

fn is_contact(rec_type: &str) -> bool {
    rec_type.eq_ignore_ascii_case(CONTACT)
}

fn signed_qso(call: &str, band: &str, date: &str, time: &str) -> Option<SignedQSO> {
    Some((
        call.trim().to_uppercase(),
        band.to_ascii_lowercase(),
        dates::moment_ms(date, time)?.div_euclid(60_000),
    ))
}

fn qso_of_record(record: &ShackLogRecord) -> Option<SignedQSO> {
    let band = effective_band(record.band.as_deref(), record.freq.as_deref())?;
    signed_qso(&record.call, &band, &record.qso_date, &record.time_on)
}

/// The QSO of a tCONTACT record; absent where it does not name one, which is then no record's.
fn qso_of_contact(fields: &Fields) -> Option<SignedQSO> {
    let date = value(fields, "QSO_DATE")?.replace('-', "");
    let time = value(fields, "QSO_TIME")?.replace([':', 'Z', 'z'], "");
    let (call, band) = (value(fields, "CALL")?, value(fields, "BAND")?);
    signed_qso(&call, &band, &date, &time)
}

/// The fields of a record, each named in capitals.
type Fields<'a> = Vec<(String, &'a [u8])>;

/// The first value of the field `name`; bytes that are no UTF-8 become U+FFFD.
fn value(fields: &Fields, name: &str) -> Option<String> {
    let (_, value) = fields.iter().find(|(n, _)| n == name)?;
    Some(String::from_utf8_lossy(value).into_owned())
}

/// The records of `content`; absent where a value is shorter than its length, a tag cannot be
/// stepped over, or anything but line breaks follows the last "<eor>".
fn records(content: &[u8]) -> Option<Vec<Fields<'_>>> {
    let mut records = Vec::new();
    let mut fields = Fields::new();
    let mut rest = content;
    while let Some(start) = rest.iter().position(|b| *b == b'<') {
        rest = &rest[start + 1..];
        let end = rest.iter().position(|b| *b == b'>')?;
        let tag = std::str::from_utf8(&rest[..end]).ok()?;
        rest = &rest[end + 1..];
        if tag.eq_ignore_ascii_case("eor") {
            records.push(std::mem::take(&mut fields));
            continue;
        }
        // <NAME>, <NAME:length> or <NAME:length:type>.
        let mut parts = tag.split(':');
        let name = parts.next().unwrap_or_default().to_ascii_uppercase();
        let length = parts.next().map_or(Ok(0), str::parse).ok()?;
        fields.push((name, rest.get(..length)?));
        rest = &rest[length..];
    }
    let ends_whole = fields.is_empty() && rest.iter().all(|b| matches!(b, b'\r' | b'\n'));
    ends_whole.then_some(records)
}
