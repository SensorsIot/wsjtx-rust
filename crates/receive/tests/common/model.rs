//! The values the crate does not hold: read from the SysmlModel, the definitions DecodeQuality,
//! NoTransmissionCorpus, Repeatability and DecodeBudgets of docs/sysml/receive/Receive.sysml, and
//! OperatingModeFigures of docs/sysml/settings/Settings.sysml.

#![allow(dead_code)]

use super::signal::{read_text, repository_file};

/// The text of the value of an attribute of an `attribute def` of this file.
fn value_in(file: &str, definition: &str, name: &str) -> String {
    let path = repository_file(file);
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

fn value(definition: &str, name: &str) -> String {
    value_in("docs/sysml/receive/Receive.sysml", definition, name)
}

fn parse(value: &str) -> f64 {
    value.parse().unwrap_or_else(|e| panic!("{value}: {e}"))
}

pub fn number(definition: &str, name: &str) -> f64 {
    parse(&value(definition, name))
}

pub fn numbers(definition: &str, name: &str) -> Vec<f64> {
    let value = value(definition, name);
    value
        .trim_matches(['(', ')'])
        .split(',')
        .map(|n| parse(n.trim()))
        .collect()
}

pub fn text(definition: &str, name: &str) -> String {
    value(definition, name).trim_matches('"').into()
}

/// A value of DecodeQuality.
pub fn quality(name: &str) -> f64 {
    number("DecodeQuality", name)
}

/// A value of OperatingModeFigures.
pub fn figure(name: &str) -> f64 {
    let file = "docs/sysml/settings/Settings.sysml";
    parse(&value_in(file, "OperatingModeFigures", name))
}
