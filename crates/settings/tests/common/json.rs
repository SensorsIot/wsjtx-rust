//! A JSON reader and writer of the tests' own, so that the form of the settings' files is
//! judged independently of the product's.

use std::collections::BTreeMap;
use std::iter::Peekable;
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
