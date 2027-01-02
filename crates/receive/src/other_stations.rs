//! Whom a decoded message decodes and whom it lets hear ('CL-007-13'), and whether Rx Frequency
//! shows it ('CL-007-17').

use crate::message::{CallsignField, CallsignFieldKind, PayloadFields};
use crate::neighbours::Activity;

/// What a decoded message tells of OtherStations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told<'a> {
    /// An OtherStation is decoded.
    pub decoded: bool,
    /// The callsign of the OtherStation heard.
    pub heard: Option<&'a str>,
}

/// What a decoded message tells of OtherStations a shack hears.
pub fn told_by<'a>(fields: Option<&'a PayloadFields>, own_callsign: &str) -> Told<'a> {
    // The from, and the field that names an OtherStation heard.
    let (from, names) = match fields {
        Some(PayloadFields::Standard(fields)) => {
            (Some(&fields.from_callsign), Some(&fields.from_callsign))
        }
        Some(PayloadFields::FieldDay(fields)) => {
            (Some(&fields.from_callsign), Some(&fields.from_callsign))
        }
        Some(PayloadFields::RttyRoundup(fields)) => {
            (Some(&fields.from_callsign), Some(&fields.from_callsign))
        }
        Some(PayloadFields::Nonstandard(fields)) if fields.cq => {
            (Some(&fields.full_callsign), Some(&fields.full_callsign))
        }
        Some(PayloadFields::Nonstandard(fields)) if fields.hash_second => {
            (Some(&fields.hashed_callsign), None)
        }
        Some(PayloadFields::Nonstandard(fields)) => (Some(&fields.full_callsign), None),
        Some(PayloadFields::EuVhf(fields)) => (Some(&fields.from_callsign), None),
        Some(
            PayloadFields::FreeText(_) | PayloadFields::Telemetry(_) | PayloadFields::Dxpedition(_),
        )
        | None => (None, None),
    };
    if from.is_some_and(|from| shows(from, own_callsign)) {
        return Told {
            decoded: false,
            heard: None,
        };
    }
    Told {
        decoded: true,
        heard: names
            .filter(|field| field.callsign_kind == CallsignFieldKind::IsCallsign)
            .and_then(|field| field.text.as_deref()),
    }
}

/// The text of the field shows the callsign, in angle brackets or not.
fn shows(field: &CallsignField, callsign: &str) -> bool {
    let shown = field.text.as_deref().unwrap_or_default();
    !callsign.is_empty() && without_brackets(shown).eq_ignore_ascii_case(callsign)
}

fn without_brackets(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '<' | '>')).collect()
}

/// What Rx Frequency judges a decoded message by.
pub struct Routing<'a> {
    /// The shack's callsign in capitals; empty without one.
    pub own_callsign: &'a str,
    /// The callsign of the QSO's OtherStation in capitals; empty without one.
    pub other_callsign: &'a str,
    /// The Rx offset.
    pub rx_offset_hz: i64,
    /// The activity in force.
    pub activity: Activity,
}

/// Whether Rx Frequency shows a decoded message.
pub fn is_for_rx_frequency(text: &str, frequency_hz: f64, routing: &Routing<'_>) -> bool {
    /// The farthest offset of a message from the Rx offset.
    const WITHIN_HZ: i64 = 10;
    /// The word before the first callsign of an RTTY Roundup message that thanks.
    const THANKS: &str = "TU;";
    let text = without_brackets(text);
    let mut words = text.split(' ').filter(|word| !word.is_empty());
    if words.clone().nth(1).is_some() {
        let distance = frequency_hz.round() as i64 - routing.rx_offset_hz;
        if distance.abs() <= WITHIN_HZ && routing.activity != Activity::Hound {
            return true;
        }
        let first_callsign = words.find(|&word| word != THANKS);
        if !routing.own_callsign.is_empty() && first_callsign == Some(routing.own_callsign) {
            return true;
        }
    }
    let base = base_callsign(routing.own_callsign);
    !base.is_empty()
        && !routing.other_callsign.is_empty()
        && text.contains(&format!("{base} {}", routing.other_callsign))
}

/// The base of a callsign in capitals ('CL-039-28').
fn base_callsign(callsign: &str) -> &str {
    /// The endings of step 3 of 'CL-055-03' that are no single digit.
    const ENDINGS: [&str; 13] = [
        "A", "M", "P", "Q", "R", "QRP", "FD", "FF", "AM", "MM", "LH", "LT", "LGT",
    ];
    let mut base = callsign;
    while let Some((before, ending)) = base.rsplit_once('/') {
        let is_digit = ending.len() == 1 && ending.bytes().all(|b| b.is_ascii_digit());
        if !is_digit && !ENDINGS.contains(&ending) {
            break;
        }
        base = before;
    }
    match base.split_once('/') {
        Some((before, after)) if after.len() >= before.len() => after,
        Some((before, _)) => before,
        None => base,
    }
}
