//! A JSON reader and writer of the tests' own, so that the form of the settings' files is
//! judged independently of the product's; and with it the record of an unfinished change of the
//! settings, written by the tests as the product's own FileStorage writes it
//! (crates/settings/src/files.rs, Change): one JSON object whose list `changes` names each file,
//! where what it held before stands, and where its new text waits.

use std::collections::BTreeMap;
use std::fs;
use std::iter::Peekable;
use std::path::{Path, PathBuf};
use std::str::Chars;

/// A JSON value. A number is its text, so that 3, 3.0 and 3e0 are three values; the members of
/// an object have no order.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(String),
    Text(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    /// Reads a text that is one JSON value; an object that names a member twice is none.
    #[track_caller]
    pub fn read(text: &str) -> Json {
        let mut chars = text.chars().peekable();
        let value = value(&mut chars).unwrap_or_else(|| panic!("no JSON: {text}"));
        blanks(&mut chars);
        assert_eq!(chars.next(), None, "text after the value: {text}");
        value
    }

    pub fn text(of: &str) -> Json {
        Json::Text(of.into())
    }

    /// The members of an object.
    #[track_caller]
    pub fn members(&mut self) -> &mut BTreeMap<String, Json> {
        match self {
            Json::Object(members) => members,
            other => panic!("no object: {other:?}"),
        }
    }

    /// The member at the end of this path of member names.
    #[track_caller]
    pub fn at(&mut self, path: &[&str]) -> &mut Json {
        path.iter().fold(self, |object, name| {
            object
                .members()
                .get_mut(*name)
                .unwrap_or_else(|| panic!("no member {name}"))
        })
    }

    pub fn write(&self) -> String {
        match self {
            Json::Null => "null".into(),
            Json::Bool(b) => b.to_string(),
            Json::Number(n) => n.clone(),
            Json::Text(t) => quoted(t),
            Json::Array(values) => {
                let values: Vec<String> = values.iter().map(Json::write).collect();
                format!("[{}]", values.join(","))
            }
            Json::Object(members) => {
                let members: Vec<String> = members
                    .iter()
                    .map(|(name, value)| format!("{}:{}", quoted(name), value.write()))
                    .collect();
                format!("{{{}}}", members.join(","))
            }
        }
    }
}

/// A text as JSON writes it.
pub fn quoted(text: &str) -> String {
    let inner: String = text
        .chars()
        .map(|c| match c {
            '"' => "\\\"".into(),
            '\\' => "\\\\".into(),
            c if (c as u32) < 0x20 => format!("\\u{:04x}", c as u32),
            c => c.to_string(),
        })
        .collect();
    format!("\"{inner}\"")
}

type Input<'a> = Peekable<Chars<'a>>;

fn blanks(chars: &mut Input) {
    while chars
        .next_if(|c| matches!(c, ' ' | '\t' | '\r' | '\n'))
        .is_some()
    {}
}

fn value(chars: &mut Input) -> Option<Json> {
    blanks(chars);
    match chars.peek()? {
        '"' => text(chars).map(Json::Text),
        '[' => {
            let mut values = Vec::new();
            members(chars, ']', |chars| {
                values.push(value(chars)?);
                Some(())
            })?;
            Some(Json::Array(values))
        }
        '{' => {
            let mut object = BTreeMap::new();
            members(chars, '}', |chars| {
                blanks(chars);
                let name = text(chars)?;
                blanks(chars);
                chars.next_if_eq(&':')?;
                object.insert(name, value(chars)?).is_none().then_some(())
            })?;
            Some(Json::Object(object))
        }
        _ => {
            let mut word = String::new();
            while let Some(c) =
                chars.next_if(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | '.'))
            {
                word.push(c);
            }
            match word.as_str() {
                "null" => Some(Json::Null),
                "true" => Some(Json::Bool(true)),
                "false" => Some(Json::Bool(false)),
                number => number.parse::<f64>().ok().map(|_| Json::Number(word)),
            }
        }
    }
}

/// The members between an opening sign and `close`, with a comma between each two.
fn members(
    chars: &mut Input,
    close: char,
    mut member: impl FnMut(&mut Input) -> Option<()>,
) -> Option<()> {
    chars.next()?;
    blanks(chars);
    if chars.next_if_eq(&close).is_some() {
        return Some(());
    }
    loop {
        member(chars)?;
        blanks(chars);
        match chars.next()? {
            ',' => {}
            c => return (c == close).then_some(()),
        }
    }
}

