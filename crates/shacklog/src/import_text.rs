//! The text of a file of a log import ('CL-010-18'): its bytes as characters, its tags, and the
//! counts by which the length of a tag ends its value.
//!
//! ADIF 3.1.8 allows only ASCII in an ADI file, where a byte is a character. Other log programs
//! write UTF-8 or Windows-1252 and count bytes or characters, and their QSOs are taken too.

use std::borrow::Cow;
use std::ops::Range;

use crate::import_value::is_space;
use crate::record::FIELD_NAMES;

/// The byte order mark of UTF-8.
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

/// The characters of the bytes 80 to 9F in Windows-1252; one it does not define is the control
/// character of its number.
const WINDOWS_1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// The field a tag names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Name {
    /// The field of ShackLogRecord at this place of FIELD_NAMES.
    OfRecord(usize),
    ProgramId,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagKind {
    EndOfHeader,
    EndOfRecord,
    Field {
        name: Name,
        length: usize,
    },
    /// A malformed tag of the field at this place of FIELD_NAMES.
    Malformed(usize),
}

/// A tag, from its "<" to behind its ">".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tag {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) kind: TagKind,
}

/// The file as text, with what would be a tag anywhere in it, also inside a value.
pub(crate) struct FileText<'a> {
    text: Cow<'a, str>,
    /// Each character is one byte of the file.
    single_byte: bool,
    characters: CharacterCount,
    pub(crate) tags: Vec<Tag>,
    /// The places in `tags` of the end tags.
    end_tags: Vec<usize>,
    /// Where the white space before each tag begins, and that before the end of the file.
    blanks: Vec<usize>,
}

impl<'a> FileText<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        let bytes = bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(bytes);
        let (text, single_byte) = match std::str::from_utf8(bytes) {
            Ok(text) => (Cow::Borrowed(text), false),
            Err(_) => (Cow::Owned(bytes.iter().map(windows_1252).collect()), true),
        };
        let tags = tags_of(&text);
        let is_end = |tag: &Tag| matches!(tag.kind, TagKind::EndOfHeader | TagKind::EndOfRecord);
        let end_tags = tags
            .iter()
            .enumerate()
            .filter(|(_, tag)| is_end(tag))
            .map(|(place, _)| place)
            .collect();
        let blanks_before = |end: usize| text[..end].trim_end_matches(is_space).len();
        let blanks = tags
            .iter()
            .map(|tag| tag.start)
            .chain([text.len()])
            .map(blanks_before)
            .collect();
        Self {
            single_byte,
            characters: CharacterCount::new(&text),
            text,
            tags,
            end_tags,
            blanks,
        }
    }

    pub(crate) fn has_end_tag(&self) -> bool {
        !self.end_tags.is_empty()
    }

    pub(crate) fn text(&self, range: Range<usize>) -> &str {
        &self.text[range]
    }

    pub(crate) fn len(&self) -> usize {
        self.text.len()
    }

    /// The place in `tags` of the first tag at `position` or after it.
    pub(crate) fn tag_from(&self, position: usize) -> usize {
        self.tags.partition_point(|tag| tag.start < position)
    }

    /// The text behind the tag at `place` up to the next tag, without the white space around it.
    pub(crate) fn text_behind(&self, place: usize) -> Range<usize> {
        let start = self.tags[place].end;
        let end = self.tags.get(place + 1).map_or(self.len(), |tag| tag.start);
        let text = &self.text[start..end];
        let start = end - text.trim_start_matches(is_space).len();
        start..start + self.text[start..end].trim_end_matches(is_space).len()
    }

    /// The end of the value of `length` behind the field's tag at `place`; none where no count
    /// applies. `is_own` stands for a record of the shack log's own export, which counts characters
    /// and whose values may hold what looks like an end tag.
    ///
    /// The count in bytes is tried before that in characters: a file that counts bytes can look
    /// right by characters, since the blank behind a value is swallowed unseen. A count that ends
    /// right before a tag goes before one that a comment follows, which is the weaker sign. No
    /// count may take an end tag into a value, else the value swallows a QSO.
    pub(crate) fn value_end(&self, place: usize, length: usize, is_own: bool) -> Option<usize> {
        let start = self.tags[place].end;
        let by_characters = self.characters.end(&self.text, start, length);
        let by_bytes = if is_own {
            None
        } else if self.single_byte {
            by_characters
        } else {
            start
                .checked_add(length)
                .filter(|end| self.text.is_char_boundary(*end))
        };
        let next_end_tag = self.end_tags.partition_point(|end_tag| *end_tag <= place);
        let end_tag = self.end_tags.get(next_end_tag).copied();
        let field_tag = (place + 1..end_tag.unwrap_or(self.tags.len()))
            .find(|at| matches!(self.tags[*at].kind, TagKind::Field { .. }));
        let holds =
            |tag: Option<usize>, end: usize| tag.is_some_and(|place| self.tags[place].end <= end);
        let ends = || [by_bytes, by_characters].into_iter().flatten();
        ends()
            .find(|end| (is_own || !holds(end_tag, *end)) && self.is_before_tag(*end))
            .or_else(|| {
                ends().find(|end| {
                    !holds(end_tag, *end)
                        && !holds(field_tag, *end)
                        && self.text[*end..].starts_with(is_space)
                })
            })
    }

    /// Whether only white space stands between `position` and the next tag or the end of the file.
    fn is_before_tag(&self, position: usize) -> bool {
        self.blanks[self.tag_from(position)] <= position
    }
}

