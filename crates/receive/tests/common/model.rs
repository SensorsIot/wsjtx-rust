//! The values of the corpora, which the crate does not hold: read from the SysmlModel, the
//! definitions DecodeQuality, NoTransmissionCorpus, Repeatability and DecodeBudgets of
//! docs/sysml/receive/Receive.sysml.

#![allow(dead_code)]

use super::signal::{read_text, repository_file};

/// The text of the value of an attribute of an `attribute def`.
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

pub fn number(definition: &str, name: &str) -> f64 {
    let value = value(definition, name);
    value.parse().unwrap_or_else(|e| panic!("{value}: {e}"))
}

pub fn numbers(definition: &str, name: &str) -> Vec<f64> {
    let value = value(definition, name);
    value
        .trim_matches(['(', ')'])
        .split(',')
        .map(|n| n.trim().parse().unwrap_or_else(|e| panic!("{value}: {e}")))
        .collect()
}

pub fn text(definition: &str, name: &str) -> String {
    value(definition, name).trim_matches('"').into()
}

/// A value of DecodeQuality.
pub fn quality(name: &str) -> f64 {
    number("DecodeQuality", name)
}
