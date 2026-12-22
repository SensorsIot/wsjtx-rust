//! What a decoded message names, and the rules of callsigns and entries ranking applies.

use crate::band_picture::{CallsignField, CallsignFieldKind, DecodedMessage, PayloadFields};
use crate::geo::grid4;
use crate::qso::QSOExchangeKind;
use crate::types::{DXpeditionAddressee, RankedMessage};

/// The parts of a callsign the prefix key drops ('CL-010-13').
const PREFIX_DROPPED_PARTS: [&str; 10] = ["P", "M", "MM", "AM", "A", "E", "J", "QRP", "B", "R"];

/// The longest entry of the ignore list and the wanted list (WantedEntry::pattern).
const ENTRY_MAX_CHARS: usize = 13;

/// The end of a message that is no call: RRR, RR73 or 73.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signoff {
    Rrr,
    Rr73,
    SeventyThree,
}

/// One decoded message as one RankedMessage reads it; a DXpedition message gives two.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct View {
    pub addressee: Option<DXpeditionAddressee>,
    /// The other station's callsign, in capitals.
    pub other: Option<String>,
    /// The callsign the message goes to, in capitals.
    pub first: Option<String>,
    /// Every callsign the fields name, in capitals.
    pub named: Vec<String>,
    pub cq: bool,
    pub cq_directive: Option<String>,
    pub signoff: Option<Signoff>,
    /// The first four characters of the grid locator in the message.
    pub grid: Option<String>,
    /// The state or province of a QSO exchange.
    pub state: Option<String>,
}

impl View {
    /// The message goes to the shack's callsign and is no RR73 and no 73, or is one of a station in
    /// keptCallsigns, whose unlogged QSO it lets go on; an RR73 of a DXpedition message lets none
    /// ('CL-097-02').
    pub(crate) fn calls(&self, my_call: &str, kept_callsigns: &[String]) -> bool {
        let is_kept = || {
            self.addressee.is_none()
                && self.other.as_deref().is_some_and(|other| {
                    kept_callsigns
                        .iter()
                        .any(|kept| kept.trim().eq_ignore_ascii_case(other))
                })
        };
        self.to(my_call)
            && (!matches!(self.signoff, Some(Signoff::Rr73 | Signoff::SeventyThree)) || is_kept())
    }

    /// The message goes to the shack's callsign.
    pub(crate) fn to(&self, my_call: &str) -> bool {
        self.first.as_deref() == Some(my_call)
    }

    /// An RR73 or a 73, with `rrr` also an RRR, to another callsign than the shack's.
    pub(crate) fn signoff_to_other(&self, my_call: &str, rrr: bool) -> bool {
        let signoff = match self.signoff {
            Some(Signoff::Rr73 | Signoff::SeventyThree) => true,
            Some(Signoff::Rrr) => rrr,
            None => false,
        };
        signoff && self.first.is_some() && !self.to(my_call)
    }
}

/// Whether a RankedMessage is of a station that calls the station: its decoded message, as this
/// RankedMessage reads it, goes to the shack's callsign and is no RR73 and no 73, or is one of a
/// station in `kept_callsigns` (QSO::keptCallsigns) ('CL-097-02').
pub fn calls_the_station(
    ranked: &RankedMessage,
    callsign: &str,
    kept_callsigns: &[String],
) -> bool {
    let callsign = callsign.trim().to_ascii_uppercase();
    views(&ranked.decoded_message)
        .iter()
        .find(|view| view.addressee == ranked.dxpedition_addressee)
        .is_some_and(|view| view.calls(&callsign, kept_callsigns))
}

