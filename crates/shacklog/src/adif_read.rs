//! The reading of an ADIF file: of a log import, with every check of 'CL-010-18', and of the
//! shack log's own kept file, by its form alone.

use crate::dates;
use crate::limits::log_limits::FIELD_CHARACTERS_MAX;
use crate::port::{ADIFault, ADIFaultKind};
use crate::record::{self, FIELD_NAMES};

/// The longest field name the shack log takes, in characters (the LeftOpen of 'CL-010-18'): far
/// above the longest of ADIF and of the application fields LoTW writes, and a guard of memory.
const FIELD_NAME_MAX: usize = 64;

/// The byte order mark of UTF-8.
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

/// What is checked of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Checks {
    /// Every check of a log import ('CL-010-18').
    Import,
    /// The form of the file only: the shack log's own kept file.
    FormOnly,
}

/// An ADIF file read: the fields of its header and of each record, each named in lower case, a
/// field of the header as often as it stands there, an empty value of a record left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AdifFile {
    pub(crate) header: Vec<(String, String)>,
    pub(crate) records: Vec<Vec<(String, String)>>,
}

impl AdifFile {
    /// The value of the field `name` of the record `fields`.
    pub(crate) fn value<'a>(fields: &'a [(String, String)], name: &str) -> Option<&'a str> {
        fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// The fields that must stand in each record of a log import, in the order they are named.
const REQUIRED: [&str; 4] = ["call", "qso_date", "time_on", "mode"];

fn fault(code: ADIFaultKind, record_index: usize, field: Option<&str>) -> ADIFault {
    ADIFault {
        code,
        record_index: Some(record_index),
        field: field.map(str::to_owned),
    }
}

/// A tag between "<" and ">".
enum Tag {
    EndOfHeader,
    EndOfRecord,
    Field { name: String, length: usize },
}

/// Reads `bytes` as an ADIF file; its first fault where it has one.
pub(crate) fn read(bytes: &[u8], checks: Checks) -> Result<AdifFile, ADIFault> {
    let bytes = bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| ADIFault {
        code: ADIFaultKind::UnsupportedCharacter,
        record_index: None,
        field: None,
    })?;
    let chars: Vec<char> = text.chars().collect();
    let mut reader = Reader {
        chars: &chars,
        position: 0,
    };
    let mut file = AdifFile::default();
    if chars.first().is_some_and(|c| *c != '<') {
        file.header = reader.header()?;
    }
    // The header is at 0; the records count from 1.
    let mut index = 1;
    let mut fields: Vec<(String, String)> = Vec::new();
    loop {
        match reader.skip_space(index)? {
            None if fields.is_empty() => return Ok(file),
            None => return Err(fault(ADIFaultKind::Malformed, index, None)),
            Some(()) => {}
        }
        match reader.tag(index)? {
            Tag::EndOfHeader => return Err(fault(ADIFaultKind::Malformed, index, None)),
            Tag::EndOfRecord => {
                if fields.is_empty() {
                    return Err(fault(ADIFaultKind::Malformed, index, None));
                }
                if checks == Checks::Import {
                    if let Some(missing) = REQUIRED
                        .iter()
                        .find(|name| AdifFile::value(&fields, name).is_none())
                    {
                        return Err(fault(
                            ADIFaultKind::MissingRequiredField,
                            index,
                            Some(missing),
                        ));
                    }
                }
                file.records.push(std::mem::take(&mut fields));
                index += 1;
            }
            Tag::Field { name, length } => {
                let value = reader.value(length, index, &name)?;
                let after = reader.text_after();
                // A control character outside a value comes before every fault of the value.
                if after.control {
                    return Err(fault(ADIFaultKind::UnsupportedCharacter, index, None));
                }
                if !FIELD_NAMES.contains(&name.as_str()) {
                    // A field ShackLogRecord does not name is left out with the text after it.
                    continue;
                }
                let text_after = after.other;
                if value.is_empty() {
                    if text_after {
                        return Err(fault(ADIFaultKind::LengthMismatch, index, Some(&name)));
                    }
                    continue;
                }
                if AdifFile::value(&fields, &name).is_some() {
                    return Err(fault(ADIFaultKind::Malformed, index, Some(&name)));
                }
                if checks == Checks::Import {
                    if let Some(code) = value_fault(&name, &value, text_after) {
                        return Err(fault(code, index, Some(&name)));
                    }
                } else if text_after {
                    return Err(fault(ADIFaultKind::LengthMismatch, index, Some(&name)));
                }
                fields.push((name, value));
            }
        }
    }
}

