//! The values of a log import ('CL-010-18'): the limits for a file, the faults of a value, and the
//! corrections that give a faulty value a reading.
//!
//! ADIF 3.1.8 knows none of these corrections. Other log programs write such values, and one of
//! them shall neither cost the operator the QSO nor refuse a whole log.

use std::borrow::Cow;

use crate::dates;
use crate::limits::log_limits::FIELD_CHARACTERS_MAX;
use crate::port::ADIFaultKind;
use crate::record;

/// A value of a file, judged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Judged {
    /// The value as it reads, corrected where it was faulty; absent where it has no reading.
    pub(crate) reading: Option<String>,
    /// Its first fault.
    pub(crate) fault: Option<ADIFaultKind>,
}

/// Judges `text`, the value of the field `name`, which the reading of its tag found to have
/// `fault`: corrects it fault by fault.
pub(crate) fn judge(name: &str, text: &str, mut fault: Option<ADIFaultKind>) -> Judged {
    let mut value = Cow::Borrowed(text);
    if let Some((end, _)) = text.char_indices().nth(FIELD_CHARACTERS_MAX) {
        fault.get_or_insert(ADIFaultKind::FieldTooLong);
        value = Cow::Borrowed(&text[..end]);
    }
    if value.chars().any(char::is_control) {
        fault.get_or_insert(ADIFaultKind::UnsupportedCharacter);
        value = Cow::Owned(without_controls(&value));
    }
    if !within_limits(name, &value) {
        fault.get_or_insert(ADIFaultKind::InvalidValue);
        value = Cow::Owned(within_reach(name, value.trim_matches(is_space)));
    }
    let has_reading = !value.is_empty() && within_limits(name, &value);
    Judged {
        reading: has_reading.then(|| match name {
            "app_wsjtrust_contact_id" => value.to_ascii_lowercase(),
            _ => value.into_owned(),
        }),
        fault,
    }
}

/// White space: blank, tab, carriage return and line feed.
pub(crate) fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// `value` with a blank for each line end and each tab, and without any other control character.
/// Several in a row become as many blanks: nothing of the text is judged to be too much.
fn without_controls(value: &str) -> String {
    value
        .replace("\r\n", " ")
        .chars()
        .map(|c| if is_space(c) { ' ' } else { c })
        .filter(|c| !c.is_control())
        .collect()
}

/// What a value outside the limits becomes by the corrections of its field; itself where none
/// fits.
fn within_reach(name: &str, value: &str) -> String {
    match name {
        "qso_date" | "qso_date_off" | "lotw_qslsdate" | "lotw_qslrdate" | "qslrdate"
        | "eqsl_qslrdate" => ["dddd-dd-dd", "dddd/dd/dd", "dddd.dd.dd"]
            .iter()
            .find_map(|form| digits_of(value, form)),
        "time_on" | "time_off" => ["dd:dd", "dd:dd:dd"]
            .iter()
            .find_map(|form| digits_of(value, form)),
        "band" => Some(value.chars().filter(|c| !is_space(*c)).collect()),
        "gridsquare" | "my_gridsquare" => value
            .get(..8)
            .filter(|locator| is_maidenhead(locator))
            .map(str::to_owned),
        "freq" | "freq_rx" => Some(with_point(without_unit(value, "MHz"), |_| true)),
        // Three digits after a comma can be thousands.
        "tx_pwr" => Some(with_point(without_unit(value, "W"), |digits| {
            (1..=2).contains(&digits)
        })),
        _ => None,
    }
    .unwrap_or_else(|| value.to_owned())
}

/// The digits of a value written in `form`, where d stands for a digit and all else for itself.
fn digits_of(value: &str, form: &str) -> Option<String> {
    let fits = value.len() == form.len()
        && value.bytes().zip(form.bytes()).all(|(v, f)| match f {
            b'd' => v.is_ascii_digit(),
            _ => v == f,
        });
    fits.then(|| value.chars().filter(char::is_ascii_digit).collect())
}

/// `value` without the unit after its number and the white space before that.
fn without_unit<'a>(value: &'a str, unit: &str) -> &'a str {
    value
        .len()
        .checked_sub(unit.len())
        .and_then(|at| Some((value.get(..at)?, value.get(at..)?)))
        .filter(|(_, end)| end.eq_ignore_ascii_case(unit))
        .map_or(value, |(number, _)| number.trim_end_matches(is_space))
}

/// `value` with a point for its one comma where it has no point and `fits` takes the number of
/// characters after the comma.
fn with_point(value: &str, fits: impl Fn(usize) -> bool) -> String {
    match value.split_once(',') {
        Some((whole, fraction))
            if !value.contains('.') && !fraction.contains(',') && fits(fraction.len()) =>
        {
            format!("{whole}.{fraction}")
        }
        _ => value.to_owned(),
    }
}

/// Whether a value without a control character lies within the limits for a file.
fn within_limits(name: &str, value: &str) -> bool {
    let length_in = |low: usize, high: usize| (low..=high).contains(&value.chars().count());
    match name {
        "call" | "station_callsign" | "operator" => {
            length_in(1, 32) && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '/')
        }
        "gridsquare" | "my_gridsquare" => is_maidenhead(value),
        "mode" | "submode" => {
            length_in(1, 32)
                && value.chars().all(|c| matches!(c, ' '..='~'))
                && !value.starts_with(' ')
                && !value.ends_with(' ')
        }
        "rst_sent" | "rst_rcvd" => length_in(0, 16),
        "qso_date" | "qso_date_off" | "lotw_qslsdate" | "lotw_qslrdate" | "qslrdate"
        | "eqsl_qslrdate" => dates::is_import_date(value),
        "time_on" | "time_off" => dates::parse_time(value).is_some(),
        "band" => record::is_band(value),
        "prop_mode" => one_of(value, &PROPAGATION_MODES),
        "freq" | "freq_rx" | "tx_pwr" => record::is_positive_decimal(value),
        "app_wsjtrust_contact_id" => is_uuid(value),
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
        && b.get(2..4).is_none_or(|d| d.iter().all(u8::is_ascii_digit))
        && b.get(4..6)
            .is_none_or(|s| s.iter().all(|c| letters(*c, b'X')))
        && b.get(6..8).is_none_or(|d| d.iter().all(u8::is_ascii_digit))
}

/// A UUID, 8-4-4-4-12 hexadecimal digits, in either case.
fn is_uuid(value: &str) -> bool {
    let groups: Vec<&str> = value.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()))
}
