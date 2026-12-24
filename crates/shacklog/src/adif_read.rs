//! The reading of the shack log's own log file by its form ('CL-010-23'): UTF-8, its lengths in
//! characters, and none of the leniency of a log import.

use crate::import_value::is_space;
use crate::record::FIELD_NAMES;

/// The fields of a part of the file in their order, each named in lower case.
pub(crate) type Fields = Vec<(String, String)>;

/// A log file read: the fields of its header, and of each record those ShackLogRecord names, an
/// empty value left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AdifFile {
    pub(crate) header: Fields,
    pub(crate) records: Vec<Fields>,
}

/// The value of the field `name` of the record `fields`.
pub(crate) fn value<'a>(fields: &'a [(String, String)], name: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

enum Tag {
    EndOfHeader,
    EndOfRecord,
    Field { name: String, length: usize },
}

/// Reads `bytes`, which begin with the first line of the header; none where they are not in the
/// form of a log file.
pub(crate) fn read(bytes: &[u8]) -> Option<AdifFile> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut reader = Reader {
        rest: &text[text.find('<')?..],
    };
    let mut file = AdifFile::default();
    loop {
        match reader.tag()? {
            Tag::EndOfHeader => break,
            Tag::EndOfRecord => return None,
            Tag::Field { name, length } => file.header.push((name, reader.value(length)?)),
        }
    }
    let mut fields = Fields::new();
    while !reader.at_end() {
        match reader.tag()? {
            Tag::EndOfHeader => return None,
            Tag::EndOfRecord if fields.is_empty() => return None,
            Tag::EndOfRecord => file.records.push(std::mem::take(&mut fields)),
            Tag::Field { name, length } => {
                let given = reader.value(length)?;
                if given.is_empty() || !FIELD_NAMES.contains(&name.as_str()) {
                    continue;
                }
                if value(&fields, &name).is_some() {
                    return None;
                }
                fields.push((name, given));
            }
        }
    }
    fields.is_empty().then_some(file)
}

struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    /// Skips the white space; whether the file ends there.
    fn at_end(&mut self) -> bool {
        self.rest = self.rest.trim_start_matches(is_space);
        self.rest.is_empty()
    }

    /// The next tag, before which only white space stands.
    fn tag(&mut self) -> Option<Tag> {
        self.rest = self.rest.trim_start_matches(is_space);
        let (inside, rest) = self.rest.strip_prefix('<')?.split_once('>')?;
        self.rest = rest;
        if inside.eq_ignore_ascii_case("eoh") {
            return Some(Tag::EndOfHeader);
        }
        if inside.eq_ignore_ascii_case("eor") {
            return Some(Tag::EndOfRecord);
        }
        let (name, length) = inside.split_once(':')?;
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        if name.is_empty() || !name.chars().all(is_name) {
            return None;
        }
        if !length.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(Tag::Field {
            name: name.to_ascii_lowercase(),
            length: length.parse().ok()?,
        })
    }

    /// The value of `length` characters, behind which white space stands: a length in bytes takes
    /// that white space, or more, into the value.
    fn value(&mut self, length: usize) -> Option<String> {
        let end = match self.rest.char_indices().nth(length) {
            Some((end, _)) => end,
            None => return None,
        };
        let (value, rest) = self.rest.split_at(end);
        if !rest.starts_with(is_space) {
            return None;
        }
        self.rest = rest;
        Some(value.to_owned())
    }
}

#[cfg(test)]
mod tests;