struct Reader<'a> {
    chars: &'a [char],
    position: usize,
}

impl Reader<'_> {
    /// The fields of a header of any text, up to "<eoh>"; a fault of the header is at 0.
    fn header(&mut self) -> Result<Vec<(String, String)>, ADIFault> {
        let mut fields = Vec::new();
        loop {
            let Some(&c) = self.chars.get(self.position) else {
                return Err(fault(ADIFaultKind::Malformed, 0, None));
            };
            if c != '<' {
                if is_control(c) {
                    return Err(fault(ADIFaultKind::UnsupportedCharacter, 0, None));
                }
                self.position += 1;
                continue;
            }
            match self.tag(0)? {
                Tag::EndOfHeader => return Ok(fields),
                Tag::EndOfRecord => return Err(fault(ADIFaultKind::Malformed, 0, None)),
                Tag::Field { name, length } => {
                    let value = self.value(length, 0, &name)?;
                    fields.push((name, value));
                }
            }
        }
    }

    /// Skips white space up to the next tag; `None` at the end of the file.
    fn skip_space(&mut self, index: usize) -> Result<Option<()>, ADIFault> {
        while let Some(&c) = self.chars.get(self.position) {
            match c {
                '<' => return Ok(Some(())),
                c if is_space(c) => self.position += 1,
                c if is_control(c) => {
                    return Err(fault(ADIFaultKind::UnsupportedCharacter, index, None))
                }
                _ => return Err(fault(ADIFaultKind::Malformed, index, None)),
            }
        }
        Ok(None)
    }

    /// The tag at the position, which holds "<".
    fn tag(&mut self, index: usize) -> Result<Tag, ADIFault> {
        let malformed = || fault(ADIFaultKind::Malformed, index, None);
        let start = self.position + 1;
        let end = self.chars[start..]
            .iter()
            .position(|c| *c == '>' || *c == '<')
            .map(|offset| start + offset)
            .filter(|end| self.chars[*end] == '>')
            .ok_or_else(malformed)?;
        self.position = end + 1;
        let inside: String = self.chars[start..end].iter().collect();
        if inside.eq_ignore_ascii_case("eoh") {
            return Ok(Tag::EndOfHeader);
        }
        if inside.eq_ignore_ascii_case("eor") {
            return Ok(Tag::EndOfRecord);
        }
        let mut parts = inside.split(':');
        let name = parts.next().unwrap_or_default();
        let length = parts.next().ok_or_else(malformed)?;
        let kind = parts.next();
        if parts.next().is_some()
            || name.is_empty()
            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || length.is_empty()
            || !length.bytes().all(|b| b.is_ascii_digit())
            || kind.is_some_and(|k| k.chars().count() != 1 || !k.chars().all(char::is_alphabetic))
        {
            return Err(malformed());
        }
        if name.chars().count() > FIELD_NAME_MAX {
            return Err(fault(ADIFaultKind::FieldTooLong, index, None));
        }
        let name = name.to_ascii_lowercase();
        // A length too large to count is beyond the end of any file.
        let length = length.parse().unwrap_or(usize::MAX);
        Ok(Tag::Field { name, length })
    }

    /// The value of `length` characters at the position.
    fn value(&mut self, length: usize, index: usize, name: &str) -> Result<String, ADIFault> {
        let end = self
            .position
            .checked_add(length)
            .filter(|end| *end <= self.chars.len())
            .ok_or_else(|| fault(ADIFaultKind::LengthMismatch, index, Some(name)))?;
        let value = self.chars[self.position..end].iter().collect();
        self.position = end;
        Ok(value)
    }

    /// What follows up to the next tag; skips it.
    fn text_after(&mut self) -> TextAfter {
        let mut after = TextAfter::default();
        while let Some(&c) = self.chars.get(self.position) {
            if c == '<' {
                break;
            }
            after.other |= !is_space(c);
            after.control |= is_control(c);
            self.position += 1;
        }
        after
    }
}