/// The views of a decoded message: one, or two for a DXpedition message, in the order of
/// their DXpeditionAddressee.
pub(crate) fn views(message: &DecodedMessage) -> Vec<View> {
    let empty = View {
        addressee: None,
        other: None,
        first: None,
        named: Vec::new(),
        cq: false,
        cq_directive: None,
        signoff: None,
        grid: None,
        state: None,
    };
    let Some(fields) = &message.fields else {
        return vec![empty];
    };
    let content_signoff = signoff_word(message.content.split_whitespace().last());
    match fields {
        PayloadFields::FreeText(_) | PayloadFields::Telemetry(_) => vec![empty],
        PayloadFields::Standard(f) => {
            let other = field_call(&f.from_callsign);
            let (cq, cq_directive) = cq_of(&f.to_callsign, &message.content, other.as_deref());
            let signoff = match f.exchange.exchange_kind {
                QSOExchangeKind::RogerOr73 => {
                    signoff_word(f.exchange.text_value.as_deref()).or(content_signoff)
                }
                _ => None,
            };
            let grid = match f.exchange.exchange_kind {
                QSOExchangeKind::Grid => f
                    .exchange
                    .text_value
                    .as_deref()
                    .and_then(|t| grid4(t.trim_start_matches("R "))),
                _ => None,
            };
            vec![pair_view(
                &f.to_callsign,
                &f.from_callsign,
                cq,
                cq_directive,
                signoff,
                grid,
                None,
            )]
        }
        PayloadFields::RttyRoundup(f) => {
            let state = match f.exchange.exchange_kind {
                QSOExchangeKind::StateOrProvince => f
                    .exchange
                    .text_value
                    .as_deref()
                    .map(|s| s.trim().to_ascii_uppercase()),
                _ => None,
            };
            vec![pair_view(
                &f.to_callsign,
                &f.from_callsign,
                false,
                None,
                None,
                None,
                state,
            )]
        }
        PayloadFields::FieldDay(f) => vec![pair_view(
            &f.to_callsign,
            &f.from_callsign,
            false,
            None,
            None,
            None,
            None,
        )],
        PayloadFields::EuVhf(f) => vec![pair_view(
            &f.to_callsign,
            &f.from_callsign,
            false,
            None,
            None,
            grid4(&f.locator),
            None,
        )],
        PayloadFields::Nonstandard(f) => {
            let (sender, to) = if f.cq {
                (&f.full_callsign, None)
            } else if f.hash_second {
                (&f.hashed_callsign, Some(&f.full_callsign))
            } else {
                (&f.full_callsign, Some(&f.hashed_callsign))
            };
            let other = field_call(sender);
            let cq_directive = if f.cq {
                content_directive(&message.content, other.as_deref())
            } else {
                None
            };
            let mut named: Vec<String> = Vec::new();
            named.extend(to.and_then(field_call));
            named.extend(other.clone());
            vec![View {
                addressee: None,
                other,
                first: to.and_then(field_call),
                named,
                cq: f.cq,
                cq_directive,
                signoff: signoff_word(Some(f.roger_word.as_str())),
                grid: None,
                state: None,
            }]
        }
        PayloadFields::Dxpedition(f) => {
            let other = field_call(&f.hashed_callsign);
            let first = field_call(&f.first_callsign);
            let second = field_call(&f.second_callsign);
            let named: Vec<String> = [first.clone(), second.clone(), other.clone()]
                .into_iter()
                .flatten()
                .collect();
            let view = |addressee, to: Option<String>, signoff| View {
                addressee: Some(addressee),
                other: other.clone(),
                first: to,
                named: named.clone(),
                cq: false,
                cq_directive: None,
                signoff,
                grid: None,
                state: None,
            };
            vec![
                view(
                    DXpeditionAddressee::FirstCallsign,
                    first.clone(),
                    Some(Signoff::Rr73),
                ),
                view(DXpeditionAddressee::SecondCallsign, second.clone(), None),
            ]
        }
    }
}

/// A view of a message with a callsign it goes to and one that sends it.
fn pair_view(
    to: &CallsignField,
    from: &CallsignField,
    cq: bool,
    cq_directive: Option<String>,
    signoff: Option<Signoff>,
    grid: Option<String>,
    state: Option<String>,
) -> View {
    let other = field_call(from);
    let first = field_call(to);
    let named = [first.clone(), other.clone()]
        .into_iter()
        .flatten()
        .collect();
    View {
        addressee: None,
        other,
        first,
        named,
        cq,
        cq_directive,
        signoff,
        grid,
        state,
    }
}

/// The callsign a field names: a callsign, or a hashed callsign receive has filled in.
pub(crate) fn field_call(field: &CallsignField) -> Option<String> {
    let text = field.text.as_deref()?.trim();
    let call = match field.callsign_kind {
        CallsignFieldKind::IsCallsign => text,
        CallsignFieldKind::IsHash => text.trim_start_matches('<').trim_end_matches('>'),
        CallsignFieldKind::IsToken => return None,
    };
    if call.is_empty() || call.contains("...") {
        None
    } else {
        Some(call.to_ascii_uppercase())
    }
}

/// Whether a field is a CQ token, and the CQ directive of the CQ.
fn cq_of(field: &CallsignField, content: &str, other: Option<&str>) -> (bool, Option<String>) {
    if field.callsign_kind != CallsignFieldKind::IsToken {
        return (false, None);
    }
    let token = field
        .text
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    let Some(rest) = token.strip_prefix("CQ") else {
        return (false, None);
    };
    if rest.is_empty() {
        return (true, content_directive(content, other));
    }
    match rest.strip_prefix(' ').or_else(|| rest.strip_prefix('_')) {
        Some(word) if !word.trim().is_empty() => (true, Some(word.trim().to_string())),
        _ => (false, None),
    }
}