fn text(chars: &mut Input) -> Option<String> {
    chars.next_if_eq(&'"')?;
    let mut units: Vec<u16> = Vec::new();
    loop {
        let c = match chars.next()? {
            '"' => return String::from_utf16(&units).ok(),
            '\\' => match chars.next()? {
                'u' => {
                    let digits: String = chars.by_ref().take(4).collect();
                    units.push(u16::from_str_radix(&digits, 16).ok()?);
                    continue;
                }
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'b' => '\u{8}',
                'f' => '\u{c}',
                c @ ('"' | '\\' | '/') => c,
                _ => return None,
            },
            c if (c as u32) < 0x20 => return None,
            c => c,
        };
        units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
    }
}

/// The record of a change that ended in its middle.
pub const OPEN_RECORD: &str = "settings_step.open.json";
/// The record of the files of unfinished changes that could not be put back yet.
pub const LEFT_RECORD: &str = "settings_step.left.json";
/// The name the open record gets as the last act of a change: a directory of this name fails each
/// change there after its files are written.
pub const ENDED_RECORD: &str = "settings_step.ended.json";

/// The change of one file.
#[derive(Debug, Clone, Default)]
pub struct Changed {
    pub file: PathBuf,
    /// Where what it held before stands; none: it was not there.
    pub before: Option<PathBuf>,
    /// `before` is the name of a part kept aside or of a copy.
    pub aside: bool,
    /// Where its new text waited; none: the file is taken away.
    pub after: Option<PathBuf>,
    /// The text the change writes; none beside an `after`: the record does not say it, as that of
    /// an earlier version.
    pub written: Option<String>,
}

impl Changed {
    /// The change of a file that was there, by the names the product gives.
    pub fn replaced(file: &Path) -> Self {
        Changed {
            before: Some(beside(file, "before-1")),
            ..Changed::added(file)
        }
    }

    /// The change that writes a file that was not there.
    pub fn added(file: &Path) -> Self {
        Changed {
            file: file.into(),
            before: None,
            aside: false,
            after: Some(beside(file, "after-1")),
            written: None,
        }
    }

    /// The same change, whose record says that it writes this text.
    pub fn writing(self, text: &str) -> Self {
        Changed {
            written: Some(text.into()),
            ..self
        }
    }

    /// Does what the run did before it ended in the middle: the file away, and the text the
    /// record says in its place.
    pub fn done(&self) {
        self.done_with(self.written.as_ref().expect("the text the record says"));
    }

    /// The same with this text.
    pub fn done_with(&self, text: &str) {
        self.moved_away();
        fs::write(&self.file, text).expect("the new text in its place");
    }

    /// Does the first half alone: the file away, nothing in its place.
    pub fn moved_away(&self) {
        if let Some(before) = &self.before {
            fs::rename(&self.file, before).expect("the file moved away");
        }
    }
}

/// The name of a file with this word before its ending.
pub fn beside(file: &Path, word: &str) -> PathBuf {
    let name = file.file_name().and_then(|n| n.to_str()).expect("a name");
    let (stem, ending) = name.rsplit_once('.').expect("an ending");
    file.with_file_name(format!("{stem}.{word}.{ending}"))
}

/// The text of the record of these changes.
pub fn record_text(changes: &[Changed]) -> String {
    let path = |path: &Path| quoted(path.to_str().expect("a path in Unicode"));
    let one = |change: &Changed| {
        let mut members = vec![format!("\"file\":{}", path(&change.file))];
        if let Some(before) = &change.before {
            members.push(format!("\"before\":{}", path(before)));
        }
        members.push(format!("\"aside\":{}", change.aside));
        if let Some(after) = &change.after {
            members.push(format!("\"after\":{}", path(after)));
        }
        if let Some(written) = &change.written {
            members.push(format!("\"written\":{}", quoted(written)));
        }
        format!("{{{}}}", members.join(","))
    };
    let changes: Vec<String> = changes.iter().map(one).collect();
    format!("{{\"changes\":[{}]}}", changes.join(","))
}

/// Writes the open record of these changes in this directory.
pub fn write_record(directory: &Path, changes: &[Changed]) {
    fs::write(directory.join(OPEN_RECORD), record_text(changes)).expect("the record written");
}