fn windows_1252(byte: &u8) -> char {
    match byte {
        0x80..=0x9f => WINDOWS_1252[usize::from(byte - 0x80)],
        _ => char::from(*byte),
    }
}

/// The tags of a text: each from the last "<" before its ">".
fn tags_of(text: &str) -> Vec<Tag> {
    let mut tags = Vec::new();
    let mut open = None;
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'<' => open = Some(at),
            b'>' => {
                if let Some(start) = open.take() {
                    if let Some(kind) = tag_kind(&text[start + 1..at]) {
                        tags.push(Tag {
                            start,
                            end: at + 1,
                            kind,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    tags
}

/// What stands between "<" and ">" as a tag; none for text.
fn tag_kind(inside: &str) -> Option<TagKind> {
    if inside.eq_ignore_ascii_case("eor") {
        return Some(TagKind::EndOfRecord);
    }
    if inside.eq_ignore_ascii_case("eoh") {
        return Some(TagKind::EndOfHeader);
    }
    field_tag(inside).or_else(|| {
        let inside = inside.trim_start_matches(' ');
        let is_of_name = |c: char| c.is_alphanumeric() || c == '_';
        // A name that nothing follows is text.
        let end = inside.find(|c| !is_of_name(c))?;
        place_of(&inside[..end]).map(TagKind::Malformed)
    })
}

fn field_tag(inside: &str) -> Option<TagKind> {
    let (name, rest) = inside.split_once(':')?;
    let name = name.trim_matches(' ');
    let is_name = !name.is_empty()
        && !name
            .chars()
            .any(|c| matches!(c, ',' | '{' | '}') || c.is_control());
    let (length, indicator) = match rest.split_once(':') {
        Some((length, indicator)) => (length, Some(indicator)),
        None => (rest, None),
    };
    let is_length = !length.is_empty() && length.bytes().all(|b| b.is_ascii_digit());
    let is_indicator =
        |text: &str| text.len() == 1 && text.bytes().all(|b| b.is_ascii_alphabetic());
    if !is_name || !is_length || !indicator.is_none_or(is_indicator) {
        return None;
    }
    let name = match place_of(name) {
        Some(place) => Name::OfRecord(place),
        None if name.eq_ignore_ascii_case("programid") => Name::ProgramId,
        None => Name::Other,
    };
    // A length too large to count is beyond the end of any file.
    let length = length.parse().unwrap_or(usize::MAX);
    Some(TagKind::Field { name, length })
}

fn place_of(name: &str) -> Option<usize> {
    FIELD_NAMES
        .iter()
        .position(|known| known.eq_ignore_ascii_case(name))
}

/// The number of characters before every BLOCK-th byte of a text, so that a length in characters
/// is counted without reading over the text again for each value.
struct CharacterCount {
    /// Empty for a text whose characters are its bytes.
    before: Vec<usize>,
}

const BLOCK: usize = 64;

/// Whether a byte of UTF-8 begins a character.
fn begins_character(byte: &u8) -> bool {
    byte & 0xc0 != 0x80
}

impl CharacterCount {
    fn new(text: &str) -> Self {
        if text.is_ascii() {
            return Self { before: Vec::new() };
        }
        let mut count = 0;
        let before = text
            .as_bytes()
            .chunks(BLOCK)
            .map(|block| {
                let before = count;
                count += block.iter().filter(|b| begins_character(b)).count();
                before
            })
            .collect();
        Self { before }
    }

    /// The end of `length` characters from `start`; none beyond the end of the text.
    fn end(&self, text: &str, start: usize, length: usize) -> Option<usize> {
        if self.before.is_empty() {
            return start.checked_add(length).filter(|end| *end <= text.len());
        }
        if length == 0 {
            return Some(start);
        }
        let bytes = text.as_bytes();
        let block = start / BLOCK;
        // A start at the end of the text can lie behind the last block.
        let before_start = self.before.get(block)?
            + bytes[block * BLOCK..start]
                .iter()
                .filter(|b| begins_character(b))
                .count();
        let wanted = before_start.checked_add(length)?;
        let block = self.before.partition_point(|count| *count <= wanted) - 1;
        let mut count = self.before[block];
        for (at, byte) in bytes.iter().enumerate().skip(block * BLOCK) {
            if begins_character(byte) {
                if count == wanted {
                    return Some(at);
                }
                count += 1;
            }
        }
        (count == wanted).then_some(text.len())
    }
}