/// The words between CQ and the other station's callsign in a message's text.
fn content_directive(content: &str, other: Option<&str>) -> Option<String> {
    let words: Vec<String> = content
        .split_whitespace()
        .map(str::to_ascii_uppercase)
        .collect();
    let start = words.iter().position(|w| w == "CQ")? + 1;
    let other = other?;
    let end = words
        .iter()
        .skip(start)
        .position(|w| w.trim_start_matches('<').trim_end_matches('>') == other)?
        + start;
    if end > start {
        Some(words[start..end].join(" "))
    } else {
        None
    }
}

fn signoff_word(word: Option<&str>) -> Option<Signoff> {
    match word?.trim().to_ascii_uppercase().as_str() {
        "RRR" => Some(Signoff::Rrr),
        "RR73" => Some(Signoff::Rr73),
        "73" => Some(Signoff::SeventyThree),
        _ => None,
    }
}

/// An entry matches the whole callsign: "*" any run, "?" one character ('CL-042-09').
pub(crate) fn entry_matches(entry: &str, callsign: &str) -> bool {
    let p: Vec<char> = entry.to_ascii_uppercase().chars().collect();
    let s: Vec<char> = callsign.to_ascii_uppercase().chars().collect();
    let (mut pi, mut si) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while si < s.len() {
        if pi < p.len() && (p[pi] == '?' || (p[pi] != '*' && p[pi] == s[si])) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, si));
            pi += 1;
        } else if let Some((sp, ss)) = star {
            pi = sp + 1;
            si = ss + 1;
            star = Some((sp, ss + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

/// An entry with neither "*" nor "?" ('CL-124-03').
pub(crate) fn is_exact(entry: &str) -> bool {
    !entry.contains(['*', '?'])
}

/// The form of WantedEntry::pattern: 1 to 13 characters of A to Z, 0 to 9, "/", "*" and "?"
/// with at least one letter.
pub(crate) fn has_entry_form(entry: &str) -> bool {
    let len = entry.chars().count();
    (1..=ENTRY_MAX_CHARS).contains(&len)
        && entry
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '/' | '*' | '?'))
        && entry.chars().any(|c| c.is_ascii_uppercase())
}

/// The entry to name among those that match a callsign: the callsign itself before a
/// pattern, of several patterns the first in the order of callsigns.
pub(crate) fn named_entry<'a>(
    entries: impl Iterator<Item = &'a str>,
    callsign: &str,
) -> Option<&'a str> {
    let mut best: Option<&str> = None;
    for entry in entries.filter(|e| entry_matches(e, callsign)) {
        let exact = is_exact(entry);
        best = match best {
            None => Some(entry),
            Some(b) if is_exact(b) => Some(b),
            Some(_) if exact => Some(entry),
            Some(b) => Some(if entry.as_bytes() < b.as_bytes() {
                entry
            } else {
                b
            }),
        };
    }
    best
}

/// The callsign guard of 'CL-097-02': at least three characters, a digit, a letter, no
/// ending /R.
pub(crate) fn passes_guard(callsign: &str) -> bool {
    callsign.chars().count() >= 3
        && callsign.chars().any(|c| c.is_ascii_digit())
        && callsign.chars().any(|c| c.is_ascii_alphabetic())
        && !callsign.ends_with("/R")
}

/// The prefix key of a callsign ('CL-010-13'); none when no part is left.
pub(crate) fn prefix_key(callsign: &str) -> Option<String> {
    let upper = callsign.trim().to_ascii_uppercase();
    let parts: Vec<&str> = upper
        .split('/')
        .filter(|p| !p.is_empty() && !PREFIX_DROPPED_PARTS.contains(p))
        .collect();
    match parts.as_slice() {
        [] => None,
        [one] => Some(part_prefix(one)),
        [a, b] if is_single_digit(b) || is_single_digit(a) => {
            let (part, digit) = if is_single_digit(b) { (a, b) } else { (b, a) };
            let mut prefix = part_prefix(part);
            prefix.pop();
            prefix.push_str(digit);
            Some(prefix)
        }
        [a, b, ..] => Some(part_prefix(if b.len() < a.len() { b } else { a })),
    }
}

fn is_single_digit(part: &str) -> bool {
    part.len() == 1 && part.as_bytes()[0].is_ascii_digit()
}

/// One part: its letters and digits up to its last digit; without a digit its first two
/// characters and 0.
fn part_prefix(part: &str) -> String {
    match part.rfind(|c: char| c.is_ascii_digit()) {
        Some(last) => part[..=last].to_string(),
        None => {
            let mut p: String = part.chars().take(2).collect();
            p.push('0');
            p
        }
    }
}

#[cfg(test)]
mod tests;