/// The text between a value and the next tag.
#[derive(Default)]
struct TextAfter {
    /// It holds other text than white space.
    other: bool,
    /// It holds a control character.
    control: bool,
}

/// White space: blank, tab, carriage return and line feed ('CL-010-18').
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// A control character other than tab, carriage return and line feed.
fn is_control(c: char) -> bool {
    c.is_control() && !matches!(c, '\t' | '\r' | '\n')
}

/// The fault of the value of the ShackLogRecord field `name`, in the order of 'CL-010-18'.
fn value_fault(name: &str, value: &str, text_after: bool) -> Option<ADIFaultKind> {
    if text_after {
        return Some(ADIFaultKind::LengthMismatch);
    }
    if value.chars().count() > FIELD_CHARACTERS_MAX {
        return Some(ADIFaultKind::FieldTooLong);
    }
    if !value.chars().all(|c| matches!(c, ' '..='~')) {
        return Some(ADIFaultKind::UnsupportedCharacter);
    }
    (!within_file_limits(name, value)).then_some(ADIFaultKind::InvalidValue)
}

/// Whether a printable ASCII value lies within the limits for a file ('CL-010-18').
fn within_file_limits(name: &str, value: &str) -> bool {
    let length_in = |low: usize, high: usize| (low..=high).contains(&value.len());
    match name {
        "call" | "station_callsign" | "operator" => {
            length_in(1, 32) && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '/')
        }
        "gridsquare" | "my_gridsquare" => is_maidenhead(value),
        "mode" | "submode" => {
            length_in(1, 32) && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        }
        "rst_sent" | "rst_rcvd" => length_in(0, 16),
        "qso_date" | "qso_date_off" | "lotw_qslsdate" | "lotw_qslrdate" | "qslrdate"
        | "eqsl_qslrdate" => dates::is_import_date(value),
        "time_on" | "time_off" => dates::parse_time(value).is_some(),
        "band" => record::is_band(value),
        "prop_mode" => one_of(value, &PROPAGATION_MODES),
        "freq" | "freq_rx" | "tx_pwr" => record::is_positive_decimal(value),
        "app_wstxrust_contact_id" => is_uuid(value),
        "lotw_qsl_sent" => one_of(value, &QSL_SENT),
        "lotw_qsl_rcvd" | "qsl_rcvd" | "eqsl_qsl_rcvd" => one_of(value, &QSL_RCVD),
        "qsl_rcvd_via" => one_of(value, &QSL_VIA),
        _ => true,
    }
}

/// The ADIF enumeration Propagation Mode.
const PROPAGATION_MODES: [&str; 20] = [
    "AS", "AUE", "AUR", "BS", "ECH", "EME", "ES", "F2", "FAI", "GWAVE", "INTERNET", "ION", "IRL",
    "LOS", "MS", "RPT", "RS", "SAT", "TEP", "TR",
];
/// The ADIF enumeration QSL Sent.
const QSL_SENT: [&str; 5] = ["Y", "N", "R", "Q", "I"];
/// The ADIF enumeration QSL Rcvd.
const QSL_RCVD: [&str; 5] = ["Y", "N", "R", "I", "V"];
/// The ADIF enumeration QSL Via.
const QSL_VIA: [&str; 4] = ["B", "D", "E", "M"];

fn one_of(value: &str, enumeration: &[&str]) -> bool {
    enumeration.iter().any(|e| e.eq_ignore_ascii_case(value))
}

/// A Maidenhead locator of 2, 4, 6 or 8 characters, in either case.
fn is_maidenhead(value: &str) -> bool {
    let b = value.as_bytes();
    let letters = |c: u8, last: u8| (b'A'..=last).contains(&c.to_ascii_uppercase());
    matches!(b.len(), 2 | 4 | 6 | 8)
        && letters(b[0], b'R')
        && letters(b[1], b'R')
        && b.get(2..4)
            .map_or(true, |d| d.iter().all(u8::is_ascii_digit))
        && b.get(4..6)
            .map_or(true, |s| s.iter().all(|c| letters(*c, b'X')))
        && b.get(6..8)
            .map_or(true, |d| d.iter().all(u8::is_ascii_digit))
}

/// A UUID, 8-4-4-4-12 hexadecimal digits, in either case.
pub(crate) fn is_uuid(value: &str) -> bool {
    let groups: Vec<&str> = value.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests;
