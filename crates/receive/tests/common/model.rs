//! The values the crate does not hold: read from the SysmlModel, the definition DecodeQuality of
//! docs/sysml/receive/Receive.sysml.

use super::signal::{read_text, repository_file};

/// The text of the value of an attribute of an `attribute def` of Receive.sysml.
fn value(definition: &str, name: &str) -> String {
    let path = repository_file("docs/sysml/receive/Receive.sysml");
    let text = read_text(&path);
    let (_, rest) = text
        .split_once(&format!("attribute def {definition} {{"))
        .unwrap_or_else(|| panic!("{definition} in {}", path.display()));
    let (body, _) = rest.split_once("\n    }").expect("the definition's end");
    let (_, rest) = body
        .split_once(&format!("attribute {name} : "))
        .unwrap_or_else(|| panic!("{name} in {definition}"));
    let (_, rest) = rest.split_once(" = ").expect("a value");
    let (value, _) = rest.split_once(';').expect("the value's end");
    value.trim().into()
}

pub fn text(definition: &str, name: &str) -> String {
    value(definition, name).trim_matches('"').into()
}

/// A value of DecodeQuality.
pub fn quality(name: &str) -> f64 {
    let value = value("DecodeQuality", name);
    value.parse().unwrap_or_else(|e| panic!("{value}: {e}"))
}
